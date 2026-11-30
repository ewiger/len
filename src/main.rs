//! The `len` binary (LEN-0014).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use len::core::{Body, Diagnostic, Goal, Level, Module, Severity, Verbatim};
use len::elaborator::check_file;

mod cli;

use cli::{apply, context, modules, plan};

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
        "check", "lint", "render", "fmt", "plan", "apply", "import", "init", "context", "help",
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
        if json {
            reports.push(report(
                &shown,
                &checked.module,
                &checked.diagnostics,
                errors,
            ));
        } else {
            for d in &checked.diagnostics {
                println!(
                    "{shown}:{}:{}: {}[{}]: {}",
                    d.pos.line, d.pos.column, d.severity, d.rule, d.message
                );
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
fn report(path: &str, module: &Module, diagnostics: &[Diagnostic], errors: bool) -> Value {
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
            let atom = claim.atom.as_ref().map(ToString::to_string);
            (claim.name.clone(), json!(atom))
        })
        .collect();
    let contexts: Vec<Value> = module
        .contexts
        .iter()
        .map(|context| {
            let mut entry = Map::new();
            entry.insert("name".into(), json!(context.name));
            if let Some((field, language)) = &context.language {
                // `foundation` is another spelling of `logic`.
                let field = if field == "code" { "code" } else { "logic" };
                entry.insert(field.into(), json!(language));
            }
            entry.insert("truth".into(), json!(context.truth));
            entry.insert("semantics".into(), json!(context.semantics));
            entry.insert("use".into(), json!(context.uses));
            let mut facts: Vec<String> = context.facts.iter().map(ToString::to_string).collect();
            if context.all_facts {
                facts.insert(0, "all".into());
            }
            entry.insert("facts".into(), json!(facts));
            let assume: Vec<Value> = context.assumptions.iter().map(text).collect();
            entry.insert("assume".into(), json!(assume));
            let fields: Map<String, Value> = context
                .fields
                .iter()
                .map(|(key, value)| (key.clone(), json!(value)))
                .collect();
            entry.insert("fields".into(), Value::Object(fields));
            Value::Object(entry)
        })
        .collect();
    let definitions: Vec<Value> = module
        .definitions
        .iter()
        .map(|definition| {
            json!({
                "symbol": definition.symbol,
                "parameters": definition.params,
                "context": definition.context,
                "body": body(&definition.body),
            })
        })
        .collect();
    let formals: Vec<Value> = module
        .formals
        .iter()
        .map(|formal| {
            json!({
                "claim": formal.claim,
                "context": formal.context,
                "body": body(&formal.body),
            })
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
            "contexts": contexts,
            "definitions": definitions,
            "formals": formals,
            "goals": module.goals.iter().map(goal).collect::<Vec<_>>(),
            "unchecked": module.unchecked,
        },
    });
    if !module.functions.is_empty() {
        result["elaborated"]["functions"] = json!(module
            .functions
            .iter()
            .map(|function| {
                json!({ "name": function.name, "signature": function.signature().to_string() })
            })
            .collect::<Vec<_>>());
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

/// Source text kept as written, with where it starts.
fn text(verbatim: &Verbatim) -> Value {
    json!({
        "line": verbatim.pos.line,
        "column": verbatim.pos.column,
        "text": verbatim.text,
    })
}

/// The body of a `define` or a `formal`: its text, or the artifact it names.
fn body(body: &Body) -> Value {
    match body {
        Body::Text(verbatim) => text(verbatim),
        Body::External(artifact) => json!({
            "line": artifact.pos.line,
            "column": artifact.pos.column,
            "from": artifact.text,
        }),
    }
}

fn constraints(constraints: &[(String, String)]) -> Vec<Value> {
    constraints
        .iter()
        .map(|(key, value)| json!({ "key": key, "value": value }))
        .collect()
}

/// A goal with its obligations, the goals it holds and the goals it needs.
fn goal(goal: &Goal) -> Value {
    let obligations: Vec<Value> = goal
        .obligations
        .iter()
        .map(|obligation| {
            let clauses: Map<String, Value> = obligation
                .clauses
                .iter()
                .map(|(word, names)| (word.clone(), json!(names)))
                .collect();
            json!({
                "verb": obligation.verb,
                "label": obligation.label,
                "target": obligation.target,
                "context": obligation.context,
                "clauses": clauses,
                "constraints": constraints(&obligation.constraints),
                "checked": obligation.checked,
            })
        })
        .collect();
    json!({
        "name": goal.name,
        "path": goal.path,
        "needs": goal.needs,
        "constraints": constraints(&goal.constraints),
        "obligations": obligations,
        "goals": goal.goals.iter().map(self::goal).collect::<Vec<_>>(),
    })
}
