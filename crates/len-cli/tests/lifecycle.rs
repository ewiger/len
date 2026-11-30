//! One claim through the whole lifecycle, with nothing done by hand
//! (the requirement "The inquiry lifecycle"; LEN-0013).
//!
//! `AliceAncestorOfCarol` of `examples/formal/contexts.len` goes from its
//! statement to a record in the knowledge base. Every expectation here is
//! what the `len` binary reports or writes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use len_core::digest;
use serde_json::Value;

const PROVE_FAMILY: &str = "prove AliceAncestorOfCarol in Family";
const PROVE_BARE: &str = "prove AliceAncestorOfCarol in Bare";
const PROVE_FOL: &str = "prove AliceAncestorOfCarol in FamilyFol";
const RECORD: &str = "len/claims/formal/contexts/AliceAncestorOfCarol.record.yaml";

/// A fresh project holding a copy of the example.
fn project(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("lifecycle-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("formal")).expect("a directory");
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/formal/contexts.len");
    fs::copy(example, dir.join("formal/contexts.len")).expect("the example");
    let init = len(&dir, &["init"]);
    assert!(init.status.success(), "{init:?}");
    dir
}

fn len(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_len"))
        .current_dir(dir)
        .args(args)
        .output()
        .expect("the len binary runs")
}

/// Runs a command with `--envelope json` and returns its one document.
fn envelope(dir: &Path, args: &[&str]) -> Value {
    let output = len(dir, &[args, &["--envelope", "json"]].concat());
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "{args:?}: not JSON ({error}): {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

fn obligations(list: &Value) -> Vec<&str> {
    list.as_array()
        .expect("a list")
        .iter()
        .map(|entry| entry["obligation"].as_str().expect("an obligation"))
        .collect()
}

/// Every file under `dir`, relative to it, sorted.
fn files(dir: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, found: &mut Vec<String>) {
        for entry in fs::read_dir(dir).expect("a readable directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                walk(root, &path, found);
            } else {
                let relative = path.strip_prefix(root).expect("under the root");
                found.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut found = Vec::new();
    walk(dir, dir, &mut found);
    found.sort();
    found
}

fn record(dir: &Path) -> Value {
    let text = fs::read_to_string(dir.join(RECORD)).expect("the record");
    serde_yaml_ng::from_str(&text).expect("the record is YAML")
}

#[test]
fn one_claim_from_its_statement_to_a_record() {
    let dir = project("one-claim");
    let before = files(&dir);
    assert_eq!(
        before,
        [".gitignore", ".len/config.toml", "formal/contexts.len"]
    );

    // 1. `len plan` lists the runs and the writes, and runs nothing.
    let plan = envelope(&dir, &["plan"]);
    assert_eq!(plan["exit"], 0);
    let plan = &plan["plan"];
    assert_eq!(obligations(&plan["runs"]), [PROVE_FAMILY, PROVE_BARE]);
    assert_eq!(plan["runs"][0]["backend"], "horn");
    assert_eq!(obligations(&plan["not_runnable"]), [PROVE_FOL]);
    assert_eq!(plan["resources"].as_array().expect("a list").len(), 1);
    let write = &plan["resources"][0];
    assert_eq!(write["action"], "create");
    assert_eq!(write["path"], RECORD);
    assert_eq!(
        write["resource"],
        "claim/formal.contexts.AliceAncestorOfCarol"
    );
    // The record waits for the runs: its content is known after apply.
    assert_eq!(
        write["after"],
        serde_json::json!([PROVE_FAMILY, PROVE_BARE])
    );
    assert_eq!(write["content"], Value::Null);
    // 2 to run, 1 not runnable, 1 record to create.
    let summary = &plan["summary"];
    assert_eq!(summary["run"], 2);
    assert_eq!(summary["not_runnable"], 1);
    assert_eq!(summary["create"], 1);
    assert_eq!(files(&dir), before, "a plan writes nothing");

    // 2. `len apply` runs the backend, keeps the artifact and writes the
    //    record.
    let applied = envelope(&dir, &["apply", "--yes"]);
    assert_eq!(applied["exit"], 0, "{applied}");
    assert_eq!(obligations(&applied["ran"]), [PROVE_FAMILY, PROVE_BARE]);
    let proved = &applied["ran"][0];
    assert_eq!(proved["outcome"], "satisfied");
    assert_eq!(proved["summary"], "proved in 2 clause steps");
    // Not derived is an open obligation, never a refutation.
    assert_eq!(applied["ran"][1]["outcome"], "unsatisfied");
    assert_eq!(applied["written"][0]["step"], "created");

    // The artifact is kept under the digest of its bytes.
    let proof = proved["artifact"].as_str().expect("a digest");
    let hex = proof.strip_prefix("sha256:").expect("a sha256 digest");
    let kept = dir.join(format!("len/artifacts/sha256/{}/{}", &hex[..2], &hex[2..]));
    let bytes = fs::read(&kept).expect("the artifact is kept");
    assert_eq!(digest::sha256(&bytes), proof);
    let derivation: Value = serde_json::from_slice(&bytes).expect("the proof is JSON");
    assert_eq!(derivation["outcome"], "proved");
    assert_eq!(derivation["derivation"]["atom"]["relation"], "ancestor");

    // The record cites the digest of the proof, and holds the conclusion.
    let written = record(&dir);
    assert_eq!(
        written["len"]["resource"],
        "claim/formal.contexts.AliceAncestorOfCarol"
    );
    assert_eq!(written["atom"], "ancestor(Alice, Carol)");
    assert_eq!(written["results"][0]["obligation"], PROVE_FAMILY);
    assert_eq!(written["results"][0]["outcome"], "satisfied");
    assert_eq!(written["results"][0]["artifact"], proof);
    assert_eq!(written["results"][0]["inputs"], plan["runs"][0]["inputs"]);
    assert_eq!(written["results"][1]["outcome"], "unsatisfied");
    let conclusions = written["conclusions"].as_array().expect("a list");
    assert_eq!(conclusions.len(), 1);
    assert_eq!(conclusions[0]["context"], "Family");
    assert_eq!(conclusions[0]["value"], "true");
    assert_eq!(conclusions[0]["artifact"], proof);
    let after_apply = files(&dir);
    assert!(after_apply.contains(&RECORD.to_string()));
    assert!(after_apply.contains(&"len/manifest.yaml".to_string()));

    // 3. A second apply runs nothing and writes nothing.
    let record_bytes = fs::read(dir.join(RECORD)).expect("the record");
    let again = envelope(&dir, &["apply", "--yes"]);
    assert_eq!(again["exit"], 0);
    assert_eq!(again["ran"], serde_json::json!([]));
    assert_eq!(again["written"], serde_json::json!([]));
    assert_eq!(again["plan"]["summary"]["run"], 0);
    assert_eq!(again["plan"]["summary"]["current"], 2);
    assert_eq!(again["plan"]["summary"]["unchanged"], 1);
    assert_eq!(
        fs::read(dir.join(RECORD)).expect("the record"),
        record_bytes
    );
    assert_eq!(files(&dir), after_apply);

    // Deleting the state loses nothing that was applied.
    fs::remove_dir_all(dir.join(".len/state")).expect("the state is deleted");
    let fresh = envelope(&dir, &["plan"]);
    assert_eq!(fresh["plan"]["summary"]["run"], 0);
    assert_eq!(fresh["plan"]["summary"]["unchanged"], 1);

    // 4. Removing a fact the proof rests on makes the next plan list the
    //    run again. The run in `Bare`, which selects no facts, stays current.
    let source = dir.join("formal/contexts.len");
    let text = fs::read_to_string(&source).expect("the source");
    let without = text.replace("fact parent(Bob, Carol)\n", "");
    assert_ne!(without, text);
    fs::write(&source, without).expect("the source is edited");
    let stale = envelope(&dir, &["plan"]);
    let stale = &stale["plan"];
    assert_eq!(obligations(&stale["runs"]), [PROVE_FAMILY]);
    assert_ne!(stale["runs"][0]["inputs"], plan["runs"][0]["inputs"]);
    assert_eq!(stale["summary"]["current"], 1);
    assert_eq!(stale["resources"][0]["action"], "update");
    assert_eq!(
        stale["resources"][0]["after"],
        serde_json::json!([PROVE_FAMILY])
    );
    assert_eq!(
        fs::read(dir.join(RECORD)).expect("the record"),
        record_bytes
    );

    // Applied, the claim is no longer proved in `Family`, and the
    // conclusion is gone with the proof: there is no third value to give.
    let reapplied = envelope(&dir, &["apply", "--yes"]);
    assert_eq!(reapplied["exit"], 0);
    assert_eq!(reapplied["ran"][0]["outcome"], "unsatisfied");
    assert_eq!(reapplied["written"][0]["step"], "updated");
    let rewritten = record(&dir);
    assert_eq!(rewritten["results"][0]["outcome"], "unsatisfied");
    assert_eq!(rewritten["conclusions"], serde_json::json!([]));
}

#[test]
fn a_record_edited_in_the_knowledge_base_is_not_written_over() {
    let dir = project("drift");
    assert_eq!(envelope(&dir, &["apply", "--yes"])["exit"], 0);
    let path = dir.join(RECORD);
    let text = fs::read_to_string(&path).expect("the record");
    let edited = text.replace("outcome: unsatisfied", "outcome: satisfied");
    assert_ne!(edited, text);
    fs::write(&path, &edited).expect("the record is edited");

    let plan = envelope(&dir, &["plan"]);
    assert_eq!(plan["plan"]["resources"][0]["action"], "drift");
    assert_eq!(plan["plan"]["summary"]["run"], 0);
    let applied = envelope(&dir, &["apply", "--yes"]);
    assert_eq!(applied["written"], serde_json::json!([]));
    assert_eq!(fs::read_to_string(&path).expect("the record"), edited);

    // A record that is listed in the manifest and gone was deleted in the
    // knowledge base: reported, and not created again.
    fs::remove_file(&path).expect("the record is deleted");
    let plan = envelope(&dir, &["plan"]);
    assert_eq!(plan["plan"]["resources"][0]["action"], "deleted");
    assert_eq!(plan["plan"]["summary"]["run"], 0);
}

#[test]
fn a_plan_needs_a_project_and_clean_declarations() {
    // Outside every project.
    let outside = Path::new(env!("CARGO_TARGET_TMPDIR")).join("lifecycle-no-project");
    let _ = fs::remove_dir_all(&outside);
    fs::create_dir_all(&outside).expect("a directory");
    let refused = len(&outside, &["plan"]);
    assert_eq!(refused.status.code(), Some(2));

    // Declarations with an error: nothing is planned.
    let dir = project("errors");
    let source = dir.join("formal/contexts.len");
    let text = fs::read_to_string(&source).expect("the source");
    fs::write(
        &source,
        text.replace("module formal.contexts", "module elsewhere"),
    )
    .expect("the source is edited");
    let refused = envelope(&dir, &["apply", "--yes"]);
    assert_eq!(refused["exit"], 1);
    assert_eq!(refused["diagnostics"][0]["rule"], "LEN-MODULE-002");
    assert!(!dir.join("len").exists());

    // An ontology-only run forbids both commands.
    assert_eq!(
        len(&dir, &["plan", "--ontology-only"]).status.code(),
        Some(2)
    );
    assert!(!dir.join(".len/state").exists());
}
