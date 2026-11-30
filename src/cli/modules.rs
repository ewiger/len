//! Where a module is on disk, and the name its path gives it (LEN-0016).
//!
//! A module is looked for under the module roots, and nowhere else: the
//! project root, a vault, the roots a configuration names, `--modules`,
//! `$LEN_PATH` and the LEN home. A root is a place to look and not a
//! priority, so a module that two of them hold is an error.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use len::elaborator::{Conflict, Loader};

/// The directories given with `--modules`, for this run.
static COMMAND_LINE: OnceLock<Vec<PathBuf>> = OnceLock::new();

/// Adds the directories given with `--modules` to the roots of this run.
pub fn set_command_line_roots(dirs: &[PathBuf]) {
    // Set once, by `main`, before anything is read.
    let _ = COMMAND_LINE.set(dirs.to_vec());
}

/// Why a directory is a module root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Project,
    Vault,
    Config,
    CommandLine,
    Path,
    Home,
    HomeConfig,
}

impl Origin {
    /// The word an envelope uses.
    pub fn key(self) -> &'static str {
        match self {
            Origin::Project => "project",
            Origin::Vault => "vault",
            Origin::Config => "config",
            Origin::CommandLine => "command-line",
            Origin::Path => "LEN_PATH",
            Origin::Home => "home",
            Origin::HomeConfig => "home-config",
        }
    }

    /// The words a person reads.
    pub fn label(self) -> &'static str {
        match self {
            Origin::Project => "the project",
            Origin::Vault => "the vault",
            Origin::Config => "[modules] roots in .len/config.toml",
            Origin::CommandLine => "--modules",
            Origin::Path => "$LEN_PATH",
            Origin::Home => "the LEN home",
            Origin::HomeConfig => "[modules] roots in ~/.len/config.toml",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Root {
    pub dir: PathBuf,
    pub origin: Origin,
}

/// The module roots in force for the sources of one directory.
#[derive(Clone, Debug, Default)]
pub struct Roots {
    /// The directory that holds `.len/`.
    pub project: Option<PathBuf>,
    /// The directory that holds `.hmd/`.
    pub vault: Option<PathBuf>,
    /// Every root, each once, under the first reason it is one.
    pub roots: Vec<Root>,
    /// Configuration that could not be read. Nothing is checked with these.
    pub problems: Vec<String>,
}

fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(path))
                .unwrap_or_else(|_| path.to_path_buf())
        }
    })
}

/// The home directory of the user. Its `.len/` and `.hmd/` hold the
/// configuration of the user, not of a project, so it is never a project
/// root and never a vault.
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|home| !home.is_empty())
        .map(|home| canonical(Path::new(&home)))
}

/// The nearest directory at or above `dir` that holds the directory `marker`.
fn marked_above(dir: &Path, marker: &str, home: Option<&Path>) -> Option<PathBuf> {
    dir.ancestors()
        .filter(|dir| home != Some(*dir))
        .find(|dir| dir.join(marker).is_dir())
        .map(Path::to_path_buf)
}

/// The directories `[modules] roots` names in a configuration file, read
/// against `base`. A file that is not there names none.
fn configured(file: &Path, base: &Path) -> Result<Vec<PathBuf>, String> {
    let Ok(text) = std::fs::read_to_string(file) else {
        return Ok(Vec::new());
    };
    let table: toml::Table = text
        .parse()
        .map_err(|error| format!("{}: {error}", file.display()))?;
    let Some(roots) = table
        .get("modules")
        .and_then(|modules| modules.get("roots"))
    else {
        return Ok(Vec::new());
    };
    let wrong = || {
        format!(
            "{}: `[modules] roots` is a list of directories, such as `roots = [\"lib\"]`",
            file.display()
        )
    };
    let items = roots.as_array().ok_or_else(wrong)?;
    items
        .iter()
        .map(|item| item.as_str().map(|dir| base.join(dir)).ok_or_else(wrong))
        .collect()
}

impl Roots {
    /// The roots in force for the sources in `dir`.
    pub fn above(dir: &Path) -> Roots {
        let dir = canonical(dir);
        let home = home();
        let mut roots = Roots {
            project: marked_above(&dir, ".len", home.as_deref()),
            vault: marked_above(&dir, ".hmd", home.as_deref()),
            ..Roots::default()
        };
        if let Some(project) = roots.project.clone() {
            roots.add(&project, Origin::Project);
        }
        if let Some(vault) = roots.vault.clone() {
            roots.add(&vault, Origin::Vault);
        }
        if let Some(project) = roots.project.clone() {
            let file = project.join(".len").join("config.toml");
            roots.add_configured(&file, &project, Origin::Config);
        }
        for dir in COMMAND_LINE.get().map(Vec::as_slice).unwrap_or_default() {
            roots.add(dir, Origin::CommandLine);
        }
        if let Some(path) = std::env::var_os("LEN_PATH") {
            for dir in std::env::split_paths(&path).filter(|dir| !dir.as_os_str().is_empty()) {
                roots.add(&dir, Origin::Path);
            }
        }
        if let Some(len_home) = home.map(|home| home.join(".len")) {
            let modules = len_home.join("modules");
            if modules.is_dir() {
                roots.add(&modules, Origin::Home);
            }
            roots.add_configured(&len_home.join("config.toml"), &len_home, Origin::HomeConfig);
        }
        roots
    }

    /// The roots in force for one source file.
    pub fn of(file: &Path) -> Roots {
        let absolute = canonical(file);
        Roots::above(absolute.parent().unwrap_or(Path::new(".")))
    }

    fn add(&mut self, dir: &Path, origin: Origin) {
        let dir = canonical(dir);
        if !self.roots.iter().any(|root| root.dir == dir) {
            self.roots.push(Root { dir, origin });
        }
    }

    fn add_configured(&mut self, file: &Path, base: &Path, origin: Origin) {
        match configured(file, base) {
            Ok(dirs) => {
                for dir in dirs {
                    self.add(&dir, origin);
                }
            }
            Err(problem) => self.problems.push(problem),
        }
    }

    /// The root a file belongs to: the innermost one that holds it. A root
    /// inside another takes its files out of the outer one, so that a file
    /// has one name.
    fn root_of(&self, file: &Path) -> Option<usize> {
        (0..self.roots.len())
            .filter(|&index| file.starts_with(&self.roots[index].dir))
            .max_by_key(|&index| self.roots[index].dir.components().count())
    }

    /// The name of the module a file is: its path under its module root,
    /// without the extension, with `/` read as `.` and `-` as `_`. `mod.len`
    /// is the module of its folder. A file outside every root is named by its
    /// file name alone.
    pub fn name(&self, file: &Path) -> String {
        let absolute = canonical(file);
        match self.root_of(&absolute) {
            Some(index) => {
                let relative = absolute
                    .strip_prefix(&self.roots[index].dir)
                    .unwrap_or(&absolute);
                name_of(&relative.with_extension(""))
            }
            None => name_of(Path::new(absolute.file_stem().unwrap_or_default())),
        }
    }

    /// Every file that is the module with this dotted path, each with the
    /// root it was found under. `a.b` is `a/b.len` or `a/b/mod.len`.
    fn sources(&self, module: &str) -> Vec<(usize, PathBuf)> {
        let segments: Vec<&str> = module.split('.').collect();
        let Some((last, folders)) = segments.split_last() else {
            return Vec::new();
        };
        let mut found: Vec<(usize, PathBuf)> = Vec::new();
        for (index, root) in self.roots.iter().enumerate() {
            let mut dirs = vec![root.dir.clone()];
            for folder in folders {
                dirs = dirs
                    .iter()
                    .flat_map(|dir| entries(dir))
                    .filter(|entry| entry.is_dir() && segment(entry) == *folder)
                    .collect();
            }
            for entry in dirs.iter().flat_map(|dir| entries(dir)) {
                let file = if entry.is_dir() && segment(&entry) == *last {
                    entry.join("mod.len")
                } else if entry.extension().is_some_and(|e| e == "len")
                    && segment(&entry.with_extension("")) == *last
                    // `a/mod.len` is `a`, and never `a.mod`.
                    && (*last != "mod" || folders.is_empty())
                {
                    entry
                } else {
                    continue;
                };
                let known = found.iter().any(|(_, other)| *other == file);
                if file.is_file() && !known && self.root_of(&file) == Some(index) {
                    found.push((index, file));
                }
            }
        }
        found
    }

    /// A path as a diagnostic shows it: under the project where it is, so
    /// that a report reads the same on every machine.
    fn shown(&self, path: &Path) -> String {
        let relative = self
            .project
            .as_deref()
            .and_then(|project| path.strip_prefix(project).ok())
            .filter(|relative| !relative.as_os_str().is_empty());
        relative
            .unwrap_or(path)
            .display()
            .to_string()
            .replace('\\', "/")
    }
}

/// The entries of a directory, in a fixed order.
fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    found.sort();
    found
}

/// The segment of a module name that a file or folder name gives.
fn segment(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().replace('-', "_"))
        .unwrap_or_default()
}

/// Finds imported modules under the module roots.
pub struct FileLoader {
    pub roots: Roots,
    /// The name of the file being checked, when it is outside every root:
    /// nothing imports it, so no file under a root is the same module.
    outside: Option<String>,
}

impl FileLoader {
    /// A loader for the imports of `file`.
    pub fn beside(file: &Path) -> Self {
        let roots = Roots::of(file);
        let outside = roots
            .root_of(&canonical(file))
            .is_none()
            .then(|| roots.name(file));
        FileLoader { roots, outside }
    }
}

impl Loader for FileLoader {
    fn configuration(&self, module: &str) -> Result<String, String> {
        let Some(project) = &self.roots.project else {
            return Ok(String::new());
        };
        let file = project.join(".len/config.toml");
        let text = match std::fs::read_to_string(&file) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
            Err(error) => return Err(format!("{}: {error}", file.display())),
        };
        len::objects::Configuration::from_toml(&text).map(|config| config.source(module))
    }

    fn load(&self, module: &str) -> Option<String> {
        match &self.roots.sources(module)[..] {
            [(_, file)] => std::fs::read_to_string(file).ok(),
            _ => None,
        }
    }

    fn conflict(&self, module: &str) -> Option<Conflict> {
        if self.outside.as_deref() == Some(module) {
            return None;
        }
        let sources = self.roots.sources(module);
        if sources.len() < 2 {
            return None;
        }
        let mut files: Vec<String> = sources
            .iter()
            .map(|(_, file)| self.roots.shown(file))
            .collect();
        files.sort();
        let mut roots: Vec<usize> = sources.iter().map(|(index, _)| *index).collect();
        roots.dedup();
        if let [_] = roots[..] {
            return Some(Conflict {
                rule: "LEN-MODULE-004",
                message: format!(
                    "`{module}` is one name with {} files, `{}`: a module has one source",
                    files.len(),
                    files.join("` and `")
                ),
                fields: vec![("module", module.to_string()), ("files", files.join(", "))],
            });
        }
        let roots: Vec<String> = roots
            .iter()
            .map(|&index| self.roots.shown(&self.roots.roots[index].dir))
            .collect();
        Some(Conflict {
            rule: "LEN-MODULE-005",
            message: format!(
                "`{module}` is found under {} module roots, `{}`: a module has one source",
                roots.len(),
                roots.join("` and `")
            ),
            fields: vec![
                ("module", module.to_string()),
                ("roots", roots.join(", ")),
                ("files", files.join(", ")),
            ],
        })
    }
}

/// The name of the module a file is, under the roots in force for it.
pub fn module_path(file: &Path) -> String {
    Roots::of(file).name(file)
}

/// The module name of a path relative to its root, extension removed.
fn name_of(relative: &Path) -> String {
    let mut segments: Vec<String> = relative
        .components()
        .map(|c| c.as_os_str().to_string_lossy().replace('-', "_"))
        .collect();
    // `ontology/mod.len` is `ontology`. A `mod.len` directly in a root has no
    // folder to name and keeps the name `mod`.
    if segments.len() > 1 && segments.last().is_some_and(|last| last == "mod") {
        segments.pop();
    }
    segments.join(".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_names_its_module() {
        assert_eq!(
            name_of(Path::new("ontology/genealogy")),
            "ontology.genealogy"
        );
        assert_eq!(
            name_of(Path::new("reject/unknown-type")),
            "reject.unknown_type"
        );
        assert_eq!(name_of(Path::new("ontology/mod")), "ontology");
        assert_eq!(name_of(Path::new("a/b/mod")), "a.b");
        assert_eq!(name_of(Path::new("mod")), "mod");
        assert_eq!(name_of(Path::new("one_file")), "one_file");
    }

    #[test]
    fn a_file_belongs_to_its_innermost_root() {
        let root = |dir: &str| Root {
            dir: PathBuf::from(dir),
            origin: Origin::Config,
        };
        let roots = Roots {
            roots: vec![root("/p"), root("/p/lib"), root("/q")],
            ..Roots::default()
        };
        assert_eq!(roots.root_of(Path::new("/p/a/b.len")), Some(0));
        assert_eq!(roots.root_of(Path::new("/p/lib/a/b.len")), Some(1));
        assert_eq!(roots.root_of(Path::new("/r/a.len")), None);
    }
}
