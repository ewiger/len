//! Where a module is on disk, and the name its path gives it (LEN-0016).
//!
//! Module roots from the configuration, `--modules` and `$LEN_PATH` are not
//! built yet (issue 0023): a module is searched for in the importing file's
//! folder and the folders above it.

use std::path::{Path, PathBuf};

use len_elaborator::Loader;

/// Finds imported modules on disk. `a.b` is `a/b.len` under the directory of
/// the importing file or the nearest directory above it that has it.
pub struct FileLoader {
    pub start: PathBuf,
}

impl FileLoader {
    /// A loader for the imports of `file`.
    pub fn beside(file: &Path) -> Self {
        let absolute = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
        FileLoader {
            start: absolute.parent().unwrap_or(Path::new(".")).to_path_buf(),
        }
    }

    fn locate(&self, module: &str) -> Option<PathBuf> {
        let relative: PathBuf = module.split('.').collect();
        self.start
            .ancestors()
            .map(|dir| dir.join(&relative).with_extension("len"))
            .find(|candidate| candidate.is_file())
    }
}

impl Loader for FileLoader {
    fn load(&self, module: &str) -> Option<String> {
        std::fs::read_to_string(self.locate(module)?).ok()
    }
}

/// The module root of a file: the nearest directory above it that holds
/// `.len/` (a project) or `.hmd/` (a vault). A file under neither is outside
/// every root.
pub fn module_root(file: &Path) -> Option<PathBuf> {
    let absolute = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    root_above(absolute.parent()?)
}

/// The nearest directory at or above `dir` that is a project or a vault. The
/// home directory is neither: its `.len/` and `.hmd/` hold the configuration
/// of the user, not of a project.
pub fn root_above(dir: &Path) -> Option<PathBuf> {
    marked_above(dir, &[".len", ".hmd"])
}

/// The nearest directory at or above `dir`, the home directory excepted,
/// that holds one of the marker directories.
pub fn marked_above(dir: &Path, markers: &[&str]) -> Option<PathBuf> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .map(|home| home.canonicalize().unwrap_or(home));
    dir.ancestors()
        .filter(|dir| home.as_deref() != Some(*dir))
        .find(|dir| markers.iter().any(|m| dir.join(m).is_dir()))
        .map(Path::to_path_buf)
}

/// The name of the module a file is: its path under its module root, without
/// the extension, with `/` read as `.` and `-` as `_`. `mod.len` is the
/// module of its folder. A file outside every root is named by its file name
/// alone.
pub fn module_path(file: &Path) -> String {
    let absolute = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    let parent = absolute.parent().unwrap_or(Path::new("."));
    let root = module_root(file).unwrap_or_else(|| parent.to_path_buf());
    let relative = absolute.strip_prefix(&root).unwrap_or(&absolute);
    name_of(&relative.with_extension(""))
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
}
