//! `len context`: what is in force where the command is run (LEN-0014).
//!
//! It lists the project, the vault, the level and the module roots
//! (LEN-0016). Targets are not listed yet.

use std::path::Path;
use std::process::ExitCode;

use len::core::Level;
use serde_json::json;

use crate::cli::modules::Roots;

/// Shows a path with `/`, as every report does.
fn shown(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

pub fn run(level: Level, json: bool) -> ExitCode {
    let cwd = match std::env::current_dir() {
        Ok(cwd) => cwd,
        Err(error) => {
            eprintln!("len context: the working directory: {error}");
            return ExitCode::from(crate::INTERNAL);
        }
    };
    let roots = Roots::above(&cwd);
    if let Some(problem) = roots.problems.first() {
        eprintln!("len context: {problem}");
        return ExitCode::from(crate::USAGE);
    }
    let level = if level == Level::OntologyOnly {
        "ontology"
    } else {
        "formal"
    };
    if json {
        let listed: Vec<_> = roots
            .roots
            .iter()
            .map(|root| json!({ "path": shown(&root.dir), "origin": root.origin.key() }))
            .collect();
        let envelope = json!({
            "command": "context",
            "status": "ok",
            "exit": 0,
            "level": level,
            "project": roots.project.as_deref().map(shown),
            "vault": roots.vault.as_deref().map(shown),
            "modules": { "roots": listed },
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&envelope).expect("an envelope is always serializable")
        );
        return ExitCode::SUCCESS;
    }
    let or_none = |dir: Option<&Path>| dir.map_or("none".to_string(), shown);
    println!("project: {}", or_none(roots.project.as_deref()));
    println!("vault: {}", or_none(roots.vault.as_deref()));
    println!("level: {level}");
    if roots.roots.is_empty() {
        println!("module roots: none");
    } else {
        println!("module roots:");
        for root in &roots.roots {
            println!("  {} ({})", shown(&root.dir), root.origin.label());
        }
    }
    ExitCode::SUCCESS
}
