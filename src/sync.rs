//! What LEN writes into a knowledge base (LEN-0013): the record of a claim,
//! the stamp it carries, and the manifest of a target.
//!
//! A record is the results about one claim, as YAML, in one file. Its stamp
//! is the `len` key: what the resource is, the digest of the content LEN
//! wrote and the digest of what that content was computed from. Any working
//! copy can therefore tell an untouched record from an edited one, and a
//! current one from a stale one, with no local state.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::digest;
use crate::state::write_atomic;
use serde::{Deserialize, Serialize};
use serde_yaml_ng::Value;

/// What LEN last wrote, recorded beside what was written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    /// The resource: `claim/<module>.<claim>`.
    pub resource: String,
    /// The digest of the content LEN wrote, the stamp excluded.
    pub digest: String,
    /// The digest of the declarations and values it was computed from.
    pub inputs: String,
    /// When it was written, in UTC.
    pub applied: String,
}

/// The result of one run about a claim.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultEntry {
    /// The obligation as written: `prove C in K`.
    pub obligation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolver: Option<String>,
    pub context: String,
    pub backend: String,
    pub version: String,
    /// The digest of the inputs of the run. The result is current while the
    /// declarations still give this digest.
    pub inputs: String,
    /// `satisfied` or `unsatisfied`.
    pub outcome: String,
    /// The digest of the artifact the run left, in the artifact store.
    pub artifact: String,
    /// What the artifact is: `derivation`, `model`.
    pub kind: String,
    pub summary: String,
    /// The values a goal with parameters was answered with, one entry per
    /// tuple. A record of any other goal has no such key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<crate::core::backend::Answer>,
}

/// A conclusion about a claim in a context: one of the context's truth
/// values, and the result it was drawn from (LEN-0012).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conclusion {
    pub context: String,
    /// The truth value, by name: `true`.
    pub value: String,
    /// The obligation whose result warrants it.
    pub from: String,
    /// The digest of that result's artifact: the proof.
    pub artifact: String,
}

/// Everything recorded about one claim.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    // Kept for reading historical claim records without changing their digest.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub claim: String,
    pub module: String,
    /// The requested proposition. Historical records call it `atom`.
    #[serde(alias = "atom")]
    pub proposition: String,
    #[serde(default)]
    pub results: Vec<ResultEntry>,
    #[serde(default)]
    pub conclusions: Vec<Conclusion>,
}

const HEADER: &str = "\
# A record written by `len apply`. The `len` key is its stamp: an edit to
# anything below it is detected by the next `len plan`.
";

impl Record {
    /// The name of the resource this record is.
    pub fn resource(&self) -> String {
        self.goal
            .as_ref()
            .map(|goal| format!("goal/{}.{goal}", self.module))
            .unwrap_or_else(|| resource(&self.module, &self.claim))
    }

    /// The content LEN writes, the stamp excluded.
    pub fn content(&self) -> String {
        serde_yaml_ng::to_string(self).expect("a record is always serializable")
    }

    /// The digest of the content.
    pub fn digest(&self) -> String {
        digest::sha256(self.content().as_bytes())
    }

    /// The stamp this record carries when written from these inputs.
    pub fn stamp(&self, inputs: &str, applied: &str) -> Stamp {
        Stamp {
            resource: self.resource(),
            digest: self.digest(),
            inputs: inputs.to_string(),
            applied: applied.to_string(),
        }
    }

    /// The file as written: the stamp, then the content.
    pub fn render(&self, stamp: &Stamp) -> String {
        #[derive(Serialize)]
        struct Stamped<'a> {
            len: &'a Stamp,
        }
        let stamp = serde_yaml_ng::to_string(&Stamped { len: stamp })
            .expect("a stamp is always serializable");
        format!("{HEADER}{stamp}{}", self.content())
    }
}

/// The name of the record of a claim as a resource.
pub fn resource(module: &str, claim: &str) -> String {
    format!("claim/{module}.{claim}")
}

/// Where the record of a claim is kept, relative to the vault, under the
/// target's root: `len/claims/ontology/genealogy/C.record.yaml`.
pub fn record_path(root: &str, module: &str, claim: &str) -> String {
    subject_path(root, module, claim, "claims")
}

pub fn goal_record_path(root: &str, module: &str, goal: &str) -> String {
    subject_path(root, module, goal, "goals")
}

fn subject_path(root: &str, module: &str, claim: &str, kind: &str) -> String {
    let mut path = String::new();
    for segment in root.split('/').filter(|s| !s.is_empty()) {
        path.push_str(segment);
        path.push('/');
    }
    path.push_str(kind);
    path.push('/');
    for segment in module.split('.').filter(|s| !s.is_empty()) {
        path.push_str(segment);
        path.push('/');
    }
    path.push_str(claim);
    path.push_str(".record.yaml");
    path
}

/// What is found where a record should be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// No file.
    Absent,
    /// The record as LEN wrote it.
    Intact { stamp: Stamp, record: Record },
    /// The content no longer hashes to the digest of its stamp: someone
    /// edited it. `actual` is the digest of what is there now.
    Edited { stamp: Stamp, actual: String },
    /// A file that is not a record: no stamp, or not YAML.
    Unreadable(String),
}

/// Reads the record at `path` and checks it against its own stamp.
pub fn read(path: &Path) -> Found {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Found::Absent,
        Err(error) => return Found::Unreadable(error.to_string()),
    };
    parse(&text)
}

/// Reads a record from its text.
pub fn parse(text: &str) -> Found {
    let mut value: Value = match serde_yaml_ng::from_str(text) {
        Ok(value) => value,
        Err(error) => return Found::Unreadable(error.to_string()),
    };
    let Some(mapping) = value.as_mapping_mut() else {
        return Found::Unreadable("not a mapping".to_string());
    };
    // `shift_remove` keeps the order of the keys that stay.
    let Some(stamp) = mapping.shift_remove("len") else {
        return Found::Unreadable("no `len` stamp".to_string());
    };
    let stamp: Stamp = match serde_yaml_ng::from_value(stamp) {
        Ok(stamp) => stamp,
        Err(error) => return Found::Unreadable(format!("the stamp is not readable: {error}")),
    };
    // The digest is of the content as LEN serializes it, so a change of
    // layout alone is not an edit, and a change of any value is.
    let content = serde_yaml_ng::to_string(&value).expect("a value is always serializable");
    let actual = digest::sha256(content.as_bytes());
    if actual != stamp.digest {
        return Found::Edited { stamp, actual };
    }
    match serde_yaml_ng::from_value::<Record>(value) {
        Ok(record) if record.digest() == stamp.digest => Found::Intact { stamp, record },
        Ok(_) => Found::Unreadable("the record holds keys LEN does not write".to_string()),
        Err(error) => Found::Unreadable(error.to_string()),
    }
}

/// The digest of the bytes of a file, or `None` when there is none. An apply
/// compares it with what its plan saw, immediately before writing.
pub fn file_digest(path: &Path) -> Option<String> {
    fs::read(path).ok().map(|bytes| digest::sha256(&bytes))
}

/// One resource LEN owns in a target, and where it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub resource: String,
    /// The path relative to the vault, with `/`.
    pub path: String,
}

/// The resources LEN owns in one target. A resource that is listed and
/// absent was deleted in the knowledge base; one that is absent and not
/// listed was never created. Stamps alone cannot tell these apart.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub resources: Vec<Entry>,
}

impl Manifest {
    /// Reads a manifest. A target with none has no resources yet.
    pub fn read(path: &Path) -> io::Result<Manifest> {
        match fs::read_to_string(path) {
            Ok(text) => serde_yaml_ng::from_str(&text)
                .map_err(|error| io::Error::new(ErrorKind::InvalidData, error.to_string())),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Manifest::default()),
            Err(error) => Err(error),
        }
    }

    /// Where a resource is, if the manifest lists it.
    pub fn path_of(&self, resource: &str) -> Option<&str> {
        self.resources
            .iter()
            .find(|entry| entry.resource == resource)
            .map(|entry| entry.path.as_str())
    }

    /// Lists a resource at a path. Returns whether the manifest changed.
    pub fn set(&mut self, resource: &str, path: &str) -> bool {
        match self.resources.iter_mut().find(|e| e.resource == resource) {
            Some(entry) if entry.path == path => false,
            Some(entry) => {
                entry.path = path.to_string();
                true
            }
            None => {
                self.resources.push(Entry {
                    resource: resource.to_string(),
                    path: path.to_string(),
                });
                self.resources.sort_by(|a, b| a.resource.cmp(&b.resource));
                true
            }
        }
    }

    pub fn write(&self, path: &Path) -> io::Result<()> {
        let text = serde_yaml_ng::to_string(self).expect("a manifest is always serializable");
        let header = "# The resources `len apply` owns in this target (LEN-0013).\n";
        write_atomic(path, format!("{header}{text}").as_bytes())
    }
}

/// The time now in UTC, to the second: `2026-11-30T10:12:04Z`.
pub fn now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    timestamp(seconds)
}

/// The UTC time a number of seconds after 1970-01-01T00:00:00Z.
fn timestamp(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // The civil date of a day number, in the proleptic Gregorian calendar,
    // counted in eras of 400 years from 0000-03-01.
    let shifted = days + 719_468;
    let (era, day_of_era) = (shifted / 146_097, shifted % 146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> Record {
        let proof = digest::sha256(b"proof");
        Record {
            goal: None,
            claim: "AliceAncestorOfCarol".into(),
            module: "formal.contexts".into(),
            proposition: "ancestor(Alice, Carol)".into(),
            results: vec![ResultEntry {
                resolver: None,
                obligation: "prove AliceAncestorOfCarol in Family".into(),
                context: "Family".into(),
                backend: "horn".into(),
                version: "0.1.0".into(),
                inputs: digest::sha256(b"inputs"),
                outcome: "satisfied".into(),
                artifact: proof.clone(),
                kind: "derivation".into(),
                summary: "proved in 2 clause steps".into(),
                answers: Vec::new(),
            }],
            conclusions: vec![Conclusion {
                context: "Family".into(),
                value: "true".into(),
                from: "prove AliceAncestorOfCarol in Family".into(),
                artifact: proof,
            }],
        }
    }

    fn written() -> (Stamp, String) {
        let record = record();
        let stamp = record.stamp(&digest::sha256(b"declarations"), "2026-11-30T10:12:04Z");
        let text = record.render(&stamp);
        (stamp, text)
    }

    #[test]
    fn a_record_is_read_back_unchanged() {
        let (stamp, text) = written();
        assert_eq!(stamp.resource, "claim/formal.contexts.AliceAncestorOfCarol");
        assert_eq!(
            parse(&text),
            Found::Intact {
                stamp,
                record: record()
            }
        );
    }

    #[test]
    fn a_tampered_record_is_detected() {
        let (stamp, text) = written();
        let edited = text.replace("outcome: satisfied", "outcome: unsatisfied");
        assert_ne!(edited, text);
        let Found::Edited {
            stamp: read,
            actual,
        } = parse(&edited)
        else {
            panic!("the edit was not detected");
        };
        assert_eq!(read, stamp);
        assert_ne!(actual, stamp.digest);

        // A key LEN does not write is an edit too.
        let extended = format!("{text}accepted: true\n");
        assert!(matches!(parse(&extended), Found::Edited { .. }));
        // A change of layout alone is not.
        let spaced = text.replace("\nclaim:", "\n\nclaim:");
        assert!(matches!(parse(&spaced), Found::Intact { .. }));
    }

    #[test]
    fn what_is_not_a_record_is_unreadable() {
        assert!(matches!(parse("claim: C\n"), Found::Unreadable(_)));
        assert!(matches!(parse("- a\n- b\n"), Found::Unreadable(_)));
        assert!(matches!(parse("len: {"), Found::Unreadable(_)));
        assert_eq!(read(Path::new("/nonexistent/record.yaml")), Found::Absent);
    }

    #[test]
    fn a_record_is_kept_under_the_root_by_module_and_claim() {
        assert_eq!(
            record_path("len", "formal.contexts", "AliceAncestorOfCarol"),
            "len/claims/formal/contexts/AliceAncestorOfCarol.record.yaml"
        );
        assert_eq!(record_path("", "m", "C"), "claims/m/C.record.yaml");
    }

    #[test]
    fn the_manifest_lists_each_resource_once() {
        let dir = std::env::temp_dir().join(format!("len-sync-{}", std::process::id()));
        let path = dir.join("manifest.yaml");
        assert_eq!(
            Manifest::read(&path).expect("none yet"),
            Manifest::default()
        );
        let mut manifest = Manifest::default();
        assert!(manifest.set("claim/m.B", "len/claims/m/B.record.yaml"));
        assert!(manifest.set("claim/m.A", "len/claims/m/A.record.yaml"));
        assert!(!manifest.set("claim/m.A", "len/claims/m/A.record.yaml"));
        manifest.write(&path).expect("written");
        let read = Manifest::read(&path).expect("read");
        assert_eq!(read, manifest);
        assert_eq!(read.resources[0].resource, "claim/m.A");
        assert_eq!(
            read.path_of("claim/m.B"),
            Some("len/claims/m/B.record.yaml")
        );
        assert_eq!(read.path_of("claim/m.C"), None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_timestamp_is_utc_to_the_second() {
        assert_eq!(timestamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(timestamp(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(timestamp(1_796_033_524), "2026-11-30T10:12:04Z");
    }
}
