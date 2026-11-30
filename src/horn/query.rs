//! Answers to the queries of a module (L0).
//!
//! A query is asked of every fact and every rule the module can see. No
//! resolver takes part: selecting among rules is what a resolver does for a
//! goal. An answer is a tuple of names for the query's variables, derived
//! bottom-up; a query without variables has the empty tuple as its one
//! possible answer. An answer is not a judgment and nothing records it.

use crate::core::resolution::{facts_in_scope, rules_in_scope};
use crate::core::{Clause, Module, Query};
use crate::horn::{evaluate, Atom, Program, Term};

/// What the facts and rules in scope answer to one query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answered {
    pub name: String,
    pub line: u32,
    /// The question as written, in canonical form.
    pub question: String,
    pub variables: Vec<String>,
    /// One row per answer, in the order of `variables`, sorted.
    pub answers: Vec<Vec<String>>,
}

impl Answered {
    /// Whether the question is derived at all. Not being derived is never a
    /// refutation: it says what these facts and rules give.
    pub fn holds(&self) -> bool {
        !self.answers.is_empty()
    }
}

/// The relation a query's answers are collected in. `$` cannot be written
/// in LEN, so it collides with nothing declared.
fn collector(index: usize) -> String {
    format!("$len.query.{index}")
}

fn atom(a: &crate::core::Atom, vars: &[String]) -> Atom {
    Atom::new(
        a.relation.clone(),
        a.args
            .iter()
            .map(|arg| {
                if vars.contains(arg) {
                    Term::Var(arg.clone())
                } else {
                    Term::Const(arg.clone())
                }
            })
            .collect(),
    )
}

/// Answers every query of a checked module. A rule in scope that is not a
/// Horn clause is not applied; the elaborator reports it (`LEN-QUERY-002`).
pub fn answer(module: &Module) -> Vec<Answered> {
    if module.queries.is_empty() {
        return Vec::new();
    }
    let mut clauses = Vec::new();
    for (id, prop) in rules_in_scope(module) {
        if let Ok(clause) = Clause::from_prop("rule", &id, &prop) {
            let vars: Vec<String> = clause.params.iter().map(|(n, _)| n.clone()).collect();
            clauses.push(crate::horn::Clause {
                head: atom(&clause.head, &vars),
                body: clause.body.iter().map(|a| atom(a, &vars)).collect(),
            });
        }
    }
    let variables =
        |query: &Query| -> Vec<String> { query.params.iter().map(|(n, _)| n.clone()).collect() };
    for (index, query) in module.queries.iter().enumerate() {
        let vars = variables(query);
        clauses.push(crate::horn::Clause {
            head: Atom::new(
                collector(index),
                vars.iter().cloned().map(Term::Var).collect(),
            ),
            body: query.atoms.iter().map(|a| atom(a, &vars)).collect(),
        });
    }
    let facts = facts_in_scope(module)
        .iter()
        .map(|f| atom(f, &[]))
        .collect();
    let model = evaluate(&Program { clauses, facts });
    module
        .queries
        .iter()
        .enumerate()
        .map(|(index, query)| {
            let relation = collector(index);
            // The model is sorted, so the answers are.
            let answers = model
                .facts()
                .iter()
                .filter(|fact| fact.atom.relation == relation)
                .map(|fact| {
                    fact.atom
                        .args
                        .iter()
                        .map(|arg| arg.name().to_string())
                        .collect()
                })
                .collect();
            Answered {
                name: query.name.clone(),
                line: query.line,
                question: query.proposition().to_string(),
                variables: variables(query),
                answers,
            }
        })
        .collect()
}
