//! Horn execution of a resolver's selected premises. Only explicit premises
//! are supplied; a goal requests derivability, and its outcome never
//! implicitly asserts a truth judgment.
//!
//! The premises are the selected facts, the selected rules and the assumed
//! claims, each of which must be a Horn clause, and the Horn sources of the extensions the resolver uses. An
//! extension may bind a LEN relation or constant to a predicate or constant
//! of its own program; every atom is renamed through those bindings.

use std::collections::BTreeSet;

use crate::core::backend::{Artifact, Backend, Finished, Inputs, Outcome as Settled};
use crate::core::Clause;

use crate::horn::{parse_program, prove, Atom, Derivation, Justification, Outcome, Program, Term};

/// The built-in backend `horn`, under least-fixed-point semantics.
pub struct HornBackend;

impl Backend for HornBackend {
    fn name(&self) -> &'static str {
        "horn"
    }

    fn version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    fn admits(&self, inputs: &Inputs) -> Result<(), String> {
        program(inputs).map(|_| ())
    }

    fn run(&self, inputs: &Inputs) -> Result<Finished, String> {
        let (program, query) = program(inputs)?;
        let outcome = prove(&program, &query);
        let (settled, kind, summary) = match &outcome {
            Outcome::Proved(derivation) => {
                let steps = steps(derivation);
                let noun = if steps == 1 { "step" } else { "steps" };
                (
                    Settled::Satisfied,
                    "derivation",
                    format!("proved in {steps} clause {noun}"),
                )
            }
            // Not a refutation: the atom does not follow from these premises
            // by these clauses, and the obligation stays open.
            Outcome::NotDerived { model } => (
                Settled::Unsatisfied,
                "model",
                format!("not derived; the least model has {} atoms", model.len()),
            ),
        };
        let mut bytes = outcome.to_json().into_bytes();
        bytes.push(b'\n');
        Ok(Finished {
            outcome: settled,
            artifact: Artifact {
                kind: kind.to_string(),
                bytes,
            },
            summary,
        })
    }
}

/// The number of clause instances in a proof tree.
fn steps(derivation: &Derivation) -> usize {
    let own = usize::from(matches!(derivation.by, Justification::Clause { .. }));
    own + derivation.premises.iter().map(steps).sum::<usize>()
}

/// The program of a run and its query.
fn program(inputs: &Inputs) -> Result<(Program, Atom), String> {
    let relation = |id: &str| {
        inputs
            .native("relations", id)
            .map_or_else(|| id.to_string(), str::to_string)
    };
    let constant = |id: &str| {
        inputs
            .native("constants", id)
            .map_or_else(|| id.to_string(), str::to_string)
    };
    let atom = |a: &crate::core::Atom, vars: &[String]| {
        Atom::new(
            relation(&a.relation),
            a.args
                .iter()
                .map(|arg| {
                    if vars.contains(arg) {
                        Term::Var(arg.clone())
                    } else {
                        Term::Const(constant(arg))
                    }
                })
                .collect(),
        )
    };
    let constants: BTreeSet<String> = inputs.constants.iter().map(|c| constant(c)).collect();
    let mut clauses = Vec::new();
    for extension in &inputs.extensions {
        for (path, text) in &extension.sources {
            let parsed = parse_program(text, &constants).map_err(|errors| {
                let first = &errors[0];
                format!(
                    "`{path}` of extension `{}` is not a Horn program: {} (line {}, column {})",
                    extension.name, first.message, first.line, first.column
                )
            })?;
            clauses.extend(parsed);
        }
    }
    let stated = inputs.rules.iter().map(|(id, prop)| ("rule", id, prop));
    let assumed = inputs.assumed.iter().map(|(id, prop)| ("claim", id, prop));
    for (what, id, prop) in stated.chain(assumed) {
        let clause = Clause::from_prop(what, id, prop)?;
        let vars: Vec<String> = clause.params.iter().map(|(n, _)| n.clone()).collect();
        clauses.push(crate::horn::Clause {
            head: atom(&clause.head, &vars),
            body: clause.body.iter().map(|a| atom(a, &vars)).collect(),
        });
    }
    let Some(atoms) = inputs.proposition.ground_atoms() else {
        return Err(format!(
            "`horn` answers a conjunction of ground atoms, and goal `{}` requests `{}`",
            inputs.goal, inputs.proposition
        ));
    };
    let query = if atoms.len() == 1 {
        atom(&atoms[0], &[])
    } else {
        let query = Atom::new("$len.goal", Vec::new());
        clauses.push(crate::horn::Clause {
            head: query.clone(),
            body: atoms.iter().map(|a| atom(a, &[])).collect(),
        });
        query
    };
    let facts = inputs.facts.iter().map(|f| atom(f, &[])).collect();
    Ok((Program { clauses, facts }, query))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::backend::UsedExtension;
    use crate::core::{Application, Prop, Type};

    fn atom(relation: &str, args: &[&str]) -> crate::core::Atom {
        crate::core::Atom {
            relation: relation.to_string(),
            args: args.iter().map(ToString::to_string).collect(),
        }
    }

    fn app(relation: &str, args: &[crate::core::Term]) -> Prop {
        Prop::Atom(Application {
            relation: relation.into(),
            args: args.to_vec(),
        })
    }

    /// The inputs of a goal `ancestor(Alice, Carol)` over two parent facts.
    fn family() -> Inputs {
        use crate::core::Term::Var;
        let person = Type::Named("Person".into());
        let direct = Prop::Forall(
            vec![("x".into(), person.clone()), ("y".into(), person)],
            Box::new(Prop::Implies(
                Box::new(app("parent", &[Var("x".into()), Var("y".into())])),
                Box::new(app("ancestor", &[Var("x".into()), Var("y".into())])),
            )),
        );
        let goal = atom("ancestor", &["Alice", "Carol"]);
        Inputs {
            module: "family".into(),
            goal: "G".into(),
            resolver: "Family".into(),
            context: "World".into(),
            backend: "horn".into(),
            proposition: Prop::Atom(Application::from(&goal)),
            requested: vec![goal],
            fields: Vec::new(),
            constants: vec!["Alice".into(), "Bob".into(), "Carol".into()],
            facts: vec![
                atom("parent", &["Alice", "Bob"]),
                atom("parent", &["Bob", "Carol"]),
            ],
            rules: vec![("Direct".into(), direct)],
            assumed: Vec::new(),
            extensions: vec![UsedExtension {
                name: "closure".into(),
                version: "0.1.0".into(),
                sources: vec![(
                    "closure.horn".into(),
                    "anc(x, z) :- parent(x, y), anc(y, z).".into(),
                )],
                bindings: vec![("relations".into(), "family.ancestor".into(), "anc".into())],
                tactic: None,
            }],
            proof: None,
        }
    }

    #[test]
    fn selected_rules_and_extension_programs_derive_the_goal() {
        let finished = HornBackend.run(&family()).expect("a run");
        assert_eq!(finished.outcome, Settled::Satisfied);
        assert_eq!(finished.summary, "proved in 2 clause steps");
        let again = HornBackend.run(&family()).expect("a run");
        assert_eq!(finished.artifact.bytes, again.artifact.bytes);
    }

    #[test]
    fn without_premises_the_obligation_stays_open() {
        let mut bare = family();
        bare.facts.clear();
        let finished = HornBackend.run(&bare).expect("a run");
        assert_eq!(finished.outcome, Settled::Unsatisfied);
        assert_eq!(finished.artifact.kind, "model");
    }

    #[test]
    fn what_the_evaluator_cannot_answer_is_not_admitted() {
        assert_eq!(HornBackend.admits(&family()), Ok(()));
        let mut open = family();
        open.proposition = Prop::Not(Box::new(open.proposition.clone()));
        let reason = HornBackend.admits(&open).expect_err("a negation");
        assert!(reason.contains("ground atoms"), "{reason}");

        let mut disjunctive = family();
        disjunctive.rules[0].1 = Prop::Or(vec![]);
        let reason = HornBackend.admits(&disjunctive).expect_err("not a clause");
        assert!(
            reason.contains("rule `Direct` is not a Horn clause"),
            "{reason}"
        );

        // A claim the resolver assumes is a premise as a selected rule is.
        let mut assumed = family();
        assumed.assumed = std::mem::take(&mut assumed.rules);
        let finished = HornBackend.run(&assumed).expect("a run");
        assert_eq!(finished.outcome, Settled::Satisfied);

        let mut broken = family();
        broken.extensions[0].sources[0].1 = "anc(x, y) :- .".into();
        let reason = HornBackend.admits(&broken).expect_err("a syntax error");
        assert!(reason.contains("closure.horn"), "{reason}");
    }
}
