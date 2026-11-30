//! Goals answered through extensions (LEN-0018), with the `len` binary on
//! a copy of `examples/mathematics` and `examples/extensions/intervals`.
//!
//! The Lean runs need `lean` on `PATH`; without it these tests check what a
//! plan reports and skip the runs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const CONFIG: &str = "[extensions]\nintervals = { path = \"extensions/intervals\" }\n";

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("a directory");
    for entry in fs::read_dir(from).expect("a readable directory") {
        let path = entry.expect("an entry").path();
        let target = to.join(path.file_name().expect("a name"));
        if path.is_dir() {
            copy(&path, &target);
        } else {
            fs::copy(&path, &target).expect("a copy");
        }
    }
}

/// A fresh project with the interval modules and the extension, allowed
/// by its configuration when `allowed` is set.
fn project(name: &str, allowed: bool) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("extensions-{name}"));
    let _ = fs::remove_dir_all(&dir);
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    copy(&examples.join("mathematics"), &dir.join("mathematics"));
    copy(
        &examples.join("extensions/intervals"),
        &dir.join("extensions/intervals"),
    );
    let init = len(&dir, &["init"]);
    assert!(init.status.success(), "{init:?}");
    if allowed {
        let config = dir.join(".len/config.toml");
        let text = fs::read_to_string(&config).unwrap_or_default();
        fs::write(&config, format!("{text}\n{CONFIG}")).expect("the configuration");
    }
    dir
}

fn len(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_len"))
        .current_dir(dir)
        .args(args)
        .output()
        .expect("the len binary runs")
}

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

fn lean_installed() -> bool {
    Command::new("lean").arg("--version").output().is_ok()
}

fn reasons(plan: &Value) -> Vec<String> {
    plan["plan"]["not_runnable"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|entry| entry["reason"].as_str().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn an_extension_the_project_does_not_allow_is_never_read() {
    let dir = project("unlisted", false);
    let plan = envelope(&dir, &["plan"]);
    assert_eq!(plan["plan"]["summary"]["run"], 0);
    let reasons = reasons(&plan);
    assert_eq!(reasons.len(), 3);
    assert!(
        reasons.iter().all(|r| r.contains("not configured")),
        "{reasons:?}"
    );
}

#[test]
fn a_missing_binding_makes_a_goal_not_runnable() {
    let dir = project("unbound", true);
    let manifest = dir.join("extensions/intervals/extension.toml");
    let text = fs::read_to_string(&manifest).expect("the manifest");
    fs::write(
        &manifest,
        text.replace("less_equal = \"Intervals.lessEqual\"\n", ""),
    )
    .expect("the manifest");
    let plan = envelope(&dir, &["plan"]);
    let reasons = reasons(&plan);
    // The binding is reported before `lean` is looked for, so the goal that
    // needs it says so on a machine without Lean too, where the other goals
    // are not runnable for that reason.
    let unbound: Vec<&String> = reasons
        .iter()
        .filter(|r| r.contains("`mathematics.interval.less_equal` has no Lean binding"))
        .collect();
    assert_eq!(unbound.len(), 1, "{plan}");
    if lean_installed() {
        assert_eq!(reasons.len(), 1, "{plan}");
    } else {
        assert_eq!(reasons.len(), 3, "{plan}");
    }
}

#[test]
fn claims_are_translated_proved_cached_and_rechecked_when_a_proof_changes() {
    if !lean_installed() {
        eprintln!("skipped: `lean` is not on PATH");
        return;
    }
    let dir = project("lean", true);
    let plan = envelope(&dir, &["plan"]);
    assert_eq!(plan["plan"]["summary"]["run"], 3, "{plan}");

    let applied = envelope(&dir, &["apply", "--yes"]);
    assert_eq!(applied["exit"], 0, "{applied}");
    for ran in applied["ran"].as_array().expect("a list") {
        assert_eq!(ran["outcome"], "satisfied", "{ran}");
        assert_eq!(ran["summary"], "proved in Lean, using no axioms");
    }
    // The artifact is the generated theorem with Lean's report.
    let proof = applied["ran"][0]["artifact"].as_str().expect("a digest");
    let hex = proof.strip_prefix("sha256:").expect("a sha256 digest");
    let artifact =
        fs::read_to_string(dir.join(format!("len/artifacts/sha256/{}/{}", &hex[..2], &hex[2..])))
            .expect("the artifact");
    assert!(
        artifact.contains(
            "∀ (a : Intervals.Interval) (b : Intervals.Interval) (x : Intervals.Number), \
             (((Intervals.subset a b) ∧ (Intervals.contains a x)) → (Intervals.contains b x))"
        ),
        "{artifact}"
    );
    let record = fs::read_to_string(
        dir.join("len/goals/mathematics/investigation/OverlapRefuted.record.yaml"),
    )
    .expect("the record");
    assert!(
        record.contains(
            "not forall a: mathematics.interval.Interval, b: mathematics.interval.Interval"
        ),
        "{record}"
    );

    let again = envelope(&dir, &["plan"]);
    assert_eq!(again["plan"]["summary"]["run"], 0);

    // A proof is an input: a broken one is rerun and is a result, not a
    // refutation.
    let proof = dir.join("extensions/intervals/proofs/BoundsOrdered.lean");
    fs::write(&proof, "intro i x h\nexact h.1\n").expect("the proof");
    let applied = envelope(&dir, &["apply", "--yes"]);
    let ran = applied["ran"].as_array().expect("a list");
    assert_eq!(ran.len(), 1, "{applied}");
    assert_eq!(ran[0]["outcome"], "unsatisfied");
    assert_eq!(ran[0]["summary"], "Lean rejects the supplied proof");

    // `sorry` is never a proof.
    fs::write(&proof, "sorry\n").expect("the proof");
    let applied = envelope(&dir, &["apply", "--yes"]);
    // An inconclusive run leaves no result to record.
    assert_eq!(applied["ran"][0]["outcome"], Value::Null, "{applied}");
    assert_eq!(
        applied["ran"][0]["reason"],
        "inconclusive: the proof uses `sorry`"
    );
}

#[test]
fn len_extensions_lists_bindings_and_rejects_ones_the_module_lacks() {
    let dir = project("listed", true);
    let listed = envelope(&dir, &["extensions"]);
    assert_eq!(listed["exit"], 0, "{listed}");
    let module = &listed["extensions"][0]["modules"][0];
    assert_eq!(module["module"], "mathematics.interval");
    assert_eq!(module["bound"], 7);
    assert_eq!(module["declared"], 7);
    assert_eq!(
        module["declarations"][4]["doc"],
        "A point lies within the interval, bounds included."
    );

    let manifest = dir.join("extensions/intervals/extension.toml");
    let text = fs::read_to_string(&manifest).expect("the manifest");
    fs::write(
        &manifest,
        text.replace(
            "less_equal = \"Intervals.lessEqual\"",
            "less_equal = \"Intervals.lessEqual\"\noverlaps = \"Intervals.overlaps\"",
        ),
    )
    .expect("the manifest");
    let listed = envelope(&dir, &["extensions"]);
    assert_eq!(listed["exit"], 1);
    let unknown = &listed["extensions"][0]["modules"][0]["unknown"];
    assert_eq!(
        unknown,
        &serde_json::json!([{ "kind": "relations", "name": "overlaps" }])
    );
}
