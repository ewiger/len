//! The `len` binary (LEN-0014).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use len::core::{Diagnostic, Level, Module, Severity};
use len::elaborator::check_file;

mod cli;

use cli::{apply, context, extensions, modules, plan};

use modules::{module_path, FileLoader};
use serde_json::{json, Map, Value};

/// Exit statuses (LEN-0014).
const FOUND_ERRORS: u8 = 1;
const USAGE: u8 = 2;
const LOCKED: u8 = 3;
const INTERNAL: u8 = 4;

#[derive(Parser)]
#[command(name = "len", version, about = "LEN: a language for reasoning")]
struct Cli {
    /// An ontology-only run: formal-level constructs are errors, and nothing
    /// is run or written.
    #[arg(long, global = true)]
    ontology_only: bool,
    /// The formal level, overriding a configured ontology-only default.
    #[arg(long, global = true, conflicts_with = "ontology_only")]
    formal: bool,
    /// Print one JSON document for the command, and nothing else.
    #[arg(long, global = true, value_name = "FORMAT", value_parser = ["json"])]
    envelope: Option<String>,
    /// A module root for this run, beside the project's own. May be repeated.
    #[arg(long, global = true, value_name = "DIR")]
    modules: Vec<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Parse, resolve and check .len files.
    Check { paths: Vec<PathBuf> },
    /// Warn about sources that are valid but suspect.
    Lint { paths: Vec<PathBuf> },
    /// Evaluate the len#eval cells of cards.
    Render { cards: Vec<PathBuf> },
    /// Format LEN source in place.
    Fmt { paths: Vec<PathBuf> },
    /// List the runs and the writes an apply would perform. Runs nothing.
    Plan {
        /// The sources to plan for; the whole project when none is given.
        paths: Vec<PathBuf>,
        #[arg(long)]
        target: Option<String>,
    },
    /// Run the backends, keep the artifacts, then write the records.
    Apply {
        /// The sources to apply; the whole project when none is given.
        paths: Vec<PathBuf>,
        #[arg(long)]
        target: Option<String>,
        /// Answer yes to the confirmation.
        #[arg(long)]
        yes: bool,
    },
    /// Take an existing card or region under LEN's ownership.
    Import {
        #[arg(long)]
        target: Option<String>,
    },
    /// Create .len/config.toml and the .gitignore entries.
    Init,
    /// Show the project, vault, level and targets in force.
    Context,
    /// List the extensions the project allows and what each binds.
    Extensions,
}

impl Command {
    fn name(&self) -> &'static str {
        match self {
            Command::Check { .. } => "check",
            Command::Lint { .. } => "lint",
            Command::Render { .. } => "render",
            Command::Fmt { .. } => "fmt",
            Command::Plan { .. } => "plan",
            Command::Apply { .. } => "apply",
            Command::Import { .. } => "import",
            Command::Init => "init",
            Command::Context => "context",
            Command::Extensions => "extensions",
        }
    }
}

fn main() -> ExitCode {
    // `len FILE` is `len check FILE`, so the most common action is shortest.
    let mut args: Vec<String> = std::env::args().collect();
    let first = (1..args.len())
        .find(|&i| !args[i].starts_with('-') && (i == 1 || !takes_a_value(&args[i - 1])));
    if let Some(index) = first {
        let word = &args[index];
        if Path::new(word).exists() && !is_command(word) {
            args.insert(index, "check".to_string());
        }
    }
    let cli = Cli::parse_from(args);
    let level = if cli.ontology_only {
        Level::OntologyOnly
    } else {
        Level::Formal
    };
    let json = cli.envelope.is_some();
    modules::set_command_line_roots(&cli.modules);
    match &cli.command {
        Command::Check { paths } => run_check(paths, level, json),
        Command::Context => context::run(level, json),
        Command::Extensions => extensions::run(json),
        // These exist only to do what an ontology-only run forbids.
        Command::Plan { .. } | Command::Apply { .. } | Command::Import { .. }
            if level == Level::OntologyOnly =>
        {
            eprintln!(
                "len {}: not available in an ontology-only run",
                cli.command.name()
            );
            ExitCode::from(USAGE)
        }
        Command::Plan { paths, target } => plan::run(paths, target.as_deref(), json),
        Command::Apply { paths, target, yes } => apply::run(paths, target.as_deref(), *yes, json),
        Command::Init => run_init(json),
        other => {
            eprintln!("len {}: not implemented yet", other.name());
            ExitCode::from(INTERNAL)
        }
    }
}

/// `len init`: makes the working directory a project.
fn run_init(json: bool) -> ExitCode {
    let done = std::env::current_dir().and_then(|dir| len::state::init(&dir));
    match done {
        Ok(done) if json => {
            plan::print_json(
                &json!({ "command": "init", "status": "ok", "exit": 0, "done": done }),
            );
            ExitCode::SUCCESS
        }
        Ok(done) => {
            for line in &done {
                println!("{line}");
            }
            if done.is_empty() {
                println!("nothing to do: this is already a project");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("len init: {error}");
            ExitCode::from(INTERNAL)
        }
    }
}

/// Whether the word after this option is its value and not a command.
fn takes_a_value(option: &str) -> bool {
    ["--envelope", "--modules"].contains(&option)
}

fn is_command(word: &str) -> bool {
    [
        "check",
        "lint",
        "render",
        "fmt",
        "plan",
        "apply",
        "import",
        "init",
        "context",
        "extensions",
        "help",
    ]
    .contains(&word)
}

/// The sources named on the command line: each `.len` file, and every `.len`
/// file under each directory.
fn collect(paths: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for path in paths {
        if path.is_dir() {
            walk(path, &mut files).map_err(|e| format!("{}: {e}", path.display()))?;
        } else if path.extension().is_some_and(|e| e == "len") {
            if !path.is_file() {
                return Err(format!("{}: no such file", path.display()));
            }
            files.push(path.clone());
        } else if path.extension().is_some_and(|e| e == "hmd") {
            // The card reader goes here (issue 0005). The `len#eval` cells of
            // a card are one module, named by the card's path, and a cell
            // never carries a `module` line: the reader checks a card with
            // `len::elaborator::check`, not `check_file`, and reports a
            // `module` line in a cell as an error (LEN-0016).
            return Err(format!(
                "{}: cards are not read yet; only .len files are",
                path.display()
            ));
        } else {
            return Err(format!("{}: not a .len file", path.display()));
        }
    }
    files.sort();
    files.dedup();
    Ok(files)
}

fn walk(dir: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let hidden = path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with('.'));
        if hidden || path.file_name().is_some_and(|n| n == "target") {
            continue;
        }
        if path.is_dir() {
            walk(&path, files)?;
        } else if path.extension().is_some_and(|e| e == "len") {
            files.push(path);
        }
    }
    Ok(())
}

fn run_check(paths: &[PathBuf], level: Level, json: bool) -> ExitCode {
    let paths = if paths.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        paths.to_vec()
    };
    let files = match collect(&paths) {
        Ok(files) => files,
        Err(message) => {
            eprintln!("len check: {message}");
            return ExitCode::from(USAGE);
        }
    };
    let mut reports = Vec::new();
    let mut failed = false;
    for file in &files {
        let source = match std::fs::read_to_string(file) {
            Ok(source) => source,
            Err(error) => {
                eprintln!("len check: {}: {error}", file.display());
                return ExitCode::from(INTERNAL);
            }
        };
        let loader = FileLoader::beside(file);
        if let Some(problem) = loader.roots.problems.first() {
            eprintln!("len check: {problem}");
            return ExitCode::from(USAGE);
        }
        let checked = check_file(&source, &module_path(file), level, &loader);
        let errors = checked
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error);
        failed |= errors;
        let shown = file.display().to_string().replace('\\', "/");
        // Queries are asked of a module that checked.
        let answered = if errors {
            Vec::new()
        } else {
            len::horn::answer(&checked.module)
        };
        if json {
            reports.push(report(
                &shown,
                &checked.module,
                &checked.diagnostics,
                &answered,
                errors,
            ));
        } else {
            for d in &checked.diagnostics {
                println!(
                    "{shown}:{}:{}: {}[{}]: {}",
                    d.pos.line, d.pos.column, d.severity, d.rule, d.message
                );
            }
            for query in &answered {
                let said = |answer: &str| {
                    println!("{shown}:{}: {}: {answer}", query.line, query.question);
                };
                if query.variables.is_empty() {
                    said(if query.holds() { "yes" } else { "not derived" });
                } else if !query.holds() {
                    said("no answers");
                }
                for row in &query.answers {
                    let bound: Vec<String> = query
                        .variables
                        .iter()
                        .zip(row)
                        .map(|(variable, value)| format!("{variable} = {value}"))
                        .collect();
                    if !bound.is_empty() {
                        said(&bound.join(", "));
                    }
                }
            }
        }
    }
    let exit = if failed { FOUND_ERRORS } else { 0 };
    if json {
        let envelope = json!({
            "command": "check",
            "level": if level == Level::OntologyOnly { "ontology" } else { "formal" },
            "status": if failed { "error" } else { "ok" },
            "exit": exit,
            "files": reports,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&envelope).expect("an envelope is always serializable")
        );
    }
    ExitCode::from(exit)
}

/// One file's part of the envelope: its diagnostics and what it declares.
fn report(
    path: &str,
    module: &Module,
    diagnostics: &[Diagnostic],
    answered: &[len::horn::Answered],
    errors: bool,
) -> Value {
    let diagnostics: Vec<Value> = diagnostics
        .iter()
        .map(|d| {
            let mut entry = Map::new();
            entry.insert("rule".into(), json!(d.rule));
            entry.insert("severity".into(), json!(d.severity.to_string()));
            entry.insert("line".into(), json!(d.pos.line));
            entry.insert("column".into(), json!(d.pos.column));
            for (name, value) in &d.fields {
                entry.insert((*name).into(), json!(value));
            }
            entry.insert("message".into(), json!(d.message));
            Value::Object(entry)
        })
        .collect();
    let constants: Map<String, Value> = module
        .constants
        .iter()
        .map(|(name, ty, _)| (name.clone(), json!(ty)))
        .collect();
    let relations: Vec<Value> = module
        .relations
        .iter()
        .map(|relation| {
            let forms: Map<String, Value> = relation
                .forms
                .iter()
                .map(|form| (form.name.clone(), json!(relation.pattern_text(form))))
                .collect();
            json!({ "relation": relation.header(), "forms": forms })
        })
        .collect();
    let claims: Map<String, Value> = module
        .claims
        .iter()
        .map(|claim| {
            let prop = claim.proposition().as_ref().map(ToString::to_string);
            (claim.name.clone(), json!(prop))
        })
        .collect();
    let mut result = json!({
        "path": path,
        "module": module.path,
        "status": if errors { "error" } else { "ok" },
        "diagnostics": diagnostics,
        "elaborated": {
            "types": module.types.iter().map(|(name, _)| name).collect::<Vec<_>>(),
            "constants": constants,
            "relations": relations,
            "facts": module.facts.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "claims": claims,
            "goals": module.requests.iter().map(|r| {
                let mut goal = json!({ "name": r.name, "claim": r.claim,
                    "proposition": r.prop.to_string() });
                if !r.params.is_empty() {
                    goal["parameters"] = r.params.iter()
                        .map(|(name, ty)| json!({ "name": name, "type": ty.to_string() }))
                        .collect();
                }
                goal
            }).collect::<Vec<_>>(),
        },
    });
    if !module.rules.is_empty() {
        let rules: Map<String, Value> = module
            .rules
            .iter()
            .map(|rule| {
                let prop = rule.proposition().as_ref().map(ToString::to_string);
                (rule.name.clone(), json!(prop))
            })
            .collect();
        result["elaborated"]["rules"] = Value::Object(rules);
    }
    if !answered.is_empty() {
        result["queries"] = json!(answered
            .iter()
            .map(|query| {
                let answers: Vec<Map<String, Value>> = query
                    .answers
                    .iter()
                    .map(|row| {
                        query
                            .variables
                            .iter()
                            .zip(row)
                            .map(|(variable, value)| (variable.clone(), json!(value)))
                            .collect()
                    })
                    .collect();
                json!({ "name": query.name, "line": query.line, "query": query.question,
                    "holds": query.holds(), "answers": answers })
            })
            .collect::<Vec<_>>());
    }
    if !module.functions.is_empty() {
        result["elaborated"]["functions"] = json!(module
            .functions
            .iter()
            .map(|function| {
                let mut entry =
                    json!({ "name": function.name, "signature": function.signature().to_string() });
                if !function.forms.is_empty() {
                    let forms: Map<String, Value> = function
                        .forms
                        .iter()
                        .map(|form| (form.name.clone(), json!(form.text(&function.params))))
                        .collect();
                    entry["forms"] = Value::Object(forms);
                }
                entry
            })
            .collect::<Vec<_>>());
    }
    if !module.composites.is_empty() {
        let forms: Map<String, Value> = module
            .composites
            .iter()
            .map(|composite| {
                let expands = composite.body.as_ref().map(ToString::to_string);
                let entry = json!({ "pattern": composite.form.text(&composite.params),
                    "expands": expands });
                (composite.name.clone(), entry)
            })
            .collect();
        result["elaborated"]["forms"] = Value::Object(forms);
    }
    if !module.docs.is_empty() {
        result["elaborated"]["docs"] = json!(module.docs);
    }
    if !module.objects.is_empty() {
        result["elaborated"]["objects"] = json!(module
            .objects
            .iter()
            .map(|object| {
                json!({ "name": object.name, "type": object.ty, "value": object.fields })
            })
            .collect::<Vec<_>>());
    }
    if !module.records.is_empty() {
        result["elaborated"]["records"] = json!(module
            .records
            .iter()
            .map(|(name, schema)| {
                json!({ "name": name, "fields": schema.fields.iter().map(|(name, ty)|
                (name.clone(), ty.to_string())).collect::<std::collections::BTreeMap<_, _>>() })
            })
            .collect::<Vec<_>>());
    }
    result
}
