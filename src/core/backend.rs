//! The backend interface: an obligation of a goal becomes a run with a digest
//! of its inputs, and a backend settles it (LEN-0013).
//!
//! A backend is anything that can settle an obligation. It is given the
//! inputs of one run and answers with an outcome and an artifact. It never
//! reads a module, a file or the knowledge base: everything a run may depend
//! on is in [`Inputs`], so that the digest of the inputs says whether a
//! recorded result is still current (LEN-0008).

use std::fmt::Write as _;

use crate::core::{digest, Atom, Body, Module};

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
}

/// Everything one run may depend on. Lists are sorted, so that the order in
/// which a module declares things decides nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inputs {
    /// The request identity and its selected resolver.
    pub module: String,
    pub verb: String,
    pub goal: String,
    pub resolver: String,
    pub context: String,
    /// All requested atoms, also retained when a native interpretation is selected.
    pub requested: Vec<Atom>,
    /// Adapter inputs. The optional semantic fields are checked by native
    /// backends; relational resolution sets them only when supported.
    pub language: (String, String),
    pub truth: Option<String>,
    pub semantics: Option<String>,
    pub uses: Vec<String>,
    pub assumptions: Vec<String>,
    pub fields: Vec<(String, String)>,
    /// The constants in scope in a body: those the context uses by name and
    /// those of a type it uses. Any other identifier in a body is a variable.
    pub constants: Vec<String>,
    /// The facts the context selects as premises.
    pub facts: Vec<Atom>,
    /// Selected native representations: identity, native binders and source.
    pub definitions: Vec<(String, Vec<String>, Body)>,
    /// An explicitly selected native query representation.
    pub formal: Body,
    /// Typed rules and a direct relational query; native representations use `formal`.
    pub rules: Vec<crate::core::Rule>,
    pub query: Option<Vec<Atom>>,
}

impl Inputs {
    /// A human-readable description of the selected resolution.
    pub fn obligation(&self) -> String {
        format!("{} {} in {}", self.verb, self.goal, self.resolver)
    }

    /// Resolve a checked goal through its declared method and selected premises.
    pub fn for_goal(module: &Module, goal: &str) -> Result<Inputs, String> {
        crate::core::resolution::inputs(module, goal)
    }

    /// The digest of the inputs and of the backend that would read them. Two
    /// runs with one digest read the same things (LEN-0008).
    pub fn digest(&self, backend: &str, version: &str) -> String {
        // Every value is on its own line with its length in bytes before it,
        // so that no two different inputs give the same text.
        fn line(out: &mut String, key: &str, value: &str) {
            let _ = writeln!(out, "{key} {} {value}", value.len());
        }
        fn body(out: &mut String, key: &str, body: &Body) {
            match body {
                Body::Text(text) => line(out, key, &text.text),
                Body::External(artifact) => line(out, &format!("{key}-from"), &artifact.text),
            }
        }
        let mut out = String::from("len-run 2\n");
        line(&mut out, "backend", backend);
        line(&mut out, "version", version);
        line(&mut out, "module", &self.module);
        line(&mut out, "verb", &self.verb);
        line(&mut out, "goal", &self.goal);
        line(&mut out, "resolver", &self.resolver);
        line(&mut out, "context", &self.context);
        for atom in &self.requested {
            line(&mut out, "requested", &atom.to_string());
        }
        line(&mut out, "language-field", &self.language.0);
        line(&mut out, "language", &self.language.1);
        line(&mut out, "truth", self.truth.as_deref().unwrap_or(""));
        line(
            &mut out,
            "semantics",
            self.semantics.as_deref().unwrap_or(""),
        );
        for used in &self.uses {
            line(&mut out, "use", used);
        }
        for assumption in &self.assumptions {
            line(&mut out, "assume", assumption);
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
        for (symbol, params, text) in &self.definitions {
            line(&mut out, "define", symbol);
            for param in params {
                line(&mut out, "parameter", param);
            }
            body(&mut out, "body", text);
        }
        body(&mut out, "formal", &self.formal);
        for rule in &self.rules {
            line(&mut out, "rule", &rule.name);
            for (param, ty) in &rule.params {
                line(&mut out, "variable", param);
                line(&mut out, "type", &ty.to_string());
            }
            for premise in &rule.body {
                line(&mut out, "premise", &premise.to_string());
            }
            line(&mut out, "head", &rule.head.to_string());
        }
        if let Some(query) = &self.query {
            for atom in query {
                line(&mut out, "query", &atom.to_string());
            }
        }
        digest::sha256(out.as_bytes())
    }
}

/// Something that settles obligations.
pub trait Backend {
    /// The name a goal or a plan uses for it: `horn`, `lean`.
    fn name(&self) -> &'static str;

    /// Its version. A result is current only for the version that gave it.
    fn version(&self) -> &'static str;

    /// Whether it settles obligations in a context of this language, where
    /// `field` is `logic` or `code`.
    fn accepts(&self, field: &str, language: &str) -> bool;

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
