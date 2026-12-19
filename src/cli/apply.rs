//! `len apply`: run the backends, keep the artifacts, write the records
//! (LEN-0013). An apply performs no action its plan does not list, and a
//! failed step does not undo the steps before it.

use std::io::{BufRead, Write as _};
use std::path::PathBuf;
use std::process::ExitCode;

use len::core::backend::Outcome;
use len::state::{write_atomic, Pending, State};
use len::sync::{Manifest, ResultEntry};
use serde_json::{json, Value};

use crate::cli::plan::{backends, compute, print_json, Action, Plan};
use crate::{FOUND_ERRORS, INTERNAL, LOCKED, USAGE};

/// What one run of an apply came to.
struct Ran {
    obligation: String,
    backend: &'static str,
    /// The result, or why there is none.
    result: Result<ResultEntry, String>,
}

/// What an apply did with one record.
struct Step {
    path: String,
    resource: String,
    /// `created`, `updated`, `unchanged` or `skipped`.
    done: &'static str,
    /// Why a step was skipped.
    reason: Option<String>,
}

/// `len apply`.
pub fn run(paths: &[PathBuf], target: Option<&str>, yes: bool, json: bool) -> ExitCode {
    let plan = match compute(paths, target) {
        Ok(plan) => plan,
        Err(refused) => return refused.report("apply", json),
    };
    let backends = backends();
    if !json {
        plan.print(&backends);
    }
    if !plan.has_actions() {
        if json {
            print_json(&envelope(&plan, &[], &[], 0));
        } else {
            println!("\nNothing to apply.");
        }
        return ExitCode::SUCCESS;
    }
    if !yes && !confirmed(json) {
        eprintln!("len apply: not confirmed; nothing was run and nothing was written");
        return ExitCode::from(USAGE);
    }

    let state = State::of(&plan.project.dir);
    let _lock = match state.lock() {
        Ok(lock) => lock,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            eprintln!(
                "len apply: another apply holds {}; retry when it is done",
                state.dir().join("lock").display()
            );
            return ExitCode::from(LOCKED);
        }
        Err(error) => {
            eprintln!("len apply: {}: {error}", state.dir().display());
            return ExitCode::from(INTERNAL);
        }
    };
    let store = plan.target.artifacts();

    // The runs, each on the backend the plan named. A run that fails or
    // settles nothing does not stop the apply.
    let mut ran = Vec::new();
    for run in &plan.runs {
        let backend = &backends[run.backend];
        let result = backend.run(&run.inputs).and_then(|finished| {
            if finished.outcome == Outcome::Inconclusive {
                return Err(format!("inconclusive: {}", finished.summary));
            }
            let artifact = store
                .put(&finished.artifact.bytes)
                .map_err(|error| format!("the artifact was not kept: {error}"))?;
            let pending = Pending {
                obligation: run.obligation.clone(),
                backend: backend.name().to_string(),
                version: backend.version().to_string(),
                outcome: finished.outcome.as_str().to_string(),
                artifact,
                kind: finished.artifact.kind,
                summary: finished.summary,
                answers: finished.answers,
            };
            // Pending from now until a record that holds it is written.
            state
                .keep(&run.digest, &pending)
                .map_err(|error| format!("the result was not kept: {error}"))?;
            Ok(ResultEntry {
                obligation: pending.obligation,
                resolver: Some(run.inputs.resolver.clone()),
                context: run.inputs.context.clone(),
                backend: pending.backend,
                version: pending.version,
                inputs: run.digest.clone(),
                outcome: pending.outcome,
                artifact: pending.artifact,
                kind: pending.kind,
                summary: pending.summary,
                answers: pending.answers,
            })
        });
        ran.push(Ran {
            obligation: run.obligation.clone(),
            backend: backend.name(),
            result,
        });
    }
    let results: Vec<Option<ResultEntry>> = ran.iter().map(|ran| ran.result.clone().ok()).collect();

    // The writes, one record at a time.
    let manifest_path = plan.target.file(&plan.target.manifest());
    let mut manifest = match Manifest::read(&manifest_path) {
        Ok(manifest) => manifest,
        Err(error) => {
            eprintln!("len apply: {}: {error}", manifest_path.display());
            return ExitCode::from(INTERNAL);
        }
    };
    let mut listed = false;
    let mut steps = Vec::new();
    for claim in plan.claims.iter().filter(|claim| claim.action.writes()) {
        let file = plan.target.file(&claim.path);
        let mut step = Step {
            path: claim.path.clone(),
            resource: claim.resource.clone(),
            done: "skipped",
            reason: None,
        };
        let Some(record) = claim.record(&results) else {
            step.reason = Some("a run it waits for left no result".to_string());
            steps.push(step);
            continue;
        };
        // The record is read again immediately before it is written: this
        // is what protects a knowledge base two working copies apply to.
        if len::sync::file_digest(&file) != claim.seen {
            step.reason = Some("changed in the knowledge base since the plan".to_string());
            steps.push(step);
            continue;
        }
        let same = claim
            .stamp
            .as_ref()
            .is_some_and(|stamp| stamp.digest == record.digest() && stamp.inputs == claim.inputs);
        if same {
            step.done = "unchanged";
        } else {
            let stamp = record.stamp(&claim.inputs, &len::sync::now());
            if let Err(error) = write_atomic(&file, record.render(&stamp).as_bytes()) {
                step.reason = Some(format!("not written: {error}"));
                steps.push(step);
                continue;
            }
            step.done = if claim.action == Action::Create {
                "created"
            } else {
                "updated"
            };
        }
        listed |= manifest.set(&claim.resource, &claim.path);
        // The results the record holds are no longer pending.
        for entry in &record.results {
            let _ = state.settle(&entry.inputs);
        }
        steps.push(step);
    }
    let mut failed = usize::from(listed && manifest.write(&manifest_path).is_err());
    if failed > 0 {
        eprintln!(
            "len apply: the manifest was not written: {}",
            manifest_path.display()
        );
    }
    failed += ran.iter().filter(|ran| ran.result.is_err()).count();
    failed += steps.iter().filter(|step| step.done == "skipped").count();
    let exit = if failed == 0 { 0 } else { FOUND_ERRORS };

    if json {
        print_json(&envelope(&plan, &ran, &steps, exit));
    } else {
        print(&ran, &steps);
    }
    ExitCode::from(exit)
}

/// Asks before carrying a plan out. Only `yes` is a yes.
fn confirmed(json: bool) -> bool {
    if json {
        // An envelope is the only thing on standard output, so there is
        // nowhere to ask.
        return false;
    }
    print!("\nApply these actions? Only `yes` is accepted: ");
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    let _ = std::io::stdin().lock().read_line(&mut answer);
    answer.trim() == "yes"
}

fn print(ran: &[Ran], steps: &[Step]) {
    println!("\nRan:");
    let width = ran
        .iter()
        .map(|ran| ran.obligation.chars().count())
        .max()
        .unwrap_or(0);
    for ran in ran {
        match &ran.result {
            Ok(entry) => {
                println!(
                    "  > {:width$}   backend {}   {}: {}",
                    ran.obligation, ran.backend, entry.outcome, entry.summary
                );
                println!("    {:width$}   {} {}", "", entry.kind, entry.artifact);
                for answer in &entry.answers {
                    let values: Vec<String> = answer
                        .iter()
                        .map(|(name, value)| format!("{name} = {value}"))
                        .collect();
                    println!("    {:width$}   {}", "", values.join(", "));
                }
            }
            Err(reason) => println!(
                "  ! {:width$}   backend {}   no result: {reason}",
                ran.obligation, ran.backend
            ),
        }
    }
    if ran.is_empty() {
        println!("  = nothing to run");
    }
    println!("\nWrote:");
    for step in steps {
        match &step.reason {
            None => println!("  {:9} {}   record {}", step.done, step.path, step.resource),
            Some(reason) => println!(
                "  {:9} {}   record {}   {reason}",
                step.done, step.path, step.resource
            ),
        }
    }
    let count = |done: &[&str]| steps.iter().filter(|s| done.contains(&s.done)).count();
    println!(
        "\nApply: {} run, {} written, {} skipped, {} failed.",
        ran.iter().filter(|ran| ran.result.is_ok()).count(),
        count(&["created", "updated"]),
        count(&["skipped"]),
        ran.iter().filter(|ran| ran.result.is_err()).count(),
    );
}

fn envelope(plan: &Plan, ran: &[Ran], steps: &[Step], exit: u8) -> Value {
    let ran: Vec<Value> = ran
        .iter()
        .map(|ran| match &ran.result {
            Ok(entry) => {
                let mut result = json!({
                    "obligation": ran.obligation,
                    "backend": ran.backend,
                    "inputs": entry.inputs,
                    "outcome": entry.outcome,
                    "summary": entry.summary,
                    "kind": entry.kind,
                    "artifact": entry.artifact,
                });
                if !entry.answers.is_empty() {
                    result["answers"] = json!(entry.answers);
                }
                result
            }
            Err(reason) => json!({
                "obligation": ran.obligation,
                "backend": ran.backend,
                "outcome": Value::Null,
                "reason": reason,
            }),
        })
        .collect();
    let written: Vec<Value> = steps
        .iter()
        .map(|step| {
            json!({
                "step": step.done,
                "resource": step.resource,
                "path": step.path,
                "reason": step.reason,
            })
        })
        .collect();
    json!({
        "command": "apply",
        "status": if exit == 0 { "ok" } else { "error" },
        "exit": exit,
        "plan": plan.to_json(&backends()),
        "ran": ran,
        "written": written,
    })
}
