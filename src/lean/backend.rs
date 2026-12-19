//! Running Lean on a generated theorem.
//!
//! A run copies the extensions' Lean sources into a fresh directory,
//! compiles each in the order given, writes the theorem beside them and
//! asks Lean to check it. Lean is found as `lean` on `PATH`, or at the path
//! in `LEN_LEAN`.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::core::backend::{Artifact, Backend, Finished, Inputs, Outcome};

use super::{module_of, theorem, Theorem};

/// The backend `lean`.
pub struct LeanBackend;

/// The file a run writes its theorem to.
const GOAL: &str = "LenGoal.lean";

fn executable() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("LEN_LEAN") {
        return Ok(PathBuf::from(path));
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|dir| dir.join("lean"))
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| {
            "`lean` is not installed: it is not on `PATH`, and `LEN_LEAN` is not set".into()
        })
}

/// What one Lean invocation reported.
struct Checked {
    success: bool,
    output: String,
}

fn lean(work: &Path, args: &[&str]) -> Result<Checked, String> {
    let output = Command::new(executable()?)
        .current_dir(work)
        .env("LEAN_PATH", work)
        .args(args)
        .output()
        .map_err(|error| format!("`lean` did not start: {error}"))?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    let errors = text.lines().any(|l| l.contains(": error"));
    Ok(Checked {
        success: output.status.success() && !errors,
        output: text,
    })
}

/// A fresh directory with the extensions' sources compiled in it.
fn prepare(inputs: &Inputs) -> Result<PathBuf, String> {
    let digest = inputs.digest("lean", env!("CARGO_PKG_VERSION"));
    // `LEAN_PATH` separates entries with `:`, so the name holds hex only.
    let hex: String = digest
        .rsplit(':')
        .next()
        .unwrap_or_default()
        .chars()
        .take(12)
        .collect();
    let work = std::env::temp_dir().join(format!("len-lean-{hex}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    for extension in &inputs.extensions {
        for (path, text) in &extension.sources {
            let file = work.join(path);
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&file, text).map_err(|e| e.to_string())?;
            let olean = format!("{}.olean", path.trim_end_matches(".lean"));
            let compiled = lean(&work, &["-o", &olean, path])?;
            if !compiled.success {
                let _ = std::fs::remove_dir_all(&work);
                return Err(format!(
                    "`{path}` of extension `{}` (Lean module `{}`) does not compile:\n{}",
                    extension.name,
                    module_of(path),
                    compiled.output.trim_end()
                ));
            }
        }
    }
    Ok(work)
}

fn check(work: &Path, theorem: &Theorem, proof: &str) -> Result<(String, Checked), String> {
    let source = theorem.source(proof);
    std::fs::write(work.join(GOAL), &source).map_err(|e| e.to_string())?;
    Ok((source, lean(work, &[GOAL])?))
}

/// The axioms `#print axioms` reports, when it reports them.
fn axioms(output: &str) -> Option<Vec<String>> {
    let line = output
        .lines()
        .find(|l| l.contains("depends on axioms") || l.contains("does not depend on any axioms"))?;
    let Some((_, list)) = line.split_once("depends on axioms:") else {
        return Some(Vec::new());
    };
    let list = list.trim().trim_start_matches('[').trim_end_matches(']');
    Some(
        list.split(',')
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty())
            .collect(),
    )
}

fn artifact(source: &str, version: &str, output: &str) -> Artifact {
    let mut text = source.to_string();
    text.push_str(&format!("\n/- {version}\n{}\n-/\n", output.trim_end()));
    Artifact {
        kind: "lean".into(),
        bytes: text.into_bytes(),
    }
}

/// A goal with parameters asks for values, which a proof checker does not
/// supply.
fn finds_no_values(inputs: &Inputs) -> Result<(), String> {
    match inputs.parameters.first() {
        None => Ok(()),
        Some((name, _)) => Err(format!(
            "`lean` checks a proof and finds no values, and goal `{}` asks for `{name}`",
            inputs.goal
        )),
    }
}

impl Backend for LeanBackend {
    fn name(&self) -> &'static str {
        "lean"
    }

    fn version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    fn admits(&self, inputs: &Inputs) -> Result<(), String> {
        finds_no_values(inputs)?;
        theorem(inputs)?;
        executable().map(|_| ())
    }

    fn run(&self, inputs: &Inputs) -> Result<Finished, String> {
        finds_no_values(inputs)?;
        let theorem = theorem(inputs)?;
        let version = Command::new(executable()?)
            .arg("--version")
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        let proof = inputs
            .proof
            .clone()
            .or_else(|| inputs.extensions.iter().find_map(|e| e.tactic.clone()));
        let work = prepare(inputs)?;
        let result = (|| {
            let Some(proof) = proof else {
                let (source, statement) = check(&work, &theorem, "sorry")?;
                if !statement.success {
                    return Err(format!(
                        "Lean rejects the statement of goal `{}`:\n{}",
                        inputs.goal,
                        statement.output.trim_end()
                    ));
                }
                return Ok(Finished {
                    outcome: Outcome::Inconclusive,
                    artifact: artifact(&source, &version, &statement.output),
                    summary: "the statement checks; no extension supplies a proof".into(),
                    answers: Vec::new(),
                });
            };
            let (source, checked) = check(&work, &theorem, &proof)?;
            if checked.success {
                let axioms = axioms(&checked.output).unwrap_or_default();
                let artifact = artifact(&source, &version, &checked.output);
                if axioms.iter().any(|a| a == "sorryAx") {
                    return Ok(Finished {
                        outcome: Outcome::Inconclusive,
                        artifact,
                        summary: "the proof uses `sorry`".into(),
                        answers: Vec::new(),
                    });
                }
                let summary = if axioms.is_empty() {
                    "proved in Lean, using no axioms".to_string()
                } else {
                    format!("proved in Lean, using axioms {}", axioms.join(", "))
                };
                return Ok(Finished {
                    outcome: Outcome::Satisfied,
                    artifact,
                    summary,
                    answers: Vec::new(),
                });
            }
            let (_, statement) = check(&work, &theorem, "sorry")?;
            if !statement.success {
                return Err(format!(
                    "Lean rejects the statement of goal `{}`:\n{}",
                    inputs.goal,
                    statement.output.trim_end()
                ));
            }
            // A rejected proof is a result, not a refutation.
            Ok(Finished {
                outcome: Outcome::Unsatisfied,
                artifact: artifact(&source, &version, &checked.output),
                summary: "Lean rejects the supplied proof".into(),
                answers: Vec::new(),
            })
        })();
        let _ = std::fs::remove_dir_all(&work);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::axioms;

    #[test]
    fn reads_what_print_axioms_reports() {
        assert_eq!(
            axioms("'LenGoal.G' does not depend on any axioms\n"),
            Some(Vec::new())
        );
        assert_eq!(
            axioms("'LenGoal.G' depends on axioms: [propext, sorryAx]\n"),
            Some(vec!["propext".to_string(), "sorryAx".to_string()])
        );
        assert_eq!(axioms("nothing"), None);
    }
}
