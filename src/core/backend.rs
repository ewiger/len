//! The backend interface: an obligation of a goal becomes a run with a digest
//! of its inputs, and a backend settles it (LEN-0013).
//!
//! A backend is anything that can settle an obligation. It is given the
//! inputs of one run and answers with an outcome and an artifact. It never
//! reads a module, a file or the knowledge base: everything a run may depend
//! on is in [`Inputs`], so that the digest of the inputs says whether a
//! recorded result is still current (LEN-0008).

use std::fmt::Write as _;

use crate::core::{digest, Atom, Module, Prop};

/// What a run established about its obligation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The obligation is met: the proof was checked, the test passed.
    Satisfied,
    /// The run finished and the obligation is not met by these inputs. It is
    /// a result, kept with its artifact, and never a refutation of the claim
    /// (LEN-0006): the obligation stays open.
    Unsatisfied,
    /// The run settled nothing: a budget ran out, the backend gave up. It is
    /// not a result, and the next plan lists the run again.
    Inconclusive,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Satisfied => "satisfied",
            Outcome::Unsatisfied => "unsatisfied",
            Outcome::Inconclusive => "inconclusive",
        }
    }
}

/// What a run leaves to be inspected later: the proof, the model, the report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artifact {
    /// What the bytes are, in the backend's own words: `derivation`, `model`.
    pub kind: String,
    pub bytes: Vec<u8>,
}

/// The answer of a backend to one run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finished {
    pub outcome: Outcome,
    pub artifact: Artifact,
    /// One line for a person: `proved in 2 steps`.
    pub summary: String,
    /// The values supplied for the parameters of the goal, one entry per
    /// tuple, sorted. Empty for a goal without parameters.
    pub answers: Vec<Answer>,
}

/// One tuple of values: each parameter of a goal with the name it was given.
pub type Answer = std::collections::BTreeMap<String, String>;

/// An extension as a run reads it: what it binds and the text of what it
/// carries, never its directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsedExtension {
    pub name: String,
    pub version: String,
    /// Native sources, each with its path in the extension and its text.
    pub sources: Vec<(String, String)>,
    /// `(kind, identity, native)`, sorted.
    pub bindings: Vec<(String, String, String)>,
    pub tactic: Option<String>,
}

/// Everything one run may depend on. Lists are sorted, so that the order in
/// which a module declares things decides nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inputs {
    /// The request identity and its selected resolver.
    pub module: String,
    pub goal: String,
    pub resolver: String,
    pub context: String,
    /// The engine the resolver names: `horn`, `lean`.
    pub backend: String,
    /// The unknowns the goal asks for, each with its type, as written.
    pub parameters: Vec<(String, String)>,
    /// The requested proposition. Identities of the checked module are
    /// unqualified; those of imported modules carry their module path.
    pub proposition: Prop,
    /// The atoms, when the proposition is a conjunction of them.
    pub requested: Vec<Atom>,
    /// The configuration objects consumed, each with its serialized fields.
    pub fields: Vec<(String, String)>,
    /// The identities of every constant in scope.
    pub constants: Vec<String>,
    /// The asserted facts the resolver selects as premises.
    pub facts: Vec<Atom>,
    /// The rules the resolver selects, by identity, with their propositions.
    pub rules: Vec<(String, Prop)>,
    /// The claims the resolver assumes, by identity, with their
    /// propositions.
    pub assumed: Vec<(String, Prop)>,
    /// The extensions the resolver uses.
    pub extensions: Vec<UsedExtension>,
    /// A proof of the goal, when an extension supplies one.
    pub proof: Option<String>,
}

impl Inputs {
    /// A human-readable description of the selected resolution.
    pub fn obligation(&self) -> String {
        format!("resolve {} in {}", self.goal, self.resolver)
    }

    /// Resolve a checked goal through its resolver, with the extensions a
    /// project allows.
    pub fn for_goal(
        module: &Module,
        goal: &str,
        extensions: &dyn crate::extension::Registry,
    ) -> Result<Inputs, String> {
        crate::core::resolution::inputs(module, goal, extensions)
    }

    /// The fully qualified identity of a name in these inputs.
    pub fn identity(&self, id: &str) -> String {
        if id.contains('.') {
            id.to_string()
        } else {
            format!("{}.{id}", self.module)
        }
    }

    /// The native symbol the used extensions bind to a declaration.
    pub fn native(&self, kind: &str, id: &str) -> Option<&str> {
        let id = self.identity(id);
        self.extensions.iter().find_map(|e| {
            e.bindings
                .iter()
                .find(|(k, i, _)| k == kind && *i == id)
                .map(|(_, _, n)| n.as_str())
        })
    }

    /// The digest of the inputs and of the backend that would read them. Two
    /// runs with one digest read the same things (LEN-0008).
    pub fn digest(&self, backend: &str, version: &str) -> String {
        // Every value is on its own line with its length in bytes before it,
        // so that no two different inputs give the same text.
        fn line(out: &mut String, key: &str, value: &str) {
            let _ = writeln!(out, "{key} {} {value}", value.len());
        }
        let mut out = String::from("len-run 4\n");
        line(&mut out, "backend", backend);
        line(&mut out, "version", version);
        line(&mut out, "module", &self.module);
        line(&mut out, "goal", &self.goal);
        line(&mut out, "resolver", &self.resolver);
        line(&mut out, "context", &self.context);
        line(&mut out, "engine", &self.backend);
        // Only a goal with parameters has these lines, so the digest of
        // every other run is what it was.
        for (name, ty) in &self.parameters {
            line(&mut out, "parameter", name);
            line(&mut out, "type", ty);
        }
        line(&mut out, "proposition", &self.proposition.to_string());
        for atom in &self.requested {
            line(&mut out, "requested", &atom.to_string());
        }
        for (key, value) in &self.fields {
            line(&mut out, "field", key);
            line(&mut out, "value", value);
        }
        for constant in &self.constants {
            line(&mut out, "constant", constant);
        }
        for fact in &self.facts {
            line(&mut out, "fact", &fact.to_string());
        }
        for (id, prop) in &self.rules {
            line(&mut out, "rule", id);
            line(&mut out, "proposition", &prop.to_string());
        }
        for (id, prop) in &self.assumed {
            line(&mut out, "assume", id);
            line(&mut out, "proposition", &prop.to_string());
        }
        for extension in &self.extensions {
            line(&mut out, "extension", &extension.name);
            line(&mut out, "extension-version", &extension.version);
            for (path, text) in &extension.sources {
                line(&mut out, "source", path);
                line(&mut out, "text", text);
            }
            for (kind, id, native) in &extension.bindings {
                line(&mut out, "bind", kind);
                line(&mut out, "identity", id);
                line(&mut out, "native", native);
            }
            line(
                &mut out,
                "tactic",
                extension.tactic.as_deref().unwrap_or(""),
            );
        }
        line(&mut out, "proof", self.proof.as_deref().unwrap_or(""));
        digest::sha256(out.as_bytes())
    }
}

/// Something that settles obligations.
pub trait Backend {
    /// The name a goal or a plan uses for it: `horn`, `lean`.
    fn name(&self) -> &'static str;

    /// Its version. A result is current only for the version that gave it.
    fn version(&self) -> &'static str;

    /// Whether it can carry out a run with these inputs, or why not. This
    /// runs nothing, so a plan may call it.
    fn admits(&self, inputs: &Inputs) -> Result<(), String>;

    /// Carries the run out. An error is a failed execution: no result.
    fn run(&self, inputs: &Inputs) -> Result<Finished, String>;
}

/// One obligation of work wanted by the goals of a module. Two goals that
/// want the same verb for the same claim in the same context want one thing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub verb: String,
    pub claim: String,
    pub context: Option<String>,
}

impl Wanted {
    /// The obligation as it is written in a goal.
    pub fn obligation(&self) -> String {
        match &self.context {
            Some(context) => format!("{} {} in {context}", self.verb, self.claim),
            None => format!("{} {}", self.verb, self.claim),
        }
    }
}

/// Every obligation the goals of a module hold, in the order written.
pub fn wanted(module: &Module) -> Vec<Wanted> {
    module
        .requests
        .iter()
        .map(|request| {
            let context = crate::core::resolution::resolver_for(module, request)
                .unwrap_or_else(|_| "unresolved".into());
            Wanted {
                verb: "resolve".into(),
                claim: request.name.clone(),
                context: Some(context),
            }
        })
        .collect()
}
