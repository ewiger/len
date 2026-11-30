//! The elaborated program: the declarations and canonical atoms of the
//! ontology level, plus typed relational rules and requests.

pub mod backend;
pub mod digest;
pub mod resolution;

use std::fmt;

pub use crate::syntax::{Body, Diagnostic, Level, Pos, Severity, Verbatim};

/// The type of a parameter or of an argument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Type {
    Named(String),
    /// Identity of a named claim declaration, not its truth or an instance.
    ClaimRef,
    /// Identity of a type declaration, without a universe or subtype relation.
    TypeRef,
    RuleRef,
    GoalRef,
    RelationRef,
    String,
    Integer,
    Boolean,
    /// The type of relations with this signature.
    Rel(Vec<Type>),
    /// A mapping signature; it promises neither an implementation nor a proof.
    Fn(Vec<Type>, Box<Type>),
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Named(name) => f.write_str(name),
            Type::ClaimRef => f.write_str("ClaimRef"),
            Type::TypeRef => f.write_str("TypeRef"),
            Type::RuleRef => f.write_str("RuleRef"),
            Type::GoalRef => f.write_str("GoalRef"),
            Type::RelationRef => f.write_str("RelationRef"),
            Type::String => f.write_str("String"),
            Type::Integer => f.write_str("Integer"),
            Type::Boolean => f.write_str("Boolean"),
            Type::Rel(args) => write!(f, "Rel({})", join(args)),
            Type::Fn(args, result) => write!(f, "Fn({}) -> {result}", join(args)),
        }
    }
}

fn join<T: fmt::Display>(items: &[T]) -> String {
    items
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// A relation applied to arguments in signature order. Every spelling of an
/// atom, canonical or formed, elaborates to one of these.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Atom {
    pub relation: String,
    pub args: Vec<String>,
}

impl fmt::Display for Atom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}({})", self.relation, self.args.join(", "))
    }
}

/// One element of a form's pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    /// The parameter at this index of the relation's signature.
    Param(usize),
    /// A form keyword, local to the form.
    Word(String),
}

/// A named notation for applying a relation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    pub relation: String,
    pub name: String,
    pub pattern: Vec<Piece>,
    pub scope: Option<Vec<Piece>>,
    pub private: bool,
}

impl Form {
    /// `relation.form`, the name a diagnostic uses.
    pub fn qualified(&self) -> String {
        format!("{}.{}", self.relation, self.name)
    }

    pub fn scope_shape(&self) -> Option<Vec<Option<&str>>> {
        self.scope.as_ref().map(|row| {
            row.iter()
                .map(|piece| match piece {
                    Piece::Param(_) => None,
                    Piece::Word(word) => Some(word.as_str()),
                })
                .collect()
        })
    }

    /// The pattern with parameters as slots, for comparing two forms.
    pub fn shape(&self) -> Vec<Option<&str>> {
        self.pattern
            .iter()
            .map(|piece| match piece {
                Piece::Param(_) => None,
                Piece::Word(word) => Some(word.as_str()),
            })
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relation {
    pub name: String,
    pub params: Vec<(String, Type)>,
    pub forms: Vec<Form>,
    pub private: bool,
}

impl Relation {
    pub fn signature(&self) -> Type {
        Type::Rel(self.params.iter().map(|(_, ty)| ty.clone()).collect())
    }

    /// The declaration as written, without its forms.
    pub fn header(&self) -> String {
        let params: Vec<String> = self
            .params
            .iter()
            .map(|(name, ty)| format!("{name}: {ty}"))
            .collect();
        format!("{}({})", self.name, params.join(", "))
    }

    /// A form's pattern as written, with parameter names in the slots.
    pub fn pattern_text(&self, form: &Form) -> String {
        let render = |pieces: &[Piece]| {
            pieces
                .iter()
                .map(|piece| match piece {
                    Piece::Param(index) => self.params[*index].0.as_str(),
                    Piece::Word(word) => word.as_str(),
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let header = render(&form.pattern);
        match &form.scope {
            Some(row) => format!("{header} {{ {} }}", render(row)),
            None => header,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub name: String,
    pub params: Vec<(String, Type)>,
    /// `None` when the body did not elaborate.
    pub atom: Option<Atom>,
    pub private: bool,
}

/// An uninterpreted mapping. Function application is deliberately not an L0 atom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub params: Vec<(String, Type)>,
    pub result: Type,
    pub private: bool,
}

/// Optional contents of a nominal type, shared by inline and configured objects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub fields: Vec<(String, Type)>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Value {
    Ref(String),
    String(String),
    Integer(i64),
    Boolean(bool),
    Record(std::collections::BTreeMap<String, Value>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Object {
    pub name: String,
    pub ty: String,
    pub fields: std::collections::BTreeMap<String, Value>,
}

impl Function {
    pub fn signature(&self) -> Type {
        Type::Fn(
            self.params.iter().map(|(_, ty)| ty.clone()).collect(),
            Box::new(self.result.clone()),
        )
    }
}

/// What a module declares, after elaboration. Imported names are not part of
/// it: a module exports only what it declares.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Module {
    pub path: String,
    pub types: Vec<(String, bool)>,
    pub records: Vec<(String, Record)>,
    /// Each constant with its type and whether it is private.
    pub constants: Vec<(String, String, bool)>,
    pub objects: Vec<Object>,
    pub relations: Vec<Relation>,
    pub functions: Vec<Function>,
    pub facts: Vec<Atom>,
    pub claims: Vec<Claim>,
    pub rules: Vec<Rule>,
    pub requests: Vec<Request>,
    /// Checked dependencies retained for resolver object/rule lookup. Imports
    /// do not re-export these names into the source language.
    pub dependencies: Vec<Module>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub name: String,
    pub params: Vec<(String, Type)>,
    pub body: Vec<Atom>,
    pub head: Atom,
    pub private: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub name: String,
    pub atoms: Vec<Atom>,
    pub claim: Option<String>,
}
