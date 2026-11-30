//! A built-in Horn-clause evaluator with least-fixed-point semantics.
//!
//! This is the object language of a context declared with `logic: horn` and
//! `semantics: least_fixed_point` (the proposal "Formal contexts and embedded
//! object languages" [LEN-0005]). The bodies of `define ... in K { ... }` and
//! `formal ... in K { ... }` are written in it:
//!
//! ```text
//! ancestor(x, y) :- parent(x, y).
//! ancestor(x, z) :- parent(x, y), ancestor(y, z).
//! ```
//!
//! The evaluator knows nothing about ontologies or contexts. The caller
//! passes the body text, the set of names that are constants, and the facts
//! the context accepts as premises. The one place that knows a context is
//! [`HornBackend`], which builds a program from the inputs of a run and
//! settles a `prove` obligation with it.
//!
//! * [`parse_program`] reads clauses, [`parse_query`] reads one ground atom.
//! * [`evaluate`] computes the least model of a [`Program`] bottom-up.
//! * [`prove`] answers a ground query with a [`Derivation`] down to the given
//!   facts, or with [`Outcome::NotDerived`].
//!
//! Everything is deterministic: the same input gives byte-identical
//! [`Display`](std::fmt::Display) and JSON output.
//!
//! ```
//! use std::collections::BTreeSet;
//! use len::horn::{parse_program, parse_query, prove, Atom, Outcome, Program, Term};
//!
//! let constants: BTreeSet<String> =
//!     ["Alice", "Bob", "Carol"].iter().map(|s| s.to_string()).collect();
//! let clauses = parse_program(
//!     "ancestor(x, y) :- parent(x, y).\n\
//!      ancestor(x, z) :- parent(x, y), ancestor(y, z).",
//!     &constants,
//! )
//! .unwrap();
//! let fact = |a: &str, b: &str| {
//!     Atom::new("parent", vec![Term::Const(a.into()), Term::Const(b.into())])
//! };
//! let program = Program {
//!     clauses,
//!     facts: vec![fact("Alice", "Bob"), fact("Bob", "Carol")],
//! };
//! let query = parse_query("ancestor(Alice, Carol).", &constants).unwrap();
//! assert!(matches!(prove(&program, &query), Outcome::Proved(_)));
//! ```

mod backend;
mod eval;
mod output;
mod parse;

use std::fmt;

pub use backend::HornBackend;
pub use eval::{evaluate, prove, Derivation, Justification, Model, ModelFact, Origin, Outcome};
pub use parse::{parse_program, parse_query, ParseError, ParseErrorKind};

/// An argument of an atom.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Term {
    /// A name from the set of constants the caller passed to the parser.
    Const(String),
    /// Any other identifier.
    Var(String),
}

impl Term {
    /// The name of the constant or of the variable.
    pub fn name(&self) -> &str {
        match self {
            Term::Const(name) | Term::Var(name) => name,
        }
    }
}

/// A relation applied to arguments: `parent(Alice, Bob)`.
///
/// Atoms order by relation name, then by arguments; a [`Model`] is stored in
/// that order.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Atom {
    /// The relation name; it may be dotted (`family.parent`).
    pub relation: String,
    pub args: Vec<Term>,
}

impl Atom {
    pub fn new(relation: impl Into<String>, args: Vec<Term>) -> Self {
        Atom {
            relation: relation.into(),
            args,
        }
    }

    /// True when no argument is a variable.
    pub fn is_ground(&self) -> bool {
        self.args.iter().all(|arg| matches!(arg, Term::Const(_)))
    }
}

/// `head :- body.`; a clause with an empty body is a fact written in the
/// program text (`head.`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Clause {
    pub head: Atom,
    pub body: Vec<Atom>,
}

impl Clause {
    /// True when every variable of the head occurs in the body, so that every
    /// instance the evaluator finds has a ground head.
    pub fn is_range_restricted(&self) -> bool {
        self.head.args.iter().all(|arg| match arg {
            Term::Const(_) => true,
            Term::Var(_) => self.body.iter().any(|atom| atom.args.contains(arg)),
        })
    }
}

/// What [`evaluate`] and [`prove`] work on.
///
/// `clauses` usually come from [`parse_program`]; a clause is identified by
/// its index in this vector. `facts` are the ground atoms given as premises,
/// for example the ontology facts a context selects.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Program {
    pub clauses: Vec<Clause>,
    pub facts: Vec<Atom>,
}

impl fmt::Display for Term {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl fmt::Display for Atom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.relation)?;
        if self.args.is_empty() {
            return Ok(());
        }
        f.write_str("(")?;
        for (i, arg) in self.args.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{arg}")?;
        }
        f.write_str(")")
    }
}

impl fmt::Display for Clause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.head)?;
        for (i, atom) in self.body.iter().enumerate() {
            f.write_str(if i == 0 { " :- " } else { ", " })?;
            write!(f, "{atom}")?;
        }
        f.write_str(".")
    }
}

#[cfg(test)]
mod tests;
