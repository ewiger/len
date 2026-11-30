//! The backend interface: an obligation of a goal becomes a run with a digest
//! of its inputs, and a backend settles it (LEN-0013).
//!
//! A backend is anything that can settle an obligation. It is given the
//! inputs of one run and answers with an outcome and an artifact. It never
//! reads a module, a file or the knowledge base: everything a run may depend
//! on is in [`Inputs`], so that the digest of the inputs says whether a
//! recorded result is still current (LEN-0008).

use std::fmt::Write as _;

use crate::core::{digest, Atom, Body, Goal, Module, Obligation};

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
    /// The obligation: its verb, the claim it is about and the context.
    pub verb: String,
    pub claim: String,
    pub context: String,
    /// The claim's atom.
    pub atom: Atom,
    /// The context's fields: the field that selects its language and the
    /// language, its truth values, its semantics, what it uses, its
    /// assumptions and the fields nothing interprets.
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
    /// What the context defines: each symbol, its parameters and its body.
    pub definitions: Vec<(String, Vec<String>, Body)>,
    /// What the claim says in the context.
    pub formal: Body,
}

impl Inputs {
    /// The obligation as it is written in a goal: `prove C in K`.
    pub fn obligation(&self) -> String {
        format!("{} {} in {}", self.verb, self.claim, self.context)
    }

    /// The inputs of the obligation `verb claim in context` of a module, or
    /// why it has none.
    pub fn of(module: &Module, verb: &str, claim: &str, context: &str) -> Result<Inputs, String> {
        let declared = module
            .claims
            .iter()
            .find(|c| c.name == claim)
            .ok_or_else(|| {
                format!("claim `{claim}` is declared in another module, which is not planned yet")
            })?;
        let atom = declared
            .atom
            .clone()
            .ok_or_else(|| format!("claim `{claim}` has no atom"))?;
        let found = module
            .contexts
            .iter()
            .find(|c| c.name == context)
            .ok_or_else(|| format!("`{context}` is not a context of this module"))?;
        let language = found
            .language
            .clone()
            .ok_or_else(|| format!("context `{context}` names no logic"))?;
        let formal = module
            .formals
            .iter()
            .find(|f| f.claim == claim && f.context == context)
            .ok_or_else(|| format!("claim `{claim}` has no `formal` in context `{context}`"))?;

        let uses = |name: &str| found.uses.iter().any(|used| used == name);
        let mut constants: Vec<String> = module
            .constants
            .iter()
            .filter(|(name, ty, _)| uses(name) || uses(ty))
            .map(|(name, _, _)| name.clone())
            .collect();
        constants.sort();
        let mut facts: Vec<Atom> = module
            .facts
            .iter()
            .filter(|fact| {
                (found.all_facts && uses(&fact.relation))
                    || found.facts.iter().any(|pattern| {
                        pattern.relation == fact.relation
                            && pattern.args.len() == fact.args.len()
                            && pattern
                                .args
                                .iter()
                                .zip(&fact.args)
                                .all(|(want, arg)| match want {
                                    Some(want) => want == arg,
                                    None => true,
                                })
                    })
            })
            .cloned()
            .collect();
        facts.sort_by_key(ToString::to_string);
        // Selected fact arguments are declaration identities, including
        // ClaimRef/TypeRef/function/relation references. In Horn they remain
        // opaque constants; their bodies are never inserted as premises.
        constants.extend(facts.iter().flat_map(|fact| fact.args.iter().cloned()));
        constants.extend(
            module
                .claims
                .iter()
                .filter(|claim| uses(&claim.name))
                .map(|claim| claim.name.clone()),
        );
        constants.sort();
        constants.dedup();
        let mut definitions: Vec<(String, Vec<String>, Body)> = module
            .definitions
            .iter()
            .filter(|d| d.context == context)
            .map(|d| (d.symbol.clone(), d.params.clone(), d.body.clone()))
            .collect();
        definitions.sort_by(|a, b| a.0.cmp(&b.0));
        let mut used = found.uses.clone();
        used.sort();
        let mut fields = found.fields.clone();
        fields.sort();
        Ok(Inputs {
            verb: verb.to_string(),
            claim: claim.to_string(),
            context: context.to_string(),
            atom,
            language,
            truth: found.truth.clone(),
            semantics: found.semantics.clone(),
            uses: used,
            assumptions: found.assumptions.iter().map(|a| a.text.clone()).collect(),
            fields,
            constants,
            facts,
            definitions,
            formal: formal.body.clone(),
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
        fn body(out: &mut String, key: &str, body: &Body) {
            match body {
                Body::Text(text) => line(out, key, &text.text),
                Body::External(artifact) => line(out, &format!("{key}-from"), &artifact.text),
            }
        }
        let mut out = String::from("len-run 1\n");
        line(&mut out, "backend", backend);
        line(&mut out, "version", version);
        line(&mut out, "verb", &self.verb);
        line(&mut out, "claim", &self.claim);
        line(&mut out, "context", &self.context);
        line(&mut out, "atom", &self.atom.to_string());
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
    /// The paths of the goals that hold it.
    pub goals: Vec<String>,
    /// The backend the obligation or a goal that holds it asks for.
    pub backend: Option<String>,
    /// Whether it names something with `using`, on its line, in its block or
    /// through a goal that holds it.
    pub using: bool,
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
    fn constraint<'a>(constraints: &'a [(String, String)], key: &str) -> Option<&'a str> {
        constraints
            .iter()
            .find(|(k, value)| k == key && !value.is_empty())
            .map(|(_, value)| value.as_str())
    }
    fn obligation(
        found: &Obligation,
        goal: &str,
        backend: Option<&str>,
        using: bool,
        out: &mut Vec<Wanted>,
    ) {
        let backend = constraint(&found.constraints, "backend").or(backend);
        let using = using
            || constraint(&found.constraints, "using").is_some()
            || found.clauses.iter().any(|(word, _)| word == "using");
        let same = out.iter_mut().find(|w| {
            w.verb == found.verb && w.claim == found.target && w.context == found.context
        });
        match same {
            Some(wanted) => {
                wanted.goals.push(goal.to_string());
                wanted.using |= using;
                if wanted.backend.is_none() {
                    wanted.backend = backend.map(str::to_string);
                }
            }
            None => out.push(Wanted {
                verb: found.verb.clone(),
                claim: found.target.clone(),
                context: found.context.clone(),
                goals: vec![goal.to_string()],
                backend: backend.map(str::to_string),
                using,
            }),
        }
    }
    fn walk(goal: &Goal, backend: Option<&str>, using: bool, out: &mut Vec<Wanted>) {
        // A goal's constraints apply to every obligation it holds that does
        // not set its own (LEN-0006).
        let backend = constraint(&goal.constraints, "backend").or(backend);
        let using = using || constraint(&goal.constraints, "using").is_some();
        for found in &goal.obligations {
            obligation(found, &goal.path, backend, using, out);
        }
        for held in &goal.goals {
            walk(held, backend, using, out);
        }
    }
    let mut out = Vec::new();
    for goal in &module.goals {
        walk(goal, None, false, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Claim, Context, Definition, FactPattern, Formal, Type, Verbatim};

    fn atom(relation: &str, args: &[&str]) -> Atom {
        Atom {
            relation: relation.to_string(),
            args: args.iter().map(ToString::to_string).collect(),
        }
    }

    fn text(text: &str) -> Body {
        Body::Text(Verbatim {
            text: text.to_string(),
            ..Verbatim::default()
        })
    }

    /// The `Family` context of examples/formal/contexts.len, built by hand.
    fn family() -> Module {
        let person = Type::Named("Person".to_string());
        Module {
            path: "family".to_string(),
            types: vec![("Person".to_string(), false)],
            constants: ["Alice", "Bob", "Carol"]
                .iter()
                .map(|name| (name.to_string(), "Person".to_string(), false))
                .collect(),
            facts: vec![
                atom("parent", &["Bob", "Carol"]),
                atom("parent", &["Alice", "Bob"]),
                atom("ancestor", &["Alice", "Bob"]),
            ],
            claims: vec![Claim {
                name: "C".to_string(),
                params: vec![("x".to_string(), person)],
                atom: Some(atom("ancestor", &["Alice", "Carol"])),
                private: false,
            }],
            contexts: vec![Context {
                name: "Family".to_string(),
                language: Some(("logic".to_string(), "horn".to_string())),
                truth: Some("boolean".to_string()),
                uses: vec!["Person".into(), "parent".into(), "ancestor".into()],
                facts: vec![FactPattern {
                    relation: "parent".to_string(),
                    args: vec![None, None],
                }],
                ..Context::default()
            }],
            definitions: vec![Definition {
                symbol: "ancestor".to_string(),
                params: Vec::new(),
                context: "Family".to_string(),
                body: text("ancestor(x, y) :- parent(x, y)."),
            }],
            formals: vec![Formal {
                claim: "C".to_string(),
                context: "Family".to_string(),
                body: text("ancestor(Alice, Carol)."),
            }],
            ..Module::default()
        }
    }

    fn digest(module: &Module) -> String {
        Inputs::of(module, "prove", "C", "Family")
            .expect("inputs")
            .digest("horn", "1")
    }

    #[test]
    fn the_inputs_are_what_the_context_selects() {
        let inputs = Inputs::of(&family(), "prove", "C", "Family").expect("inputs");
        assert_eq!(inputs.obligation(), "prove C in Family");
        let facts: Vec<String> = inputs.facts.iter().map(ToString::to_string).collect();
        assert_eq!(facts, ["parent(Alice, Bob)", "parent(Bob, Carol)"]);
        assert_eq!(inputs.constants, ["Alice", "Bob", "Carol"]);
        assert_eq!(inputs.definitions.len(), 1);
        let missing = Inputs::of(&family(), "prove", "C", "Nowhere");
        assert!(missing.is_err());
    }

    #[test]
    fn a_change_to_an_input_changes_the_digest() {
        let base = digest(&family());
        assert_eq!(base, digest(&family()));
        assert!(base.starts_with("sha256:"));

        let mut fewer_facts = family();
        fewer_facts.facts.remove(0);
        assert_ne!(base, digest(&fewer_facts));

        let mut another_definition = family();
        another_definition.definitions[0].body = text("ancestor(x, y) :- parent(y, x).");
        assert_ne!(base, digest(&another_definition));

        let mut another_use = family();
        another_use.contexts[0].uses.pop();
        assert_ne!(base, digest(&another_use));

        let mut another_formal = family();
        another_formal.formals[0].body = text("ancestor(Alice, Bob).");
        assert_ne!(base, digest(&another_formal));

        let inputs = Inputs::of(&family(), "prove", "C", "Family").expect("inputs");
        assert_ne!(base, inputs.digest("horn", "2"));
    }

    #[test]
    fn what_a_context_does_not_select_changes_nothing() {
        let base = digest(&family());
        // A fact of a relation the context selects no facts of.
        let mut more = family();
        more.facts.push(atom("ancestor", &["Bob", "Carol"]));
        assert_eq!(base, digest(&more));
        // The order of declarations.
        let mut reordered = family();
        reordered.facts.reverse();
        reordered.contexts[0].uses.reverse();
        assert_eq!(base, digest(&reordered));
    }

    #[test]
    fn two_goals_want_one_obligation() {
        let obligation = |verb: &str, constraints: &[(&str, &str)]| Obligation {
            verb: verb.to_string(),
            label: None,
            target: "C".to_string(),
            context: Some("Family".to_string()),
            clauses: Vec::new(),
            constraints: constraints
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            checked: true,
        };
        let mut module = family();
        module.goals = vec![
            Goal {
                name: "A".into(),
                path: "A".into(),
                constraints: vec![("backend".into(), "lean".into())],
                obligations: vec![obligation("prove", &[])],
                goals: vec![Goal {
                    name: "B".into(),
                    path: "A.B".into(),
                    obligations: vec![obligation("conclude", &[("using", "J1")])],
                    ..Goal::default()
                }],
                ..Goal::default()
            },
            Goal {
                name: "D".into(),
                path: "D".into(),
                obligations: vec![obligation("prove", &[])],
                ..Goal::default()
            },
        ];
        let wanted = wanted(&module);
        assert_eq!(wanted.len(), 2);
        assert_eq!(wanted[0].obligation(), "prove C in Family");
        assert_eq!(wanted[0].goals, ["A", "D"]);
        assert_eq!(wanted[0].backend.as_deref(), Some("lean"));
        assert!(!wanted[0].using);
        assert_eq!(wanted[1].goals, ["A.B"]);
        assert!(wanted[1].using);
    }
}
