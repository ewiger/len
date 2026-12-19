//! Modules, imports, name resolution, form matching and type checks of the
//! ontology level (LEN-0003), and the checks of contexts, meanings and goals
//! of the formal level. This module reads no files: the caller supplies
//! imported modules through [`Loader`].

mod relational;

use std::collections::HashMap;

use crate::core::{
    Atom, Claim, Composite, Diagnostic, Form, FormKind, Function, Level, Module, Object, Piece,
    Pos, Query, Record, Relation, Rule, Type, Value,
};
use crate::syntax::{
    Binds, FormDecl, Import, Item, Name, Param, Taken, TakenForms, Token, TokenKind, TypeRef,
};

/// Supplies the source of an imported module.
pub trait Loader {
    /// The source of the module with this dotted path, if it exists.
    fn load(&self, module: &str) -> Option<String>;

    /// Objects supplied by a host or project configuration, expressed through
    /// the same `decl` frontend as inline objects. Names must not collide.
    fn configuration(&self, _module: &str) -> Result<String, String> {
        Ok(String::new())
    }

    /// Why the module with this dotted path has no single source: two files
    /// with one name, or two module roots that both hold it (LEN-0016).
    fn conflict(&self, _module: &str) -> Option<Conflict> {
        None
    }
}

/// A module name that more than one source answers to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub rule: &'static str,
    pub message: String,
    pub fields: Vec<(&'static str, String)>,
}

impl Conflict {
    fn at(self, pos: Pos) -> Diagnostic {
        let mut diagnostic = Diagnostic::error(self.rule, pos, self.message);
        diagnostic.fields = self.fields;
        diagnostic
    }
}

/// A loader without project modules. The bundled standard library remains available.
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
    let mut session = Session {
        stack: vec![path.to_string()],
        ..Session::default()
    };
    check_module(
        source,
        path,
        level,
        &crate::library::WithLibrary(loader),
        &mut session,
    )
}

/// Parses and checks a `.len` file, which opens with `module <name>`, where
/// the name is the one its path gives (LEN-0016).
pub fn check_file(source: &str, path: &str, level: Level, loader: &dyn Loader) -> Checked {
    let mut checked = check(source, path, level, loader);
    let stated = crate::syntax::parse(source, level).0.name;
    if let Some(conflict) = loader.conflict(path) {
        let pos = stated
            .as_ref()
            .map_or(Pos { line: 1, column: 1 }, |name| name.pos);
        checked.diagnostics.push(conflict.at(pos));
    }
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

/// What one check carries from module to module while it follows imports.
#[derive(Default)]
struct Session {
    /// The module being checked and, after it, the chain of imports that
    /// leads to the module being read now.
    stack: Vec<String>,
    /// The chain of imports that came back to the module being checked.
    cycle: Option<Vec<String>>,
    /// How many imports were cut short because they named a module that is
    /// still being read. A module read past such a cut is not complete.
    cuts: usize,
    /// The modules read in full, by path.
    read: HashMap<String, Module>,
}

fn check_module(
    source: &str,
    path: &str,
    level: Level,
    loader: &dyn Loader,
    session: &mut Session,
) -> Checked {
    let config = loader.configuration(path);
    let combined = format!("{source}\n{}", config.as_deref().unwrap_or_default());
    let config_start = source.chars().filter(|c| *c == '\n').count() as u32 + 2;
    let (syntax, mut diagnostics) = crate::syntax::parse(&combined, level);
    if let Err(error) = config {
        diagnostics.push(Diagnostic::error(
            "LEN-CONFIG-001",
            Pos { line: 1, column: 1 },
            error,
        ));
    }
    let mut elaborator = Elaborator {
        module: Module {
            path: path.to_string(),
            ..Module::default()
        },
        diagnostics,
        scope: Scope::default(),
        forms: Vec::new(),
        imported_forms: Vec::new(),
        relations: HashMap::new(),
        functions: HashMap::new(),
        composites: HashMap::new(),
        unread_forms: HashMap::new(),
        expanding: Vec::new(),
        in_goal: false,
        settling: false,
        blocked: false,
        schemas: HashMap::new(),
        imported_claims: HashMap::new(),
        level,
    };
    elaborator.run(&syntax, level, loader, session);
    for diagnostic in &mut elaborator.diagnostics {
        if diagnostic.pos.line >= config_start {
            diagnostic
                .fields
                .push(("source", ".len/config.toml (generated decl)".into()));
        }
    }
    sort(&mut elaborator.diagnostics);
    Checked {
        module: elaborator.module,
        diagnostics: elaborator.diagnostics,
    }
}

/// What a name in scope refers to.
///
/// A declaration has one identity wherever it is named: its own name in the
/// module that declares it, and `module.path.name` in a module that imports
/// it, under whatever name the import binds. A type is named by that
/// identity in [`Entity::Const`] and in a relation's parameters, and a
/// relation carries it as its name, so that two modules' `Person` are two
/// types and a relation imported `as` another name is still that relation.
#[derive(Clone, Debug)]
enum Entity {
    Type(Option<Record>),
    /// A constant, with its type.
    Const(String),
    Relation(Relation),
    Function(Function),
    /// A claim; its proposition is held by the module that declares it.
    Claim,
    /// A rule; as for a claim, the declaring module holds its proposition.
    Rule,
    /// A named query. It names a question, not a value.
    Query,
    Goal,
    /// A composite form: notation, not a value.
    Form(Composite),
}

/// A declaration of another module, as an import binds it.
#[derive(Clone, Debug)]
struct Bound {
    /// The identity of the declaration: `module.path.name`.
    id: String,
    entity: Entity,
}

/// The names of a module (LEN-0016): its own declarations, the names its
/// `from` statements bind, and the modules its `import` statements bind.
#[derive(Default)]
struct Scope {
    own: HashMap<String, Entity>,
    /// Each name with the different declarations imports bind it to. More
    /// than one makes the name ambiguous where it is used.
    imported: HashMap<String, Vec<Bound>>,
    /// Each module name with the module's path and what it exports.
    modules: HashMap<String, (String, Vec<(String, Bound)>)>,
}

impl Scope {
    /// The declaration a name refers to, with its identity. The module's own
    /// declaration wins; then the one declaration imports bind the name to;
    /// then `module.name` through a bound module.
    fn lookup(&self, name: &str) -> Option<(&str, &Entity)> {
        if let Some((own, entity)) = self.own.get_key_value(name) {
            return Some((own, entity));
        }
        if let Some([one]) = self.imported.get(name).map(Vec::as_slice) {
            return Some((&one.id, &one.entity));
        }
        let (module, declared) = name.split_once('.')?;
        let (_, exports) = self.modules.get(module)?;
        exports
            .iter()
            .find(|(name, _)| name == declared)
            .map(|(_, bound)| (bound.id.as_str(), &bound.entity))
    }

    fn get(&self, name: &str) -> Option<&Entity> {
        self.lookup(name).map(|(_, entity)| entity)
    }

    /// The identity of the declaration a name refers to.
    fn id(&self, name: &str) -> Option<String> {
        self.lookup(name).map(|(id, _)| id.to_string())
    }
}

impl Entity {
    fn kind(&self) -> &'static str {
        match self {
            Entity::Type(_) => "a type",
            Entity::Const(_) => "a constant",
            Entity::Relation(_) => "a relation",
            Entity::Function(_) => "a function",
            Entity::Claim => "a claim",
            Entity::Rule => "a rule",
            Entity::Query => "a query",
            Entity::Goal => "a goal",
            Entity::Form(_) => "a form",
        }
    }
}

struct Elaborator {
    module: Module,
    diagnostics: Vec<Diagnostic>,
    scope: Scope,
    /// The module's own forms.
    forms: Vec<Form>,
    /// The public forms of the relations the module imports. A form of the
    /// module's own that matches wins over these.
    imported_forms: Vec<Form>,
    /// The relations forms belong to, by identity.
    relations: HashMap<String, Relation>,
    /// The functions forms belong to, by identity.
    functions: HashMap<String, Function>,
    /// The composite forms in scope, by identity.
    composites: HashMap<String, Composite>,
    /// The bodies of the module's own composite forms that are not read
    /// yet. One is read when it is first needed, so that a form may use
    /// another whichever is written first.
    unread_forms: HashMap<String, (Vec<crate::syntax::Prop>, Pos, bool)>,
    /// The composite forms whose bodies are being read, outermost first.
    expanding: Vec<String>,
    /// Whether the proposition being read is a goal's.
    in_goal: bool,
    /// Set when a body names, as a proposition, a claim of this module
    /// whose own body is not read yet. The body is read again later.
    blocked: bool,
    /// Whether the bodies still waiting are being read for the last time,
    /// so that what blocks one is an error.
    settling: bool,
    schemas: HashMap<String, Record>,
    /// The propositions of imported claims, by identity.
    imported_claims: HashMap<String, crate::core::Prop>,
    level: Level,
}

impl Elaborator {
    fn object_fields(
        &mut self,
        pos: Pos,
        fields: &[(Name, crate::syntax::Value)],
        schema: Option<&Record>,
    ) -> Option<std::collections::BTreeMap<String, Value>> {
        let Some(schema) = schema else {
            self.error(
                "LEN-OBJECT-001",
                pos,
                "typed contents require a record schema: declare fields on the type".to_string(),
            );
            return None;
        };
        let mut out = std::collections::BTreeMap::new();
        let mut seen = std::collections::HashSet::new();
        let mut valid = true;
        for (name, value) in fields {
            if !seen.insert(name.text.clone()) {
                self.error(
                    "LEN-OBJECT-002",
                    name.pos,
                    format!("field `{}` is supplied twice", name.text),
                );
                valid = false;
                continue;
            }
            let Some((_, expected)) = schema.fields.iter().find(|(field, _)| *field == name.text)
            else {
                self.error(
                    "LEN-OBJECT-003",
                    name.pos,
                    format!("unknown field `{}`", name.text),
                );
                valid = false;
                continue;
            };
            if let Some(value) = self.object_value(value, expected) {
                out.insert(name.text.clone(), value);
            } else {
                valid = false;
            }
        }
        for (field, _) in &schema.fields {
            if !seen.contains(field) {
                self.error("LEN-OBJECT-004", pos, format!("missing field `{field}`"));
                valid = false;
            }
        }
        valid.then_some(out)
    }

    fn object_value(&mut self, value: &crate::syntax::Value, expected: &Type) -> Option<Value> {
        use crate::syntax::ValueKind;
        match (&value.kind, expected) {
            (ValueKind::Ref(name), _) => {
                let token = Token {
                    kind: TokenKind::Ident,
                    text: name.text.clone(),
                    pos: name.pos,
                    offset: 0,
                };
                self.argument(&[token], expected, &[]).map(Value::Ref)
            }
            (ValueKind::String(text), Type::String) => Some(Value::String(text.clone())),
            (ValueKind::Integer(number), Type::Integer) => Some(Value::Integer(*number)),
            (ValueKind::Boolean(boolean), Type::Boolean) => Some(Value::Boolean(*boolean)),
            (ValueKind::Record(fields), Type::Named(id)) => {
                let schema = self.schema(id);
                self.object_fields(value.pos, fields, schema.as_ref())
                    .map(Value::Record)
            }
            _ => {
                self.error(
                    "LEN-OBJECT-005",
                    value.pos,
                    format!("value is incompatible with `{expected}`"),
                );
                None
            }
        }
    }

    fn schema(&self, id: &str) -> Option<Record> {
        self.schemas.get(id).cloned()
    }

    fn error(&mut self, rule: &'static str, pos: Pos, message: String) -> &mut Diagnostic {
        self.diagnostics.push(Diagnostic::error(rule, pos, message));
        self.diagnostics.last_mut().expect("just pushed")
    }

    fn field(&mut self, name: &'static str, value: &str) {
        if let Some(last) = self.diagnostics.last_mut() {
            last.fields.push((name, value.to_string()));
        }
    }

    /// Binds a name the module declares, reporting a second declaration of
    /// it. An imported declaration of the same name is not one: the module's
    /// own wins.
    fn bind(&mut self, name: &Name, entity: Entity) -> bool {
        if let Some(existing) = self.scope.own.get(&name.text) {
            let message = format!("`{}` is already declared as {}", name.text, existing.kind());
            self.error("LEN-NAME-002", name.pos, message);
            self.field("name", &name.text);
            return false;
        }
        self.scope.own.insert(name.text.clone(), entity);
        true
    }

    /// Explains a name that resolves to nothing when the imports are why:
    /// two imports bind it, or its module is imported qualified, or the
    /// module it is written through does not export it. Returns whether an
    /// error was reported.
    fn unbound(&mut self, name: &Name) -> bool {
        let written = name.text.as_str();
        if self.scope.get(written).is_some() {
            return false;
        }
        if let Some(bound) = self.scope.imported.get(written) {
            let mut ids: Vec<&str> = bound.iter().map(|b| b.id.as_str()).collect();
            ids.sort_unstable();
            let candidates = ids.join(", ");
            let message = format!(
                "`{written}` is imported from `{}`, so it is ambiguous: import one of them \
                 under another name with `as`, or write it through its module",
                ids.join("` and `")
            );
            self.error("LEN-IMPORT-006", name.pos, message);
            self.field("name", written);
            self.field("candidates", &candidates);
            return true;
        }
        if let Some((module, declared)) = written.split_once('.') {
            let Some((path, _)) = self.scope.modules.get(module) else {
                return false;
            };
            let path = path.clone();
            let message = format!("the module `{path}` declares no public `{declared}`");
            self.error("LEN-IMPORT-002", name.pos, message);
            self.field("name", declared);
            self.field("module", &path);
            return true;
        }
        let mut qualified: Vec<(String, String)> = self
            .scope
            .modules
            .iter()
            .filter(|(_, (_, exports))| exports.iter().any(|(name, _)| name == written))
            .map(|(bound, (path, _))| (bound.clone(), path.clone()))
            .collect();
        qualified.sort();
        let Some((bound, path)) = qualified.first() else {
            return false;
        };
        let message = format!(
            "`{written}` is declared in the module `{path}`, which is imported qualified: \
             write `{bound}.{written}`, or `from {path} import {written}`"
        );
        self.error("LEN-IMPORT-004", name.pos, message);
        self.field("name", written);
        self.field("module", path);
        self.field("qualified", &format!("{bound}.{written}"));
        true
    }

    // The ontology level is declarative: the order of declarations means
    // nothing, so each kind is read in its own pass.
    fn run(
        &mut self,
        syntax: &crate::syntax::Module,
        level: Level,
        loader: &dyn Loader,
        session: &mut Session,
    ) {
        for item in &syntax.items {
            if let Item::Import(import) = item {
                self.import(import, level, loader, session);
            }
        }
        for item in &syntax.items {
            if let Item::Type { name, private, .. } = item {
                if self.bind(name, Entity::Type(None)) {
                    self.module.types.push((name.text.clone(), *private));
                }
            }
        }
        for item in &syntax.items {
            if let Item::Type {
                name,
                fields: Some(fields),
                private,
            } = item
            {
                if !private {
                    self.hidden_types(fields, "record", &name.text);
                }
                if let Some(fields) = self.params(fields) {
                    let schema = Record { fields };
                    if let Some(Entity::Type(held)) = self.scope.own.get_mut(&name.text) {
                        *held = Some(schema.clone());
                        self.schemas.insert(name.text.clone(), schema.clone());
                        self.module.records.push((name.text.clone(), schema));
                    }
                }
            }
        }
        let mut objects = Vec::new();
        for item in &syntax.items {
            match item {
                Item::Const { names, ty, private } => self.constants(names, ty, *private),
                Item::Object {
                    name, ty, private, ..
                } => {
                    let before = self.module.constants.len();
                    self.constants(std::slice::from_ref(name), ty, *private);
                    if self.module.constants.len() > before {
                        objects.push(name.pos);
                    }
                }
                _ => {}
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
            if let Item::Fn {
                name,
                params,
                result,
                forms,
                private,
            } = item
            {
                self.function(name, params, result, forms, *private);
            }
        }
        for item in &syntax.items {
            if let Item::Form {
                pos,
                name,
                params,
                pattern,
                body,
                private,
            } = item
            {
                self.composite(*pos, name, params, pattern, body, *private);
            }
        }
        for item in &syntax.items {
            if let Item::Goal { name, .. } = item {
                self.bind(name, Entity::Goal);
            }
        }
        // Prebind identities independently of bodies. References (including
        // cycles) are edges in the ontology, never evaluation or premises.
        let mut claims = Vec::new();
        for item in &syntax.items {
            match item {
                Item::Claim { name, .. } => {
                    if self.bind(name, Entity::Claim) {
                        claims.push(name.pos);
                    }
                }
                Item::Rule { name, .. } => {
                    if self.bind(name, Entity::Rule) {
                        claims.push(name.pos);
                    }
                }
                Item::Query {
                    name: Some(name), ..
                } if self.bind(name, Entity::Query) => claims.push(name.pos),
                _ => {}
            }
        }
        // Every composite form has its body read, used or not, before
        // anything is written with it.
        for item in &syntax.items {
            if let Item::Form { name, .. } = item {
                self.composite_body(&name.text, name.pos);
            }
        }
        // A body may name another claim of the module as a proposition, at
        // a `Prop` parameter. The order of declarations means nothing, so a
        // body that names one not read yet waits for it.
        let mut waiting = Vec::new();
        for item in &syntax.items {
            match item {
                Item::Fact { pos, atom } => {
                    if let Some(atoms) = self.expression(atom, &[]) {
                        for atom in atoms {
                            self.register_fact(*pos, atom);
                        }
                    }
                }
                Item::Claim { name, .. } | Item::Rule { name, .. }
                    if claims.contains(&name.pos) && !self.statement_of(item) =>
                {
                    waiting.push(item);
                }
                _ => {}
            }
        }
        let waited = !waiting.is_empty();
        loop {
            let before = waiting.len();
            waiting.retain(|item| !self.statement_of(item));
            if waiting.is_empty() || waiting.len() == before {
                break;
            }
        }
        self.settling = true;
        for item in waiting {
            self.statement_of(item);
        }
        self.settling = false;
        if waited {
            let order = |name: &str| {
                syntax.items.iter().position(|item| {
                    matches!(item, Item::Claim { name: n, .. } | Item::Rule { name: n, .. }
                        if n.text == name)
                })
            };
            self.module.claims.sort_by_key(|claim| order(&claim.name));
            self.module.rules.sort_by_key(|rule| order(&rule.name));
        }
        for item in &syntax.items {
            if let Item::Query {
                pos,
                name,
                params,
                body,
            } = item
            {
                if name.as_ref().is_none_or(|name| claims.contains(&name.pos)) {
                    self.query(*pos, name.as_ref(), params, body);
                }
            }
        }
        self.unreadable_rules(syntax);
        for item in &syntax.items {
            if let Item::Object {
                name, ty, fields, ..
            } = item
            {
                if objects.contains(&name.pos) {
                    if let Some((id, Entity::Type(schema))) = self.scope.lookup(&ty.text) {
                        let id = id.to_string();
                        let schema = schema.clone();
                        if let Some(fields) = self.object_fields(name.pos, fields, schema.as_ref())
                        {
                            self.module.objects.push(Object {
                                name: name.text.clone(),
                                ty: id,
                                fields,
                            });
                        }
                    }
                }
            }
        }
        self.relational_level(syntax);
        self.docs(syntax);
    }

    /// Reads the body of a claim or of a rule. Returns whether it was read:
    /// it is not when it names, as a proposition, a claim of this module
    /// whose body is not read yet, and then nothing it did is kept.
    fn statement_of(&mut self, item: &Item) -> bool {
        let kept = (
            self.diagnostics.len(),
            self.module.claims.len(),
            self.module.rules.len(),
        );
        self.blocked = false;
        match item {
            Item::Claim {
                name,
                params,
                body,
                private,
            } => self.claim(name, params, body, *private),
            Item::Rule {
                name,
                params,
                body,
                private,
            } => self.rule(name, params, body, *private),
            _ => {}
        }
        if self.blocked && !self.settling {
            self.diagnostics.truncate(kept.0);
            self.module.claims.truncate(kept.1);
            self.module.rules.truncate(kept.2);
            return false;
        }
        true
    }

    /// Attaches each `///` block to the declaration on the line below it.
    fn docs(&mut self, syntax: &crate::syntax::Module) {
        let mut names: Vec<&Name> = Vec::new();
        for item in &syntax.items {
            match item {
                Item::Type { name, .. }
                | Item::Object { name, .. }
                | Item::Rel { name, .. }
                | Item::Fn { name, .. }
                | Item::Form { name, .. }
                | Item::Claim { name, .. }
                | Item::Rule { name, .. }
                | Item::Query {
                    name: Some(name), ..
                }
                | Item::Goal { name, .. } => names.push(name),
                Item::Const { names: all, .. } => names.extend(all),
                Item::Import(_) | Item::Fact { .. } | Item::Query { name: None, .. } => {}
            }
        }
        for name in names {
            if let Some(doc) = syntax.docs.get(&name.pos.line) {
                self.module.docs.insert(name.text.clone(), doc.clone());
            }
        }
        if let Some(name) = &syntax.name {
            if let Some(doc) = syntax.docs.get(&name.pos.line) {
                // `module` is reserved, so it names no declaration.
                self.module.docs.insert("module".into(), doc.clone());
            }
        }
    }

    fn import(
        &mut self,
        import: &Import,
        level: Level,
        loader: &dyn Loader,
        session: &mut Session,
    ) {
        let path = import
            .module
            .iter()
            .map(|n| n.text.as_str())
            .collect::<Vec<_>>()
            .join(".");
        // Only the module being checked reports a cycle, at its own import,
        // so every module of a cycle reports it when it is the one checked.
        let checked = session.stack.len() == 1;
        let imported = if let Some(at) = session.stack.iter().position(|m| *m == path) {
            session.cuts += 1;
            if at == 0 {
                let mut cycle = session.stack.clone();
                cycle.push(path.clone());
                session.cycle = Some(cycle);
            }
            None
        } else if let Some(conflict) = loader.conflict(&path) {
            self.diagnostics.push(conflict.at(import.pos));
            return;
        } else if let Some(module) = session.read.get(&path) {
            Some(module.clone())
        } else {
            let Some(source) = loader.load(&path) else {
                self.error(
                    "LEN-IMPORT-001",
                    import.pos,
                    format!("module `{path}` was not found"),
                );
                self.field("module", &path);
                return;
            };
            let cuts = session.cuts;
            session.stack.push(path.clone());
            let imported = check_module(&source, &path, level, loader, session);
            session.stack.pop();
            if let Some(error) = imported
                .diagnostics
                .iter()
                .find(|d| d.severity == crate::core::Severity::Error)
            {
                self.error(
                    "LEN-IMPORT-009",
                    import.pos,
                    format!(
                        "module `{path}` failed checking: {} [{}]",
                        error.message, error.rule
                    ),
                );
                self.field("module", &path);
                return;
            }
            let module = imported.module;
            if session.cuts == cuts {
                session.read.insert(path.clone(), module.clone());
            }
            Some(module)
        };
        let closed = if checked { session.cycle.take() } else { None };
        if let Some(cycle) = closed {
            let message = format!(
                "this import closes a cycle: `{}`",
                cycle.join("` imports `")
            );
            self.error("LEN-IMPORT-003", import.pos, message);
            self.field("module", &path);
            self.field("cycle", &cycle.join(" -> "));
        }
        let Some(imported) = imported else {
            return;
        };
        if path.starts_with(&format!("{}.", self.module.path)) {
            let message = format!(
                "`{}` imports its child `{path}`: a child may import its parent, and a \
                 parent that needs its child usually holds what belongs in the child",
                self.module.path
            );
            self.diagnostics.push(
                Diagnostic::warning("LEN-IMPORT-008", import.pos, message).with("module", &path),
            );
        }

        // A selected public record can contain a type imported by its
        // defining module. Keep schemas reachable without binding their names
        // in the caller's scope (imports still do not re-export names).
        for (owner, loaded) in &session.read {
            for (name, schema) in &loaded.records {
                self.schemas.insert(
                    identity(owner, name),
                    Record {
                        fields: schema
                            .fields
                            .iter()
                            .map(|(name, ty)| (name.clone(), identity_of_type(owner, ty)))
                            .collect(),
                    },
                );
            }
        }
        if !self
            .module
            .dependencies
            .iter()
            .any(|m| m.path == imported.path)
        {
            self.module.dependencies.push(imported.clone());
        }
        for claim in imported.claims.iter().filter(|c| !c.private) {
            if let Some(prop) = claim.proposition() {
                self.imported_claims.insert(
                    identity(&imported.path, &claim.name),
                    prop.qualified(&imported.path),
                );
            }
        }
        let exports = exports_of(&imported);
        for (_, bound) in &exports {
            if let Entity::Type(Some(schema)) = &bound.entity {
                self.schemas.insert(bound.id.clone(), schema.clone());
            }
        }
        match &import.binds {
            // `import a.b` binds `b`: declarations are written `b.name`. It
            // brings no notation; a `from` statement names the forms it takes.
            Binds::Module { alias } => {
                let Some(bound) = alias.as_ref().or(import.module.last()) else {
                    return;
                };
                if let Some((existing, _)) = self.scope.modules.get(&bound.text) {
                    if *existing != path {
                        let message = format!(
                            "`{}` already names the module `{existing}` here: import `{path}` \
                             under another name with `as`",
                            bound.text
                        );
                        let existing = existing.clone();
                        self.error("LEN-IMPORT-005", import.pos, message);
                        self.field("name", &bound.text);
                        self.field("module", &path);
                        self.field("bound", &existing);
                        return;
                    }
                }
                for (_, export) in &exports {
                    self.know(&export.entity);
                }
                self.scope
                    .modules
                    .insert(bound.text.clone(), (path, exports));
            }
            Binds::Names(names) => {
                for taken in names {
                    let Some(export) = self.exported(&exports, &path, &taken.name) else {
                        continue;
                    };
                    match &taken.forms {
                        TakenForms::None => {
                            let bound = taken.alias.as_ref().unwrap_or(&taken.name);
                            self.take(&bound.text, export, taken.name.pos);
                        }
                        TakenForms::One(form) => {
                            if let Some(form) = self.exported_form(&export, &path, taken, form) {
                                self.know(&export.entity);
                                self.notation(&[form], taken.name.pos);
                            }
                        }
                        TakenForms::All => {
                            if let Some(forms) = self.forms_of(&export, &path, taken) {
                                self.know(&export.entity);
                                self.notation(&forms, taken.name.pos);
                            }
                        }
                    }
                }
            }
            // `from m import *` binds every public name and brings every
            // public form, but for what `except` lists: a name leaves out the
            // declaration with its forms, `r.f` one form, `r.*` its forms.
            Binds::All { except } => {
                let mut left_out: Vec<(String, Option<String>)> = Vec::new();
                for taken in except {
                    let Some(export) = self.exported(&exports, &path, &taken.name) else {
                        continue;
                    };
                    match &taken.forms {
                        TakenForms::None => {}
                        TakenForms::One(form) => {
                            if self.exported_form(&export, &path, taken, form).is_some() {
                                left_out.push((export.id.clone(), Some(form.text.clone())));
                            }
                        }
                        TakenForms::All => {
                            if self.forms_of(&export, &path, taken).is_some() {
                                left_out.push((export.id.clone(), None));
                            }
                        }
                    }
                }
                for (name, export) in &exports {
                    let whole = except
                        .iter()
                        .any(|t| t.forms == TakenForms::None && t.name.text == *name);
                    if whole {
                        continue;
                    }
                    self.take(name, export.clone(), import.pos);
                    let forms: Vec<Form> = forms_in(&export.entity)
                        .iter()
                        .filter(|form| {
                            !left_out.iter().any(|(owner, left)| {
                                *owner == form.relation
                                    && left.as_ref().is_none_or(|left| *left == form.name)
                            })
                        })
                        .cloned()
                        .collect();
                    self.notation(&forms, import.pos);
                }
            }
        }
    }

    /// The public forms of an imported relation or function, for `r.*`, or
    /// an error at the name when it is neither.
    fn forms_of(&mut self, export: &Bound, path: &str, taken: &Taken) -> Option<Vec<Form>> {
        if !matches!(export.entity, Entity::Relation(_) | Entity::Function(_)) {
            let message = format!(
                "`{}` of the module `{path}` is {}, which has no forms: a relation or a \
                 function has them",
                taken.name.text,
                export.entity.kind()
            );
            self.error("LEN-IMPORT-010", taken.name.pos, message);
            self.field("name", &taken.name.text);
            self.field("module", path);
            return None;
        }
        Some(forms_in(&export.entity).to_vec())
    }

    /// The public form that `r.f` names in an import, or an error at `f`.
    fn exported_form(
        &mut self,
        export: &Bound,
        path: &str,
        taken: &Taken,
        form: &Name,
    ) -> Option<Form> {
        let forms = self.forms_of(export, path, taken)?;
        let found = forms.into_iter().find(|f| f.name == form.text);
        if found.is_none() {
            let name = format!("{}.{}", taken.name.text, form.text);
            let message = format!("the module `{path}` declares no public form `{name}`");
            self.error("LEN-IMPORT-002", form.pos, message);
            self.field("name", &name);
            self.field("module", path);
        }
        found
    }

    /// The public declaration of a module that an import names, or an error
    /// at the name.
    fn exported(&mut self, exports: &[(String, Bound)], path: &str, name: &Name) -> Option<Bound> {
        let found = exports.iter().find(|(declared, _)| *declared == name.text);
        if found.is_none() {
            let message = format!("the module `{path}` declares no public `{}`", name.text);
            self.error("LEN-IMPORT-002", name.pos, message);
            self.field("name", &name.text);
            self.field("module", path);
        }
        found.map(|(_, bound)| bound.clone())
    }

    /// Binds a name to an imported declaration. Binding one declaration twice
    /// changes nothing; a second declaration makes the name ambiguous where
    /// it is used.
    fn take(&mut self, name: &str, bound: Bound, pos: Pos) {
        self.know(&bound.entity);
        if let Entity::Form(composite) = &bound.entity {
            // A composite form is notation and nothing else: taking its name
            // takes its pattern.
            let form = composite.form.clone();
            self.notation(&[form], pos);
        }
        let bindings = self.scope.imported.entry(name.to_string()).or_default();
        if !bindings.iter().any(|existing| existing.id == bound.id) {
            bindings.push(bound);
        }
    }

    /// Records an imported declaration that notation may apply, by identity.
    /// This brings no notation: an import names the forms it takes
    /// (LEN-0022).
    fn know(&mut self, entity: &Entity) {
        match entity {
            Entity::Relation(relation) => {
                self.relations
                    .insert(relation.name.clone(), relation.clone());
            }
            Entity::Function(function) => {
                self.functions
                    .insert(function.name.clone(), function.clone());
            }
            Entity::Form(composite) => {
                self.composites
                    .insert(composite.name.clone(), composite.clone());
            }
            _ => {}
        }
    }

    /// Brings imported forms into scope. Taking one form twice changes
    /// nothing. Two different forms with one pattern cannot both be taken:
    /// the second is an error at the import, and is left out.
    fn notation(&mut self, forms: &[Form], pos: Pos) {
        for form in forms {
            let same = |f: &Form| {
                f.relation == form.relation && f.name == form.name && f.kind == form.kind
            };
            if self.imported_forms.iter().any(same) {
                continue;
            }
            let clash = self.imported_forms.iter().find(|f| {
                f.shape() == form.shape()
                    && f.scope_shape() == form.scope_shape()
                    && f.spells_term() == form.spells_term()
            });
            if let Some(existing) = clash {
                let (name, conflicts) = (form.qualified(), existing.qualified());
                let message = format!(
                    "the imported form `{name}` has the same pattern as `{conflicts}`, \
                     which is already imported: take one of them, or leave one out with \
                     `except`"
                );
                self.error("LEN-IMPORT-011", pos, message);
                self.field("name", &name);
                self.field("conflicts", &conflicts);
                continue;
            }
            self.imported_forms.push(form.clone());
        }
    }

    /// Registers a form of the module's own unless another of its forms has
    /// the same pattern.
    fn add_form(&mut self, form: Form, pos: Pos) -> bool {
        if let Some(existing) = self.forms.iter().find(|f| {
            f.shape() == form.shape()
                && f.scope_shape() == form.scope_shape()
                && f.spells_term() == form.spells_term()
        }) {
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

    /// Whether a type, named by its identity, is a private one of this
    /// module.
    fn is_private_type(&self, id: &str) -> bool {
        self.module
            .types
            .iter()
            .any(|(name, private)| name == id && *private)
    }

    /// Reports each private type in the signature of a public declaration:
    /// an importer would hold something it cannot name (LEN-0016).
    fn hidden_types(&mut self, params: &[Param], what: &str, declared: &str) {
        fn leaves<'a>(ty: &'a TypeRef, names: &mut Vec<&'a Name>) {
            match ty {
                TypeRef::Named(name) => names.push(name),
                TypeRef::Rel(args, _) => args.iter().for_each(|arg| leaves(arg, names)),
                TypeRef::Fn(args, result, _) => {
                    args.iter().for_each(|arg| leaves(arg, names));
                    leaves(result, names);
                }
            }
        }
        let mut names = Vec::new();
        for param in params {
            leaves(&param.ty, &mut names);
        }
        // A type is reported once for a declaration, where it is first
        // written.
        names.sort_by_key(|name| name.pos);
        let mut seen: Vec<&str> = Vec::new();
        for name in names {
            if !seen.contains(&name.text.as_str()) {
                seen.push(&name.text);
                self.hidden_type(name, what, declared);
            }
        }
    }

    fn hidden_type(&mut self, ty: &Name, what: &str, declared: &str) {
        let private = self
            .scope
            .id(&ty.text)
            .is_some_and(|id| self.is_private_type(&id));
        if private {
            let message = format!(
                "the public {what} `{declared}` mentions the private type `{}`, which an \
                 importer cannot name: mark `{declared}` `private`, or make the type public",
                ty.text
            );
            self.error("LEN-VIS-001", ty.pos, message);
            self.field("name", declared);
            self.field("type", &ty.text);
        }
    }

    fn constants(&mut self, names: &[Name], ty: &Name, private: bool) {
        let id = match self.scope.lookup(&ty.text) {
            Some((id, Entity::Type(_))) => Some(id.to_string()),
            _ => None,
        };
        if id.is_none() && !self.unbound(ty) {
            self.error(
                "LEN-NAME-001",
                ty.pos,
                format!("`{}` is not a type", ty.text),
            );
            self.field("name", &ty.text);
        }
        if let (false, Some(first)) = (private, names.first()) {
            self.hidden_type(ty, "constant", &first.text);
        }
        for name in names {
            let of = id.clone().unwrap_or_else(|| ty.text.clone());
            if self.bind(name, Entity::Const(of.clone())) && id.is_some() {
                self.module.constants.push((name.text.clone(), of, private));
            }
        }
    }

    fn resolve_type(&mut self, ty: &TypeRef) -> Option<Type> {
        match ty {
            TypeRef::Named(name) => {
                match name.text.as_str() {
                    "ClaimRef" => return Some(Type::ClaimRef),
                    "RuleRef" => return Some(Type::RuleRef),
                    "TypeRef" => return Some(Type::TypeRef),
                    "GoalRef" => return Some(Type::GoalRef),
                    "RelationRef" => return Some(Type::RelationRef),
                    "FormRef" => return Some(Type::FormRef),
                    "String" => return Some(Type::String),
                    "Integer" => return Some(Type::Integer),
                    "Boolean" => return Some(Type::Boolean),
                    "Prop" => return Some(Type::Prop),
                    _ => {}
                }
                if let Some((id, Entity::Type(_))) = self.scope.lookup(&name.text) {
                    return Some(Type::Named(id.to_string()));
                }
                if !self.unbound(name) {
                    self.error(
                        "LEN-NAME-001",
                        name.pos,
                        format!("`{}` is not a type", name.text),
                    );
                    self.field("name", &name.text);
                }
                None
            }
            TypeRef::Rel(args, _) => {
                let resolved: Vec<Option<Type>> =
                    args.iter().map(|a| self.resolve_type(a)).collect();
                resolved
                    .into_iter()
                    .collect::<Option<Vec<_>>>()
                    .map(Type::Rel)
            }
            TypeRef::Fn(args, result, _) => {
                let args = args
                    .iter()
                    .map(|a| self.resolve_type(a))
                    .collect::<Option<Vec<_>>>();
                let result = self.resolve_type(result);
                Some(Type::Fn(args?, Box::new(result?)))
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
        if !private {
            self.hidden_types(params, "relation", &name.text);
        }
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
            let read = self.form(
                &relation.name,
                &relation.params,
                decl,
                FormKind::Relation,
                &relation.forms,
            );
            if let Some(form) = read {
                if self.add_form(form.clone(), decl.pos) {
                    relation.forms.push(form);
                }
            }
        }
        if self.bind(name, Entity::Relation(relation.clone())) {
            self.relations
                .insert(relation.name.clone(), relation.clone());
            self.module.relations.push(relation);
        }
    }

    fn function(
        &mut self,
        name: &Name,
        params: &[Param],
        result: &TypeRef,
        forms: &[FormDecl],
        private: bool,
    ) {
        if !private {
            let mut signature = params.to_vec();
            signature.push(Param {
                name: name.clone(),
                ty: result.clone(),
            });
            self.hidden_types(&signature, "function", &name.text);
        }
        let params = self.params(params);
        let result = self.resolve_type(result);
        if let (Some(params), Some(result)) = (params, result) {
            let mut function = Function {
                name: name.text.clone(),
                params,
                result,
                forms: Vec::new(),
                private,
            };
            for decl in forms {
                if let Some(first) = decl.scope.first().and_then(|row| row.first()) {
                    let qualified = format!("{}.{}", function.name, decl.name.text);
                    let message = format!(
                        "form `{qualified}` has a row pattern: a form of a function spells a \
                         term, and a term has no rows"
                    );
                    self.error("LEN-FORM-005", first.pos, message);
                    self.field("name", &qualified);
                    continue;
                }
                let read = self.form(
                    &function.name,
                    &function.params,
                    decl,
                    FormKind::Function,
                    &function.forms,
                );
                if let Some(form) = read {
                    if self.add_form(form.clone(), decl.pos) {
                        function.forms.push(form);
                    }
                }
            }
            if self.bind(name, Entity::Function(function.clone())) {
                self.functions
                    .insert(function.name.clone(), function.clone());
                self.module.functions.push(function);
            }
        }
    }

    /// Reads a form's pattern. It must mention every parameter exactly
    /// once, across its header and the row patterns of its scope.
    fn form(
        &mut self,
        target: &str,
        params: &[(String, Type)],
        decl: &FormDecl,
        kind: FormKind,
        declared: &[Form],
    ) -> Option<Form> {
        let qualified = match kind {
            FormKind::Composite => target.to_string(),
            _ => format!("{target}.{}", decl.name.text),
        };
        if declared.iter().any(|f| f.name == decl.name.text) {
            let message = format!("form `{qualified}` is declared twice");
            self.error("LEN-NAME-002", decl.name.pos, message);
            self.field("name", &qualified);
            return None;
        }
        let mut seen = vec![0usize; params.len()];
        let mut pieces = |tokens: &[Token]| -> Vec<Piece> {
            tokens
                .iter()
                .map(
                    |token| match params.iter().position(|(name, _)| *name == token.text) {
                        Some(index) => {
                            seen[index] += 1;
                            Piece::Param(index)
                        }
                        None => Piece::Word(token.text.clone()),
                    },
                )
                .collect()
        };
        let pattern = pieces(&decl.pattern);
        let scope: Vec<Vec<Piece>> = decl.scope.iter().map(|row| pieces(row)).collect();
        let mut complete = true;
        for (index, count) in seen.iter().enumerate() {
            if *count != 1 {
                let parameter = params[index].0.clone();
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
            relation: target.to_string(),
            name: decl.name.text.clone(),
            pattern,
            scope,
            private: decl.private,
            kind,
        })
    }

    /// Declares a composite form: its parameters and its pattern. Its body is
    /// read later, when every form of the module is declared.
    fn composite(
        &mut self,
        pos: Pos,
        name: &Name,
        params: &[Param],
        pattern: &[Token],
        body: &[crate::syntax::Prop],
        private: bool,
    ) {
        if !private {
            self.hidden_types(params, "form", &name.text);
        }
        let Some(params) = self.params(params) else {
            return;
        };
        let decl = FormDecl {
            pos,
            name: name.clone(),
            pattern: pattern.to_vec(),
            scope: Vec::new(),
            private,
        };
        let Some(form) = self.form(&name.text, &params, &decl, FormKind::Composite, &[]) else {
            return;
        };
        let composite = Composite {
            name: name.text.clone(),
            params,
            form: form.clone(),
            body: None,
            private,
        };
        // The form is known by its parameters while its pattern is compared
        // with the others.
        if !self.bind(name, Entity::Form(composite.clone())) {
            return;
        }
        self.composites.insert(name.text.clone(), composite.clone());
        if !self.add_form(form, pos) {
            self.composites.remove(&name.text);
            return;
        }
        self.unread_forms
            .insert(name.text.clone(), (body.to_vec(), name.pos, private));
        self.module.composites.push(composite);
    }

    /// The expansion of a composite form, over its parameters. The body of
    /// one of the module's own is read the first time it is needed, here or
    /// by another form that uses it.
    fn composite_body(&mut self, id: &str, pos: Pos) -> Option<crate::core::Prop> {
        if self.expanding.iter().any(|name| name == id) {
            let mut cycle = self.expanding.clone();
            cycle.push(id.to_string());
            let message = format!(
                "form `{id}` expands into itself: `{}`",
                cycle.join("` uses `")
            );
            self.error("LEN-FORM-006", pos, message);
            self.field("name", id);
            self.field("cycle", &cycle.join(" -> "));
            return None;
        }
        let Some((body, at, private)) = self.unread_forms.remove(id) else {
            return self.composites.get(id).and_then(|c| c.body.clone());
        };
        let params = self.composites.get(id)?.params.clone();
        if let Some(second) = body.get(1) {
            let message =
                format!("the body of form `{id}` is one proposition: join its parts with `and`");
            self.error("LEN-FORM-007", second.pos(), message);
            self.field("name", id);
            return None;
        }
        self.expanding.push(id.to_string());
        let prop = self.proposition(body.first()?, &params, false);
        self.expanding.pop();
        let prop = prop?;
        let hidden = (!private)
            .then(|| {
                prop.relations().into_iter().find(|relation| {
                    self.module
                        .relations
                        .iter()
                        .any(|r| r.name == *relation && r.private)
                })
            })
            .flatten();
        if let Some(relation) = hidden {
            let message = format!(
                "the public form `{id}` expands to the private relation `{relation}`, which an \
                 importer cannot name: mark the form `private`, or make the relation public"
            );
            self.error("LEN-VIS-002", at, message);
            self.field("form", id);
            self.field("relation", &relation);
        }
        if let Some(composite) = self.composites.get_mut(id) {
            composite.body = Some(prop.clone());
        }
        if let Some(composite) = self.module.composites.iter_mut().find(|c| c.name == id) {
            composite.body = Some(prop.clone());
        }
        if let Some(Entity::Form(composite)) = self.scope.own.get_mut(id) {
            composite.body = Some(prop.clone());
        }
        Some(prop)
    }

    /// What a composite form spells for these captures: its body with the
    /// arguments in place.
    fn expansion(
        &mut self,
        form: &Form,
        args: &[Vec<Token>],
        params: &[(String, Type)],
        pos: Pos,
    ) -> Option<crate::core::Prop> {
        let declared = self.composites.get(&form.relation)?.params.clone();
        let body = self.composite_body(&form.relation, pos);
        let mut map = std::collections::BTreeMap::new();
        let mut complete = true;
        for ((name, ty), arg) in declared.iter().zip(args) {
            match self.term(arg, ty, params, relational::Slot::Capture) {
                Some(term) => {
                    map.insert(name.clone(), term);
                }
                None => complete = false,
            }
        }
        let body = body?;
        complete.then(|| body.substitute(&map))
    }

    fn register_fact(&mut self, pos: Pos, atom: Atom) {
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

    /// What a claim and a rule share: typed parameters, one proposition, and
    /// nothing public said about a private relation (LEN-0016). `rule` is
    /// the diagnostic for a body that is not one proposition.
    fn statement(
        &mut self,
        what: &'static str,
        rule: &'static str,
        name: &Name,
        params: &[Param],
        body: &[crate::syntax::Prop],
        private: bool,
    ) -> (Vec<(String, Type)>, Option<crate::core::Prop>) {
        if !private {
            self.hidden_types(params, what, &name.text);
        }
        let params = self.params(params);
        if let Some(second) = body.get(1) {
            let message = format!(
                "the body of {what} `{}` is one proposition: join its parts with `and`",
                name.text
            );
            self.error(rule, second.pos(), message);
            self.field(what, &name.text);
        }
        let prop = match (&params, body.first()) {
            (Some(params), Some(first)) if body.len() == 1 => {
                self.proposition(first, params, false)
            }
            _ => None,
        };
        let hidden = prop.as_ref().filter(|_| !private).and_then(|prop| {
            prop.relations().into_iter().find_map(|id| {
                self.module
                    .relations
                    .iter()
                    .find(|r| r.name == id && r.private)
                    .map(|r| r.name.clone())
            })
        });
        if let Some(relation) = hidden {
            let pos = body
                .first()
                .map(crate::syntax::Prop::pos)
                .unwrap_or(name.pos);
            let message = format!(
                "the public {what} `{}` is about the private relation `{relation}`, which an \
                 importer cannot name: mark the {what} `private`, or make the relation public",
                name.text
            );
            self.error("LEN-VIS-002", pos, message);
            self.field(what, &name.text);
            self.field("relation", &relation);
        }
        (params.unwrap_or_default(), prop)
    }

    fn claim(
        &mut self,
        name: &Name,
        params: &[Param],
        body: &[crate::syntax::Prop],
        private: bool,
    ) {
        let (params, prop) = self.statement("claim", "LEN-CLAIM-001", name, params, body, private);
        let atom = match &prop {
            Some(crate::core::Prop::Atom(app)) => app.atom(),
            _ => None,
        };
        let scope = body
            .first()
            .and_then(|p| p.leaf())
            .is_some_and(|expr| expr.rows.is_some());
        let several = prop
            .as_ref()
            .is_some_and(|p| matches!(p.shape(), crate::core::Shape::And(_)));
        if several && scope {
            // A scope in a claim spells several atoms.
            let message = format!(
                "the body of claim `{}` spells several atoms: join them with `and`",
                name.text
            );
            self.error("LEN-CLAIM-001", name.pos, message);
            self.field("claim", &name.text);
        }
        self.module.claims.push(Claim {
            name: name.text.clone(),
            params,
            atom,
            prop,
            private,
        });
    }

    /// A rule states an implication, under its parameters and its leading
    /// universal quantifiers. Whether an engine can apply it is that
    /// engine's question, asked when it is applied.
    fn rule(&mut self, name: &Name, params: &[Param], body: &[crate::syntax::Prop], private: bool) {
        let (params, prop) = self.statement("rule", "LEN-RULE-001", name, params, body, private);
        if let (Some(prop), Some(first)) = (&prop, body.first()) {
            // A quantified body of several parts is already reported where
            // it is written; implications side by side are not one more
            // mistake.
            let stated = prop.under_universals().1;
            use crate::core::Shape;
            let reported = matches!(stated.shape(), Shape::And(parts)
                if parts.iter().all(|p| matches!(p.shape(), Shape::Implies(..))));
            if !reported && !matches!(stated.shape(), Shape::Implies(..)) {
                let message = format!(
                    "rule `{}` states an implication: write `premises implies conclusion`; a \
                     sentence without premises is a fact",
                    name.text
                );
                self.error("LEN-RULE-001", first.pos(), message);
                self.field("rule", &name.text);
            }
            if prop.applies_function() && self.level == Level::OntologyOnly {
                let message = "function application is L1; this run is ontology-only".to_string();
                self.error("LEN-L0-001", first.pos(), message)
                    .fields
                    .push(("construct", "function application".into()));
            }
        }
        self.module.rules.push(Rule {
            name: name.text.clone(),
            params,
            prop,
            private,
        });
    }

    /// A query is a conjunction of atoms over names and its typed variables,
    /// so that every answer is a tuple of names.
    fn query(
        &mut self,
        pos: Pos,
        name: Option<&Name>,
        params: &[Param],
        body: &[crate::syntax::Prop],
    ) {
        let shown = match name {
            Some(name) => name.text.clone(),
            None => {
                let anonymous = self
                    .module
                    .queries
                    .iter()
                    .filter(|q| q.name.starts_with('?'))
                    .count();
                format!("?{}", anonymous + 1)
            }
        };
        let params = self.params(params);
        if let Some(second) = body.get(1) {
            let message = "a query is one conjunction: join its atoms with `and`".to_string();
            self.error("LEN-QUERY-001", second.pos(), message);
            self.field("query", &shown);
            return;
        }
        let (Some(params), Some(first)) = (params, body.first()) else {
            return;
        };
        let Some(prop) = self.proposition(first, &params, false) else {
            return;
        };
        let Some(atoms) = prop.atoms() else {
            let message = format!(
                "a query is a conjunction of atoms over names and its variables, and this asks \
                 `{prop}`: state it as a claim and request it with a goal"
            );
            self.error("LEN-QUERY-001", first.pos(), message);
            self.field("query", &shown);
            return;
        };
        self.module.queries.push(Query {
            name: shown,
            line: pos.line,
            params,
            atoms,
        });
    }

    /// A query applies every rule in scope. One the native engine cannot
    /// read is left out of the answers, which is said where the first query
    /// stands.
    fn unreadable_rules(&mut self, syntax: &crate::syntax::Module) {
        let Some(pos) = syntax.items.iter().find_map(|item| match item {
            Item::Query { pos, .. } => Some(*pos),
            _ => None,
        }) else {
            return;
        };
        for (id, prop) in crate::core::resolution::rules_in_scope(&self.module) {
            if let Err(reason) = crate::core::Clause::from_prop("rule", &id, &prop) {
                let message = format!("{reason}; the queries of this module do not apply it");
                self.diagnostics.push(
                    Diagnostic::warning("LEN-QUERY-002", pos, message).with("rule", id.clone()),
                );
            }
        }
    }

    /// Elaborates the tokens of an atom to its canonical application, or to
    /// the expansion of the composite form they are written with.
    fn application(
        &mut self,
        tokens: &[Token],
        params: &[(String, Type)],
    ) -> Option<crate::core::Prop> {
        use relational::Slot;
        let first = tokens.first()?;
        let (relation, args, slot) = match split_canonical(tokens) {
            Some((name, args)) if matches!(self.scope.get(&name), Some(Entity::Relation(_))) => {
                let Some(Entity::Relation(relation)) = self.scope.get(&name).cloned() else {
                    unreachable!()
                };
                (relation, args, Slot::Call)
            }
            Some((name, _)) if !self.any_form_matches(tokens) => {
                let written = Name {
                    text: name.clone(),
                    pos: first.pos,
                };
                if let Some(Entity::Form(composite)) = self.scope.get(&name).cloned() {
                    let message = format!(
                        "`{name}` is a form, which is written with its pattern: `{}`",
                        composite.form.text(&composite.params)
                    );
                    self.error("LEN-NAME-001", first.pos, message);
                    self.field("name", &name);
                } else if !self.unbound(&written) {
                    self.error(
                        "LEN-NAME-001",
                        first.pos,
                        format!("`{name}` is not a relation"),
                    );
                    self.field("name", &name);
                }
                return None;
            }
            _ => {
                let (form, args) = self.formed(tokens, false)?;
                if form.kind == FormKind::Composite {
                    return self.expansion(&form, &args, params, first.pos);
                }
                let relation = self.relations.get(&form.relation).cloned()?;
                (relation, args, Slot::Capture)
            }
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
        if args.iter().any(Vec::is_empty) {
            self.error(
                "LEN-ATOM-003",
                first.pos,
                "an atom argument is empty".to_string(),
            );
            self.field("relation", &relation.name);
            return None;
        }
        let mut complete = true;
        let mut terms = Vec::new();
        for (arg, (_, expected)) in args.iter().zip(&relation.params) {
            match self.term(arg, expected, params, slot) {
                Some(term) => terms.push(term),
                None => complete = false,
            }
        }
        complete.then(|| {
            crate::core::Prop::Atom(crate::core::Application {
                relation: relation.name.clone(),
                args: terms,
            })
        })
    }

    /// Checks one argument against its parameter's type and returns what it
    /// names: a parameter, or the identity of a constant or a relation.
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
        let (id, found) = if let Some((_, ty)) = params.iter().find(|(n, _)| *n == name) {
            (name.clone(), ty.clone())
        } else {
            let resolved = self.scope.lookup(&name);
            match resolved.map(|(id, entity)| (id.to_string(), entity.clone())) {
                Some((id, Entity::Const(ty))) => (id, Type::Named(ty)),
                Some((id, Entity::Relation(relation))) => (id, relation.signature()),
                Some((id, Entity::Function(function))) => (id, function.signature()),
                Some((id, Entity::Claim)) => (id, Type::ClaimRef),
                Some((id, Entity::Rule)) => (id, Type::RuleRef),
                Some((_, Entity::Query)) => {
                    let message = format!("`{name}` is a query, which names a question");
                    self.error("LEN-NAME-001", first.pos, message);
                    self.field("name", &name);
                    return None;
                }
                Some((id, Entity::Type(_))) => (id, Type::TypeRef),
                Some((id, Entity::Goal)) => (id, Type::GoalRef),
                Some((id, Entity::Form(_))) => (id, Type::FormRef),
                None => match self.form_id(&name) {
                    Some(id) => (id, Type::FormRef),
                    None => {
                        let written = Name {
                            text: name.clone(),
                            pos: first.pos,
                        };
                        if !self.unbound(&written) {
                            self.error(
                                "LEN-NAME-001",
                                first.pos,
                                format!("`{name}` is not declared"),
                            );
                            self.field("name", &name);
                        }
                        return None;
                    }
                },
            }
        };
        if found != *expected && !(matches!(found, Type::Rel(_)) && *expected == Type::RelationRef)
        {
            let message = format!("`{name}` is of type `{found}`, expected `{expected}`");
            self.error("LEN-TYPE-001", first.pos, message);
            self.field("name", &name);
            self.field("expected", &expected.to_string());
            self.field("found", &found.to_string());
            return None;
        }
        Some(id)
    }
}

impl Elaborator {
    /// The identity of the form that `relation.form` names: a form of a
    /// relation or of a function in scope. A private form of an imported
    /// declaration is not in scope.
    fn form_id(&self, name: &str) -> Option<String> {
        let (owner, form) = name.rsplit_once('.')?;
        let (id, entity) = self.scope.lookup(owner)?;
        let forms = match entity {
            Entity::Relation(relation) => &relation.forms,
            Entity::Function(function) => &function.forms,
            _ => return None,
        };
        forms
            .iter()
            .any(|f| f.name == form)
            .then(|| format!("{id}.{form}"))
    }
}

/// The identity, in an importer, of something a module names: its own
/// declaration gains the module's path, and one it imported has its already.
fn identity(path: &str, id: &str) -> String {
    if id.contains('.') {
        id.to_string()
    } else {
        format!("{path}.{id}")
    }
}

fn identity_of_type(path: &str, ty: &Type) -> Type {
    match ty {
        Type::Named(name) => Type::Named(identity(path, name)),
        Type::Rel(args) => Type::Rel(args.iter().map(|a| identity_of_type(path, a)).collect()),
        Type::Fn(args, result) => Type::Fn(
            args.iter().map(|a| identity_of_type(path, a)).collect(),
            Box::new(identity_of_type(path, result)),
        ),
        Type::ClaimRef
        | Type::RuleRef
        | Type::TypeRef
        | Type::GoalRef
        | Type::RelationRef
        | Type::FormRef
        | Type::String
        | Type::Integer
        | Type::Boolean
        | Type::Prop => ty.clone(),
    }
}

/// The public forms an exported declaration carries.
fn forms_in(entity: &Entity) -> &[Form] {
    match entity {
        Entity::Relation(relation) => &relation.forms,
        Entity::Function(function) => &function.forms,
        Entity::Form(composite) => std::slice::from_ref(&composite.form),
        _ => &[],
    }
}

/// What a module offers to an importer: its public declarations, each under
/// its own name, with its identity. A private form of a public relation is
/// not offered.
fn exports_of(module: &Module) -> Vec<(String, Bound)> {
    let path = module.path.as_str();
    let mut exports = Vec::new();
    let mut offer = |name: &str, entity: Entity| {
        let bound = Bound {
            id: identity(path, name),
            entity,
        };
        exports.push((name.to_string(), bound));
    };
    for (name, private) in &module.types {
        if !private {
            let schema = module
                .records
                .iter()
                .find(|(id, _)| id == name)
                .map(|(_, schema)| Record {
                    fields: schema
                        .fields
                        .iter()
                        .map(|(name, ty)| (name.clone(), identity_of_type(path, ty)))
                        .collect(),
                });
            offer(name, Entity::Type(schema));
        }
    }
    for (name, ty, private) in &module.constants {
        if !private {
            offer(name, Entity::Const(identity(path, ty)));
        }
    }
    for relation in module.relations.iter().filter(|r| !r.private) {
        let id = identity(path, &relation.name);
        let exported = Relation {
            name: id.clone(),
            params: relation
                .params
                .iter()
                .map(|(name, ty)| (name.clone(), identity_of_type(path, ty)))
                .collect(),
            forms: relation
                .forms
                .iter()
                .filter(|form| !form.private)
                .map(|form| Form {
                    relation: id.clone(),
                    ..form.clone()
                })
                .collect(),
            private: false,
        };
        offer(&relation.name, Entity::Relation(exported));
    }
    for function in module.functions.iter().filter(|f| !f.private) {
        offer(
            &function.name,
            Entity::Function(Function {
                name: identity(path, &function.name),
                params: function
                    .params
                    .iter()
                    .map(|(name, ty)| (name.clone(), identity_of_type(path, ty)))
                    .collect(),
                result: identity_of_type(path, &function.result),
                forms: function
                    .forms
                    .iter()
                    .filter(|form| !form.private)
                    .map(|form| Form {
                        relation: identity(path, &function.name),
                        ..form.clone()
                    })
                    .collect(),
                private: false,
            }),
        );
    }
    for composite in module.composites.iter().filter(|c| !c.private) {
        let id = identity(path, &composite.name);
        offer(
            &composite.name,
            Entity::Form(Composite {
                name: id.clone(),
                params: composite
                    .params
                    .iter()
                    .map(|(name, ty)| (name.clone(), identity_of_type(path, ty)))
                    .collect(),
                form: Form {
                    relation: id,
                    ..composite.form.clone()
                },
                // The names of the body resolved where the form is declared.
                body: composite.body.as_ref().map(|body| body.qualified(path)),
                private: false,
            }),
        );
    }
    for request in &module.requests {
        offer(&request.name, Entity::Goal);
    }
    for claim in module.claims.iter().filter(|c| !c.private) {
        offer(&claim.name, Entity::Claim);
    }
    for rule in module.rules.iter().filter(|r| !r.private) {
        offer(&rule.name, Entity::Rule);
    }
    exports
}

/// Splits `name(a, b)` into the name and its arguments, if the tokens have
/// that shape: one name, possibly dotted (`m.member`), and one pair of
/// parentheses that encloses everything after it. A comma separates two
/// arguments when it is inside no further parenthesis or brace.
pub(super) fn split_canonical(tokens: &[Token]) -> Option<(String, Vec<Vec<Token>>)> {
    let open = tokens
        .iter()
        .position(|t| t.text == "(" && t.kind == TokenKind::Symbol)?;
    if open == 0 || relational::closing(tokens, open) != Some(tokens.len()) {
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
    if !dotted || head.len().is_multiple_of(2) {
        return None;
    }
    let name = head.iter().map(|t| t.text.as_str()).collect::<String>();
    let inner = &tokens[open + 1..tokens.len() - 1];
    let mut args = Vec::new();
    let mut current = Vec::new();
    let mut depth = 0;
    for token in inner {
        if token.kind == TokenKind::Symbol {
            match token.text.as_str() {
                "(" | "{" => depth += 1,
                ")" | "}" => depth -= 1,
                "," if depth == 0 => {
                    args.push(std::mem::take(&mut current));
                    continue;
                }
                _ => {}
            }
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
        check(source, "test", Level::Formal, &NoImports)
            .diagnostics
            .iter()
            .map(|d| (d.rule, d.pos.line, d.pos.column))
            .collect()
    }

    #[test]
    fn the_baseline_checks_clean() {
        let checked = check(BASELINE, "test", Level::Formal, &NoImports);
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        assert_eq!(checked.module.facts[0].to_string(), "member(Alice, CERN)");
        let claim = checked.module.claims[0].atom.as_ref().expect("an atom");
        assert_eq!(claim.to_string(), "member(Bob, CERN)");
    }

    #[test]
    fn every_spelling_is_the_same_atom() {
        let source =
            format!("{BASELINE}claim A {{ member(Bob, CERN) }}\nclaim B {{ CERN contains Bob }}\n");
        let checked = check(&source, "test", Level::Formal, &NoImports);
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
        assert!(rules("type prove\n").is_empty());
        let ontology = |source: &str| -> Vec<(&'static str, u32, u32)> {
            check(source, "test", Level::OntologyOnly, &NoImports)
                .diagnostics
                .iter()
                .map(|d| (d.rule, d.pos.line, d.pos.column))
                .collect()
        };
        assert_eq!(ontology("goal G { a }\ntype P\n"), [("LEN-L0-001", 1, 1)]);
        assert_eq!(ontology("claim C { a }\ntype P\n"), [("LEN-L0-001", 1, 1)]);
    }

    const FAMILY: &str = "\
type Person
type City
const Alice, Bob, Carol: Person
const Minsk: City
rel parent(x: Person, y: Person)
rel ancestor(x: Person, y: Person)
rel lives(x: Person, c: City)
fact parent(Alice, Bob)
fact parent(Bob, Carol)
fact lives(Bob, Minsk)
rule Direct { forall x: Person, y: Person { parent(x, y) implies ancestor(x, y) } }
rule Through(x: Person, z: Person) {
    forall y: Person { parent(x, y) and ancestor(y, z) implies ancestor(x, z) }
}
";

    #[test]
    fn a_rule_is_an_ontology_declaration_that_states_an_implication() {
        let checked = check(FAMILY, "test", Level::OntologyOnly, &NoImports);
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        let stated: Vec<String> = checked
            .module
            .rules
            .iter()
            .map(|r| r.proposition().expect("a proposition").to_string())
            .collect();
        assert_eq!(
            stated,
            [
                "forall x: Person, y: Person { parent(x, y) implies ancestor(x, y) }",
                "forall x: Person, z: Person { forall y: Person { (parent(x, y) and \
                 ancestor(y, z)) implies ancestor(x, z) } }",
            ]
        );
        // A rule is not a claim: it is declared, never put up for judgment.
        assert!(checked.module.claims.is_empty());

        let rules = |extra: &str| -> Vec<(&'static str, u32, u32)> {
            check(
                &format!("{FAMILY}{extra}"),
                "test",
                Level::OntologyOnly,
                &NoImports,
            )
            .diagnostics
            .iter()
            .map(|d| (d.rule, d.pos.line, d.pos.column))
            .collect()
        };
        assert_eq!(
            rules("rule Bare { ancestor(Alice, Bob) }\n"),
            [("LEN-RULE-001", 15, 13)]
        );
        assert_eq!(
            rules("rule Two { parent(Alice, Bob) implies ancestor(Alice, Bob)\n lives(Bob, Minsk) }\n"),
            [("LEN-RULE-001", 16, 2)]
        );
        assert_eq!(
            rules("rule Typed { forall c: City { lives(Alice, c) implies parent(Alice, c) } }\n"),
            [("LEN-TYPE-001", 15, 69)]
        );
        assert_eq!(
            rules("rule Direct { parent(Alice, Bob) implies ancestor(Alice, Bob) }\n"),
            [("LEN-NAME-002", 15, 6)]
        );
    }

    #[test]
    fn a_query_is_a_typed_conjunction_of_atoms() {
        let source = format!(
            "{FAMILY}query Descendants {{ ancestor(Alice, x: Person) }}\n\
             ?- ancestor(Alice, Carol)\n?- ancestor(Alice, x: Person) and lives(x, c: City)\n"
        );
        let checked = check(&source, "test", Level::OntologyOnly, &NoImports);
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        let names: Vec<&str> = checked
            .module
            .queries
            .iter()
            .map(|q| q.name.as_str())
            .collect();
        assert_eq!(names, ["Descendants", "?1", "?2"]);
        assert_eq!(
            checked.module.queries[2].proposition().to_string(),
            "ancestor(Alice, x) and lives(x, c)"
        );

        let rules = |extra: &str| -> Vec<(&'static str, u32, u32)> {
            check(
                &format!("{FAMILY}{extra}"),
                "test",
                Level::OntologyOnly,
                &NoImports,
            )
            .diagnostics
            .iter()
            .map(|d| (d.rule, d.pos.line, d.pos.column))
            .collect()
        };
        assert_eq!(
            rules("?- not ancestor(Alice, Bob)\n"),
            [("LEN-QUERY-001", 15, 4)]
        );
        // A variable has the type its position in the relation requires, is
        // typed once, and a bare name that is no constant is no variable.
        assert_eq!(
            rules("?- ancestor(Alice, c: City)\n"),
            [("LEN-TYPE-001", 15, 20)]
        );
        assert_eq!(
            rules("?- parent(x: Person, y: Person) and ancestor(y: Person, x)\n"),
            [("LEN-NAME-002", 15, 46)]
        );
        assert_eq!(
            rules("?- ancestor(Alice, somebody)\n"),
            [("LEN-NAME-001", 15, 20)]
        );
        // A rule the native engine cannot read is named, and not applied.
        assert_eq!(
            rules(
                "rule Open { forall x: Person { parent(x, x) implies not ancestor(x, x) } }\n\
                 ?- ancestor(Alice, Bob)\n"
            ),
            [("LEN-QUERY-002", 16, 1)]
        );
    }

    #[test]
    fn a_file_states_the_name_its_path_gives() {
        let rules = |source: &str| -> Vec<(&'static str, u32, u32)> {
            check_file(source, "a.b", Level::Formal, &NoImports)
                .diagnostics
                .iter()
                .map(|d| (d.rule, d.pos.line, d.pos.column))
                .collect()
        };
        assert_eq!(rules("// a note\nmodule a.b\ntype P\n"), []);
        assert_eq!(rules("// a note\ntype P\n"), [("LEN-MODULE-001", 1, 1)]);
        assert_eq!(rules("module a.c\ntype P\n"), [("LEN-MODULE-002", 1, 8)]);
        let missing = check_file("type P\n", "a.b", Level::Formal, &NoImports);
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
    fn an_import_brings_the_forms_it_names() {
        let source = "from base import Person, Organization, member.english, Bob, CERN\n\
                      claim C { Bob belongs_to CERN }\n";
        let checked = check(source, "test", Level::Formal, &One(BASELINE));
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        assert!(checked.module.relations.is_empty());
        let rules_of = |source: &str| -> Vec<(&'static str, u32, u32)> {
            check(source, "test", Level::Formal, &One(BASELINE))
                .diagnostics
                .iter()
                .map(|d| (d.rule, d.pos.line, d.pos.column))
                .collect()
        };
        // The relation's name brings none of its notation.
        assert_eq!(
            rules_of("from base import member, Bob, CERN\nclaim C { Bob belongs_to CERN }\n"),
            [("LEN-ATOM-001", 2, 11)]
        );
        // One form is taken and the other is not.
        assert_eq!(
            rules_of("from base import member.english, Bob, CERN\nclaim C { CERN contains Bob }\n"),
            [("LEN-ATOM-001", 2, 11)]
        );
        // A form brings notation and does not bind the relation's name.
        assert_eq!(
            rules_of("from base import member.english, Bob, CERN\nclaim C { member(Bob, CERN) }\n"),
            [("LEN-NAME-001", 2, 11)]
        );
        // `r.*` takes every public form of the declaration.
        assert_eq!(
            rules_of(
                "from base import member.*, Bob, CERN\n\
                 claim C { Bob belongs_to CERN and CERN contains Bob }\n"
            ),
            []
        );
        // A form the relation does not have, and forms of what has none.
        assert_eq!(
            rules_of("from base import member.french\n"),
            [("LEN-IMPORT-002", 1, 25)]
        );
        assert_eq!(
            rules_of("from base import Person.english\n"),
            [("LEN-IMPORT-010", 1, 18)]
        );
        // A form keeps its identity: `as` does not rename one.
        assert_eq!(
            rules_of("from base import member.english as short\n"),
            [("LEN-SYNTAX-001", 1, 33)]
        );
        let missing = check(
            "from base import Nothing\nfrom nowhere import X\n",
            "test",
            Level::Formal,
            &One(BASELINE),
        );
        let seen: Vec<&str> = missing.diagnostics.iter().map(|d| d.rule).collect();
        assert_eq!(seen, ["LEN-IMPORT-002", "LEN-IMPORT-001"]);
    }

    /// Modules by path.
    struct Many(&'static [(&'static str, &'static str)]);

    impl Loader for Many {
        fn load(&self, module: &str) -> Option<String> {
            let found = self.0.iter().find(|(path, _)| *path == module);
            found.map(|(_, source)| (*source).to_string())
        }
    }

    const PEOPLE: &str = "\
type Person
private type Secret
const Alice, Bob: Person
private const Carol: Person
rel knows(x: Person, y: Person) {
    form english: x knows y
    private form short: x k y
}
private rel hidden(x: Person)
claim Friends { knows(Alice, Bob) }
";
    const PLACES: &str = "type Place\nconst Alice, Geneva: Place\n";
    const LIBRARY: &[(&str, &str)] = &[
        ("lib.people", PEOPLE),
        ("lib.places", PLACES),
        ("other.people", "type Person\n"),
        ("lib", "import lib.people\n"),
        ("loop.a", "import loop.b\n"),
        ("loop.b", "import loop.c\n"),
        ("loop.c", "import loop.a\n"),
    ];

    fn checked_as(path: &str, source: &str) -> Checked {
        check(source, path, Level::Formal, &Many(LIBRARY))
    }

    fn found(source: &str) -> Vec<(&'static str, u32, u32)> {
        checked_as("test", source)
            .diagnostics
            .iter()
            .map(|d| (d.rule, d.pos.line, d.pos.column))
            .collect()
    }

    fn value(diagnostic: &Diagnostic, field: &str) -> String {
        let found = diagnostic.fields.iter().find(|(name, _)| *name == field);
        found.map(|(_, value)| value.clone()).unwrap_or_default()
    }

    #[test]
    fn import_binds_the_last_segment_of_the_module() {
        let source = "import lib.people\nimport lib.places as where\n\
                      const Dan: people.Person\nconst Bern: where.Place\n\
                      rel lives(x: people.Person, y: where.Place)\n\
                      fact people.knows(people.Alice, Dan)\nfact lives(Dan, where.Geneva)\n";
        let checked = checked_as("test", source);
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        let facts: Vec<String> = checked.module.facts.iter().map(Atom::to_string).collect();
        assert_eq!(
            facts,
            [
                "lib.people.knows(lib.people.Alice, Dan)",
                "lives(Dan, lib.places.Geneva)"
            ]
        );
        // The alias is the only name bound, and the full path is not one.
        assert_eq!(
            found("import lib.places as where\nconst B: places.Place\n"),
            [("LEN-NAME-001", 2, 10)]
        );
        assert_eq!(
            found("import lib.people\nconst B: lib.people.Person\n"),
            [("LEN-NAME-001", 2, 10)]
        );
    }

    #[test]
    fn a_bare_name_after_import_names_both_spellings() {
        let checked = checked_as("test", "import lib.people\nconst Dan: Person\n");
        let [diagnostic] = &checked.diagnostics[..] else {
            panic!("expected one diagnostic: {:?}", checked.diagnostics);
        };
        assert_eq!(diagnostic.rule, "LEN-IMPORT-004");
        assert_eq!((diagnostic.pos.line, diagnostic.pos.column), (2, 12));
        assert_eq!(value(diagnostic, "qualified"), "people.Person");
        assert!(diagnostic.message.contains("from lib.people import Person"));
        // A private declaration is reached by no importer, qualified or not.
        assert_eq!(
            found("import lib.people\nconst Dan: people.Secret\n"),
            [("LEN-IMPORT-002", 2, 12)]
        );
        assert_eq!(
            found("from lib.people import Carol\n"),
            [("LEN-IMPORT-002", 1, 24)]
        );
    }

    #[test]
    fn import_brings_no_notation() {
        // `import` binds the module's name and nothing else.
        assert_eq!(
            found("import lib.people\nfact people.Alice knows people.Bob\n"),
            [("LEN-ATOM-001", 2, 6)]
        );
        // A `from` statement beside it names the form.
        let source = "import lib.people\nfrom lib.people import knows.english\n\
                      fact people.Alice knows people.Bob\n";
        let checked = checked_as("test", source);
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        assert_eq!(
            checked.module.facts[0].to_string(),
            "lib.people.knows(lib.people.Alice, lib.people.Bob)"
        );
        // A private form is offered to no importer.
        assert_eq!(
            found("from lib.people import knows.short\n"),
            [("LEN-IMPORT-002", 1, 30)]
        );
    }

    #[test]
    fn two_imported_forms_do_not_share_a_pattern() {
        const OTHER: &str = "type Person\nrel acquainted(x: Person, y: Person) {\n    \
                             form english: x knows y\n    form long: x has_met y\n}\n";
        let modules: &[(&str, &str)] = &[("lib.people", PEOPLE), ("other", OTHER)];
        let found = |source: &str| -> Vec<(&'static str, u32, u32)> {
            check(source, "test", Level::Formal, &Many(modules))
                .diagnostics
                .iter()
                .map(|d| (d.rule, d.pos.line, d.pos.column))
                .collect()
        };
        // The clash is reported at the import that brings the second form.
        let source = "from lib.people import knows.english\nfrom other import acquainted.english\n";
        let checked = check(source, "test", Level::Formal, &Many(modules));
        let [diagnostic] = &checked.diagnostics[..] else {
            panic!("expected one diagnostic: {:?}", checked.diagnostics);
        };
        assert_eq!(diagnostic.rule, "LEN-IMPORT-011");
        assert_eq!((diagnostic.pos.line, diagnostic.pos.column), (2, 19));
        assert_eq!(value(diagnostic, "name"), "other.acquainted.english");
        assert_eq!(value(diagnostic, "conflicts"), "lib.people.knows.english");
        // Taking a different form of each, or leaving one out, is the remedy.
        assert_eq!(
            found("from lib.people import knows.english\nfrom other import acquainted.long\n"),
            []
        );
        assert_eq!(
            found(
                "from lib.people import *\n\
                 from other import * except (Person, acquainted.english)\n"
            ),
            []
        );
        assert_eq!(
            found("from lib.people import *\nfrom other import * except Person\n"),
            [("LEN-IMPORT-011", 2, 1)]
        );
        // Taking one form twice changes nothing.
        assert_eq!(
            found("from lib.people import knows.english, knows.*\nfrom lib.people import *\n"),
            []
        );
    }

    #[test]
    fn two_imports_do_not_bind_one_module_name_to_two_modules() {
        let checked = checked_as("test", "import lib.people\nimport other.people\n");
        let [diagnostic] = &checked.diagnostics[..] else {
            panic!("expected one diagnostic: {:?}", checked.diagnostics);
        };
        assert_eq!(
            (diagnostic.rule, diagnostic.pos.line),
            ("LEN-IMPORT-005", 2)
        );
        assert_eq!(value(diagnostic, "bound"), "lib.people");
        assert_eq!(found("import lib.people\nimport lib.people\n"), []);
        assert_eq!(
            found("import lib.people\nimport other.people as others\n"),
            []
        );
    }

    #[test]
    fn from_binds_names_a_star_and_exceptions() {
        let source = "from lib.people import Person as Human, knows as acquainted, Bob\n\
                      from lib.people import knows.english\n\
                      const Dan: Human\nfact acquainted(Dan, Bob)\nfact Bob knows Dan\n";
        let checked = checked_as("test", source);
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        assert_eq!(
            checked.module.constants,
            [("Dan".to_string(), "lib.people.Person".to_string(), false)]
        );
        // `from` binds neither the module's name nor a name it does not list.
        assert_eq!(
            found("from lib.people import Person\nconst D: people.Person\n"),
            [("LEN-NAME-001", 2, 10)]
        );
        assert_eq!(
            found("from lib.people import Person as Human\nconst D: Person\n"),
            [("LEN-NAME-001", 2, 10)]
        );
        assert_eq!(
            found("from lib.people import *\nconst Dan: Person\nfact knows(Dan, Alice)\n"),
            []
        );
        assert_eq!(
            found("from lib.people import * except (Alice, Bob)\nconst Alice: Person\n"),
            []
        );
        assert_eq!(
            found("from lib.people import * except Person\nconst Dan: Person\n"),
            [("LEN-NAME-001", 2, 12)]
        );
        assert_eq!(
            found("from lib.people import * except (Person, Nobody)\n"),
            [("LEN-IMPORT-002", 1, 42)]
        );
        // A star brings every public form, but for those `except` lists.
        assert_eq!(
            found("from lib.people import *\nfact Alice knows Bob\n"),
            []
        );
        assert_eq!(
            found("from lib.people import * except knows.english\nfact Alice knows Bob\n"),
            [("LEN-ATOM-001", 2, 6)]
        );
        assert_eq!(
            found(
                "from lib.people import * except (knows.*)\n\
                 fact knows(Alice, Bob)\nfact Alice knows Bob\n"
            ),
            [("LEN-ATOM-001", 3, 6)]
        );
        assert_eq!(
            found("from lib.people import * except knows.french\n"),
            [("LEN-IMPORT-002", 1, 39)]
        );
    }

    #[test]
    fn the_modules_own_name_wins() {
        let source = "from lib.people import *\nimport lib.people\ntype Place\n\
                      const Alice: Place\nrel at(x: Person, y: Place)\n\
                      fact at(people.Alice, Alice)\n";
        let checked = checked_as("test", source);
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        assert_eq!(
            checked.module.facts[0].to_string(),
            "at(lib.people.Alice, Alice)"
        );
        // A form of the module's own wins over an imported one it matches.
        let source = "from lib.people import *\nrel trusts(a: Person, b: Person) {\n    \
                      form english: a knows b\n}\nfact Alice knows Bob\n";
        let checked = checked_as("test", source);
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        assert_eq!(checked.module.facts[0].relation, "trusts");
    }

    #[test]
    fn a_name_two_imports_bind_is_ambiguous_where_it_is_used() {
        let unused = "from lib.people import *\nfrom lib.places import *\n\
                      const Dan: Person\nconst Bern: Place\n";
        assert_eq!(found(unused), []);
        let used = format!("{unused}fact knows(Dan, Alice)\n");
        let checked = checked_as("test", &used);
        let [diagnostic] = &checked.diagnostics[..] else {
            panic!("expected one diagnostic: {:?}", checked.diagnostics);
        };
        assert_eq!(diagnostic.rule, "LEN-IMPORT-006");
        assert_eq!((diagnostic.pos.line, diagnostic.pos.column), (5, 17));
        assert_eq!(
            value(diagnostic, "candidates"),
            "lib.people.Alice, lib.places.Alice"
        );
        // Binding one declaration twice is not an error.
        assert_eq!(
            found(
                "from lib.people import *\nfrom lib.people import Alice, Bob as Alice2\n\
                 fact knows(Alice, Alice2)\n"
            ),
            []
        );
    }

    #[test]
    fn imports_form_no_cycle() {
        let checked = checked_as("loop.a", "import loop.b\n");
        let [diagnostic] = &checked.diagnostics[..] else {
            panic!("expected one diagnostic: {:?}", checked.diagnostics);
        };
        assert_eq!(
            (diagnostic.rule, diagnostic.pos.line),
            ("LEN-IMPORT-003", 1)
        );
        assert_eq!(
            value(diagnostic, "cycle"),
            "loop.a -> loop.b -> loop.c -> loop.a"
        );
        let itself = checked_as("test", "import test\n");
        assert_eq!(value(&itself.diagnostics[0], "cycle"), "test -> test");
        // A cycle the module is not part of is reported in its own modules.
        assert_eq!(found("import loop.a\n"), []);
    }

    #[test]
    fn a_parent_that_imports_its_child_is_warned() {
        let checked = checked_as("lib", "import lib.people\n");
        let [diagnostic] = &checked.diagnostics[..] else {
            panic!("expected one diagnostic: {:?}", checked.diagnostics);
        };
        assert_eq!(diagnostic.rule, "LEN-IMPORT-008");
        assert_eq!(diagnostic.severity, crate::core::Severity::Warning);
        // A child may import its parent.
        assert_eq!(
            checked_as("lib.people.more", "import lib.people\n")
                .diagnostics
                .len(),
            0
        );
    }

    #[test]
    fn a_public_declaration_mentions_no_private_one() {
        let source = "private type Secret\ntype Open\nrel r(x, y: Secret, z: Rel(Open, Secret))\n\
                      const S: Secret\nclaim C(s: Secret) { r(s, s, q) }\n\
                      private rel p(x: Secret)\nprivate const T: Secret\n\
                      claim D { p(T) }\nprivate claim E { p(T) }\n\
                      private rel q(x: Open, y: Secret)\n";
        assert_eq!(
            found(source),
            [
                // Once for the relation, where the type is first written.
                ("LEN-VIS-001", 3, 13),
                ("LEN-VIS-001", 4, 10),
                ("LEN-VIS-001", 5, 12),
                ("LEN-VIS-002", 8, 11),
            ]
        );
    }

    /// A loader whose every module has two sources.
    struct Twice;

    impl Loader for Twice {
        fn load(&self, _module: &str) -> Option<String> {
            Some(String::new())
        }

        fn conflict(&self, module: &str) -> Option<Conflict> {
            Some(Conflict {
                rule: "LEN-MODULE-005",
                message: format!("`{module}` is under two module roots"),
                fields: vec![("module", module.to_string())],
            })
        }
    }

    #[test]
    fn a_module_with_two_sources_is_reported_at_the_import_and_at_the_file() {
        let seen = |source: &str| -> Vec<(&'static str, u32, u32)> {
            check_file(source, "a", Level::Formal, &Twice)
                .diagnostics
                .iter()
                .map(|d| (d.rule, d.pos.line, d.pos.column))
                .collect()
        };
        assert_eq!(seen("module a\n"), [("LEN-MODULE-005", 1, 8)]);
        assert_eq!(
            seen("module a\nimport b\n"),
            [("LEN-MODULE-005", 1, 8), ("LEN-MODULE-005", 2, 1)]
        );
    }
}
