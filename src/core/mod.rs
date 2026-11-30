//! The elaborated program: the declarations and canonical atoms of the
//! ontology level (LEN-0003), and the contexts, meanings and goals of the
//! formal level (LEN-0005, LEN-0006).

pub mod backend;
pub mod digest;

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
    pub contexts: Vec<Context>,
    pub definitions: Vec<Definition>,
    pub formals: Vec<Formal>,
    /// The goals at the top level, each with the goals it holds.
    pub goals: Vec<Goal>,
    /// The keywords of what the module holds and the checker does not read
    /// yet, in source order: formal-level nouns that are only delimited, and
    /// obligations whose verb is not a reserved one.
    pub unchecked: Vec<String>,
}

/// An object language a context can select, and the truth value sets it
/// admits (LEN-0005).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Language {
    /// The context field that selects it: `logic` or `code`.
    pub field: &'static str,
    pub name: &'static str,
    /// The truth value sets it admits. The first is its default.
    pub truths: &'static [&'static str],
    /// Whether a `define` may take a schematic parameter in it.
    pub schematic: bool,
}

/// The object languages known to this build. None has a frontend yet: their
/// bodies are kept as source text.
pub const LANGUAGES: &[Language] = &[
    Language {
        field: "logic",
        name: "fol",
        truths: &["boolean"],
        schematic: false,
    },
    Language {
        field: "logic",
        name: "horn",
        truths: &["boolean"],
        schematic: false,
    },
    Language {
        field: "logic",
        name: "belnap",
        truths: &["four_valued"],
        schematic: true,
    },
    Language {
        field: "logic",
        name: "type_theory",
        truths: &["witnessed"],
        schematic: true,
    },
    Language {
        field: "code",
        name: "rust",
        truths: &["witnessed"],
        schematic: true,
    },
];

/// The context fields that select an object language. `foundation` is another
/// spelling of `logic`.
pub const LANGUAGE_FIELDS: &[&str] = &["logic", "foundation", "code"];

/// The language a context field selects, if the build knows it.
pub fn language(field: &str, name: &str) -> Option<&'static Language> {
    let field = if field == "foundation" {
        "logic"
    } else {
        field
    };
    LANGUAGES
        .iter()
        .find(|language| language.field == field && language.name == name)
}

/// A selection of the facts a context accepts as premises: a relation applied
/// to constants, with `None` for `*`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactPattern {
    pub relation: String,
    pub args: Vec<Option<String>>,
}

impl fmt::Display for FactPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let args: Vec<&str> = self
            .args
            .iter()
            .map(|arg| arg.as_deref().unwrap_or("*"))
            .collect();
        write!(f, "{}({})", self.relation, args.join(", "))
    }
}

/// A context: a language, the names it interprets and its premises.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Context {
    pub name: String,
    /// The field that selects the language, as written, and the language.
    pub language: Option<(String, String)>,
    /// The truth value set: the one stated, or the default of the language.
    pub truth: Option<String>,
    pub semantics: Option<String>,
    /// The ontology names the context interprets.
    pub uses: Vec<String>,
    /// `facts: all`.
    pub all_facts: bool,
    pub facts: Vec<FactPattern>,
    /// The premises written with `assume`, in the context's language.
    pub assumptions: Vec<Verbatim>,
    /// Fields the checker keeps and does not interpret, such as `toolchain`.
    pub fields: Vec<(String, String)>,
}

impl Context {
    /// The language the context selects, if the build knows it.
    pub fn known_language(&self) -> Option<&'static Language> {
        let (field, name) = self.language.as_ref()?;
        language(field, name)
    }
}

/// What a symbol means in a context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    pub symbol: String,
    /// Schematic parameters, as in `define transitive(r) in K`.
    pub params: Vec<String>,
    pub context: String,
    pub body: Body,
}

/// What a claim says in a context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Formal {
    pub claim: String,
    pub context: String,
    pub body: Body,
}

/// A verb of work applied to a target (LEN-0006).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Obligation {
    pub verb: String,
    /// The name the author gave the obligation, if any.
    pub label: Option<String>,
    pub target: String,
    /// The context after `in`.
    pub context: Option<String>,
    /// The other words on the obligation's line, each with its names:
    /// `for`, `against`, `using`.
    pub clauses: Vec<(String, Vec<String>)>,
    /// The lines of the obligation's block, each a key and its text.
    pub constraints: Vec<(String, String)>,
    /// Whether the verb is one the checker reads.
    pub checked: bool,
}

/// A goal: obligations, the goals it holds and the goals it needs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Goal {
    pub name: String,
    /// The identity within the module: the names of the holding goals and
    /// its own, joined by `.`.
    pub path: String,
    /// The paths of the goals that must be met first.
    pub needs: Vec<String>,
    pub constraints: Vec<(String, String)>,
    pub obligations: Vec<Obligation>,
    pub goals: Vec<Goal>,
}
