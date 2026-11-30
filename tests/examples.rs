//! The example corpus as a test suite (LEN-0011).
//!
//! A rejection example is compared with the hand-written expectation beside
//! it. Every other example is compared with a snapshot of
//! `len check --envelope json`; `LEN_BLESS=1 cargo test` writes the snapshots.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples")
}

/// Runs `len check --envelope json` in `dir` and returns the report of the
/// one file checked, without message text, which a test must not depend on.
fn check(dir: &Path, file: &str, flags: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_len"))
        .current_dir(dir)
        // The corpus is checked under the project's own module roots.
        .env_remove("LEN_PATH")
        .args(["check", "--envelope", "json"])
        .args(flags)
        .arg(file)
        .output()
        .expect("the len binary runs");
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "{file}: the envelope is not JSON ({error}): {}",
            String::from_utf8_lossy(&output.stderr)
        )
    });
    let mut report = envelope["files"][0].clone();
    if let Some(diagnostics) = report["diagnostics"].as_array_mut() {
        for diagnostic in diagnostics {
            diagnostic
                .as_object_mut()
                .expect("an object")
                .remove("message");
        }
    }
    report
}

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("a readable directory")
        .map(|entry| entry.expect("a directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "len") {
            found.push(path);
        }
    }
}

/// Compares a report with a hand-written expectation, field by field.
fn mismatches(expected: &Value, report: &Value) -> Vec<String> {
    let mut found = Vec::new();
    let expected = &expected["check"];
    if expected["status"] != report["status"] {
        found.push(format!(
            "status: expected {}, found {}",
            expected["status"], report["status"]
        ));
    }
    let empty = Vec::new();
    let wanted = expected["diagnostics"].as_array().unwrap_or(&empty);
    let actual = report["diagnostics"].as_array().unwrap_or(&empty);
    if wanted.len() != actual.len() {
        found.push(format!(
            "diagnostics: expected {}, found {}: {}",
            wanted.len(),
            actual.len(),
            Value::Array(actual.clone())
        ));
        return found;
    }
    for (index, (want, got)) in wanted.iter().zip(actual).enumerate() {
        for (field, value) in want.as_object().expect("a diagnostic is a mapping") {
            if got.get(field) != Some(value) {
                found.push(format!(
                    "diagnostic {index}, field `{field}`: expected {value}, found {}",
                    got.get(field).unwrap_or(&Value::Null)
                ));
            }
        }
    }
    found
}

fn expectation(source: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(source.with_extension("expect.yaml")).ok()?;
    Some(serde_yaml_ng::from_str(&text).expect("the expectation is YAML"))
}

#[test]
fn the_corpus() {
    let root = examples();
    let index: toml::Table = std::fs::read_to_string(root.join("index.toml"))
        .expect("examples/index.toml")
        .parse()
        .expect("examples/index.toml is TOML");
    let bless = std::env::var_os("LEN_BLESS").is_some();
    let mut files = Vec::new();
    sources(&root, &mut files);
    let mut failures = Vec::new();

    for file in files {
        let relative = file
            .strip_prefix(&root)
            .expect("under examples/")
            .to_string_lossy()
            .replace('\\', "/");
        if index["documentation_only"].get(&relative).is_some() {
            continue;
        }
        if relative.starts_with("reject/") {
            let Some(expected) = expectation(&file) else {
                failures.push(format!("{relative}: no .expect.yaml beside it"));
                continue;
            };
            for mismatch in mismatches(&expected, &check(&root, &relative, &[])) {
                failures.push(format!("{relative}: {mismatch}"));
            }
            continue;
        }
        let mut modes = vec![("check", vec![])];
        if relative.starts_with("ontology/") {
            modes.push(("check.ontology-only", vec!["--ontology-only"]));
        }
        for (mode, flags) in modes {
            let report = check(&root, &relative, &flags);
            if report["status"] == "error" {
                failures.push(format!(
                    "{relative}: positive example failed: {}",
                    report["diagnostics"]
                ));
                continue;
            }
            let text = serde_json::to_string_pretty(&report).expect("JSON") + "\n";
            let snapshot = root
                .join("snapshots")
                .join(Path::new(&relative).with_extension(format!("{mode}.json")));
            if bless {
                std::fs::create_dir_all(snapshot.parent().expect("a parent")).expect("a directory");
                std::fs::write(&snapshot, text).expect("a snapshot written");
                continue;
            }
            match std::fs::read_to_string(&snapshot) {
                Ok(saved) if saved == text => {}
                Ok(saved) => failures.push(format!(
                    "{relative}: `{mode}` differs from its snapshot\n--- snapshot\n{saved}--- actual\n{text}"
                )),
                Err(_) => failures.push(format!(
                    "{relative}: no snapshot for `{mode}`; run with LEN_BLESS=1 and review it"
                )),
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// The harness tests itself: a wrong expectation is reported by field.
#[test]
fn a_wrong_expectation_names_the_field() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let expected = expectation(&fixtures.join("wrong-line.len")).expect("an expectation");
    let found = mismatches(&expected, &check(&fixtures, "wrong-line.len", &[]));
    assert_eq!(found, ["diagnostic 0, field `line`: expected 11, found 12"]);
}
