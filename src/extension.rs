//! Extensions: packages that implement the declarations of LEN modules in
//! a native system (LEN-0018).
//!
//! A LEN module declares vocabulary and nothing about its implementation.
//! An extension is a directory with an `extension.toml` that says which
//! backend reads it, which native sources it carries, and which native
//! symbol implements each declaration it covers:
//!
//! ```toml
//! [extension]
//! name = "intervals"
//! version = "0.1.0"
//! backend = "lean"
//! sources = ["Intervals.lean"]
//!
//! [modules."mathematics.interval".types]
//! Interval = "Intervals.Interval"
//! [modules."mathematics.interval".relations]
//! contains = "Intervals.contains"
//!
//! [proofs]
//! "mathematics.interval.SubsetPreservesMembership" = { file = "proofs/Subset.lean" }
//! ```
//!
//! A project allows an extension to load by listing it under
//! `[extensions]` in `.len/config.toml`. The ontology then selects it for a
//! resolver with `std.resolution.uses`. An extension that is not listed is
//! never read, whatever the ontology says.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The file at the root of an extension.
pub const MANIFEST: &str = "extension.toml";

/// The kinds of declaration an extension binds.
pub const KINDS: [&str; 4] = ["types", "constants", "functions", "relations"];

/// What one extension implements of one module, by declaration name.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Bindings {
    #[serde(default)]
    pub types: BTreeMap<String, String>,
    #[serde(default)]
    pub constants: BTreeMap<String, String>,
    #[serde(default)]
    pub functions: BTreeMap<String, String>,
    #[serde(default)]
    pub relations: BTreeMap<String, String>,
}

impl Bindings {
    /// Each binding as `(kind, name, native)`.
    pub fn entries(&self) -> Vec<(&'static str, &str, &str)> {
        let tables = [
            ("types", &self.types),
            ("constants", &self.constants),
            ("functions", &self.functions),
            ("relations", &self.relations),
        ];
        tables
            .iter()
            .flat_map(|(kind, table)| {
                table
                    .iter()
                    .map(move |(name, native)| (*kind, name.as_str(), native.as_str()))
            })
            .collect()
    }
}

/// A proof supplied by the extension: tactic text, inline or in a file.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
enum ProofSource {
    Text(String),
    File { file: String },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    name: String,
    version: String,
    backend: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    sources: Vec<String>,
    /// What the backend tries when no proof is supplied for a goal.
    #[serde(default)]
    tactic: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    extension: Header,
    #[serde(default)]
    modules: BTreeMap<String, Bindings>,
    #[serde(default)]
    proofs: BTreeMap<String, ProofSource>,
}

/// An extension, read from its directory with the text of every file it
/// names. Nothing in it has been executed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extension {
    pub name: String,
    pub version: String,
    pub backend: String,
    pub description: Option<String>,
    pub dir: PathBuf,
    /// Native sources in the order given, each with its path relative to
    /// the extension and its text.
    pub sources: Vec<(String, String)>,
    pub tactic: Option<String>,
    /// Proofs by the identity of the goal or claim they prove.
    pub proofs: BTreeMap<String, String>,
    /// Bindings by module path.
    pub modules: BTreeMap<String, Bindings>,
}

impl Extension {
    /// Reads the extension in `dir`.
    pub fn read(dir: &Path) -> Result<Extension, String> {
        let path = dir.join(MANIFEST);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let document: Document =
            toml::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
        let file = |relative: &str| -> Result<String, String> {
            if Path::new(relative).is_absolute() || relative.split('/').any(|s| s == "..") {
                return Err(format!(
                    "{}: `{relative}` is outside the extension",
                    path.display()
                ));
            }
            let full = dir.join(relative);
            std::fs::read_to_string(&full).map_err(|error| format!("{}: {error}", full.display()))
        };
        let header = document.extension;
        let sources = header
            .sources
            .iter()
            .map(|s| file(s).map(|text| (s.clone(), text)))
            .collect::<Result<Vec<_>, _>>()?;
        let proofs = document
            .proofs
            .iter()
            .map(|(id, source)| {
                let text = match source {
                    ProofSource::Text(text) => text.clone(),
                    ProofSource::File { file: f } => file(f)?,
                };
                Ok((id.clone(), text))
            })
            .collect::<Result<BTreeMap<_, _>, String>>()?;
        for (module, bindings) in &document.modules {
            for (_, name, native) in bindings.entries() {
                if name.is_empty() || name.contains('.') || native.trim().is_empty() {
                    return Err(format!(
                        "{}: module `{module}` binds `{name}` to `{native}`: a binding maps a \
                         declaration's own name to a native symbol",
                        path.display()
                    ));
                }
            }
        }
        Ok(Extension {
            name: header.name,
            version: header.version,
            backend: header.backend,
            description: header.description,
            dir: dir.to_path_buf(),
            sources,
            tactic: header.tactic,
            proofs,
            modules: document.modules,
        })
    }

    /// The native symbol bound to the declaration with this identity, of
    /// this kind (`types`, `constants`, `functions`, `relations`).
    pub fn native(&self, kind: &str, id: &str) -> Option<&str> {
        let (module, name) = id.rsplit_once('.')?;
        let bindings = self.modules.get(module)?;
        let table = match kind {
            "types" => &bindings.types,
            "constants" => &bindings.constants,
            "functions" => &bindings.functions,
            "relations" => &bindings.relations,
            _ => return None,
        };
        table.get(name).map(String::as_str)
    }
}

/// The extensions a run may read.
pub trait Registry {
    /// The extension a project allows under this name.
    fn extension(&self, name: &str) -> Result<Extension, String>;
}

/// No extension is allowed: every lookup fails.
pub struct NoExtensions;

impl Registry for NoExtensions {
    fn extension(&self, name: &str) -> Result<Extension, String> {
        Err(format!(
            "extension `{name}` is not configured: list it under `[extensions]` in \
             `.len/config.toml`"
        ))
    }
}

/// The `[extensions]` table of a project's `.len/config.toml`: each name
/// with the directory of the extension, relative to the project.
#[derive(Clone, Debug, Default)]
pub struct Configured {
    pub dir: PathBuf,
    pub entries: BTreeMap<String, PathBuf>,
}

impl Configured {
    /// Reads `[extensions]` from the configuration text of the project in
    /// `dir`. Every entry is `name = { path = "..." }`.
    pub fn from_toml(dir: &Path, text: &str) -> Result<Configured, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Entry {
            path: String,
        }
        #[derive(Deserialize)]
        struct Config {
            #[serde(default)]
            extensions: BTreeMap<String, Entry>,
        }
        let config: Config = toml::from_str(text).map_err(|error| error.to_string())?;
        let entries = config
            .extensions
            .into_iter()
            .map(|(name, entry)| (name, dir.join(entry.path)))
            .collect();
        Ok(Configured {
            dir: dir.to_path_buf(),
            entries,
        })
    }
}

impl Registry for Configured {
    fn extension(&self, name: &str) -> Result<Extension, String> {
        let Some(dir) = self.entries.get(name) else {
            return NoExtensions.extension(name);
        };
        let extension = Extension::read(dir)?;
        if extension.name != name {
            return Err(format!(
                "`[extensions] {name}` points at an extension named `{}`",
                extension.name
            ));
        }
        Ok(extension)
    }
}
