//! The `len` binary (LEN-0014).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use len_core::{Body, Diagnostic, Goal, Level, Module, Severity, Verbatim};
use len_elaborator::{check, Loader};
use serde_json::{json, Map, Value};

/// Exit statuses (LEN-0014).
const FOUND_ERRORS: u8 = 1;
const USAGE: u8 = 2;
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
    /// List the runs and the writes an apply would perform.
    Plan {
        #[arg(long)]
        target: Option<String>,
    },
    /// Run the backends, then write the resources.
    Apply {
        #[arg(long)]
        target: Option<String>,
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
        .find(|&i| !args[i].starts_with('-') && (i == 1 || args[i - 1] != "--envelope"));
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
    match &cli.command {
        Command::Check { paths } => run_check(paths, level, json),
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
        other => {
            eprintln!("len {}: not implemented yet", other.name());
            ExitCode::from(INTERNAL)
        }
    }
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

/// Finds imported modules on disk. `a.b` is `a/b.len` under the directory of
/// the importing file or the nearest directory above it that has it.
struct FileLoader {
    start: PathBuf,
}

impl FileLoader {
    fn locate(&self, module: &str) -> Option<PathBuf> {
        let relative: PathBuf = module.split('.').collect();
        self.start
            .ancestors()
            .map(|dir| dir.join(&relative).with_extension("len"))
            .find(|candidate| candidate.is_file())
    }
}

impl Loader for FileLoader {
    fn load(&self, module: &str) -> Option<String> {
        std::fs::read_to_string(self.locate(module)?).ok()
    }
}

/// The module path of a file: its path under the module root, with `/` read
/// as `.`. The root is the nearest directory above the file that is marked as
/// a project or a vault, or else the file's own directory.
fn module_path(file: &Path) -> String {
    let absolute = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    let parent = absolute.parent().unwrap_or(Path::new("."));
    let root = parent
        .ancestors()
        .find(|dir| {
            [".len", ".hmd", ".git"]
                .iter()
                .any(|m| dir.join(m).exists())
        })
        .unwrap_or(parent);
    absolute
        .strip_prefix(root)
        .unwrap_or(&absolute)
        .with_extension("")
        .components()
        .map(|c| c.as_os_str().to_string_lossy().replace('-', "_"))
        .collect::<Vec<_>>()
        .join(".")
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
        let absolute = file.canonicalize().unwrap_or_else(|_| file.clone());
        let loader = FileLoader {
            start: absolute.parent().unwrap_or(Path::new(".")).to_path_buf(),
        };
        let checked = check(&source, &module_path(file), level, &loader);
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
    json!({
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
    })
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
