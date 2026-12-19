//! The elaborated program: the declarations and canonical atoms of the
//! ontology level, plus the compound propositions and requests of L1.

pub mod backend;
pub mod digest;
pub mod resolution;

use std::fmt;

pub use crate::syntax::{Diagnostic, Level, Pos, Severity};

/// The type of a parameter or of an argument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Type {
    Named(String),
    /// Identity of a named claim declaration, not its truth or an instance.
    ClaimRef,
    /// Identity of a rule declaration, not its application.
    RuleRef,
    /// Identity of a type declaration, without a universe or subtype relation.
    TypeRef,
    GoalRef,
    RelationRef,
    /// Identity of a form declaration, not a use of its notation.
    FormRef,
    String,
    Integer,
    Boolean,
    /// A proposition written in place, as an argument. It has no identity of
    /// its own, unlike a `ClaimRef` (LEN-0019).
    Prop,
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
            Type::RuleRef => f.write_str("RuleRef"),
            Type::TypeRef => f.write_str("TypeRef"),
            Type::GoalRef => f.write_str("GoalRef"),
            Type::RelationRef => f.write_str("RelationRef"),
            Type::FormRef => f.write_str("FormRef"),
            Type::String => f.write_str("String"),
            Type::Integer => f.write_str("Integer"),
            Type::Boolean => f.write_str("Boolean"),
            Type::Prop => f.write_str("Prop"),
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

/// What a form is notation for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormKind {
    /// A relation applied: the form spells an atom.
    Relation,
    /// A function applied: the form spells a term (LEN-0019).
    Function,
    /// A proposition a module names: the form spells its expansion
    /// (LEN-0019).
    Composite,
}

/// A named notation. Its pattern, its captures and an expansion: a relation
/// applied, a function applied, or the body of a composite form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    /// The identity of what the form applies: a relation, a function, or
    /// the composite form itself.
    pub relation: String,
    pub name: String,
    pub pattern: Vec<Piece>,
    /// The row patterns of a scoped form, outermost first. Each but the last
    /// is the header of the level below it. Empty when the form has no
    /// scope.
    pub scope: Vec<Vec<Piece>>,
    pub private: bool,
    pub kind: FormKind,
}

fn shape_of(pieces: &[Piece]) -> Vec<Option<&str>> {
    pieces
        .iter()
        .map(|piece| match piece {
            Piece::Param(_) => None,
            Piece::Word(word) => Some(word.as_str()),
        })
        .collect()
}

impl Form {
    /// `relation.form`, the identity of the form: what a diagnostic names
    /// and what a place of type `FormRef` holds. A composite form has one
    /// name.
    pub fn qualified(&self) -> String {
        match self.kind {
            FormKind::Composite => self.relation.clone(),
            _ => format!("{}.{}", self.relation, self.name),
        }
    }

    /// Whether the form spells a term. Terms and propositions are read in
    /// different places, so a pattern may be used once for each.
    pub fn spells_term(&self) -> bool {
        self.kind == FormKind::Function
    }

    pub fn scope_shape(&self) -> Vec<Vec<Option<&str>>> {
        self.scope.iter().map(|row| shape_of(row)).collect()
    }

    /// The pattern with parameters as slots, for comparing two forms.
    pub fn shape(&self) -> Vec<Option<&str>> {
        shape_of(&self.pattern)
    }

    /// The pattern as written, with parameter names in the slots.
    pub fn text(&self, params: &[(String, Type)]) -> String {
        let render = |pieces: &[Piece]| {
            pieces
                .iter()
                .map(|piece| match piece {
                    Piece::Param(index) => params[*index].0.as_str(),
                    Piece::Word(word) => word.as_str(),
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut text = render(&self.pattern);
        for row in &self.scope {
            text.push_str(&format!(" {{ {}", render(row)));
        }
        for _ in &self.scope {
            text.push_str(" }");
        }
        text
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
        form.text(&self.params)
    }
}

/// An argument of a proposition: a bound variable, a declaration's
/// identity, a function applied to arguments (L1), or a proposition written
/// in place at a `Prop` parameter (LEN-0019).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Term {
    Var(String),
    Const(String),
    Apply(String, Vec<Term>),
    Prop(Box<Prop>),
}

impl fmt::Display for Term {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Term::Var(name) | Term::Const(name) => f.write_str(name),
            Term::Apply(function, args) => write!(f, "{function}({})", join(args)),
            Term::Prop(prop) => write!(f, "{prop}"),
        }
    }
}

/// A relation applied to terms in signature order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Application {
    pub relation: String,
    pub args: Vec<Term>,
}

impl Application {
    /// The application as an L0 atom, when every argument is a name.
    pub fn atom(&self) -> Option<Atom> {
        let args = self
            .args
            .iter()
            .map(|term| match term {
                Term::Var(name) | Term::Const(name) => Some(name.clone()),
                Term::Apply(..) | Term::Prop(_) => None,
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Atom {
            relation: self.relation.clone(),
            args,
        })
    }
}

impl From<&Atom> for Application {
    /// Reads an atom whose arguments are all identities.
    fn from(atom: &Atom) -> Self {
        Application {
            relation: atom.relation.clone(),
            args: atom.args.iter().cloned().map(Term::Const).collect(),
        }
    }
}

impl fmt::Display for Application {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}({})", self.relation, join(&self.args))
    }
}

/// The relations of the bundled `std.logic` that the six reserved words of
/// propositions denote (LEN-0019). The parser reads the words; these are
/// their identities, which a module cannot rebind.
pub mod logic {
    pub const NEGATION: &str = "std.logic.negation";
    pub const CONJUNCTION: &str = "std.logic.conjunction";
    pub const DISJUNCTION: &str = "std.logic.disjunction";
    pub const IMPLICATION: &str = "std.logic.implication";
    pub const UNIVERSAL: &str = "std.logic.universal";
    pub const EXISTENTIAL: &str = "std.logic.existential";

    /// Whether an identity is one of the six operators.
    pub fn is(relation: &str) -> bool {
        [
            NEGATION,
            CONJUNCTION,
            DISJUNCTION,
            IMPLICATION,
            UNIVERSAL,
            EXISTENTIAL,
        ]
        .contains(&relation)
    }
}

/// A proposition over the vocabulary. A fact is one atom; rules and claims
/// compose atoms. A proposition names its question; it asserts nothing and
/// selects no method.
///
/// It has three shapes of its own and no shape per connective (LEN-0019): a
/// relation applied to arguments, a name, and a binder. `not p` is
/// `std.logic.negation` applied to `p`, and `forall x: T { p }` is
/// `std.logic.universal` applied to a binder of `x: T` over `p`. Read one
/// with [`Prop::shape`] and build one with the constructors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Prop {
    /// A relation applied to arguments in signature order.
    Atom(Application),
    /// A variable that stands for a proposition: a parameter of type `Prop`.
    Var(String),
    /// Typed variables bound over a body. It occurs as the argument of an
    /// operator that quantifies.
    Bind(Vec<(String, Type)>, Box<Prop>),
}

/// How a proposition reads: one of the six operators of `std.logic` applied
/// as the grammar applies it, or anything else as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape<'a> {
    /// Any other relation applied, whether to terms or to propositions.
    Atom(&'a Application),
    Var(&'a str),
    Not(&'a Prop),
    And(Vec<&'a Prop>),
    Or(Vec<&'a Prop>),
    Implies(&'a Prop, &'a Prop),
    Forall(&'a [(String, Type)], &'a Prop),
    Exists(&'a [(String, Type)], &'a Prop),
    /// A binder that no operator is applied to.
    Binder(&'a [(String, Type)], &'a Prop),
}

impl Prop {
    fn operator(relation: &str, args: Vec<Prop>) -> Prop {
        Prop::Atom(Application {
            relation: relation.to_string(),
            args: args.into_iter().map(|p| Term::Prop(Box::new(p))).collect(),
        })
    }

    #[allow(clippy::should_implement_trait)]
    pub fn not(inner: Prop) -> Prop {
        Prop::operator(logic::NEGATION, vec![inner])
    }

    /// The conjunction of the members, in the order given.
    pub fn and(parts: Vec<Prop>) -> Prop {
        Prop::operator(logic::CONJUNCTION, parts)
    }

    pub fn or(parts: Vec<Prop>) -> Prop {
        Prop::operator(logic::DISJUNCTION, parts)
    }

    pub fn implies(premise: Prop, conclusion: Prop) -> Prop {
        Prop::operator(logic::IMPLICATION, vec![premise, conclusion])
    }

    pub fn forall(vars: Vec<(String, Type)>, body: Prop) -> Prop {
        Prop::operator(logic::UNIVERSAL, vec![Prop::Bind(vars, Box::new(body))])
    }

    pub fn exists(vars: Vec<(String, Type)>, body: Prop) -> Prop {
        Prop::operator(logic::EXISTENTIAL, vec![Prop::Bind(vars, Box::new(body))])
    }

    /// The proposition as a reader of the six operators sees it.
    pub fn shape(&self) -> Shape<'_> {
        let app = match self {
            Prop::Atom(app) => app,
            Prop::Var(name) => return Shape::Var(name),
            Prop::Bind(vars, body) => return Shape::Binder(vars, body),
        };
        let props: Option<Vec<&Prop>> = app
            .args
            .iter()
            .map(|arg| match arg {
                Term::Prop(prop) => Some(prop.as_ref()),
                _ => None,
            })
            .collect();
        let Some(props) = props.filter(|_| logic::is(&app.relation)) else {
            return Shape::Atom(app);
        };
        match (app.relation.as_str(), props.as_slice()) {
            (logic::NEGATION, [inner]) => Shape::Not(inner),
            (logic::CONJUNCTION, _) => Shape::And(props),
            (logic::DISJUNCTION, _) => Shape::Or(props),
            (logic::IMPLICATION, [premise, conclusion]) => Shape::Implies(premise, conclusion),
            (logic::UNIVERSAL, [Prop::Bind(vars, body)]) => Shape::Forall(vars, body),
            (logic::EXISTENTIAL, [Prop::Bind(vars, body)]) => Shape::Exists(vars, body),
            _ => Shape::Atom(app),
        }
    }

    /// Every relation the proposition applies, in order of first use. The
    /// six operators are structure and are not among them.
    pub fn relations(&self) -> Vec<String> {
        let mut found = Vec::new();
        self.visit(&mut |app| {
            if !found.contains(&app.relation) {
                found.push(app.relation.clone());
            }
        });
        found
    }

    /// Calls `f` on every application of a relation other than the six
    /// operators, left to right, propositions written as arguments included.
    pub fn visit(&self, f: &mut dyn FnMut(&Application)) {
        match self {
            Prop::Atom(app) => {
                if !logic::is(&app.relation) {
                    f(app);
                }
                for arg in &app.args {
                    if let Term::Prop(prop) = arg {
                        prop.visit(f);
                    }
                }
            }
            Prop::Var(_) => {}
            Prop::Bind(_, body) => body.visit(f),
        }
    }

    /// The atoms of a conjunction of atoms over names and variables.
    pub fn atoms(&self) -> Option<Vec<Atom>> {
        match self.shape() {
            Shape::Atom(app) => app.atom().map(|atom| vec![atom]),
            Shape::And(parts) => {
                let mut atoms = Vec::new();
                for part in parts {
                    atoms.extend(part.atoms()?);
                }
                Some(atoms)
            }
            _ => None,
        }
    }

    /// The ground atoms of a conjunction of ground atoms, which is what a
    /// finite relational resolver answers.
    pub fn ground_atoms(&self) -> Option<Vec<Atom>> {
        match self.shape() {
            Shape::Atom(app) => {
                let atom = app.atom()?;
                app.args
                    .iter()
                    .all(|t| matches!(t, Term::Const(_)))
                    .then(|| vec![atom])
            }
            Shape::And(parts) => {
                let mut atoms = Vec::new();
                for part in parts {
                    atoms.extend(part.ground_atoms()?);
                }
                Some(atoms)
            }
            _ => None,
        }
    }

    /// The proposition as an importer names it: every identity declared in
    /// the module at `path` gains that path; bound variables do not.
    pub fn qualified(&self, path: &str) -> Prop {
        fn id(path: &str, name: &str) -> String {
            if name.contains('.') {
                name.to_string()
            } else {
                format!("{path}.{name}")
            }
        }
        fn ty(path: &str, t: &Type) -> Type {
            match t {
                Type::Named(name) => Type::Named(id(path, name)),
                Type::Rel(args) => Type::Rel(args.iter().map(|a| ty(path, a)).collect()),
                Type::Fn(args, result) => Type::Fn(
                    args.iter().map(|a| ty(path, a)).collect(),
                    Box::new(ty(path, result)),
                ),
                other => other.clone(),
            }
        }
        fn term(path: &str, t: &Term) -> Term {
            match t {
                Term::Var(name) => Term::Var(name.clone()),
                Term::Const(name) => Term::Const(id(path, name)),
                Term::Apply(f, args) => {
                    Term::Apply(id(path, f), args.iter().map(|a| term(path, a)).collect())
                }
                Term::Prop(prop) => Term::Prop(Box::new(prop.qualified(path))),
            }
        }
        match self {
            Prop::Atom(app) => Prop::Atom(Application {
                relation: id(path, &app.relation),
                args: app.args.iter().map(|a| term(path, a)).collect(),
            }),
            Prop::Var(name) => Prop::Var(name.clone()),
            Prop::Bind(vars, body) => Prop::Bind(
                vars.iter().map(|(n, t)| (n.clone(), ty(path, t))).collect(),
                Box::new(body.qualified(path)),
            ),
        }
    }

    /// The proposition with terms in place of variables: the expansion of a
    /// composite form for its arguments. A variable the body binds is
    /// renamed when an argument mentions one of the same name.
    pub fn substitute(&self, map: &std::collections::BTreeMap<String, Term>) -> Prop {
        fn names_of_term(term: &Term, out: &mut Vec<String>) {
            match term {
                Term::Var(name) => out.push(name.clone()),
                Term::Const(_) => {}
                Term::Apply(_, args) => args.iter().for_each(|a| names_of_term(a, out)),
                Term::Prop(prop) => names(prop, out),
            }
        }
        fn names(prop: &Prop, out: &mut Vec<String>) {
            match prop {
                Prop::Atom(app) => app.args.iter().for_each(|a| names_of_term(a, out)),
                Prop::Var(name) => out.push(name.clone()),
                Prop::Bind(vars, body) => {
                    out.extend(vars.iter().map(|(name, _)| name.clone()));
                    names(body, out);
                }
            }
        }
        fn term(t: &Term, map: &std::collections::BTreeMap<String, Term>) -> Term {
            match t {
                Term::Var(name) => map.get(name).cloned().unwrap_or_else(|| t.clone()),
                Term::Const(_) => t.clone(),
                Term::Apply(f, args) => {
                    Term::Apply(f.clone(), args.iter().map(|a| term(a, map)).collect())
                }
                Term::Prop(prop) => Term::Prop(Box::new(prop.substitute(map))),
            }
        }
        match self {
            Prop::Atom(app) => Prop::Atom(Application {
                relation: app.relation.clone(),
                args: app.args.iter().map(|a| term(a, map)).collect(),
            }),
            Prop::Var(name) => match map.get(name) {
                Some(Term::Prop(prop)) => prop.as_ref().clone(),
                Some(Term::Var(other)) => Prop::Var(other.clone()),
                _ => self.clone(),
            },
            Prop::Bind(vars, body) => {
                let mut inner = map.clone();
                for (name, _) in vars {
                    inner.remove(name);
                }
                let mut taken = Vec::new();
                inner.values().for_each(|t| names_of_term(t, &mut taken));
                let arriving = taken.clone();
                names(body, &mut taken);
                let mut bound = Vec::new();
                for (name, ty) in vars {
                    if !arriving.contains(name) {
                        bound.push((name.clone(), ty.clone()));
                        continue;
                    }
                    let mut index = 1;
                    let mut fresh = format!("{name}_{index}");
                    while taken.contains(&fresh) {
                        index += 1;
                        fresh = format!("{name}_{index}");
                    }
                    taken.push(fresh.clone());
                    inner.insert(name.clone(), Term::Var(fresh.clone()));
                    bound.push((fresh, ty.clone()));
                }
                Prop::Bind(bound, Box::new(body.substitute(&inner)))
            }
        }
    }

    /// Whether a function is applied anywhere in the proposition.
    pub fn applies_function(&self) -> bool {
        let mut found = false;
        self.visit(&mut |app| {
            found |= app.args.iter().any(|t| matches!(t, Term::Apply(..)));
        });
        found
    }

    /// Whether a proposition is written as an argument of a relation other
    /// than the six operators, or a variable stands for one.
    pub fn mentions_proposition(&self) -> bool {
        match self {
            Prop::Atom(app) => {
                let operator = logic::is(&app.relation);
                app.args.iter().any(|arg| match arg {
                    Term::Prop(prop) => !operator || prop.mentions_proposition(),
                    _ => false,
                })
            }
            Prop::Var(_) => true,
            Prop::Bind(_, body) => body.mentions_proposition(),
        }
    }

    /// The proposition under its leading universal quantifiers, with the
    /// variables they bind, outermost first.
    pub fn under_universals(&self) -> (Vec<(String, Type)>, &Prop) {
        let mut vars = Vec::new();
        let mut body = self;
        while let Shape::Forall(bound, inner) = body.shape() {
            vars.extend(bound.iter().cloned());
            body = inner;
        }
        (vars, body)
    }

    /// The universal closure over the given parameters.
    pub fn closed(self, params: &[(String, Type)]) -> Prop {
        if params.is_empty() {
            self
        } else {
            Prop::forall(params.to_vec(), self)
        }
    }
}

impl fmt::Display for Prop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fn binders(vars: &[(String, Type)]) -> String {
            vars.iter()
                .map(|(name, ty)| format!("{name}: {ty}"))
                .collect::<Vec<_>>()
                .join(", ")
        }
        fn part(prop: &Prop) -> String {
            match prop.shape() {
                Shape::And(_) | Shape::Or(_) | Shape::Implies(..) => format!("({prop})"),
                _ => prop.to_string(),
            }
        }
        fn joined(parts: &[&Prop], word: &str) -> String {
            parts.iter().map(|p| part(p)).collect::<Vec<_>>().join(word)
        }
        match self.shape() {
            Shape::Atom(app) => write!(f, "{app}"),
            Shape::Var(name) => f.write_str(name),
            Shape::Not(inner) => write!(f, "not {}", part(inner)),
            Shape::And(parts) => f.write_str(&joined(&parts, " and ")),
            Shape::Or(parts) => f.write_str(&joined(&parts, " or ")),
            Shape::Implies(a, b) => write!(f, "{} implies {}", part(a), part(b)),
            Shape::Forall(vars, body) => write!(f, "forall {} {{ {body} }}", binders(vars)),
            Shape::Exists(vars, body) => write!(f, "exists {} {{ {body} }}", binders(vars)),
            Shape::Binder(vars, body) => write!(f, "{} {{ {body} }}", binders(vars)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub name: String,
    pub params: Vec<(String, Type)>,
    /// The single atom of an atomic claim; `None` for a compound proposition or
    /// a body that did not elaborate.
    pub atom: Option<Atom>,
    /// The body, without the closure over `params`. `None` when it did not
    /// elaborate.
    pub prop: Option<Prop>,
    pub private: bool,
}

impl Claim {
    /// The proposition the claim names: its body, closed over its parameters.
    pub fn proposition(&self) -> Option<Prop> {
        self.prop.clone().map(|p| p.closed(&self.params))
    }
}

/// A declared inference principle (L0). It has its own identity, distinct
/// from a claim that states the same proposition: a rule is not put up for
/// judgment, and declaring it applies it nowhere. A query applies the rules
/// in scope; a resolver applies the ones it selects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub name: String,
    pub params: Vec<(String, Type)>,
    /// The body, without the closure over `params`. `None` when it did not
    /// elaborate.
    pub prop: Option<Prop>,
    pub private: bool,
}

impl Rule {
    /// The proposition the rule states: its body, closed over its parameters.
    pub fn proposition(&self) -> Option<Prop> {
        self.prop.clone().map(|p| p.closed(&self.params))
    }
}

/// A question asked of the facts and rules in scope (L0): a conjunction of
/// atoms over typed variables. It is answered, never judged or recorded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    /// The declared name, or `?1`, `?2`, ... for the anonymous queries of a
    /// module in the order written.
    pub name: String,
    pub line: u32,
    pub params: Vec<(String, Type)>,
    pub atoms: Vec<Atom>,
}

impl Query {
    /// The question as a proposition.
    pub fn proposition(&self) -> Prop {
        let mut atoms: Vec<Prop> = self
            .atoms
            .iter()
            .map(|a| {
                Prop::Atom(Application {
                    relation: a.relation.clone(),
                    args: a
                        .args
                        .iter()
                        .map(|arg| {
                            if self.params.iter().any(|(n, _)| n == arg) {
                                Term::Var(arg.clone())
                            } else {
                                Term::Const(arg.clone())
                            }
                        })
                        .collect(),
                })
            })
            .collect();
        if atoms.len() == 1 {
            atoms.remove(0)
        } else {
            Prop::and(atoms)
        }
    }
}

/// An uninterpreted mapping. Function application is deliberately not an L0 atom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub params: Vec<(String, Type)>,
    pub result: Type,
    /// Notations for applying the function, each of which spells a term
    /// (LEN-0019).
    pub forms: Vec<Form>,
    pub private: bool,
}

/// A composite form (LEN-0019): notation for a proposition over the form's
/// own parameters. Using it is writing its body with the arguments in place;
/// it introduces no relation and has no identity in a proposition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Composite {
    pub name: String,
    pub params: Vec<(String, Type)>,
    pub form: Form,
    /// The expansion, over the parameters as variables. `None` when it did
    /// not elaborate.
    pub body: Option<Prop>,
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
    pub composites: Vec<Composite>,
    pub facts: Vec<Atom>,
    pub claims: Vec<Claim>,
    pub rules: Vec<Rule>,
    pub queries: Vec<Query>,
    pub requests: Vec<Request>,
    /// Doc comments, by the name of the declaration they document.
    pub docs: std::collections::BTreeMap<String, String>,
    /// Checked dependencies retained for resolver object/rule lookup. Imports
    /// do not re-export these names into the source language.
    pub dependencies: Vec<Module>,
}

/// A definite Horn clause read from a proposition of the form
/// `forall xs { p1 and ... implies q }`. It is not syntax: an engine derives
/// it from a rule it applies or from a claim a resolver assumes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clause {
    /// The identity of the declaration it was read from.
    pub name: String,
    pub params: Vec<(String, Type)>,
    pub body: Vec<Atom>,
    pub head: Atom,
}

impl Clause {
    /// The clause a proposition denotes, or why it is not one. `what` says
    /// which kind of declaration `name` is: `rule`, `claim`.
    pub fn from_prop(what: &str, name: &str, prop: &Prop) -> Result<Clause, String> {
        let (params, body) = prop.under_universals();
        let atom = |p: &Prop| match p.shape() {
            Shape::Atom(app) if app.args.iter().any(|t| matches!(t, Term::Prop(_))) => {
                Err(format!(
                    "{what} `{name}` applies `{}` to a proposition, which a Horn clause cannot",
                    app.relation
                ))
            }
            Shape::Atom(app) => app.atom().ok_or_else(|| {
                format!("{what} `{name}` applies a function, which a Horn clause cannot")
            }),
            _ => Err(format!(
                "{what} `{name}` is not a Horn clause: write `forall xs {{ p and q implies r }}`"
            )),
        };
        let (premises, head) = match body.shape() {
            Shape::Implies(premises, head) => {
                let premises = match premises.shape() {
                    Shape::And(parts) => {
                        parts.into_iter().map(atom).collect::<Result<Vec<_>, _>>()?
                    }
                    _ => vec![atom(premises)?],
                };
                (premises, atom(head)?)
            }
            _ => (Vec::new(), atom(body)?),
        };
        if let Some((var, _)) = params
            .iter()
            .find(|(var, _)| !premises.iter().any(|a| a.args.contains(var)))
        {
            return Err(format!(
                "{what} `{name}` is not range-restricted: `{var}` occurs in no premise"
            ));
        }
        Ok(Clause {
            name: name.to_string(),
            params,
            body: premises,
            head,
        })
    }
}

/// A goal after elaboration: the proposition it requests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub name: String,
    /// The unknowns the goal asks its resolver to supply. A goal without
    /// any asks whether its proposition is established.
    pub params: Vec<(String, Type)>,
    /// The requested proposition, with named claims replaced by theirs.
    pub prop: Prop,
    /// The atoms, when the proposition is a conjunction of them over names
    /// and the parameters.
    pub atoms: Vec<Atom>,
    /// The claim requested, when the goal requests exactly one.
    pub claim: Option<String>,
}
