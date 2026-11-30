//! Plain-text and JSON forms of models, derivations and outcomes.
//!
//! Both forms are functions of the value alone: models are sorted, premises
//! keep the order of the clause body, and JSON keys are written in a fixed
//! order, so the same input always gives the same bytes.

use std::fmt::{self, Write as _};

use crate::horn::{Atom, Derivation, Justification, Model, ModelFact, Origin, Outcome};

impl Derivation {
    /// The derivation as compact JSON. Every step has the same keys, in this
    /// order: `atom` (`relation`, `args`), `by` (`"fact"` or `"clause"`),
    /// `clause_index` and `clause` (both `null` for a fact; the clause is
    /// its text), `premises`.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        self.write_json(&mut out);
        out
    }

    fn write_json(&self, out: &mut String) {
        out.push_str("{\"atom\":");
        atom_json(&self.atom, out);
        match &self.by {
            Justification::Fact => {
                out.push_str(",\"by\":\"fact\",\"clause_index\":null,\"clause\":null");
            }
            Justification::Clause { index, clause } => {
                let _ = write!(
                    out,
                    ",\"by\":\"clause\",\"clause_index\":{index},\"clause\":"
                );
                string_json(&clause.to_string(), out);
            }
        }
        out.push_str(",\"premises\":[");
        for (i, premise) in self.premises.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            premise.write_json(out);
        }
        out.push_str("]}");
    }

    fn write_text(&self, f: &mut fmt::Formatter<'_>, depth: usize) -> fmt::Result {
        if depth > 0 {
            writeln!(f)?;
        }
        write!(f, "{:indent$}{}", "", self.atom, indent = depth * 2)?;
        match &self.by {
            Justification::Fact => f.write_str("  [fact]")?,
            Justification::Clause { index, clause } => write!(f, "  [clause {index}: {clause}]")?,
        }
        self.premises
            .iter()
            .try_for_each(|premise| premise.write_text(f, depth + 1))
    }
}

/// One step per line, premises indented under their conclusion:
///
/// ```text
/// ancestor(Alice, Carol)  [clause 1: ancestor(x, z) :- parent(x, y), ancestor(y, z).]
///   parent(Alice, Bob)  [fact]
///   ancestor(Bob, Carol)  [clause 0: ancestor(x, y) :- parent(x, y).]
///     parent(Bob, Carol)  [fact]
/// ```
///
/// Clause numbers are indices into `Program::clauses`. There is no trailing
/// newline.
impl fmt::Display for Derivation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_text(f, 0)
    }
}

impl Model {
    /// The model as compact JSON: `{"facts":[...]}`, sorted. Every fact has
    /// the same keys, in this order: `atom` (`relation`, `args`), `by`
    /// (`"fact"` or `"clause"`), `clause_index` (`null` for a fact),
    /// `premises` (atoms).
    pub fn to_json(&self) -> String {
        let mut out = String::from("{\"facts\":[");
        for (i, fact) in self.facts.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"atom\":");
            atom_json(&fact.atom, &mut out);
            match &fact.origin {
                Origin::Given => out.push_str(",\"by\":\"fact\",\"clause_index\":null"),
                Origin::Derived { clause, .. } => {
                    let _ = write!(out, ",\"by\":\"clause\",\"clause_index\":{clause}");
                }
            }
            out.push_str(",\"premises\":[");
            for (j, premise) in self.premises_of(fact).enumerate() {
                if j > 0 {
                    out.push(',');
                }
                atom_json(premise, &mut out);
            }
            out.push_str("]}");
        }
        out.push_str("]}");
        out
    }

    fn premises_of<'a>(&'a self, fact: &'a ModelFact) -> impl Iterator<Item = &'a Atom> {
        let premises: &[usize] = match &fact.origin {
            Origin::Given => &[],
            Origin::Derived { premises, .. } => premises,
        };
        premises.iter().map(|&index| &self.facts[index].atom)
    }
}

/// One fact per line, sorted, each with its origin:
///
/// ```text
/// ancestor(Alice, Bob)  [clause 0: parent(Alice, Bob)]
/// parent(Alice, Bob)  [fact]
/// ```
///
/// There is no trailing newline, and an empty model prints nothing.
impl fmt::Display for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, fact) in self.facts.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            write!(f, "{}", fact.atom)?;
            match &fact.origin {
                Origin::Given => f.write_str("  [fact]")?,
                Origin::Derived { clause, .. } => {
                    write!(f, "  [clause {clause}")?;
                    for (j, premise) in self.premises_of(fact).enumerate() {
                        f.write_str(if j == 0 { ": " } else { ", " })?;
                        write!(f, "{premise}")?;
                    }
                    f.write_str("]")?;
                }
            }
        }
        Ok(())
    }
}

impl Outcome {
    /// `{"outcome":"proved","derivation":{...}}` or
    /// `{"outcome":"not_derived","model":{...}}`.
    pub fn to_json(&self) -> String {
        match self {
            Outcome::Proved(derivation) => format!(
                "{{\"outcome\":\"proved\",\"derivation\":{}}}",
                derivation.to_json()
            ),
            Outcome::NotDerived { model } => format!(
                "{{\"outcome\":\"not_derived\",\"model\":{}}}",
                model.to_json()
            ),
        }
    }
}

/// A first line `proved` or `not derived`, then the derivation or the model.
impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Outcome::Proved(derivation) => write!(f, "proved\n{derivation}"),
            Outcome::NotDerived { model } if model.is_empty() => f.write_str("not derived"),
            Outcome::NotDerived { model } => write!(f, "not derived\n{model}"),
        }
    }
}

fn atom_json(atom: &Atom, out: &mut String) {
    out.push_str("{\"relation\":");
    string_json(&atom.relation, out);
    out.push_str(",\"args\":[");
    for (i, arg) in atom.args.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        string_json(arg.name(), out);
    }
    out.push_str("]}");
}

fn string_json(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
