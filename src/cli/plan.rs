//! `len plan`: the runs and the writes an apply would perform (LEN-0013).
//!
//! A plan evaluates the declarations, reads the target and compares. It
//! calls a backend only to ask whether it admits a run, which runs nothing,
//! and it writes nothing: not the target, and not the state.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use len::core::backend::{wanted, Backend, Inputs};
use len::core::{digest, Diagnostic, Level, Module, Severity};
use len::elaborator::check_file;
use len::horn::HornBackend;
use len::state::State;
use len::sync::{Conclusion, Found, Manifest, Record, ResultEntry, Stamp};
use serde_json::{json, Value};

use crate::cli::modules::{module_path, FileLoader};
use crate::cli::project::{Project, Target};
use crate::{collect, FOUND_ERRORS, INTERNAL, USAGE};

/// The backends of this build. `horn` is built in and needs no declaration
/// in the project's configuration.
pub fn backends() -> Vec<Box<dyn Backend>> {
    vec![Box::new(HornBackend)]
}

/// A run an apply would start.
pub struct RunAction {
    pub obligation: String,
    /// The index of its backend in [`backends`].
    pub backend: usize,
    pub inputs: Inputs,
    /// The digest of the inputs and of the backend.
    pub digest: String,
}

/// Where one `prove` obligation of a claim stands.
pub enum Status {
    /// A result for these inputs exists: in the record, or pending in the
    /// state.
    Current(ResultEntry),
    /// An apply would run it: an index into [`Plan::runs`].
    Run(usize),
    /// No backend can run it, and why.
    NotRunnable(String),
}

pub struct Proof {
    pub obligation: String,
    pub status: Status,
}

/// What an apply would do with the record of a claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Create,
    Update,
    Unchanged,
    /// Nothing is recorded about the claim and nothing would be.
    Nothing,
    /// The record was edited in the knowledge base: reported, no action.
    Drift,
    /// The manifest lists the record and it is gone: reported, no action.
    Deleted,
    /// What is at the record's path is not a record: reported, no action.
    Unreadable,
}

impl Action {
    fn word(self) -> &'static str {
        match self {
            Action::Create => "create",
            Action::Update => "update",
            Action::Unchanged => "unchanged",
            Action::Nothing => "nothing",
            Action::Drift => "drift",
            Action::Deleted => "deleted",
            Action::Unreadable => "unreadable",
        }
    }

    /// Whether an apply writes the record.
    pub fn writes(self) -> bool {
        matches!(self, Action::Create | Action::Update)
    }
}

/// One claim, the work wanted about it, and its record.
pub struct ClaimPlan {
    pub module: String,
    pub claim: String,
    pub atom: String,
    pub resource: String,
    /// The record's path, relative to the vault.
    pub path: String,
    pub proofs: Vec<Proof>,
    /// The boolean contexts a conclusion is wanted in.
    pub conclusions: Vec<String>,
    /// The digest the record's stamp would carry as `inputs`.
    pub inputs: String,
    pub action: Action,
    /// The stamp of the record as found, when it has a readable one.
    pub stamp: Option<Stamp>,
    /// The digest of the record's bytes as found. An apply writes only if
    /// it is still this.
    pub seen: Option<String>,
    /// The runs whose pending results the record would take from the state.
    pub pending: Vec<String>,
}

impl ClaimPlan {
    /// The obligations the record's content waits for.
    pub fn waits_for(&self) -> Vec<&str> {
        self.proofs
            .iter()
            .filter(|proof| matches!(proof.status, Status::Run(_)))
            .map(|proof| proof.obligation.as_str())
            .collect()
    }

    /// The record of the claim, given the result of each run of the plan.
    /// `None` when a run it waits for left no result.
    pub fn record(&self, results: &[Option<ResultEntry>]) -> Option<Record> {
        let mut entries = Vec::new();
        for proof in &self.proofs {
            match &proof.status {
                Status::Current(entry) => entries.push(entry.clone()),
                Status::Run(index) => entries.push(results.get(*index)?.clone()?),
                Status::NotRunnable(_) => {}
            }
        }
        // In a boolean context a conclusion is `true` when the proof was
        // checked. Otherwise there is none: not derived is not false.
        let conclusions = self
            .conclusions
            .iter()
            .filter_map(|context| {
                let proved = entries
                    .iter()
                    .find(|entry| &entry.context == context && entry.outcome == "satisfied")?;
                Some(Conclusion {
                    context: context.clone(),
                    value: "true".to_string(),
                    from: proved.obligation.clone(),
                    artifact: proved.artifact.clone(),
                })
            })
            .collect();
        Some(Record {
            claim: self.claim.clone(),
            module: self.module.clone(),
            atom: self.atom.clone(),
            results: entries,
            conclusions,
        })
    }
}

pub struct Plan {
    pub project: Project,
    pub target: Target,
    pub runs: Vec<RunAction>,
    pub claims: Vec<ClaimPlan>,
    /// Obligations whose verb has no behaviour yet, counted by verb.
    pub unplanned: BTreeMap<String, usize>,
}

/// Why no plan was computed.
pub enum Refused {
    Usage(String),
    /// The declarations have errors: each with the path of its file.
    Errors(Vec<(String, Diagnostic)>),
    Internal(String),
}

impl Refused {
    /// Prints the refusal for `command` and gives the exit status.
    pub fn report(&self, command: &str, json: bool) -> ExitCode {
        let (exit, message) = match self {
            Refused::Usage(message) => (USAGE, message.clone()),
            Refused::Internal(message) => (INTERNAL, message.clone()),
            Refused::Errors(_) => (
                FOUND_ERRORS,
                "the declarations have errors; nothing was planned".to_string(),
            ),
        };
        let found: &[(String, Diagnostic)] = match self {
            Refused::Errors(found) => found,
            _ => &[],
        };
        if json {
            let diagnostics: Vec<Value> = found
                .iter()
                .map(|(path, d)| {
                    json!({
                        "path": path,
                        "rule": d.rule,
                        "severity": d.severity.to_string(),
                        "line": d.pos.line,
                        "column": d.pos.column,
                        "message": d.message,
                    })
                })
                .collect();
            print_json(&json!({
                "command": command,
                "status": "error",
                "exit": exit,
                "message": message,
                "diagnostics": diagnostics,
            }));
        } else {
            for (path, d) in found {
                println!(
                    "{path}:{}:{}: {}[{}]: {}",
                    d.pos.line, d.pos.column, d.severity, d.rule, d.message
                );
            }
            eprintln!("len {command}: {message}");
        }
        ExitCode::from(exit)
    }
}

pub fn print_json(value: &Value) {
    println!(
        "{}",
        serde_json::to_string_pretty(value).expect("an envelope is always serializable")
    );
}

/// Reads and checks the sources: the paths given, or the whole project.
fn modules(project: &Project, paths: &[PathBuf]) -> Result<Vec<Module>, Refused> {
    let paths = if paths.is_empty() {
        vec![project.dir.clone()]
    } else {
        paths.to_vec()
    };
    let files = collect(&paths).map_err(Refused::Usage)?;
    let mut modules = Vec::new();
    let mut errors = Vec::new();
    for file in &files {
        let source = std::fs::read_to_string(file)
            .map_err(|error| Refused::Internal(format!("{}: {error}", file.display())))?;
        let loader = FileLoader::beside(file);
        let checked = check_file(&source, &module_path(file), Level::Formal, &loader);
        let shown = file.display().to_string().replace('\\', "/");
        errors.extend(
            checked
                .diagnostics
                .into_iter()
                .filter(|d| d.severity == Severity::Error)
                .map(|d| (shown.clone(), d)),
        );
        modules.push(checked.module);
    }
    if errors.is_empty() {
        Ok(modules)
    } else {
        Err(Refused::Errors(errors))
    }
}

/// Computes the plan for the sources at `paths` against a target.
pub fn compute(paths: &[PathBuf], target: Option<&str>) -> Result<Plan, Refused> {
    let here = std::env::current_dir().map_err(|error| Refused::Internal(error.to_string()))?;
    let project = Project::find(&here).map_err(Refused::Usage)?;
    let target = project.target(target).map_err(Refused::Usage)?;
    let modules = modules(&project, paths)?;
    let backends = backends();
    let state = State::of(&project.dir);
    let store = target.artifacts();
    let manifest = Manifest::read(&target.file(&target.manifest()))
        .map_err(|error| Refused::Internal(format!("{}: {error}", target.manifest())))?;

    let mut runs: Vec<RunAction> = Vec::new();
    let mut building: Vec<Building> = Vec::new();
    let mut unplanned: BTreeMap<String, usize> = BTreeMap::new();
    for module in &modules {
        // Claims are looked up among those of this module only: two modules
        // may each declare a claim of one name.
        let first = building.len();
        for want in wanted(module) {
            let boolean = want.context.as_ref().is_some_and(|context| {
                module
                    .contexts
                    .iter()
                    .any(|c| &c.name == context && c.truth.as_deref() == Some("boolean"))
            });
            let planned = match (want.verb.as_str(), &want.context) {
                ("prove", _) => true,
                // A conclusion drawn from justifications is weighed, and
                // weighing has no behaviour yet.
                ("conclude", Some(_)) => boolean && !want.using,
                _ => false,
            };
            if !planned {
                *unplanned.entry(want.verb.clone()).or_default() += 1;
                continue;
            }
            let at = match building[first..]
                .iter()
                .position(|found| found.plan.claim == want.claim)
            {
                Some(offset) => first + offset,
                None => {
                    building.push(found_claim(module, &want.claim, &target, &manifest));
                    building.len() - 1
                }
            };
            let found = &mut building[at];
            let context = want.context.clone().unwrap_or_default();
            if want.verb == "conclude" {
                found.plan.conclusions.push(context);
                continue;
            }
            let obligation = want.obligation();
            let admitted = if want.context.is_none() {
                Err("the obligation names no context".to_string())
            } else {
                Inputs::of(module, "prove", &want.claim, &context)
                    .and_then(|inputs| admitted(&backends, want.backend.as_deref(), inputs))
            };
            let status = match admitted {
                Err(reason) => Status::NotRunnable(reason),
                Ok((backend, inputs)) => {
                    let run = inputs.digest(backends[backend].name(), backends[backend].version());
                    let recorded = found.recorded.iter().find(|entry| {
                        entry.obligation == obligation
                            && entry.inputs == run
                            && store.contains(&entry.artifact)
                    });
                    let pending = state
                        .pending(&run)
                        .filter(|pending| store.contains(&pending.artifact));
                    if let Some(entry) = recorded {
                        Status::Current(entry.clone())
                    } else if let Some(pending) = pending {
                        found.plan.pending.push(run.clone());
                        Status::Current(ResultEntry {
                            obligation: obligation.clone(),
                            context: context.clone(),
                            backend: pending.backend,
                            version: pending.version,
                            inputs: run,
                            outcome: pending.outcome,
                            artifact: pending.artifact,
                            kind: pending.kind,
                            summary: pending.summary,
                        })
                    } else {
                        runs.push(RunAction {
                            obligation: obligation.clone(),
                            backend,
                            inputs,
                            digest: run,
                        });
                        Status::Run(runs.len() - 1)
                    }
                }
            };
            found.plan.proofs.push(Proof { obligation, status });
        }
    }
    let claims = building
        .into_iter()
        .map(|found| decide(found, &mut runs))
        .collect();
    let mut plan = Plan {
        project,
        target,
        runs,
        claims,
        unplanned,
    };
    plan.compact();
    Ok(plan)
}

/// A plan while it is being computed: each claim with what was found where
/// its record should be.
struct Building {
    plan: ClaimPlan,
    /// The results of the record as found, when it is intact.
    recorded: Vec<ResultEntry>,
}

/// Reads what the target holds about a claim.
fn found_claim(module: &Module, claim: &str, target: &Target, manifest: &Manifest) -> Building {
    let resource = len::sync::resource(&module.path, claim);
    let path = len::sync::record_path(&target.root, &module.path, claim);
    let file = target.file(&path);
    let atom = module
        .claims
        .iter()
        .find(|c| c.name == claim)
        .and_then(|c| c.atom.as_ref())
        .map(ToString::to_string)
        .unwrap_or_default();
    let (action, stamp, recorded) = match len::sync::read(&file) {
        Found::Absent if manifest.path_of(&resource).is_some() => {
            (Action::Deleted, None, Vec::new())
        }
        Found::Absent => (Action::Create, None, Vec::new()),
        Found::Intact { stamp, record } => (Action::Update, Some(stamp), record.results),
        Found::Edited { stamp, .. } => (Action::Drift, Some(stamp), Vec::new()),
        Found::Unreadable(_) => (Action::Unreadable, None, Vec::new()),
    };
    Building {
        plan: ClaimPlan {
            module: module.path.clone(),
            claim: claim.to_string(),
            atom,
            resource,
            path,
            proofs: Vec::new(),
            conclusions: Vec::new(),
            inputs: String::new(),
            action,
            stamp,
            seen: len::sync::file_digest(&file),
            pending: Vec::new(),
        },
        recorded,
    }
}

/// The backend that would carry out a run with these inputs, or why none
/// would.
fn admitted(
    backends: &[Box<dyn Backend>],
    asked: Option<&str>,
    inputs: Inputs,
) -> Result<(usize, Inputs), String> {
    let (field, language) = (&inputs.language.0, &inputs.language.1);
    let index = match asked {
        Some(name) => {
            let index = backends
                .iter()
                .position(|backend| backend.name() == name)
                .ok_or_else(|| format!("backend `{name}` is not configured"))?;
            if !backends[index].accepts(field, language) {
                return Err(format!("backend `{name}` does not read `{language}`"));
            }
            index
        }
        None => backends
            .iter()
            .position(|backend| backend.accepts(field, language))
            .ok_or_else(|| {
                let field = if field == "code" { "code" } else { "logic" };
                format!("no backend for {field} `{language}`")
            })?,
    };
    backends[index].admits(&inputs)?;
    Ok((index, inputs))
}

/// Settles what an apply would do with a claim's record, by the comparison
/// table of LEN-0013. A record that was edited or deleted in the knowledge
/// base gets no action, so its runs are taken out of the plan.
fn decide(found: Building, runs: &mut [RunAction]) -> ClaimPlan {
    let mut claim = found.plan;
    let mut text = format!("len-record 1\n{}\n{}\n", claim.resource, claim.atom);
    for proof in &claim.proofs {
        let run = match &proof.status {
            Status::Current(entry) => entry.inputs.as_str(),
            Status::Run(index) => runs[*index].digest.as_str(),
            Status::NotRunnable(_) => "not runnable",
        };
        text.push_str(&format!("{} {run}\n", proof.obligation));
    }
    for context in &claim.conclusions {
        text.push_str(&format!("conclude {} in {context}\n", claim.claim));
    }
    claim.inputs = digest::sha256(text.as_bytes());

    let waits = !claim.waits_for().is_empty();
    let has_results = claim
        .proofs
        .iter()
        .any(|proof| !matches!(proof.status, Status::NotRunnable(_)));
    claim.action = match claim.action {
        Action::Create if !has_results => Action::Nothing,
        Action::Update
            if !waits
                && claim.pending.is_empty()
                && claim
                    .stamp
                    .as_ref()
                    .is_some_and(|s| s.inputs == claim.inputs) =>
        {
            Action::Unchanged
        }
        other => other,
    };
    if matches!(
        claim.action,
        Action::Drift | Action::Deleted | Action::Unreadable
    ) {
        // Mark this claim's runs as taken out; `Plan::compact` drops them.
        for proof in &mut claim.proofs {
            if let Status::Run(index) = proof.status {
                runs[index].obligation.clear();
                proof.status =
                    Status::NotRunnable("its record needs a person's attention".to_string());
            }
        }
    }
    claim
}

impl Plan {
    /// Drops the runs `decide` took out, and renumbers the rest.
    fn compact(&mut self) {
        let mut renumbered = Vec::new();
        let mut kept = 0;
        for run in &self.runs {
            renumbered.push(kept);
            kept += usize::from(!run.obligation.is_empty());
        }
        self.runs.retain(|run| !run.obligation.is_empty());
        for claim in &mut self.claims {
            for proof in &mut claim.proofs {
                if let Status::Run(index) = &mut proof.status {
                    *index = renumbered[*index];
                }
            }
        }
    }

    fn count(&self, action: Action) -> usize {
        self.claims.iter().filter(|c| c.action == action).count()
    }

    fn proofs(&self) -> impl Iterator<Item = &Proof> {
        self.claims.iter().flat_map(|claim| &claim.proofs)
    }

    fn not_runnable(&self) -> usize {
        self.proofs()
            .filter(|p| matches!(p.status, Status::NotRunnable(_)))
            .count()
    }

    fn current(&self) -> usize {
        self.proofs()
            .filter(|p| matches!(p.status, Status::Current(_)))
            .count()
    }

    /// Whether an apply would do anything.
    pub fn has_actions(&self) -> bool {
        !self.runs.is_empty() || self.claims.iter().any(|claim| claim.action.writes())
    }

    /// The last line of a plan: `Plan: 2 to run, 1 not runnable, 1 to create.`
    pub fn summary(&self) -> String {
        let mut parts = vec![format!("{} to run", self.runs.len())];
        let mut some = |count: usize, what: &str| {
            if count > 0 {
                parts.push(format!("{count} {what}"));
            }
        };
        some(self.not_runnable(), "not runnable");
        some(self.count(Action::Create), "to create");
        some(self.count(Action::Update), "to update");
        some(self.count(Action::Drift), "drift");
        some(self.count(Action::Deleted), "deleted");
        some(self.count(Action::Unreadable), "unreadable");
        if self.count(Action::Create) + self.count(Action::Update) == 0 {
            parts.push("nothing to write".to_string());
        }
        format!("Plan: {}.", parts.join(", "))
    }

    pub fn print(&self, backends: &[Box<dyn Backend>]) {
        println!(
            "len will perform the following actions on target {} ({}):",
            self.target.name,
            shown(&self.target.vault)
        );
        println!("\nRun:");
        let width = self
            .proofs()
            .map(|proof| proof.obligation.chars().count())
            .max()
            .unwrap_or(0);
        for run in &self.runs {
            let backend = backends[run.backend].name();
            println!(
                "  > run       {:width$}   backend {backend}",
                run.obligation
            );
        }
        for proof in self.proofs() {
            if let Status::NotRunnable(reason) = &proof.status {
                println!(
                    "  x no run    {:width$}   not runnable: {reason}",
                    proof.obligation
                );
            }
        }
        println!("  = {} results current", self.current());
        if !self.unplanned.is_empty() {
            let verbs: Vec<String> = self
                .unplanned
                .iter()
                .map(|(verb, count)| format!("`{verb}` ({count})"))
                .collect();
            println!(
                "  - not planned, their verbs have no behaviour yet: {}",
                verbs.join(", ")
            );
        }
        println!("\nWrite:");
        for claim in &self.claims {
            let (mark, note) = match claim.action {
                Action::Create => ("+", String::new()),
                Action::Update => ("~", String::new()),
                Action::Drift => (
                    "!",
                    "   edited in the knowledge base since it was applied; no action".to_string(),
                ),
                Action::Deleted => (
                    "!",
                    "   deleted in the knowledge base; no action".to_string(),
                ),
                Action::Unreadable => ("!", "   not a record LEN wrote; no action".to_string()),
                Action::Unchanged | Action::Nothing => continue,
            };
            println!(
                "  {mark} {:9} {}   record {}{note}",
                claim.action.word(),
                claim.path,
                claim.resource
            );
            if !claim.action.writes() {
                continue;
            }
            let waits = claim.waits_for();
            if waits.is_empty() {
                // Every input is current, so the content is known now.
                if let Some(record) = claim.record(&[]) {
                    for line in record.content().lines() {
                        println!("              {line}");
                    }
                }
            } else {
                println!("              known after apply: {}", waits.join(", "));
            }
        }
        println!("  = {} resources unchanged", self.count(Action::Unchanged));
        println!("\n{}", self.summary());
    }

    pub fn to_json(&self, backends: &[Box<dyn Backend>]) -> Value {
        let runs: Vec<Value> = self
            .runs
            .iter()
            .map(|run| {
                json!({
                    "obligation": run.obligation,
                    "backend": backends[run.backend].name(),
                    "version": backends[run.backend].version(),
                    "inputs": run.digest,
                })
            })
            .collect();
        let not_runnable: Vec<Value> = self
            .proofs()
            .filter_map(|proof| match &proof.status {
                Status::NotRunnable(reason) => {
                    Some(json!({ "obligation": proof.obligation, "reason": reason }))
                }
                _ => None,
            })
            .collect();
        let resources: Vec<Value> = self
            .claims
            .iter()
            .filter(|claim| claim.action != Action::Nothing)
            .map(|claim| {
                let waits = claim.waits_for();
                let content = (claim.action.writes() && waits.is_empty())
                    .then(|| claim.record(&[]).map(|record| record.content()))
                    .flatten();
                json!({
                    "action": claim.action.word(),
                    "resource": claim.resource,
                    "path": claim.path,
                    "after": waits,
                    "content": content,
                })
            })
            .collect();
        json!({
            "target": {
                "name": self.target.name,
                "vault": shown(&self.target.vault),
                "root": self.target.root,
            },
            "runs": runs,
            "not_runnable": not_runnable,
            "current": self.current(),
            "unplanned": self.unplanned,
            "resources": resources,
            "summary": {
                "run": self.runs.len(),
                "not_runnable": self.not_runnable(),
                "current": self.current(),
                "create": self.count(Action::Create),
                "update": self.count(Action::Update),
                "unchanged": self.count(Action::Unchanged),
                "drift": self.count(Action::Drift),
                "deleted": self.count(Action::Deleted),
                "unreadable": self.count(Action::Unreadable),
            },
        })
    }
}

fn shown(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// `len plan`.
pub fn run(paths: &[PathBuf], target: Option<&str>, json: bool) -> ExitCode {
    let plan = match compute(paths, target) {
        Ok(plan) => plan,
        Err(refused) => return refused.report("plan", json),
    };
    let backends = backends();
    if json {
        let mut envelope = json!({ "command": "plan", "status": "ok", "exit": 0 });
        envelope["plan"] = plan.to_json(&backends);
        print_json(&envelope);
    } else {
        plan.print(&backends);
    }
    ExitCode::SUCCESS
}
