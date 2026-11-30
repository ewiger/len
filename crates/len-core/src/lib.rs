//! The elaborated ontology level: declarations and canonical atoms (LEN-0003).

use std::fmt;

pub use len_syntax::{Diagnostic, Level, Pos, Severity};

/// The type of a parameter or of an argument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Type {
    Named(String),
    /// The type of relations with this signature.
    Rel(Vec<Type>),
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Named(name) => f.write_str(name),
            Type::Rel(args) => write!(f, "Rel({})", join(args)),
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
    pub private: bool,
}

impl Form {
    /// `relation.form`, the name a diagnostic uses.
    pub fn qualified(&self) -> String {
        format!("{}.{}", self.relation, self.name)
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
        form.pattern
            .iter()
            .map(|piece| match piece {
                Piece::Param(index) => self.params[*index].0.as_str(),
                Piece::Word(word) => word.as_str(),
            })
            .collect::<Vec<_>>()
            .join(" ")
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

/// What a module declares, after elaboration. Imported names are not part of
/// it: a module exports only what it declares.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Module {
    pub path: String,
    pub types: Vec<(String, bool)>,
    /// Each constant with its type and whether it is private.
    pub constants: Vec<(String, String, bool)>,
    pub relations: Vec<Relation>,
    pub facts: Vec<Atom>,
    pub claims: Vec<Claim>,
    /// The keywords of the formal-level items the module holds, in source
    /// order. They are delimited and not checked yet.
    pub unchecked: Vec<String>,
}
