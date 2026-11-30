//! The project a command runs in, and the targets it declares (LEN-0013).

use std::path::{Path, PathBuf};

use len::state::ArtifactStore;

use crate::cli::modules::Roots;

/// A knowledge base `len apply` may write.
#[derive(Clone, Debug)]
pub struct Target {
    pub name: String,
    /// The vault, as a directory.
    pub vault: PathBuf,
    /// The folder of the vault for what LEN creates itself, with `/`.
    pub root: String,
}

impl Target {
    /// A path of the vault given relative to it, with `/`.
    pub fn file(&self, relative: &str) -> PathBuf {
        relative
            .split('/')
            .fold(self.vault.clone(), |path, segment| path.join(segment))
    }

    /// The artifact store. It lives in the knowledge base, so that a fresh
    /// working copy finds the artifacts a record cites.
    pub fn artifacts(&self) -> ArtifactStore {
        ArtifactStore::at(self.file(&format!("{}/artifacts", self.root)))
    }

    /// The manifest, relative to the vault.
    pub fn manifest(&self) -> String {
        format!("{}/manifest.yaml", self.root)
    }
}

/// The name of the target a project has when it declares none: the project
/// itself is then the knowledge base.
const OWN: &str = "local";

/// The folder of a vault for what LEN creates, unless the target names one.
const ROOT: &str = "len";

#[derive(Clone, Debug)]
pub struct Project {
    /// The directory that holds `.len/`.
    pub dir: PathBuf,
    targets: Vec<Target>,
    /// The extensions `[extensions]` allows to load.
    pub extensions: len::extension::Configured,
}

impl Project {
    /// The project at or above `from`.
    pub fn find(from: &Path) -> Result<Project, String> {
        let from = from.canonicalize().unwrap_or_else(|_| from.to_path_buf());
        let dir = Roots::above(&from).project.ok_or_else(|| {
            "no project here: no `.len/` at or above this directory; run `len init`".to_string()
        })?;
        let config = dir.join(".len").join("config.toml");
        let text = match std::fs::read_to_string(&config) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(format!("{}: {error}", config.display())),
        };
        let table: toml::Table = text
            .parse()
            .map_err(|error| format!("{}: {error}", config.display()))?;
        let extensions = len::extension::Configured::from_toml(&dir, &text)
            .map_err(|error| format!("{}: {error}", config.display()))?;
        let mut targets = Vec::new();
        if let Some(declared) = table.get("target") {
            let declared = declared
                .as_table()
                .ok_or_else(|| format!("{}: `target` is not a table", config.display()))?;
            for (name, target) in declared {
                targets.push(read_target(&dir, name, target).map_err(|message| {
                    format!("{}: target `{name}`: {message}", config.display())
                })?);
            }
        }
        if targets.is_empty() {
            targets.push(Target {
                name: OWN.to_string(),
                vault: dir.clone(),
                root: ROOT.to_string(),
            });
        }
        Ok(Project {
            dir,
            targets,
            extensions,
        })
    }

    /// The target a command names, or the only one there is.
    pub fn target(&self, name: Option<&str>) -> Result<Target, String> {
        let names = || {
            let names: Vec<&str> = self.targets.iter().map(|t| t.name.as_str()).collect();
            names.join(", ")
        };
        match name {
            Some(name) => self
                .targets
                .iter()
                .find(|target| target.name == name)
                .cloned()
                .ok_or_else(|| format!("no target `{name}`; this project has: {}", names())),
            None if self.targets.len() == 1 => Ok(self.targets[0].clone()),
            None => Err(format!(
                "this project has several targets; name one with `--target`: {}",
                names()
            )),
        }
    }
}

fn read_target(project: &Path, name: &str, value: &toml::Value) -> Result<Target, String> {
    let table = value.as_table().ok_or("not a table")?;
    let text = |key: &str| -> Result<Option<&str>, String> {
        match table.get(key) {
            None => Ok(None),
            Some(value) => value
                .as_str()
                .map(Some)
                .ok_or_else(|| format!("`{key}` is not a string")),
        }
    };
    match text("kind")? {
        Some("hmd") => {}
        Some(other) => return Err(format!("`{other}` is not a target kind; `hmd` is")),
        None => return Err("no `kind`".to_string()),
    }
    let vault = text("vault")?.ok_or("no `vault`")?;
    let root = text("root")?.unwrap_or(ROOT).trim_matches('/').to_string();
    Ok(Target {
        name: name.to_string(),
        vault: project.join(vault),
        root,
    })
}
