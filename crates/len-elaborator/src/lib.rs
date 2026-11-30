//! Modules, imports, name resolution, form matching and type checks of the
//! ontology level (LEN-0003), and the checks of contexts, meanings and goals
//! of the formal level. This crate reads no files: the caller supplies
//! imported modules through [`Loader`].

mod formal;

use std::collections::HashMap;

use len_core::{Atom, Claim, Diagnostic, Form, Level, Module, Piece, Pos, Relation, Type};
use len_syntax::{FormDecl, Import, Item, Name, Param, Token, TokenKind, TypeRef};

/// Supplies the source of an imported module.
pub trait Loader {
    /// The source of the module with this dotted path, if it exists.
    fn load(&self, module: &str) -> Option<String>;
}

/// A loader for a module that imports nothing.
pub struct NoImports;

impl Loader for NoImports {
    fn load(&self, _module: &str) -> Option<String> {
        None
    }
}

pub struct Checked {
    pub module: Module,
    pub diagnostics: Vec<Diagnostic>,
}

/// Parses and checks the declarations of one module, named `path` by where
/// its source is. Whether the source states that name is not checked here.
pub fn check(source: &str, path: &str, level: Level, loader: &dyn Loader) -> Checked {
    let mut stack = vec![path.to_string()];
    check_module(source, path, level, loader, &mut stack)
}

/// Parses and checks a `.len` file, which opens with `module <name>`, where
/// the name is the one its path gives (LEN-0016).
pub fn check_file(source: &str, path: &str, level: Level, loader: &dyn Loader) -> Checked {
    let mut checked = check(source, path, level, loader);
    let stated = len_syntax::parse(source, level).0.name;
    match stated {
        None => {
            let first = Pos { line: 1, column: 1 };
            let message = format!("a `.len` file opens with its name: write `module {path}`");
            checked
                .diagnostics
                .push(Diagnostic::error("LEN-MODULE-001", first, message).with("module", path));
        }
        Some(name) if name.text != path => {
            let message = format!(
                "this file states the module `{}`, and its path gives `{path}`",
                name.text
            );
            checked.diagnostics.push(
                Diagnostic::error("LEN-MODULE-002", name.pos, message)
                    .with("declared", name.text)
                    .with("expected", path),
            );
        }
        Some(_) => {}
    }
    sort(&mut checked.diagnostics);
    checked
}

fn sort(diagnostics: &mut [Diagnostic]) {
    diagnostics.sort_by(|a, b| (a.pos, a.rule).cmp(&(b.pos, b.rule)));
}

fn check_module(
    source: &str,
    path: &str,
    level: Level,
    loader: &dyn Loader,
    stack: &mut Vec<String>,
) -> Checked {
    let (syntax, diagnostics) = len_syntax::parse(source, level);
    let mut elaborator = Elaborator {
        module: Module {
            path: path.to_string(),
            ..Module::default()
        },
        diagnostics,
        scope: HashMap::new(),
        forms: Vec::new(),
    };
    elaborator.run(&syntax, level, loader, stack);
    sort(&mut elaborator.diagnostics);
    Checked {
        module: elaborator.module,
        diagnostics: elaborator.diagnostics,
    }
}

/// What a name in scope refers to.
#[derive(Clone, Debug)]
enum Entity {
    Type,
    Const(String),
    Relation(Relation),
    /// A claim with its atom, if the body elaborated.
    Claim(Option<Atom>),
    Context,
    Goal,
}

impl Entity {
    fn kind(&self) -> &'static str {
        match self {
            Entity::Type => "a type",
            Entity::Const(_) => "a constant",
            Entity::Relation(_) => "a relation",
            Entity::Claim(_) => "a claim",
            Entity::Context => "a context",
            Entity::Goal => "a goal",
        }
    }
}

struct Elaborator {
    module: Module,
    diagnostics: Vec<Diagnostic>,
    scope: HashMap<String, Entity>,
    /// Every form usable in this module: its own, and the public forms of the
    /// relations it imports.
    forms: Vec<Form>,
}

impl Elaborator {
    fn error(&mut self, rule: &'static str, pos: Pos, message: String) -> &mut Diagnostic {
        self.diagnostics.push(Diagnostic::error(rule, pos, message));
        self.diagnostics.last_mut().expect("just pushed")
    }

    fn field(&mut self, name: &'static str, value: &str) {
        if let Some(last) = self.diagnostics.last_mut() {
            last.fields.push((name, value.to_string()));
        }
    }

    /// Binds a name, reporting a second declaration of it.
    fn bind(&mut self, name: &Name, entity: Entity) -> bool {
        if let Some(existing) = self.scope.get(&name.text) {
            let message = format!("`{}` is already declared as {}", name.text, existing.kind());
            self.error("LEN-NAME-002", name.pos, message);
            self.field("name", &name.text);
            return false;
        }
        self.scope.insert(name.text.clone(), entity);
        true
    }

    // The ontology level is declarative: the order of declarations means
    // nothing, so each kind is read in its own pass.
    fn run(
        &mut self,
        syntax: &len_syntax::Module,
        level: Level,
        loader: &dyn Loader,
        stack: &mut Vec<String>,
    ) {
        for item in &syntax.items {
            if let Item::Import(import) = item {
                self.import(import, level, loader, stack);
            }
        }
        for item in &syntax.items {
            if let Item::Type { name, private } = item {
                if self.bind(name, Entity::Type) {
                    self.module.types.push((name.text.clone(), *private));
                }
            }
        }
        for item in &syntax.items {
            if let Item::Const { names, ty, private } = item {
                self.constants(names, ty, *private);
            }
        }
        for item in &syntax.items {
            if let Item::Rel {
                name,
                params,
                forms,
                private,
            } = item
            {
                self.relation(name, params, forms, *private);
            }
        }
        for item in &syntax.items {
            match item {
                Item::Fact { pos, atom } => self.fact(*pos, atom),
                Item::Claim {
                    name,
                    params,
                    atoms,
                    private,
                } => {
                    self.claim(name, params, atoms, *private);
                }
                _ => {}
            }
        }
        self.formal_level(syntax);
    }

    fn import(
        &mut self,
        import: &Import,
        level: Level,
        loader: &dyn Loader,
        stack: &mut Vec<String>,
    ) {
        let path = import
            .module
            .iter()
            .map(|n| n.text.as_str())
            .collect::<Vec<_>>()
            .join(".");
        if stack.contains(&path) {
            self.error(
                "LEN-IMPORT-003",
                import.pos,
                format!("module `{path}` imports itself"),
            );
            self.field("module", &path);
            return;
        }
        let Some(source) = loader.load(&path) else {
            self.error(
                "LEN-IMPORT-001",
                import.pos,
                format!("module `{path}` was not found"),
            );
            self.field("module", &path);
            return;
        };
        stack.push(path.clone());
        let imported = check_module(&source, &path, level, loader, stack).module;
        stack.pop();

        let exports = exports_of(&imported);
        match &import.names {
            // `import m` binds the qualified names `m.a`.
            None => {
                for (name, entity) in exports {
                    self.take(&format!("{path}.{name}"), import.pos, entity);
                }
            }
            Some(names) => {
                for (name, alias) in names {
                    let Some((_, entity)) = exports.iter().find(|(n, _)| *n == name.text) else {
                        let message = format!("module `{path}` does not export `{}`", name.text);
                        self.error("LEN-IMPORT-002", name.pos, message);
                        self.field("name", &name.text);
                        continue;
                    };
                    let bound = alias.as_ref().unwrap_or(name);
                    self.take(&bound.text, bound.pos, entity.clone());
                }
            }
        }
    }

    /// Brings an imported entity into scope, with the public forms of a
    /// relation.
    fn take(&mut self, name: &str, pos: Pos, entity: Entity) {
        let bound = Name {
            text: name.to_string(),
            pos,
        };
        let forms = match &entity {
            Entity::Relation(relation) => relation.forms.clone(),
            _ => Vec::new(),
        };
        if !self.bind(&bound, entity) {
            return;
        }
        for form in forms.into_iter().filter(|f| !f.private) {
            let form = Form {
                relation: name.to_string(),
                ..form
            };
            self.add_form(form, pos);
        }
    }

    /// Registers a form unless one with the same pattern is already in scope.
    fn add_form(&mut self, form: Form, pos: Pos) -> bool {
        if let Some(existing) = self.forms.iter().find(|f| f.shape() == form.shape()) {
            let (name, conflicts) = (form.qualified(), existing.qualified());
            let message = format!("form `{name}` has the same pattern as `{conflicts}`");
            self.error("LEN-FORM-002", pos, message);
            self.field("name", &name);
            self.field("conflicts", &conflicts);
            return false;
        }
        self.forms.push(form);
        true
    }

    fn constants(&mut self, names: &[Name], ty: &Name, private: bool) {
        let known = matches!(self.scope.get(&ty.text), Some(Entity::Type));
        if !known {
            self.error(
                "LEN-NAME-001",
                ty.pos,
                format!("`{}` is not a type", ty.text),
            );
            self.field("name", &ty.text);
        }
        for name in names {
            if self.bind(name, Entity::Const(ty.text.clone())) && known {
                self.module
                    .constants
                    .push((name.text.clone(), ty.text.clone(), private));
            }
        }
    }

    fn resolve_type(&mut self, ty: &TypeRef) -> Option<Type> {
        match ty {
            TypeRef::Named(name) => {
                if matches!(self.scope.get(&name.text), Some(Entity::Type)) {
                    Some(Type::Named(name.text.clone()))
                } else {
                    self.error(
                        "LEN-NAME-001",
                        name.pos,
                        format!("`{}` is not a type", name.text),
                    );
                    self.field("name", &name.text);
                    None
                }
            }
            TypeRef::Rel(args, _) => {
                let resolved: Vec<Option<Type>> =
                    args.iter().map(|a| self.resolve_type(a)).collect();
                resolved
                    .into_iter()
                    .collect::<Option<Vec<_>>>()
                    .map(Type::Rel)
            }
        }
    }

    fn params(&mut self, params: &[Param]) -> Option<Vec<(String, Type)>> {
        let mut out = Vec::new();
        let mut complete = true;
        for param in params {
            if out.iter().any(|(name, _)| *name == param.name.text) {
                let message = format!("parameter `{}` is declared twice", param.name.text);
                self.error("LEN-NAME-002", param.name.pos, message);
                self.field("name", &param.name.text);
                complete = false;
                continue;
            }
            match self.resolve_type(&param.ty) {
                Some(ty) => out.push((param.name.text.clone(), ty)),
                None => complete = false,
            }
        }
        complete.then_some(out)
    }

    fn relation(&mut self, name: &Name, params: &[Param], forms: &[FormDecl], private: bool) {
        let Some(params) = self.params(params) else {
            return;
        };
        let mut relation = Relation {
            name: name.text.clone(),
            params,
            forms: Vec::new(),
            private,
        };
        for decl in forms {
            if let Some(form) = self.form(&relation, decl) {
                if self.add_form(form.clone(), decl.pos) {
                    relation.forms.push(form);
                }
            }
        }
        if self.bind(name, Entity::Relation(relation.clone())) {
            self.module.relations.push(relation);
        }
    }

    /// Reads a form's pattern. It must mention every parameter exactly once.
    fn form(&mut self, relation: &Relation, decl: &FormDecl) -> Option<Form> {
        let qualified = format!("{}.{}", relation.name, decl.name.text);
        if relation.forms.iter().any(|f| f.name == decl.name.text) {
            let message = format!("form `{qualified}` is declared twice");
            self.error("LEN-NAME-002", decl.name.pos, message);
            self.field("name", &qualified);
            return None;
        }
        let mut pattern = Vec::new();
        let mut seen = vec![0usize; relation.params.len()];
        for token in &decl.pattern {
            match relation
                .params
                .iter()
                .position(|(name, _)| *name == token.text)
            {
                Some(index) => {
                    seen[index] += 1;
                    pattern.push(Piece::Param(index));
                }
                None => pattern.push(Piece::Word(token.text.clone())),
            }
        }
        let mut complete = true;
        for (index, count) in seen.iter().enumerate() {
            if *count != 1 {
                let parameter = relation.params[index].0.clone();
                let how = if *count == 0 {
                    "does not mention"
                } else {
                    "repeats"
                };
                let message = format!("form `{qualified}` {how} parameter `{parameter}`");
                self.error("LEN-FORM-001", decl.pos, message);
                self.field("name", &qualified);
                self.field("parameter", &parameter);
                complete = false;
            }
        }
        complete.then(|| Form {
            relation: relation.name.clone(),
            name: decl.name.text.clone(),
            pattern,
            private: decl.private,
        })
    }

    fn fact(&mut self, pos: Pos, tokens: &[Token]) {
        let Some(atom) = self.atom(tokens, &[]) else {
            return;
        };
        if self.module.facts.contains(&atom) {
            let text = atom.to_string();
            self.error(
                "LEN-FACT-001",
                pos,
                format!("fact `{text}` is declared twice"),
            );
            self.field("fact", &text);
            return;
        }
        self.module.facts.push(atom);
    }

    fn claim(&mut self, name: &Name, params: &[Param], atoms: &[Vec<Token>], private: bool) {
        let params = self.params(params);
        // A body of several atoms would need a meaning the ontology level
        // does not have, so only the first is read.
        if let Some(second) = atoms.get(1).and_then(|tokens| tokens.first()) {
            let message = format!("the body of claim `{}` must be exactly one atom", name.text);
            self.error("LEN-CLAIM-001", second.pos, message);
            self.field("claim", &name.text);
        }
        if atoms.is_empty() {
            let message = format!("the body of claim `{}` is empty", name.text);
            self.error("LEN-CLAIM-002", name.pos, message);
            self.field("claim", &name.text);
        }
        let atom = match (&params, atoms.first()) {
            (Some(params), Some(tokens)) => self.atom(tokens, params),
            _ => None,
        };
        if self.bind(name, Entity::Claim(atom.clone())) {
            self.module.claims.push(Claim {
                name: name.text.clone(),
                params: params.unwrap_or_default(),
                atom,
                private,
            });
        }
    }

    /// Elaborates the tokens of an atom to its canonical application.
    fn atom(&mut self, tokens: &[Token], params: &[(String, Type)]) -> Option<Atom> {
        let first = tokens.first()?;
        let (relation, args) = match split_canonical(tokens) {
            Some((name, args)) => {
                let Some(Entity::Relation(relation)) = self.scope.get(&name).cloned() else {
                    self.error(
                        "LEN-NAME-001",
                        first.pos,
                        format!("`{name}` is not a relation"),
                    );
                    self.field("name", &name);
                    return None;
                };
                (relation, args)
            }
            None => self.formed(tokens)?,
        };
        if args.len() != relation.params.len() {
            let message = format!(
                "`{}` takes {} arguments, found {}",
                relation.name,
                relation.params.len(),
                args.len()
            );
            self.error("LEN-ATOM-003", first.pos, message);
            self.field("relation", &relation.name);
            return None;
        }
        let mut complete = true;
        let mut names = Vec::new();
        for (arg, (_, expected)) in args.iter().zip(&relation.params) {
            match self.argument(arg, expected, params) {
                Some(name) => names.push(name),
                None => complete = false,
            }
        }
        complete.then(|| Atom {
            relation: relation.name.clone(),
            args: names,
        })
    }

    /// Matches a formed atom against the forms in scope. Exactly one must
    /// match; the arguments come back in signature order.
    fn formed(&mut self, tokens: &[Token]) -> Option<(Relation, Vec<Vec<Token>>)> {
        let first = tokens.first()?;
        let matches: Vec<Form> = self
            .forms
            .iter()
            .filter(|form| {
                form.pattern.len() == tokens.len()
                    && form
                        .pattern
                        .iter()
                        .zip(tokens)
                        .all(|(piece, token)| match piece {
                            Piece::Param(_) => token.kind != TokenKind::Symbol,
                            Piece::Word(word) => {
                                *word == token.text && token.kind != TokenKind::Str
                            }
                        })
            })
            .cloned()
            .collect();
        let text = tokens
            .iter()
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let form = match matches.as_slice() {
            [form] => form,
            [] => {
                self.error(
                    "LEN-ATOM-001",
                    first.pos,
                    format!("`{text}` matches no form in scope"),
                );
                return None;
            }
            several => {
                let candidates = several
                    .iter()
                    .map(Form::qualified)
                    .collect::<Vec<_>>()
                    .join(", ");
                let message = format!("`{text}` matches more than one form: {candidates}");
                self.error("LEN-ATOM-002", first.pos, message);
                self.field("candidates", &candidates);
                return None;
            }
        };
        let Some(Entity::Relation(relation)) = self.scope.get(&form.relation).cloned() else {
            return None;
        };
        let mut args = vec![Vec::new(); relation.params.len()];
        for (piece, token) in form.pattern.iter().zip(tokens) {
            if let Piece::Param(index) = piece {
                args[*index] = vec![token.clone()];
            }
        }
        Some((relation, args))
    }

    /// Checks one argument against its parameter's type and returns its name.
    fn argument(
        &mut self,
        arg: &[Token],
        expected: &Type,
        params: &[(String, Type)],
    ) -> Option<String> {
        let first = arg.first()?;
        if first.kind != TokenKind::Ident {
            let message = "literals are not yet specified at the ontology level".to_string();
            self.error("LEN-SPEC-001", first.pos, message);
            return None;
        }
        let name = arg.iter().map(|t| t.text.as_str()).collect::<String>();
        let found = if let Some((_, ty)) = params.iter().find(|(n, _)| *n == name) {
            ty.clone()
        } else {
            match self.scope.get(&name) {
                Some(Entity::Const(ty)) => Type::Named(ty.clone()),
                Some(Entity::Relation(relation)) => relation.signature(),
                Some(other) => {
                    let message =
                        format!("`{name}` is {}, not a constant or a relation", other.kind());
                    self.error("LEN-NAME-001", first.pos, message);
                    self.field("name", &name);
                    return None;
                }
                None => {
                    self.error(
                        "LEN-NAME-001",
                        first.pos,
                        format!("`{name}` is not declared"),
                    );
                    self.field("name", &name);
                    return None;
                }
            }
        };
        if found != *expected {
            let message = format!("`{name}` is of type `{found}`, expected `{expected}`");
            self.error("LEN-TYPE-001", first.pos, message);
            self.field("name", &name);
            self.field("expected", &expected.to_string());
            self.field("found", &found.to_string());
            return None;
        }
        Some(name)
    }
}

/// What a module offers to an importer: its public declarations.
fn exports_of(module: &Module) -> Vec<(String, Entity)> {
    let mut exports = Vec::new();
    for (name, private) in &module.types {
        if !private {
            exports.push((name.clone(), Entity::Type));
        }
    }
    for (name, ty, private) in &module.constants {
        if !private {
            exports.push((name.clone(), Entity::Const(ty.clone())));
        }
    }
    for relation in module.relations.iter().filter(|r| !r.private) {
        exports.push((relation.name.clone(), Entity::Relation(relation.clone())));
    }
    for claim in module.claims.iter().filter(|c| !c.private) {
        exports.push((claim.name.clone(), Entity::Claim(claim.atom.clone())));
    }
    exports
}

/// Splits `name(a, b)` into the name and its arguments, if the tokens have
/// that shape. A dotted name (`m.member`) is one name.
fn split_canonical(tokens: &[Token]) -> Option<(String, Vec<Vec<Token>>)> {
    let open = tokens
        .iter()
        .position(|t| t.text == "(" && t.kind == TokenKind::Symbol)?;
    let last = tokens.last()?;
    if open == 0 || last.text != ")" || last.kind != TokenKind::Symbol {
        return None;
    }
    let head = &tokens[..open];
    let dotted = head.iter().enumerate().all(|(i, t)| {
        if i % 2 == 0 {
            t.kind == TokenKind::Ident
        } else {
            t.text == "."
        }
    });
    if !dotted || head.len() % 2 == 0 {
        return None;
    }
    let name = head.iter().map(|t| t.text.as_str()).collect::<String>();
    let inner = &tokens[open + 1..tokens.len() - 1];
    let mut args = Vec::new();
    let mut current = Vec::new();
    let mut depth = 0;
    for token in inner {
        match token.text.as_str() {
            "(" if token.kind == TokenKind::Symbol => depth += 1,
            ")" if token.kind == TokenKind::Symbol => depth -= 1,
            "," if depth == 0 && token.kind == TokenKind::Symbol => {
                args.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(token.clone());
    }
    if !current.is_empty() || !args.is_empty() {
        args.push(current);
    }
    Some((name, args))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASELINE: &str = "\
type Person
type Organization

const Alice, Bob: Person
const CERN: Organization

rel member(person: Person, organization: Organization) {
    form english: person belongs_to organization
    form inverse: organization contains person
}

fact member(Alice, CERN)

claim Membership {
    Bob belongs_to CERN
}
";

    fn rules(source: &str) -> Vec<(&'static str, u32, u32)> {
        check(source, "test", Level::OntologyOnly, &NoImports)
            .diagnostics
            .iter()
            .map(|d| (d.rule, d.pos.line, d.pos.column))
            .collect()
    }

    #[test]
    fn the_baseline_checks_clean() {
        let checked = check(BASELINE, "test", Level::OntologyOnly, &NoImports);
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        assert_eq!(checked.module.facts[0].to_string(), "member(Alice, CERN)");
        let claim = checked.module.claims[0].atom.as_ref().expect("an atom");
        assert_eq!(claim.to_string(), "member(Bob, CERN)");
    }

    #[test]
    fn every_spelling_is_the_same_atom() {
        let source =
            format!("{BASELINE}claim A {{ member(Bob, CERN) }}\nclaim B {{ CERN contains Bob }}\n");
        let checked = check(&source, "test", Level::OntologyOnly, &NoImports);
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        let atoms: Vec<String> = checked
            .module
            .claims
            .iter()
            .map(|c| c.atom.as_ref().expect("an atom").to_string())
            .collect();
        assert_eq!(atoms, ["member(Bob, CERN)"; 3]);
    }

    #[test]
    fn declarations_may_come_in_any_order() {
        let source = "fact knows(A, B)\nrel knows(x: P, y: P)\nconst A, B: P\ntype P\n";
        assert_eq!(rules(source), []);
    }

    #[test]
    fn a_relation_may_be_an_argument() {
        let source = "type P\nrel ancestor(x: P, y: P)\nrel transitive(r: Rel(P, P))\n\
                      claim T { transitive(ancestor) }\n";
        assert_eq!(rules(source), []);
    }

    #[test]
    fn rejections() {
        assert_eq!(rules("const A: Nobody\n"), [("LEN-NAME-001", 1, 10)]);
        assert_eq!(
            rules(&format!("{BASELINE}fact member(CERN, Alice)\n")),
            [("LEN-TYPE-001", 17, 13), ("LEN-TYPE-001", 17, 19)]
        );
        assert_eq!(
            rules(&format!("{BASELINE}fact Alice belongs_to CERN\n")),
            [("LEN-FACT-001", 17, 1)]
        );
        assert_eq!(
            rules(&format!("{BASELINE}fact Alice likes CERN\n")),
            [("LEN-ATOM-001", 17, 6)]
        );
        assert_eq!(
            rules("type P\ntype Q\nconst A: P\nconst A: Q\n"),
            [("LEN-NAME-002", 4, 7)]
        );
        assert_eq!(
            rules("type P\nrel r(x: P, y: P) {\n    form half: x only\n}\n"),
            [("LEN-FORM-001", 3, 5)]
        );
        assert_eq!(rules("type prove\n"), [("LEN-NAME-003", 1, 6)]);
        assert_eq!(rules("rule r(x) { a }\ntype P\n"), [("LEN-RULE-001", 1, 1)]);
    }

    #[test]
    fn a_file_states_the_name_its_path_gives() {
        let rules = |source: &str| -> Vec<(&'static str, u32, u32)> {
            check_file(source, "a.b", Level::OntologyOnly, &NoImports)
                .diagnostics
                .iter()
                .map(|d| (d.rule, d.pos.line, d.pos.column))
                .collect()
        };
        assert_eq!(rules("// a note\nmodule a.b\ntype P\n"), []);
        assert_eq!(rules("// a note\ntype P\n"), [("LEN-MODULE-001", 1, 1)]);
        assert_eq!(rules("module a.c\ntype P\n"), [("LEN-MODULE-002", 1, 8)]);
        let missing = check_file("type P\n", "a.b", Level::OntologyOnly, &NoImports);
        assert_eq!(
            missing.diagnostics[0].fields,
            [("module", "a.b".to_string())]
        );
    }

    struct One(&'static str);

    impl Loader for One {
        fn load(&self, module: &str) -> Option<String> {
            (module == "base").then(|| self.0.to_string())
        }
    }

    #[test]
    fn an_import_brings_a_relation_with_its_forms() {
        let source = "from base import Person, Organization, member, Bob, CERN\n\
                      claim C { Bob belongs_to CERN }\n";
        let checked = check(source, "test", Level::OntologyOnly, &One(BASELINE));
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        assert!(checked.module.relations.is_empty());
        let missing = check(
            "from base import Nothing\nfrom nowhere import X\n",
            "test",
            Level::OntologyOnly,
            &One(BASELINE),
        );
        let seen: Vec<&str> = missing.diagnostics.iter().map(|d| d.rule).collect();
        assert_eq!(seen, ["LEN-IMPORT-002", "LEN-IMPORT-001"]);
    }
}
