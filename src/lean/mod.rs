//! The `lean` backend: a goal's proposition becomes a Lean theorem through
//! the bindings of the extensions its resolver uses, and Lean checks a proof
//! of it (LEN-0018).
//!
//! Lean knows nothing about LEN. LEN knows the Lean symbol of each
//! declaration from the extension's manifest, and the logical structure of
//! the proposition from the claim. The translation is structural:
//!
//! | LEN | Lean |
//! | --- | --- |
//! | `r(a, b)` | `R a b`, with `R` the binding of `r` |
//! | `f(a)` | `F a` |
//! | `not p`, `p and q`, `p or q`, `p implies q` | `¬p`, `p ∧ q`, `p ∨ q`, `p → q` |
//! | `forall x: T { p }`, `exists x: T { p }` | `∀ (x : T), p`, `∃ (x : T), p` |
//!
//! The selected facts, selected rules and assumed claims become hypotheses of
//! the theorem.
//! The proof comes from an extension: one written for the goal or its
//! claim, or the extension's default tactic. LEN generates the question;
//! the extension supplies the answer; Lean checks it. A proof establishes
//! the proposition under the extension's definitions, not that those
//! definitions are faithful to the ontology.

mod backend;

pub use backend::LeanBackend;

use crate::core::backend::Inputs;
use crate::core::{Prop, Shape, Term, Type};

/// A theorem to check: the generated Lean statement of a goal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theorem {
    /// The theorem's name, inside the namespace `LenGoal`.
    pub name: String,
    /// The Lean modules of the extensions' sources.
    pub imports: Vec<String>,
    /// Each premise as `(name, proposition)`.
    pub hypotheses: Vec<(String, String)>,
    pub proposition: String,
}

/// Words Lean reads as syntax; a LEN name equal to one is quoted.
const KEYWORDS: &[&str] = &[
    "at",
    "by",
    "do",
    "else",
    "end",
    "fun",
    "have",
    "if",
    "import",
    "in",
    "let",
    "match",
    "namespace",
    "open",
    "show",
    "then",
    "theorem",
    "def",
    "from",
    "with",
    "where",
    "Type",
    "Prop",
    "Sort",
    "section",
    "variable",
    "universe",
    "deriving",
    "instance",
    "structure",
    "class",
    "inductive",
    "axiom",
    "example",
    "abbrev",
    "calc",
    "suffices",
    "this",
];

fn ident(name: &str) -> String {
    if KEYWORDS.contains(&name) {
        format!("«{name}»")
    } else {
        name.to_string()
    }
}

/// The Lean module a source file defines: `A/B.lean` is `A.B`.
pub fn module_of(path: &str) -> String {
    path.trim_end_matches(".lean").replace('/', ".")
}

struct Translator<'a> {
    inputs: &'a Inputs,
}

impl Translator<'_> {
    fn bound(&self, kind: &str, id: &str) -> Result<String, String> {
        self.inputs
            .native(kind, id)
            .map(str::to_string)
            .ok_or_else(|| {
                let what = kind.trim_end_matches('s');
                format!(
                    "the {what} `{}` has no Lean binding in the extensions resolver `{}` uses",
                    self.inputs.identity(id),
                    self.inputs.resolver
                )
            })
    }

    fn ty(&self, ty: &Type) -> Result<String, String> {
        match ty {
            Type::Named(id) => self.bound("types", id),
            Type::Integer => Ok("Int".into()),
            Type::Boolean => Ok("Bool".into()),
            Type::String => Ok("String".into()),
            Type::Prop => Ok("Prop".into()),
            other => Err(format!("`{other}` has no Lean translation")),
        }
    }

    fn term(&self, term: &Term) -> Result<String, String> {
        match term {
            Term::Var(name) => Ok(ident(name)),
            Term::Const(id) => self.bound("constants", id),
            Term::Apply(f, args) => {
                let mut out = self.bound("functions", f)?;
                for arg in args {
                    out.push(' ');
                    out.push_str(&self.term(arg)?);
                }
                Ok(format!("({out})"))
            }
            Term::Prop(prop) => self.prop(prop),
        }
    }

    fn binders(&self, vars: &[(String, Type)]) -> Result<String, String> {
        vars.iter()
            .map(|(name, ty)| Ok(format!("({} : {})", ident(name), self.ty(ty)?)))
            .collect::<Result<Vec<_>, String>>()
            .map(|b| b.join(" "))
    }

    fn prop(&self, prop: &Prop) -> Result<String, String> {
        Ok(match prop.shape() {
            Shape::Atom(app) => {
                let mut out = self.bound("relations", &app.relation)?;
                for arg in &app.args {
                    out.push(' ');
                    out.push_str(&self.term(arg)?);
                }
                if app.args.is_empty() {
                    out
                } else {
                    format!("({out})")
                }
            }
            Shape::Var(name) => ident(name),
            Shape::Not(inner) => format!("(¬{})", self.prop(inner)?),
            Shape::And(parts) if parts.is_empty() => "True".into(),
            Shape::Or(parts) if parts.is_empty() => "False".into(),
            shape @ (Shape::And(_) | Shape::Or(_)) => {
                let (parts, op) = match shape {
                    Shape::And(parts) => (parts, " ∧ "),
                    Shape::Or(parts) => (parts, " ∨ "),
                    _ => unreachable!(),
                };
                let parts = parts
                    .into_iter()
                    .map(|p| self.prop(p))
                    .collect::<Result<Vec<_>, _>>()?;
                format!("({})", parts.join(op))
            }
            Shape::Implies(a, b) => format!("({} → {})", self.prop(a)?, self.prop(b)?),
            Shape::Forall(vars, body) => {
                format!("(∀ {}, {})", self.binders(vars)?, self.prop(body)?)
            }
            Shape::Exists(vars, body) => {
                format!("(∃ {}, {})", self.binders(vars)?, self.prop(body)?)
            }
            Shape::Binder(..) => {
                return Err(format!(
                    "`{prop}` binds variables under no operator, which has no Lean translation"
                ))
            }
        })
    }
}

/// Removes the outer parentheses of a translated proposition.
fn bare(text: String) -> String {
    let inner = text
        .strip_prefix('(')
        .and_then(|t| t.strip_suffix(')'))
        .filter(|inner| {
            let mut depth = 0i32;
            inner.chars().all(|c| {
                match c {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                depth >= 0
            })
        });
    inner.map_or(text.clone(), str::to_string)
}

/// The theorem a run checks, or why the goal cannot be stated in Lean.
pub fn theorem(inputs: &Inputs) -> Result<Theorem, String> {
    let t = Translator { inputs };
    let mut hypotheses = Vec::new();
    for (index, fact) in inputs.facts.iter().enumerate() {
        let prop = Prop::Atom(crate::core::Application::from(fact));
        hypotheses.push((format!("fact{}", index + 1), bare(t.prop(&prop)?)));
    }
    for (id, prop) in &inputs.rules {
        let short = id.rsplit('.').next().unwrap_or(id);
        hypotheses.push((format!("rule_{short}"), bare(t.prop(prop)?)));
    }
    for (id, prop) in &inputs.assumed {
        let short = id.rsplit('.').next().unwrap_or(id);
        hypotheses.push((format!("premise_{short}"), bare(t.prop(prop)?)));
    }
    let imports = inputs
        .extensions
        .iter()
        .flat_map(|e| e.sources.iter().map(|(path, _)| module_of(path)))
        .collect();
    Ok(Theorem {
        name: ident(&inputs.goal),
        imports,
        hypotheses,
        proposition: bare(t.prop(&inputs.proposition)?),
    })
}

impl Theorem {
    /// The Lean source that checks `proof`, a tactic script, against the
    /// statement, and prints the axioms the proof depends on.
    pub fn source(&self, proof: &str) -> String {
        let mut out = String::new();
        for import in &self.imports {
            out.push_str(&format!("import {import}\n"));
        }
        out.push_str("\nnamespace LenGoal\n\n");
        out.push_str(&format!("theorem {}", self.name));
        for (name, prop) in &self.hypotheses {
            out.push_str(&format!("\n    ({name} : {prop})"));
        }
        out.push_str(&format!(" :\n    {} := by\n", self.proposition));
        for line in proof.trim_end().lines() {
            out.push_str(&format!("  {line}\n"));
        }
        out.push_str(&format!(
            "\nend LenGoal\n\n#print axioms LenGoal.{}\n",
            self.name
        ));
        out
    }
}
