//! Horn execution for selected typed rules and native representations.
//! Only explicit premises are supplied; a goal requests derivability and its
//! outcome never implicitly asserts a truth judgment.

use std::collections::BTreeSet;

use crate::core::backend::{Artifact, Backend, Finished, Inputs, Outcome as Settled};
use crate::core::Body;

use crate::horn::{
    parse_program, parse_query, prove, Atom, Derivation, Justification, Outcome, Program, Term,
};

/// The built-in backend for `logic: horn` under least-fixed-point semantics.
pub struct HornBackend;

/// The semantics the evaluator has. It is the default of `horn`.
const SEMANTICS: &str = "least_fixed_point";

impl Backend for HornBackend {
    fn name(&self) -> &'static str {
        "horn"
    }

    fn version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    fn accepts(&self, field: &str, language: &str) -> bool {
        matches!(field, "logic" | "foundation") && language == "horn"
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

/// The program of a context and the query of a claim: the selected facts,
/// the `define` bodies as clauses, and the native query as one ground atom.
fn program(inputs: &Inputs) -> Result<(Program, Atom), String> {
    if let Some(semantics) = inputs.semantics.as_deref().filter(|s| *s != SEMANTICS) {
        return Err(format!(
            "the `horn` backend has `{SEMANTICS}` semantics, not `{semantics}`"
        ));
    }
    if !inputs.assumptions.is_empty() {
        return Err("the `horn` backend does not read `assume` yet".to_string());
    }
    let constants: BTreeSet<String> = inputs.constants.iter().cloned().collect();
    let mut clauses = Vec::new();
    for (symbol, params, body) in &inputs.definitions {
        let Body::Text(body) = body else {
            return Err(format!(
                "native program `{symbol}` is an external artifact, which `horn` does not read"
            ));
        };
        if !params.is_empty() {
            return Err(format!(
                "native program `{symbol}` takes a schematic parameter"
            ));
        }
        let parsed = parse_program(&body.text, &constants).map_err(|errors| {
            let first = &errors[0];
            format!(
                "native program `{symbol}` is not a Horn program: {} (line {}, column {} of the body)",
                first.message, first.line, first.column
            )
        })?;
        clauses.extend(parsed);
    }
    for rule in &inputs.rules {
        let typed = |atom: &crate::core::Atom| {
            Atom::new(
                atom.relation.clone(),
                atom.args
                    .iter()
                    .map(|arg| {
                        if rule.params.iter().any(|(name, _)| name == arg) {
                            Term::Var(arg.clone())
                        } else {
                            Term::Const(arg.clone())
                        }
                    })
                    .collect(),
            )
        };
        clauses.push(crate::horn::Clause {
            head: typed(&rule.head),
            body: rule.body.iter().map(typed).collect(),
        });
    }
    let query = if let Some(atoms) = &inputs.query {
        if atoms.len() == 1 {
            Atom::new(
                atoms[0].relation.clone(),
                atoms[0].args.iter().cloned().map(Term::Const).collect(),
            )
        } else {
            let query = Atom::new("$len.goal", Vec::new());
            clauses.push(crate::horn::Clause {
                head: query.clone(),
                body: atoms
                    .iter()
                    .map(|a| {
                        Atom::new(
                            a.relation.clone(),
                            a.args.iter().cloned().map(Term::Const).collect(),
                        )
                    })
                    .collect(),
            });
            query
        }
    } else {
        let Body::Text(formal) = &inputs.formal else {
            return Err(
                "the native query is an external artifact, which `horn` does not read".to_string(),
            );
        };
        parse_query(&formal.text, &constants).map_err(|error| {
            if error.is_not_runnable() {
                format!(
                    "the native query is not one ground atom, which is what `horn` answers: {}",
                    error.message
                )
            } else {
                format!(
                    "the native query is not a Horn query: {} (line {}, column {} of the body)",
                    error.message, error.line, error.column
                )
            }
        })?
    };
    let facts = inputs
        .facts
        .iter()
        .map(|fact| {
            let args = fact.args.iter().cloned().map(Term::Const).collect();
            Atom::new(fact.relation.clone(), args)
        })
        .collect();
    Ok((Program { clauses, facts }, query))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Verbatim;

    fn text(text: &str) -> Body {
        Body::Text(Verbatim {
            text: text.to_string(),
            ..Verbatim::default()
        })
    }

    fn atom(relation: &str, args: &[&str]) -> crate::core::Atom {
        crate::core::Atom {
            relation: relation.to_string(),
            args: args.iter().map(ToString::to_string).collect(),
        }
    }

    /// The inputs of `prove AliceAncestorOfCarol in Family`.
    fn family() -> Inputs {
        Inputs {
            module: "family".into(),
            verb: "prove".into(),
            goal: "AliceAncestorOfCarol".into(),
            resolver: "Family".into(),
            context: "Family".into(),
            requested: vec![atom("ancestor", &["Alice", "Carol"])],
            language: ("logic".into(), "horn".into()),
            truth: Some("boolean".into()),
            semantics: Some("least_fixed_point".into()),
            uses: vec!["Person".into(), "ancestor".into(), "parent".into()],
            assumptions: Vec::new(),
            fields: Vec::new(),
            constants: vec!["Alice".into(), "Bob".into(), "Carol".into()],
            facts: vec![
                atom("parent", &["Alice", "Bob"]),
                atom("parent", &["Bob", "Carol"]),
            ],
            definitions: vec![(
                "ancestor".into(),
                Vec::new(),
                text(
                    "ancestor(x, y) :- parent(x, y).\n\
                     ancestor(x, z) :- parent(x, y), ancestor(y, z).",
                ),
            )],
            rules: Vec::new(),
            query: None,
            formal: text("ancestor(Alice, Carol)."),
        }
    }

    #[test]
    fn a_claim_is_proved_from_the_facts_and_the_definition() {
        let finished = HornBackend.run(&family()).expect("a run");
        assert_eq!(finished.outcome, Settled::Satisfied);
        assert_eq!(finished.summary, "proved in 2 clause steps");
        assert_eq!(finished.artifact.kind, "derivation");
        let proof = String::from_utf8(finished.artifact.bytes).expect("text");
        assert!(proof.starts_with("{\"outcome\":\"proved\""), "{proof}");
        // The same inputs give the same artifact, byte for byte.
        let again = HornBackend.run(&family()).expect("a run");
        assert_eq!(proof.as_bytes(), again.artifact.bytes);
    }

    #[test]
    fn without_premises_the_obligation_stays_open() {
        let mut bare = family();
        bare.facts.clear();
        bare.definitions.clear();
        let finished = HornBackend.run(&bare).expect("a run");
        assert_eq!(finished.outcome, Settled::Unsatisfied);
        assert_eq!(finished.artifact.kind, "model");
        assert_eq!(finished.summary, "not derived; the least model has 0 atoms");
    }

    #[test]
    fn what_the_evaluator_cannot_answer_is_not_admitted() {
        assert!(HornBackend.accepts("logic", "horn"));
        assert!(!HornBackend.accepts("logic", "fol"));
        assert!(!HornBackend.accepts("code", "horn"));
        assert_eq!(HornBackend.admits(&family()), Ok(()));

        let mut clause = family();
        clause.formal = text("ancestor(x, z) :- ancestor(x, y), ancestor(y, z).");
        let reason = HornBackend.admits(&clause).expect_err("a clause");
        assert!(reason.contains("not one ground atom"), "{reason}");

        let mut stable = family();
        stable.semantics = Some("stable_model".into());
        assert!(HornBackend.admits(&stable).is_err());

        let mut assumed = family();
        assumed.assumptions.push("parent(Alice, Carol).".into());
        assert!(HornBackend.admits(&assumed).is_err());

        let mut broken = family();
        broken.definitions[0].2 = text("ancestor(x, y) :- .");
        let reason = HornBackend.admits(&broken).expect_err("a syntax error");
        assert!(reason.contains("native program `ancestor`"), "{reason}");
    }
}
