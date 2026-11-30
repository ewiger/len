//! Module roots (LEN-0016): where a module is looked for, and what
//! `len context` lists. Each test builds its own directories, with a home
//! directory of its own, outside every project.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

/// A directory tree that is removed when the test ends.
struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("len-roots-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("home")).expect("a sandbox");
        // The paths `len` prints are canonical.
        let root = root.canonicalize().expect("a canonical sandbox");
        Sandbox { root }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.path(relative);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
        std::fs::write(path, text).expect("a file written");
    }

    fn dir(&self, relative: &str) {
        std::fs::create_dir_all(self.path(relative)).expect("a directory");
    }

    /// `len` run in `cwd`, with this sandbox's home and no `$LEN_PATH`.
    fn len(&self, cwd: &str, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_len"));
        command
            .current_dir(self.path(cwd))
            .args(args)
            .env("HOME", self.path("home"))
            .env_remove("USERPROFILE")
            .env_remove("LEN_PATH");
        command
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn shown(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// A project whose one file imports a module from every kind of root.
fn project(sandbox: &Sandbox) {
    sandbox.dir("project/.len");
    sandbox.write("project/.len/config.toml", "[modules]\nroots = [\"lib\"]\n");
    sandbox.write("project/own/mod.len", "module own\ntype A\n");
    sandbox.write("project/lib/configured.len", "module configured\ntype B\n");
    sandbox.write("extra/given.len", "module given\ntype C\n");
    sandbox.write("shared/on_path.len", "module on_path\ntype D\n");
    sandbox.write("home/.len/modules/at_home.len", "module at_home\ntype E\n");
    sandbox.write("home/.len/config.toml", "[modules]\nroots = [\"more\"]\n");
    sandbox.write(
        "home/.len/more/home_configured.len",
        "module home_configured\ntype F\n",
    );
    sandbox.write(
        "project/main.len",
        "module main\nimport own\nimport configured\nimport given\nimport on_path\n\
         import at_home\nimport home_configured\n\
         const X: own.A\nconst Y: configured.B\nconst Z: given.C\nconst U: on_path.D\n\
         const V: at_home.E\nconst W: home_configured.F\n",
    );
}

#[test]
fn a_module_is_found_under_every_kind_of_root() {
    let sandbox = Sandbox::new("found");
    project(&sandbox);
    let extra = shown(&sandbox.path("extra"));
    let output = sandbox
        .len("project", &["check", "--modules", &extra, "main.len"])
        .env("LEN_PATH", sandbox.path("shared"))
        .output()
        .expect("len runs");
    assert_eq!(stdout(&output), "");
    assert!(output.status.success());

    // Without `--modules` and `$LEN_PATH`, those two are not found.
    let output = sandbox
        .len("project", &["check", "main.len"])
        .output()
        .expect("len runs");
    let lines: Vec<String> = stdout(&output)
        .lines()
        .map(|line| line.split(": ").take(2).collect::<Vec<_>>().join(": "))
        .collect();
    assert_eq!(
        lines,
        [
            "main.len:4:1: error[LEN-IMPORT-001]",
            "main.len:5:1: error[LEN-IMPORT-001]",
            "main.len:10:10: error[LEN-NAME-001]",
            "main.len:11:10: error[LEN-NAME-001]",
        ]
    );
}

#[test]
fn context_lists_the_project_and_the_roots() {
    let sandbox = Sandbox::new("context");
    project(&sandbox);
    let extra = shown(&sandbox.path("extra"));
    let output = sandbox
        .len("project/own", &["context", "--modules", &extra])
        .env("LEN_PATH", sandbox.path("shared"))
        .output()
        .expect("len runs");
    assert!(output.status.success());
    let at = |relative: &str| shown(&sandbox.path(relative));
    let expected = format!(
        "project: {}\nvault: none\nlevel: formal\nmodule roots:\n  \
         {} (the project)\n  \
         {} ([modules] roots in .len/config.toml)\n  \
         {} (--modules)\n  \
         {} ($LEN_PATH)\n  \
         {} (the LEN home)\n  \
         {} ([modules] roots in ~/.len/config.toml)\n",
        at("project"),
        at("project"),
        at("project/lib"),
        at("extra"),
        at("shared"),
        at("home/.len/modules"),
        at("home/.len/more"),
    );
    assert_eq!(stdout(&output), expected);

    let output = sandbox
        .len("project", &["context", "--envelope", "json"])
        .output()
        .expect("len runs");
    let envelope: Value = serde_json::from_slice(&output.stdout).expect("JSON");
    assert_eq!(envelope["command"], "context");
    assert_eq!(envelope["project"], at("project"));
    assert_eq!(envelope["vault"], Value::Null);
    let origins: Vec<&str> = envelope["modules"]["roots"]
        .as_array()
        .expect("roots")
        .iter()
        .map(|root| root["origin"].as_str().expect("an origin"))
        .collect();
    assert_eq!(origins, ["project", "config", "home", "home-config"]);
}

#[test]
fn a_vault_is_a_root_and_the_home_directory_is_not_a_project() {
    let sandbox = Sandbox::new("vault");
    sandbox.dir("vault/.hmd");
    sandbox.write("vault/notes/terms.len", "module notes.terms\ntype T\n");
    sandbox.write(
        "vault/notes/use.len",
        "module notes.use\nimport notes.terms\nconst X: terms.T\n",
    );
    let output = sandbox
        .len("vault", &["check", "notes"])
        .output()
        .expect("len runs");
    assert_eq!(stdout(&output), "");
    let output = sandbox.len("vault", &["context"]).output().expect("len");
    let vault = shown(&sandbox.path("vault"));
    assert_eq!(
        stdout(&output),
        format!(
            "project: none\nvault: {vault}\nlevel: formal\nmodule roots:\n  {vault} (the vault)\n"
        )
    );

    // `~/.len/` holds the user's configuration. A file under the home
    // directory and no project is named by its file name alone.
    sandbox.dir("home/.len");
    sandbox.write("home/scratch/one.len", "module one\ntype P\n");
    let output = sandbox
        .len("home/scratch", &["check", "one.len"])
        .output()
        .expect("len runs");
    assert_eq!(stdout(&output), "");
    let output = sandbox
        .len("home/scratch", &["context"])
        .output()
        .expect("len runs");
    assert_eq!(
        stdout(&output),
        "project: none\nvault: none\nlevel: formal\nmodule roots: none\n"
    );
}

#[test]
fn a_module_is_looked_for_under_the_roots_and_nowhere_else() {
    let sandbox = Sandbox::new("nowhere");
    // No project: the file beside this one is under no root.
    sandbox.write("loose/base.len", "module base\ntype P\n");
    sandbox.write("loose/main.len", "module main\nimport base\n");
    let output = sandbox
        .len("loose", &["check", "main.len"])
        .output()
        .expect("len runs");
    assert!(stdout(&output).starts_with("main.len:2:1: error[LEN-IMPORT-001]"));
    // A root given for the run makes it one.
    let output = sandbox
        .len("loose", &["check", "--modules", ".", "main.len"])
        .output()
        .expect("len runs");
    assert_eq!(stdout(&output), "");
}

#[test]
fn a_configuration_that_does_not_parse_fails_the_run() {
    let sandbox = Sandbox::new("config");
    sandbox.write("project/.len/config.toml", "[modules]\nroots = \"lib\"\n");
    sandbox.write("project/main.len", "module main\n");
    for args in [&["check", "main.len"][..], &["context"][..]] {
        let output = sandbox.len("project", args).output().expect("len runs");
        assert_eq!(output.status.code(), Some(2));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("config.toml"), "{stderr}");
        assert!(stderr.contains("[modules] roots"), "{stderr}");
    }
}
