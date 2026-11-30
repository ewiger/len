//! `len extensions`: the extensions a project allows, and how each binds
//! the modules it implements (LEN-0018).
//!
//! For every module an extension binds, the module is checked and each of
//! its public declarations is listed with the native symbol bound to it, or
//! as unbound. A binding that names no declaration of that kind is an error:
//! the manifest and the module disagree.

use std::process::ExitCode;

use len::core::{Level, Module};
use len::extension::{Extension, Registry};
use serde_json::{json, Value};

use crate::cli::modules::FileLoader;
use crate::cli::plan::print_json;
use crate::cli::project::Project;
use crate::{FOUND_ERRORS, USAGE};

/// One declaration of a bound module.
struct Row {
    kind: &'static str,
    name: String,
    native: Option<String>,
    doc: Option<String>,
}

struct Report {
    module: String,
    rows: Vec<Row>,
    /// Bindings that name no declaration of their kind.
    unknown: Vec<(String, String)>,
    error: Option<String>,
}

/// The public declarations of a module, by binding kind.
fn declarations(module: &Module) -> Vec<(&'static str, String)> {
    let mut found = Vec::new();
    found.extend(
        module
            .types
            .iter()
            .filter(|(_, private)| !private)
            .map(|(name, _)| ("types", name.clone())),
    );
    found.extend(
        module
            .constants
            .iter()
            .filter(|(_, _, private)| !private)
            .map(|(name, _, _)| ("constants", name.clone())),
    );
    found.extend(
        module
            .functions
            .iter()
            .filter(|f| !f.private)
            .map(|f| ("functions", f.name.clone())),
    );
    found.extend(
        module
            .relations
            .iter()
            .filter(|r| !r.private)
            .map(|r| ("relations", r.name.clone())),
    );
    found
}

fn report(project: &Project, extension: &Extension, path: &str) -> Report {
    let bindings = &extension.modules[path];
    let loader = FileLoader::beside(&project.dir.join(".len").join("config.toml"));
    let probe = format!("import {path}\n");
    let checked = len::elaborator::check(&probe, "len_extensions", Level::Formal, &loader);
    let Some(module) = checked
        .module
        .dependencies
        .iter()
        .find(|m| m.path == path)
        .cloned()
    else {
        return Report {
            module: path.to_string(),
            rows: Vec::new(),
            unknown: Vec::new(),
            error: Some(format!(
                "the module `{path}` is not found under the module roots"
            )),
        };
    };
    let declared = declarations(&module);
    let rows = declared
        .iter()
        .map(|(kind, name)| Row {
            kind,
            name: name.clone(),
            native: extension
                .native(kind, &format!("{path}.{name}"))
                .map(str::to_string),
            doc: module.docs.get(name).cloned(),
        })
        .collect();
    let unknown = bindings
        .entries()
        .into_iter()
        .filter(|(kind, name, _)| !declared.iter().any(|(k, n)| k == kind && n == name))
        .map(|(kind, name, _)| (kind.to_string(), name.to_string()))
        .collect();
    Report {
        module: path.to_string(),
        rows,
        unknown,
        error: None,
    }
}

pub fn run(json: bool) -> ExitCode {
    let here = std::env::current_dir().unwrap_or_default();
    let project = match Project::find(&here) {
        Ok(project) => project,
        Err(message) => {
            eprintln!("len extensions: {message}");
            return ExitCode::from(USAGE);
        }
    };
    let mut failed = false;
    let mut listed = Vec::new();
    for (name, dir) in &project.extensions.entries {
        let relative = dir
            .strip_prefix(&project.dir)
            .unwrap_or(dir)
            .display()
            .to_string()
            .replace('\\', "/");
        let extension = match project.extensions.extension(name) {
            Ok(extension) => extension,
            Err(error) => {
                failed = true;
                listed.push(json!({ "name": name, "path": relative, "error": error }));
                if !json {
                    println!("{name}  {relative}\n  error: {error}\n");
                }
                continue;
            }
        };
        let reports: Vec<Report> = extension
            .modules
            .keys()
            .map(|path| report(&project, &extension, path))
            .collect();
        failed |= reports
            .iter()
            .any(|r| r.error.is_some() || !r.unknown.is_empty());
        if json {
            listed.push(json!({
                "name": extension.name,
                "version": extension.version,
                "backend": extension.backend,
                "description": extension.description,
                "path": relative,
                "sources": extension.sources.iter().map(|(p, _)| p).collect::<Vec<_>>(),
                "proofs": extension.proofs.keys().collect::<Vec<_>>(),
                "modules": reports.iter().map(|r| json!({
                    "module": r.module,
                    "error": r.error,
                    "bound": r.rows.iter().filter(|row| row.native.is_some()).count(),
                    "declared": r.rows.len(),
                    "declarations": r.rows.iter().map(|row| json!({
                        "kind": row.kind,
                        "name": row.name,
                        "native": row.native,
                        "doc": row.doc,
                    })).collect::<Vec<Value>>(),
                    "unknown": r.unknown.iter().map(|(k, n)| json!({ "kind": k, "name": n })).collect::<Vec<Value>>(),
                })).collect::<Vec<Value>>(),
            }));
            continue;
        }
        println!(
            "{}  {}  backend {}  {relative}",
            extension.name, extension.version, extension.backend
        );
        if let Some(description) = &extension.description {
            println!("  {description}");
        }
        let sources: Vec<&str> = extension.sources.iter().map(|(p, _)| p.as_str()).collect();
        println!("  sources: {}", sources.join(", "));
        for id in extension.proofs.keys() {
            println!("  proof:   {id}");
        }
        for r in &reports {
            if let Some(error) = &r.error {
                println!("  {}: error: {error}", r.module);
                continue;
            }
            let bound = r.rows.iter().filter(|row| row.native.is_some()).count();
            println!(
                "  {}: {bound} of {} declarations bound",
                r.module,
                r.rows.len()
            );
            let width = r.rows.iter().map(|row| row.name.len()).max().unwrap_or(0);
            for row in &r.rows {
                let kind = row.kind.trim_end_matches('s');
                let native = row.native.as_deref().unwrap_or("(unbound)");
                println!("    {kind:<9} {:<width$}  {native}", row.name);
                if let Some(doc) = &row.doc {
                    for line in doc.lines() {
                        println!("    {:<9} {:<width$}  // {line}", "", "");
                    }
                }
            }
            for (kind, name) in &r.unknown {
                println!(
                    "    error: `{name}` is bound as one of the {kind}, and `{}` declares no such {}",
                    r.module,
                    kind.trim_end_matches('s')
                );
            }
        }
        println!();
    }
    if json {
        print_json(&json!({
            "command": "extensions",
            "status": if failed { "error" } else { "ok" },
            "exit": if failed { FOUND_ERRORS } else { 0 },
            "extensions": listed,
        }));
    } else if project.extensions.entries.is_empty() {
        println!("no extensions: `.len/config.toml` lists none under `[extensions]`");
    }
    if failed {
        ExitCode::from(FOUND_ERRORS)
    } else {
        ExitCode::SUCCESS
    }
}
