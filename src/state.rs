//! What LEN keeps on disk outside the declarations (LEN-0013): the artifact
//! store, which is content-addressed and lives in the knowledge base, and
//! the state under `.len/state/`, which is a cache and can be deleted at any
//! time. `init` creates a project.

use std::fs;
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use crate::core::digest;
use serde_json::{json, Value};

/// Writes a file whole or not at all: a temporary file beside it, then a
/// rename.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temporary = parent.join(format!(".{name}.{}.tmp", std::process::id()));
    let written = fs::File::create(&temporary)
        .and_then(|mut file| file.write_all(bytes).and_then(|()| file.sync_all()))
        .and_then(|()| fs::rename(&temporary, path));
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

/// A store of immutable artifacts, each named by the digest of its bytes
/// (LEN-0007). The same bytes stored twice are one artifact.
#[derive(Clone, Debug)]
pub struct ArtifactStore {
    root: PathBuf,
}

impl ArtifactStore {
    /// The store kept in this directory. Nothing is created until an
    /// artifact is put.
    pub fn at(root: impl Into<PathBuf>) -> Self {
        ArtifactStore { root: root.into() }
    }

    /// Where the artifact with this digest is kept, if the text is a digest:
    /// `sha256/ab/cdef…` under the store.
    pub fn path(&self, digest: &str) -> Option<PathBuf> {
        let hex = digest::hex(digest)?;
        Some(self.root.join("sha256").join(&hex[..2]).join(&hex[2..]))
    }

    /// Keeps the bytes and returns their digest.
    pub fn put(&self, bytes: &[u8]) -> io::Result<String> {
        let digest = digest::sha256(bytes);
        let path = self.path(&digest).expect("a digest just computed");
        if !path.is_file() {
            write_atomic(&path, bytes)?;
        }
        Ok(digest)
    }

    pub fn contains(&self, digest: &str) -> bool {
        self.path(digest).is_some_and(|path| path.is_file())
    }

    /// The bytes of an artifact. Bytes that no longer hash to their name are
    /// an error, never a result.
    pub fn get(&self, digest: &str) -> io::Result<Vec<u8>> {
        let path = self
            .path(digest)
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "not a digest"))?;
        let bytes = fs::read(path)?;
        if digest::sha256(&bytes) != digest {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("the artifact {digest} was changed after it was stored"),
            ));
        }
        Ok(bytes)
    }
}

/// A result an apply computed and has not yet written to a resource. It is
/// lost with the state, and the next plan then lists its run again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub obligation: String,
    pub backend: String,
    pub version: String,
    pub outcome: String,
    /// The digest of the artifact, which is in the artifact store.
    pub artifact: String,
    pub kind: String,
    pub summary: String,
    /// The values a goal with parameters was answered with.
    pub answers: Vec<crate::core::backend::Answer>,
}

/// The state of one working copy: `.len/state/` under the project.
#[derive(Clone, Debug)]
pub struct State {
    dir: PathBuf,
}

impl State {
    pub fn of(project: &Path) -> Self {
        State {
            dir: project.join(".len").join("state"),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn pending_path(&self, run: &str) -> Option<PathBuf> {
        let hex = digest::hex(run)?;
        Some(self.dir.join("pending").join(format!("{hex}.json")))
    }

    /// The pending result of the run with this digest of inputs, if any. A
    /// missing or unreadable entry is no entry: the cache is never trusted
    /// to be there.
    pub fn pending(&self, run: &str) -> Option<Pending> {
        let text = fs::read_to_string(self.pending_path(run)?).ok()?;
        let value: Value = serde_json::from_str(&text).ok()?;
        let field = |name: &str| value.get(name)?.as_str().map(str::to_string);
        if field("run")? != run {
            return None;
        }
        Some(Pending {
            obligation: field("obligation")?,
            backend: field("backend")?,
            version: field("version")?,
            outcome: field("outcome")?,
            artifact: field("artifact")?,
            kind: field("kind")?,
            summary: field("summary")?,
            answers: value
                .get("answers")
                .and_then(|answers| serde_json::from_value(answers.clone()).ok())
                .unwrap_or_default(),
        })
    }

    /// Keeps a result as pending. The write is atomic: after a crash the
    /// result is there whole or not at all.
    pub fn keep(&self, run: &str, pending: &Pending) -> io::Result<()> {
        let path = self
            .pending_path(run)
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "not a digest"))?;
        let value = json!({
            "run": run,
            "obligation": pending.obligation,
            "backend": pending.backend,
            "version": pending.version,
            "outcome": pending.outcome,
            "artifact": pending.artifact,
            "kind": pending.kind,
            "summary": pending.summary,
            "answers": pending.answers,
        });
        let mut text = serde_json::to_string_pretty(&value).map_err(io::Error::other)?;
        text.push('\n');
        write_atomic(&path, text.as_bytes())
    }

    /// Forgets a pending result, once a resource that holds it is written.
    pub fn settle(&self, run: &str) -> io::Result<()> {
        match self.pending_path(run).map(fs::remove_file) {
            Some(Err(error)) if error.kind() != ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// Takes the lock of the working copy for the life of the value. A
    /// second process gets `AlreadyExists`.
    pub fn lock(&self) -> io::Result<Lock> {
        fs::create_dir_all(&self.dir)?;
        let path = self.dir.join("lock");
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        writeln!(file, "{}", std::process::id())?;
        Ok(Lock { path })
    }
}

/// The lock of a working copy, released when dropped. It protects the cache,
/// not the knowledge base.
#[derive(Debug)]
pub struct Lock {
    path: PathBuf,
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// What the state and the machine-local settings are called in `.gitignore`.
const IGNORED: &[&str] = &[".len/state/", ".len/local.toml"];

const CONFIG: &str = "\
# The configuration of this LEN project (LEN-0013). Committed.
#
# A target is a knowledge base `len apply` may write. With none declared, the
# project itself is the target, and what LEN creates goes under `len/`.
#
# [target.kb]
# kind = \"hmd\"
# vault = \"../knowledge-base\"
# root = \"len\"
";

/// Makes `dir` a project: `.len/config.toml`, and the `.gitignore` entries
/// for the state and the machine-local settings. Returns one line for each
/// thing it did; it does nothing twice.
pub fn init(dir: &Path) -> io::Result<Vec<String>> {
    let mut done = Vec::new();
    let config = dir.join(".len").join("config.toml");
    if !config.exists() {
        write_atomic(&config, CONFIG.as_bytes())?;
        done.push("created .len/config.toml".to_string());
    }
    let ignore = dir.join(".gitignore");
    let mut text = match fs::read_to_string(&ignore) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    let missing: Vec<&str> = IGNORED
        .iter()
        .copied()
        .filter(|entry| !text.lines().any(|line| line.trim() == *entry))
        .collect();
    if !missing.is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        for entry in &missing {
            text.push_str(entry);
            text.push('\n');
        }
        write_atomic(&ignore, text.as_bytes())?;
        done.push(format!("added {} to .gitignore", missing.join(" and ")));
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh directory under the system's temporary directory.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("len-state-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a directory");
        dir
    }

    fn pending() -> Pending {
        Pending {
            obligation: "prove C in K".into(),
            backend: "horn".into(),
            version: "1".into(),
            outcome: "satisfied".into(),
            artifact: digest::sha256(b"proof"),
            kind: "derivation".into(),
            summary: "proved in 2 clause steps".into(),
            answers: Vec::new(),
        }
    }

    #[test]
    fn an_artifact_is_named_by_its_bytes() {
        let dir = scratch("store");
        let store = ArtifactStore::at(dir.join("artifacts"));
        let digest = store.put(b"a proof\n").expect("stored");
        assert_eq!(digest, digest::sha256(b"a proof\n"));
        assert_eq!(store.put(b"a proof\n").expect("stored again"), digest);
        assert!(store.contains(&digest));
        assert_eq!(store.get(&digest).expect("read"), b"a proof\n");
        assert!(!store.contains(&digest::sha256(b"another")));
        assert!(store.path("not a digest").is_none());

        // An artifact changed after it was stored is not returned.
        fs::write(store.path(&digest).expect("a path"), b"another").expect("tampered");
        let error = store.get(&digest).expect_err("tampered");
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_pending_result_is_kept_until_settled() {
        let dir = scratch("pending");
        let state = State::of(&dir);
        let run = digest::sha256(b"inputs");
        assert_eq!(state.pending(&run), None);
        state.keep(&run, &pending()).expect("kept");
        assert_eq!(state.pending(&run), Some(pending()));
        assert_eq!(state.pending(&digest::sha256(b"other inputs")), None);
        state.settle(&run).expect("settled");
        state.settle(&run).expect("settled twice");
        assert_eq!(state.pending(&run), None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn deleting_the_state_is_supported() {
        let dir = scratch("deleted");
        let state = State::of(&dir);
        let run = digest::sha256(b"inputs");
        state.keep(&run, &pending()).expect("kept");
        fs::remove_dir_all(state.dir()).expect("deleted");
        assert_eq!(state.pending(&run), None);
        state.keep(&run, &pending()).expect("kept again");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_lock_admits_one_holder() {
        let dir = scratch("lock");
        let state = State::of(&dir);
        let held = state.lock().expect("locked");
        let second = state.lock().expect_err("held");
        assert_eq!(second.kind(), ErrorKind::AlreadyExists);
        drop(held);
        state.lock().expect("locked again");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn init_makes_a_project_once() {
        let dir = scratch("init");
        fs::write(dir.join(".gitignore"), "target/").expect("an ignore file");
        let done = init(&dir).expect("initialised");
        assert_eq!(
            done,
            [
                "created .len/config.toml",
                "added .len/state/ and .len/local.toml to .gitignore"
            ]
        );
        let ignore = fs::read_to_string(dir.join(".gitignore")).expect("readable");
        assert_eq!(ignore, "target/\n.len/state/\n.len/local.toml\n");
        assert!(dir.join(".len/config.toml").is_file());
        assert!(!dir.join(".len/state").exists());
        assert_eq!(init(&dir).expect("again"), Vec::<String>::new());
        let _ = fs::remove_dir_all(dir);
    }
}
