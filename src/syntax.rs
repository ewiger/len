//! Lexer, parser and syntax tree of LEN, and the level gate (LEN-0002, LEN-0003).
//!
//! L0 declares the vocabulary, the facts, the rules, and the queries asked of
//! them. Forms spell relational expressions; L1 adds claims and goals.
//! Native implementations live in extensions, never in LEN source.

use std::fmt;

/// A position in a source file, counted from 1 in characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Pos {
    pub line: u32,
    pub column: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        })
    }
}

/// One finding about a source, identified by a stable rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub rule: &'static str,
    pub severity: Severity,
    pub pos: Pos,
    pub message: String,
    /// Named values a test may compare, such as the claim or the form involved.
    pub fields: Vec<(&'static str, String)>,
}

impl Diagnostic {
    pub fn error(rule: &'static str, pos: Pos, message: impl Into<String>) -> Self {
        Diagnostic {
            rule,
            severity: Severity::Error,
            pos,
            message: message.into(),
            fields: Vec::new(),
        }
    }

    pub fn warning(rule: &'static str, pos: Pos, message: impl Into<String>) -> Self {
        Diagnostic {
            severity: Severity::Warning,
            ..Diagnostic::error(rule, pos, message)
        }
    }

    #[must_use]
    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.fields.push((name, value.into()));
        self
    }
}

/// The level of a run (LEN-0002).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Formal-level constructs are errors.
    OntologyOnly,
    /// The default: the ontology level and the formal level.
    Formal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Ident,
    Number,
    Str,
    Symbol,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub text: String,
    pub pos: Pos,
    /// The index of the token's first character in the source.
    pub offset: usize,
}

impl Token {
    fn is(&self, text: &str) -> bool {
        self.kind != TokenKind::Str && self.text == text
    }
}

/// Splits a source into tokens. Any character is a token of some kind, so
/// that an unknown symbol is reported where it stands.
pub fn lex(source: &str) -> Vec<Token> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let (mut i, mut line, mut column) = (0usize, 1u32, 1u32);
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            i += 1;
            line += 1;
            column = 1;
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            column += 1;
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        let start = i;
        let pos = Pos { line, column };
        let kind = if c.is_alphabetic() || c == '_' {
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            TokenKind::Ident
        } else if c.is_ascii_digit() {
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            TokenKind::Number
        } else if c == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' && chars[i] != '\n' {
                i += if chars[i] == '\\' { 2 } else { 1 };
            }
            i = (i + 1).min(chars.len());
            TokenKind::Str
        } else {
            i += 1;
            TokenKind::Symbol
        };
        let text: String = chars[start..i.min(chars.len())].iter().collect();
        column += u32::try_from(i.min(chars.len()) - start).unwrap_or(u32::MAX);
        tokens.push(Token {
            kind,
            text,
            pos,
            offset: start,
        });
    }
    tokens
}

/// Keywords of the ontology level.
pub const ONTOLOGY_KEYWORDS: &[&str] = &[
    "module", "import", "from", "as", "except", "type", "const", "rel", "form", "fact", "rule",
    "query", "private", "internal", "fn", "decl",
];
/// Formal mechanisms; domain-specific words remain available to library forms.
/// A claim is a proposition put up for judgment, which is formal reasoning.
pub const FORMAL_KEYWORDS: &[&str] = &["claim", "goal"];
/// The words of compound propositions (L1). They are expression syntax, not
/// declarations.
pub const CONNECTIVES: &[&str] = &["and", "or", "not", "implies", "forall", "exists"];

pub fn is_reserved(word: &str) -> bool {
    ONTOLOGY_KEYWORDS.contains(&word)
        || FORMAL_KEYWORDS.contains(&word)
        || CONNECTIVES.contains(&word)
        || matches!(
            word,
            "ClaimRef"
                | "RuleRef"
                | "TypeRef"
                | "GoalRef"
                | "RelationRef"
                | "FormRef"
                | "String"
                | "Integer"
                | "Boolean"
                | "Prop"
                | "true"
                | "false"
        )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Name {
    pub text: String,
    pub pos: Pos,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypeRef {
    Named(Name),
    /// `Rel(A, B)`: the type of relations with that signature.
    Rel(Vec<TypeRef>, Pos),
    Fn(Vec<TypeRef>, Box<TypeRef>, Pos),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Param {
    pub name: Name,
    pub ty: TypeRef,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    pub pos: Pos,
    /// The dotted module path.
    pub module: Vec<Name>,
    pub binds: Binds,
}

/// What an import statement binds (LEN-0016).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Binds {
    /// `import a.b` binds `b`, and `import a.b as c` binds `c`: the name of
    /// the module, through which its declarations are written.
    Module { alias: Option<Name> },
    /// `from m import a as b, r.f`: the names and the forms taken.
    Names(Vec<Taken>),
    /// `from m import * except (a, r.f)`: every public name and form but
    /// those listed.
    All { except: Vec<Taken> },
}

/// One entry of a `from` statement: a declaration by its name, or notation
/// by the identity of a form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    pub name: Name,
    pub forms: TakenForms,
    /// Another name for the declaration. A form has none.
    pub alias: Option<Name>,
}

/// Which notation an entry of a `from` statement names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TakenForms {
    /// `r`: the declaration and none of its forms.
    None,
    /// `r.f`: one form.
    One(Name),
    /// `r.*`: every public form of the declaration.
    All,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormDecl {
    pub pos: Pos,
    pub name: Name,
    pub pattern: Vec<Token>,
    /// The row patterns of a scoped form, outermost first: each but the
    /// last is the header of the level below it. Empty when the form has no
    /// scope.
    pub scope: Vec<Vec<Token>>,
    pub private: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Import(Import),
    Type {
        name: Name,
        private: bool,
        fields: Option<Vec<Param>>,
    },
    Const {
        names: Vec<Name>,
        ty: Name,
        private: bool,
    },
    Object {
        name: Name,
        ty: Name,
        fields: Vec<(Name, Value)>,
        private: bool,
    },
    Rel {
        name: Name,
        params: Vec<Param>,
        forms: Vec<FormDecl>,
        private: bool,
    },
    Fn {
        name: Name,
        params: Vec<Param>,
        result: TypeRef,
        forms: Vec<FormDecl>,
        private: bool,
    },
    /// A composite form (LEN-0019): notation a module declares for a
    /// proposition over its own typed parameters.
    Form {
        pos: Pos,
        name: Name,
        params: Vec<Param>,
        pattern: Vec<Token>,
        /// One proposition; more than one is reported by the elaborator.
        body: Vec<Prop>,
        private: bool,
    },
    /// The tokens of the atom, to be read after name resolution, because the
    /// forms in scope decide the parse.
    Fact {
        pos: Pos,
        atom: Expression,
    },
    Claim {
        name: Name,
        params: Vec<Param>,
        /// One proposition for each proposition written at the top of the
        /// body; more than one is reported by the elaborator.
        body: Vec<Prop>,
        private: bool,
    },
    /// A declared inference principle. Declaring it applies it nowhere: a
    /// query applies the rules in scope, and a resolver the ones it selects.
    Rule {
        name: Name,
        params: Vec<Param>,
        /// As for a claim: one proposition, checked by the elaborator.
        body: Vec<Prop>,
        private: bool,
    },
    /// A question asked of the facts and rules in scope. `?-` writes one
    /// without a name.
    Query {
        pos: Pos,
        name: Option<Name>,
        /// The variables of the pattern, each with the type written at its
        /// first occurrence.
        params: Vec<Param>,
        body: Vec<Prop>,
    },
    Goal {
        name: Name,
        /// The unknowns a resolver is asked to supply (LEN-0019).
        params: Vec<Param>,
        /// The requested propositions, conjoined.
        body: Vec<Prop>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Value {
    pub pos: Pos,
    pub kind: ValueKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValueKind {
    Ref(Name),
    String(String),
    Integer(i64),
    Boolean(bool),
    Record(Vec<(Name, Value)>),
}

/// Relational notation: a scope supplies shared arguments, never assertion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expression {
    pub tokens: Vec<Token>,
    pub rows: Option<Vec<Expression>>,
}

/// A quantifier of a compound proposition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quantifier {
    Forall,
    Exists,
}

/// A proposition as written. Its leaves are read after name resolution,
/// because the forms in scope decide their parse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Prop {
    Leaf(Expression),
    Not(Pos, Box<Prop>),
    And(Pos, Vec<Prop>),
    Or(Pos, Vec<Prop>),
    Implies(Pos, Box<Prop>, Box<Prop>),
    Quantified {
        pos: Pos,
        quantifier: Quantifier,
        binders: Vec<Param>,
        body: Box<Prop>,
    },
}

impl Prop {
    /// Where the proposition starts.
    pub fn pos(&self) -> Pos {
        match self {
            Prop::Leaf(expr) => expr.tokens.first().map(|t| t.pos).unwrap_or_default(),
            Prop::Not(pos, _)
            | Prop::And(pos, _)
            | Prop::Or(pos, _)
            | Prop::Implies(pos, _, _)
            | Prop::Quantified { pos, .. } => *pos,
        }
    }

    /// The single relational expression, when the proposition is one.
    pub fn leaf(&self) -> Option<&Expression> {
        match self {
            Prop::Leaf(expr) => Some(expr),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Module {
    /// The name the source states with `module a.b` (LEN-0016). A `.len` file
    /// states one; the cells of a card do not.
    pub name: Option<Name>,
    pub items: Vec<Item>,
    /// Doc comments, by the line of the declaration they document: the
    /// `///` lines written directly above it, joined without their markers.
    pub docs: std::collections::BTreeMap<u32, String>,
}

/// The `///` blocks of a source, each by the line that follows it.
pub fn doc_comments(source: &str) -> std::collections::BTreeMap<u32, String> {
    let mut docs = std::collections::BTreeMap::new();
    let mut block: Vec<&str> = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let trimmed = line.trim_start();
        if let Some(text) = trimmed.strip_prefix("///") {
            block.push(text.strip_prefix(' ').unwrap_or(text));
            continue;
        }
        if !block.is_empty() {
            let line = u32::try_from(index + 1).unwrap_or(u32::MAX);
            docs.insert(line, block.join("\n"));
            block.clear();
        }
    }
    docs
}

/// Parses a module at the given level.
pub fn parse(source: &str, level: Level) -> (Module, Vec<Diagnostic>) {
    let mut parser = Parser {
        tokens: lex(source),
        at: 0,
        level,
        diagnostics: Vec::new(),
    };
    let mut module = Module {
        docs: doc_comments(source),
        ..Module::default()
    };
    let mut first = true;
    let mut declared = false;
    while parser.at < parser.tokens.len() {
        if parser.peek_is("module") {
            parser.module_statement(first, &mut module.name);
        } else if let Some(item) = parser.item() {
            match &item {
                Item::Import(import) if declared => parser.diagnostics.push(Diagnostic::error(
                    "LEN-IMPORT-007",
                    import.pos,
                    "imports come first, before every declaration of the module",
                )),
                Item::Import(_) => {}
                _ => declared = true,
            }
            module.items.push(item);
        }
        first = false;
    }
    (module, parser.diagnostics)
}

/// Reads the tokens of an argument as a proposition (LEN-0019). An argument
/// of a canonical call is any proposition. A capture of a form is one
/// `unary`: an atom, a negation, a quantified proposition, or a proposition
/// in parentheses, so that no precedence between forms is ever needed.
pub fn parse_argument(tokens: &[Token], unary: bool) -> Result<Prop, Diagnostic> {
    let mut parser = Parser {
        tokens: tokens.to_vec(),
        at: 0,
        level: Level::Formal,
        diagnostics: Vec::new(),
    };
    let prop = if unary {
        parser.unary()
    } else {
        parser.proposition()
    };
    if let Some(diagnostic) = parser.diagnostics.into_iter().next() {
        return Err(diagnostic);
    }
    match (prop, parser.tokens.get(parser.at)) {
        (Some(prop), None) => Ok(prop),
        (_, rest) => {
            let pos = rest.or(tokens.first()).map(|t| t.pos).unwrap_or_default();
            Err(Diagnostic::error(
                "LEN-ATOM-004",
                pos,
                "a proposition written as an argument of a form is one proposition: put a \
                 compound one in parentheses",
            ))
        }
    }
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
    level: Level,
    diagnostics: Vec<Diagnostic>,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn peek_is(&self, text: &str) -> bool {
        self.peek().is_some_and(|t| t.is(text))
    }

    fn eat(&mut self, text: &str) -> bool {
        let found = self.peek_is(text);
        if found {
            self.at += 1;
        }
        found
    }

    /// The position to report when something is missing: the next token, or
    /// the end of the last one.
    fn here(&self) -> Pos {
        match (self.peek(), self.tokens.last()) {
            (Some(t), _) => t.pos,
            (None, Some(last)) => Pos {
                line: last.pos.line,
                column: last.pos.column + u32::try_from(last.text.chars().count()).unwrap_or(0),
            },
            (None, None) => Pos { line: 1, column: 1 },
        }
    }

    fn syntax(&mut self, message: impl Into<String>) {
        let pos = self.here();
        self.diagnostics
            .push(Diagnostic::error("LEN-SYNTAX-001", pos, message));
    }

    fn expect(&mut self, text: &str) -> bool {
        if self.eat(text) {
            return true;
        }
        self.syntax(format!("expected `{text}`"));
        false
    }

    fn name(&mut self, what: &str) -> Option<Name> {
        match self.peek() {
            Some(t) if t.kind == TokenKind::Ident => {
                let name = Name {
                    text: t.text.clone(),
                    pos: t.pos,
                };
                self.at += 1;
                Some(name)
            }
            _ => {
                self.syntax(format!("expected {what}"));
                None
            }
        }
    }

    /// A name that a declaration introduces, which must not be a keyword.
    fn declared_name(&mut self, what: &str) -> Option<Name> {
        let name = self.name(what)?;
        if is_reserved(&name.text) {
            self.diagnostics.push(
                Diagnostic::error(
                    "LEN-NAME-003",
                    name.pos,
                    format!("`{}` is reserved and cannot name {what}", name.text),
                )
                .with("name", name.text.clone()),
            );
        }
        Some(name)
    }

    /// Skips the rest of the item that starts on `line`: the remaining tokens
    /// of that line, and any brace block or parenthesis they open.
    fn skip_item(&mut self, line: u32) {
        let mut depth = 0i32;
        while let Some(t) = self.peek() {
            if depth <= 0 && t.pos.line != line {
                break;
            }
            if t.kind == TokenKind::Symbol {
                match t.text.as_str() {
                    "{" | "(" => depth += 1,
                    "}" | ")" => depth -= 1,
                    _ => {}
                }
            }
            let closed = depth == 0 && t.is("}");
            self.at += 1;
            if closed {
                break;
            }
        }
    }

    /// `module a.b`: the name of the module, stated once, before everything
    /// else in the file (LEN-0016).
    fn module_statement(&mut self, first: bool, declared: &mut Option<Name>) {
        let keyword = self.tokens[self.at].clone();
        self.at += 1;
        if !self.on_line(keyword.pos.line) {
            self.syntax("expected a module name after `module`");
            return;
        }
        let Some(name) = self.path("a module name") else {
            self.skip_item(keyword.pos.line);
            return;
        };
        if self.on_line(keyword.pos.line) {
            self.syntax("expected the end of the line after the module name");
            self.skip_item(keyword.pos.line);
        }
        if let Some(existing) = declared {
            let message = format!("the module is already named `{}`", existing.text);
            self.diagnostics.push(
                Diagnostic::error("LEN-MODULE-003", keyword.pos, message)
                    .with("module", name.text.clone()),
            );
            return;
        }
        if !first {
            self.diagnostics.push(
                Diagnostic::error(
                    "LEN-MODULE-003",
                    keyword.pos,
                    "`module` is the first statement of a file, before every import",
                )
                .with("module", name.text.clone()),
            );
        }
        *declared = Some(name);
    }

    fn item(&mut self) -> Option<Item> {
        let first = self.peek()?.clone();
        let line = first.pos.line;
        if first.kind != TokenKind::Ident && !first.is("?") {
            self.syntax("expected a declaration");
            self.skip_item(line);
            return None;
        }
        let private = first.is("private");
        if private || self.internal() {
            self.at += 1;
        }
        let keyword = self.peek()?.clone();
        let word = keyword.text.as_str();
        if FORMAL_KEYWORDS.contains(&word) && self.level == Level::OntologyOnly {
            self.skip_item(line);
            self.diagnostics.push(
                Diagnostic::error(
                    "LEN-L0-001",
                    keyword.pos,
                    format!("`{word}` is a formal-level mechanism; this run is ontology-only"),
                )
                .with("construct", word),
            );
            return None;
        }
        let item = match word {
            "import" | "from" => {
                if private {
                    self.diagnostics.push(Diagnostic::error(
                        "LEN-VIS-003",
                        first.pos,
                        "`private` does not mark an import: an import is already private to \
                         its module",
                    ));
                }
                self.import()
            }
            "type" => self.type_decl(private),
            "const" => self.const_decl(private),
            "decl" => self.object_decl(private),
            "rel" => self.rel(private),
            "fn" => self.function(private),
            "form" => self.composite(private),
            "fact" => {
                if private {
                    // LEN-0016 leaves open whether a fact may be private.
                    self.diagnostics.push(Diagnostic::error(
                        "LEN-SPEC-001",
                        first.pos,
                        "whether a fact may be `private` is not yet specified; the fact is \
                         read as public",
                    ));
                }
                self.at += 1;
                let atom = self.expression()?;
                Some(Item::Fact {
                    pos: keyword.pos,
                    atom,
                })
            }
            "claim" => self.claim(private),
            "rule" => self.rule(private),
            "query" | "?" => {
                if private {
                    self.diagnostics.push(Diagnostic::error(
                        "LEN-VIS-003",
                        first.pos,
                        "a query asks a question and declares nothing that could be private",
                    ));
                }
                self.query()
            }
            "goal" => {
                if private {
                    self.diagnostics.push(Diagnostic::error(
                        "LEN-VIS-003",
                        first.pos,
                        "a goal is an operational request and cannot be private",
                    ));
                }
                self.relational_goal()
            }
            _ => {
                self.syntax(format!("`{word}` does not start a declaration"));
                None
            }
        };
        if item.is_none() {
            self.at = self.at.max(self.index_of(&keyword));
            self.skip_item(line);
        }
        item
    }

    /// Reports `internal` where a visibility is written. The word is passed
    /// over by the caller, and what it marks is read as public.
    fn internal(&mut self) -> bool {
        let Some(word) = self.peek().filter(|t| t.is("internal")) else {
            return false;
        };
        let pos = word.pos;
        self.diagnostics.push(Diagnostic::error(
            "LEN-VIS-004",
            pos,
            "`internal` is reserved for visibility across one package: mark the declaration \
             `private`, or leave it public",
        ));
        true
    }

    fn index_of(&self, token: &Token) -> usize {
        self.tokens
            .iter()
            .position(|t| t.pos == token.pos)
            .unwrap_or(self.at)
    }

    fn on_line(&self, line: u32) -> bool {
        self.peek().is_some_and(|t| t.pos.line == line)
    }

    /// A reference to a declaration: a name, or a dotted name such as
    /// `module.member`.
    fn path(&mut self, what: &str) -> Option<Name> {
        let mut name = self.name(what)?;
        while self.peek_is(".")
            && self
                .tokens
                .get(self.at + 1)
                .is_some_and(|t| t.kind == TokenKind::Ident)
        {
            self.at += 1;
            let next = self.name(what)?;
            name.text.push('.');
            name.text.push_str(&next.text);
        }
        Some(name)
    }

    fn import(&mut self) -> Option<Item> {
        let keyword = self.peek()?.clone();
        self.at += 1;
        let mut module = vec![self.name("a module path")?];
        while self.eat(".") {
            module.push(self.name("a module name")?);
        }
        if keyword.is("import") {
            let alias = if self.eat("as") {
                Some(self.declared_name("a module name")?)
            } else {
                None
            };
            return Some(Item::Import(Import {
                pos: keyword.pos,
                module,
                binds: Binds::Module { alias },
            }));
        }
        if !self.expect("import") {
            return None;
        }
        if self.eat("*") {
            let mut except = Vec::new();
            if self.eat("except") {
                if self.eat("(") {
                    loop {
                        except.push(self.taken("a name to leave out")?);
                        if !self.eat(",") {
                            break;
                        }
                    }
                    if !self.expect(")") {
                        return None;
                    }
                } else {
                    except.push(self.taken("a name to leave out")?);
                }
            }
            return Some(Item::Import(Import {
                pos: keyword.pos,
                module,
                binds: Binds::All { except },
            }));
        }
        let mut names = Vec::new();
        loop {
            let mut taken = self.taken("a name to import")?;
            if self.peek_is("as") {
                if taken.forms != TakenForms::None {
                    let pos = self.here();
                    self.diagnostics.push(Diagnostic::error(
                        "LEN-SYNTAX-001",
                        pos,
                        "a form is imported under its own identity: `as` renames a \
                         declaration, and a form's notation is its pattern",
                    ));
                    return None;
                }
                self.at += 1;
                taken.alias = Some(self.declared_name("an alias")?);
            }
            names.push(taken);
            if !self.eat(",") {
                break;
            }
        }
        Some(Item::Import(Import {
            pos: keyword.pos,
            module,
            binds: Binds::Names(names),
        }))
    }

    /// One entry of a `from` statement: `r`, `r.f` or `r.*`.
    fn taken(&mut self, what: &str) -> Option<Taken> {
        let name = self.name(what)?;
        let forms = if self.eat(".") {
            if self.eat("*") {
                TakenForms::All
            } else {
                TakenForms::One(self.name("a form of the declaration, or `*`")?)
            }
        } else {
            TakenForms::None
        };
        Some(Taken {
            name,
            forms,
            alias: None,
        })
    }

    fn type_decl(&mut self, private: bool) -> Option<Item> {
        self.at += 1;
        let name = self.declared_name("a type")?;
        if self.peek_is(":") && self.peek().is_some_and(|t| t.pos.line == name.pos.line) {
            let pos = self.here();
            self.diagnostics.push(Diagnostic::error(
                "LEN-SPEC-001",
                pos,
                "subtypes are not yet specified",
            ));
            self.skip_item(name.pos.line);
        }
        let fields = if self.eat("{") {
            let mut fields = Vec::new();
            while !self.peek_is("}") {
                let name = self.name("a field")?;
                if !self.expect(":") {
                    return None;
                }
                let ty = self.type_ref()?;
                fields.push(Param { name, ty });
                self.eat(",");
            }
            self.at += 1;
            Some(fields)
        } else {
            None
        };
        Some(Item::Type {
            name,
            private,
            fields,
        })
    }

    fn const_decl(&mut self, private: bool) -> Option<Item> {
        self.at += 1;
        let mut names = vec![self.declared_name("a constant")?];
        while self.eat(",") {
            names.push(self.declared_name("a constant")?);
        }
        if !self.expect(":") {
            return None;
        }
        let ty = self.path("a type")?;
        Some(Item::Const { names, ty, private })
    }

    fn type_ref(&mut self) -> Option<TypeRef> {
        let name = self.path("a type")?;
        if (name.text == "Rel" || name.text == "Fn") && self.eat("(") {
            let mut args = Vec::new();
            if !self.peek_is(")") {
                loop {
                    args.push(self.type_ref()?);
                    if !self.eat(",") {
                        break;
                    }
                }
            }
            if !self.expect(")") {
                return None;
            }
            return if name.text == "Fn" {
                if !self.expect("-") || !self.expect(">") {
                    return None;
                }
                Some(TypeRef::Fn(args, Box::new(self.type_ref()?), name.pos))
            } else {
                Some(TypeRef::Rel(args, name.pos))
            };
        }
        Some(TypeRef::Named(name))
    }

    /// An inline configuration object. Contents are checked against the
    /// optional record schema on its nominal type, never treated as facts.
    fn object_decl(&mut self, private: bool) -> Option<Item> {
        self.at += 1;
        let name = self.declared_name("an object")?;
        if !self.expect(":") {
            return None;
        }
        let ty = self.path("a type")?;
        let fields = self.object_fields()?;
        Some(Item::Object {
            name,
            ty,
            fields,
            private,
        })
    }

    fn object_fields(&mut self) -> Option<Vec<(Name, Value)>> {
        if !self.expect("{") {
            return None;
        }
        let mut fields = Vec::new();
        while !self.peek_is("}") {
            let name = self.name("a field")?;
            if !self.expect(":") {
                return None;
            }
            fields.push((name, self.value()?));
            self.eat(",");
        }
        self.at += 1;
        Some(fields)
    }

    fn value(&mut self) -> Option<Value> {
        let Some(first) = self.peek().cloned() else {
            self.syntax("expected a value");
            return None;
        };
        let kind = if first.is("{") {
            ValueKind::Record(self.object_fields()?)
        } else if first.kind == TokenKind::Str {
            self.at += 1;
            match serde_json::from_str::<String>(&first.text) {
                Ok(text) => ValueKind::String(text),
                Err(_) => {
                    self.syntax("expected a quoted string with valid escapes");
                    return None;
                }
            }
        } else if first.kind == TokenKind::Number || first.is("-") {
            self.at += 1;
            let text = if first.is("-") {
                let Some(digits) = self.peek().map(|t| t.text.clone()) else {
                    self.syntax("expected digits after `-`");
                    return None;
                };
                self.at += 1;
                format!("-{digits}")
            } else {
                first.text.clone()
            };
            match text.parse::<i64>() {
                Ok(number) => ValueKind::Integer(number),
                Err(_) => {
                    self.syntax("expected a signed 64-bit integer");
                    return None;
                }
            }
        } else if first.is("true") || first.is("false") {
            self.at += 1;
            ValueKind::Boolean(first.is("true"))
        } else {
            ValueKind::Ref(self.path("an object reference or a scalar value")?)
        };
        Some(Value {
            pos: first.pos,
            kind,
        })
    }

    fn function(&mut self, private: bool) -> Option<Item> {
        self.at += 1;
        let name = self.declared_name("a function")?;
        let params = self.params()?;
        if !self.expect("-") || !self.expect(">") {
            return None;
        }
        let result = self.type_ref()?;
        let forms = self.forms("function")?;
        Some(Item::Fn {
            name,
            params,
            result,
            forms,
            private,
        })
    }

    /// `form Name(params): pattern { proposition }`, at module level. The
    /// pattern is every token up to the brace that opens the body.
    fn composite(&mut self, private: bool) -> Option<Item> {
        let pos = self.here();
        self.at += 1;
        let name = self.declared_name("a form")?;
        let params = self.params()?;
        if !self.expect(":") {
            return None;
        }
        let mut pattern: Vec<Token> = Vec::new();
        while let Some(t) = self.peek() {
            // A declaration that starts a line ends a pattern with no body.
            let starts_line = pattern
                .last()
                .is_some_and(|last| last.pos.line != t.pos.line);
            let keyword = ONTOLOGY_KEYWORDS.contains(&t.text.as_str())
                || FORMAL_KEYWORDS.contains(&t.text.as_str());
            if t.is("{") || t.is("}") || (starts_line && t.kind == TokenKind::Ident && keyword) {
                break;
            }
            pattern.push(t.clone());
            self.at += 1;
        }
        if pattern.is_empty() {
            self.syntax("expected the pattern of the form");
            return None;
        }
        let body = self.propositions("form")?;
        Some(Item::Form {
            pos,
            name,
            params,
            pattern,
            body,
            private,
        })
    }

    fn params(&mut self) -> Option<Vec<Param>> {
        let mut params = Vec::new();
        if !self.expect("(") {
            return None;
        }
        if !self.peek_is(")") {
            loop {
                // `x, y: Person` gives both names the type that follows.
                let mut names = vec![self.declared_name("a parameter")?];
                while self.eat(",") {
                    names.push(self.declared_name("a parameter")?);
                }
                if !self.expect(":") {
                    return None;
                }
                let ty = self.type_ref()?;
                params.extend(names.into_iter().map(|name| Param {
                    name,
                    ty: ty.clone(),
                }));
                if !self.eat(",") {
                    break;
                }
            }
        }
        if !self.expect(")") {
            return None;
        }
        Some(params)
    }

    fn rel(&mut self, private: bool) -> Option<Item> {
        self.at += 1;
        let name = self.declared_name("a relation")?;
        let params = self.params()?;
        let forms = self.forms("relation")?;
        Some(Item::Rel {
            name,
            params,
            forms,
            private,
        })
    }

    /// The forms of a relation or of a function: an optional brace block of
    /// `form name: pattern`, each with the row patterns of its scope.
    fn forms(&mut self, what: &str) -> Option<Vec<FormDecl>> {
        let mut forms = Vec::new();
        if !self.eat("{") {
            return Some(forms);
        }
        while !self.peek_is("}") {
            let Some(start) = self.peek().cloned() else {
                self.syntax(format!("expected `}}` to close the {what}"));
                return None;
            };
            let form_private = self.eat("private");
            if !form_private && self.internal() {
                self.at += 1;
            }
            if !self.eat("form") {
                self.syntax("expected `form`");
                self.skip_item(start.pos.line);
                continue;
            }
            let form_name = self.declared_name("a form")?;
            if !self.expect(":") {
                self.skip_item(start.pos.line);
                continue;
            }
            let expression = self.expression()?;
            // One form declares every level of its scope: each level has
            // exactly one row pattern, which may be the header of the next.
            let mut scope = Vec::new();
            let mut rows = expression.rows;
            while let Some(level) = rows {
                let [row] = &level[..] else {
                    self.syntax("a scoped form has exactly one row pattern at each level");
                    return None;
                };
                scope.push(row.tokens.clone());
                rows = row.rows.clone();
            }
            forms.push(FormDecl {
                pos: start.pos,
                name: form_name,
                pattern: expression.tokens,
                scope,
                private: form_private,
            });
        }
        self.at += 1;
        Some(forms)
    }

    fn expression(&mut self) -> Option<Expression> {
        let Some(first) = self.peek().cloned() else {
            self.syntax("expected a relational expression");
            return None;
        };
        let mut tokens = Vec::new();
        let mut depth = 0i32;
        while let Some(t) = self.peek() {
            if depth == 0
                && (t.is("{")
                    || t.is("}")
                    || t.is(")")
                    || t.is("and")
                    || t.is("or")
                    || t.is("implies")
                    || (!tokens.is_empty() && t.pos.line != first.pos.line))
            {
                break;
            }
            if t.is("(") {
                depth += 1;
            }
            if t.is(")") {
                depth -= 1;
            }
            tokens.push(t.clone());
            self.at += 1;
        }
        if depth != 0 {
            self.syntax("unbalanced parentheses in expression");
            return None;
        }
        if tokens.is_empty() {
            self.syntax("expected a relational expression");
            return None;
        }
        let rows = if self.eat("{") {
            let mut rows = Vec::new();
            while !self.peek_is("}") {
                if self.peek().is_none() {
                    self.syntax("expected `}` to close the scope");
                    return None;
                }
                rows.push(self.expression()?);
                if self.eat("and") && self.peek_is("}") {
                    self.syntax("expected an expression after `and`");
                    return None;
                }
            }
            self.at += 1;
            if rows.is_empty() {
                self.syntax("a relational scope must contain a row");
                return None;
            }
            Some(rows)
        } else {
            None
        };
        Some(Expression { tokens, rows })
    }

    /// The propositions of a brace block, up to its `}`, which is consumed.
    fn propositions(&mut self, what: &str) -> Option<Vec<Prop>> {
        if !self.expect("{") {
            return None;
        }
        let mut props = Vec::new();
        while !self.peek_is("}") {
            if self.peek().is_none() {
                self.syntax(format!("expected `}}` to close the {what}"));
                return None;
            }
            props.push(self.proposition()?);
        }
        self.at += 1;
        if props.is_empty() {
            self.syntax(format!("the {what} must contain a proposition"));
            return None;
        }
        Some(props)
    }

    /// `p implies q`, right-associative and weakest.
    fn proposition(&mut self) -> Option<Prop> {
        let pos = self.here();
        let left = self.disjunction()?;
        if self.eat("implies") {
            let right = self.proposition()?;
            return Some(Prop::Implies(pos, Box::new(left), Box::new(right)));
        }
        Some(left)
    }

    fn disjunction(&mut self) -> Option<Prop> {
        let pos = self.here();
        let mut parts = vec![self.conjunction()?];
        while self.eat("or") {
            parts.push(self.conjunction()?);
        }
        Some(if parts.len() == 1 {
            parts.remove(0)
        } else {
            Prop::Or(pos, parts)
        })
    }

    fn conjunction(&mut self) -> Option<Prop> {
        let pos = self.here();
        let mut parts = vec![self.unary()?];
        while self.eat("and") {
            if self.peek_is("}") || self.peek_is("implies") || self.peek().is_none() {
                self.syntax("expected a proposition after `and`");
                return None;
            }
            parts.push(self.unary()?);
        }
        Some(if parts.len() == 1 {
            parts.remove(0)
        } else {
            Prop::And(pos, parts)
        })
    }

    fn unary(&mut self) -> Option<Prop> {
        let pos = self.here();
        if self.eat("not") {
            return Some(Prop::Not(pos, Box::new(self.unary()?)));
        }
        if self.peek_is("(") && !self.parenthesised_term() {
            self.at += 1;
            let inner = self.proposition()?;
            if !self.expect(")") {
                return None;
            }
            return Some(inner);
        }
        for (word, quantifier) in [
            ("forall", Quantifier::Forall),
            ("exists", Quantifier::Exists),
        ] {
            if self.eat(word) {
                let binders = self.binders()?;
                let body = self.propositions("quantified proposition")?;
                let body = if body.len() == 1 {
                    body.into_iter().next()?
                } else {
                    self.diagnostics.push(Diagnostic::error(
                        "LEN-CLAIM-001",
                        body[1].pos(),
                        "a quantified body is one proposition: join its parts with `and`",
                    ));
                    Prop::And(pos, body)
                };
                return Some(Prop::Quantified {
                    pos,
                    quantifier,
                    binders,
                    body: Box::new(body),
                });
            }
        }
        if self
            .peek()
            .is_some_and(|t| CONNECTIVES.contains(&t.text.as_str()))
        {
            self.syntax("expected a proposition");
            return None;
        }
        Some(Prop::Leaf(self.expression()?))
    }

    /// Whether the parenthesis here opens a term that begins a formed
    /// expression, `(a ∩ b) ⊆ c`, and not a proposition in parentheses. It
    /// does when its closing parenthesis is followed, on the same line, by
    /// something that continues an expression.
    fn parenthesised_term(&self) -> bool {
        let mut depth = 0i32;
        let mut at = self.at;
        while let Some(t) = self.tokens.get(at) {
            if t.is("(") {
                depth += 1;
            } else if t.is(")") {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            at += 1;
        }
        let (Some(close), Some(next)) = (self.tokens.get(at), self.tokens.get(at + 1)) else {
            return false;
        };
        next.pos.line == close.pos.line
            && !["and", "or", "implies", ")", "}", "{", ","]
                .iter()
                .any(|word| next.is(word))
    }

    /// `a, b: T, x: U`: names, each group with the type that follows it.
    fn binders(&mut self) -> Option<Vec<Param>> {
        let mut binders = Vec::new();
        loop {
            let mut names = vec![self.declared_name("a bound variable")?];
            while self.eat(",") {
                names.push(self.declared_name("a bound variable")?);
            }
            if !self.expect(":") {
                return None;
            }
            let ty = self.type_ref()?;
            binders.extend(names.into_iter().map(|name| Param {
                name,
                ty: ty.clone(),
            }));
            if !self.eat(",") {
                break;
            }
        }
        Some(binders)
    }

    /// `goal Name { .. }` asks whether; `goal Name(params) { .. }` asks which.
    fn relational_goal(&mut self) -> Option<Item> {
        self.at += 1;
        let name = self.declared_name("a goal")?;
        let params = if self.peek().is_some_and(|t| t.is("(")) {
            self.params()?
        } else {
            Vec::new()
        };
        let body = self.propositions("goal")?;
        Some(Item::Goal { name, params, body })
    }

    fn rule(&mut self, private: bool) -> Option<Item> {
        self.at += 1;
        let name = self.declared_name("a rule")?;
        let params = if self.peek_is("(") {
            self.params()?
        } else {
            Vec::new()
        };
        let body = self.propositions("rule")?;
        Some(Item::Rule {
            name,
            params,
            body,
            private,
        })
    }

    /// `query Name { pattern }`, or the anonymous `?- pattern`. A pattern
    /// is atoms joined by `and`; a variable is written with its type where
    /// it first occurs, `ancestor(Alice, who: Person)`, and bare after that.
    fn query(&mut self) -> Option<Item> {
        let keyword = self.peek()?.clone();
        self.at += 1;
        let (name, mut body) = if keyword.is("query") {
            let name = self.declared_name("a query")?;
            (Some(name), self.propositions("query")?)
        } else {
            let adjacent = self
                .peek()
                .is_some_and(|t| t.is("-") && t.offset == keyword.offset + 1);
            if !adjacent {
                self.syntax("expected `-`: an anonymous query is written `?-`");
                return None;
            }
            self.at += 1;
            if !self.on_line(keyword.pos.line) {
                self.syntax("expected a query after `?-`");
                return None;
            }
            (None, vec![self.proposition()?])
        };
        let mut params = Vec::new();
        for prop in &mut body {
            self.query_variables(prop, &mut params);
        }
        Some(Item::Query {
            pos: keyword.pos,
            name,
            params,
            body,
        })
    }

    /// Takes each `name: Type` out of a pattern, leaving the name where it
    /// stood, and collects the variables in the order they are introduced.
    fn query_variables(&mut self, prop: &mut Prop, params: &mut Vec<Param>) {
        match prop {
            Prop::Leaf(expr) => self.typed_names(expr, params),
            Prop::Not(_, inner) | Prop::Quantified { body: inner, .. } => {
                self.query_variables(inner, params);
            }
            Prop::And(_, parts) | Prop::Or(_, parts) => {
                for part in parts {
                    self.query_variables(part, params);
                }
            }
            Prop::Implies(_, a, b) => {
                self.query_variables(a, params);
                self.query_variables(b, params);
            }
        }
    }

    fn typed_names(&mut self, expr: &mut Expression, params: &mut Vec<Param>) {
        let tokens = std::mem::take(&mut expr.tokens);
        let ident = |i: usize| tokens.get(i).is_some_and(|t| t.kind == TokenKind::Ident);
        let mut i = 0;
        while i < tokens.len() {
            expr.tokens.push(tokens[i].clone());
            if !(ident(i) && tokens.get(i + 1).is_some_and(|t| t.is(":")) && ident(i + 2)) {
                i += 1;
                continue;
            }
            let mut ty = Name {
                text: tokens[i + 2].text.clone(),
                pos: tokens[i + 2].pos,
            };
            let mut end = i + 3;
            while tokens.get(end).is_some_and(|t| t.is(".")) && ident(end + 1) {
                ty.text.push('.');
                ty.text.push_str(&tokens[end + 1].text);
                end += 2;
            }
            let name = Name {
                text: tokens[i].text.clone(),
                pos: tokens[i].pos,
            };
            if is_reserved(&name.text) {
                self.diagnostics.push(
                    Diagnostic::error(
                        "LEN-NAME-003",
                        name.pos,
                        format!("`{}` is reserved and cannot name a variable", name.text),
                    )
                    .with("name", name.text.clone()),
                );
            }
            params.push(Param {
                name,
                ty: TypeRef::Named(ty),
            });
            i = end;
        }
        for row in expr.rows.iter_mut().flatten() {
            self.typed_names(row, params);
        }
    }

    fn claim(&mut self, private: bool) -> Option<Item> {
        self.at += 1;
        let name = self.declared_name("a claim")?;
        let params = if self.peek_is("(") {
            self.params()?
        } else {
            Vec::new()
        };
        let body = self.propositions("claim")?;
        Some(Item::Claim {
            name,
            params,
            body,
            private,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexes_positions_and_skips_comments() {
        let tokens = lex("// note\ntype Person\n  const A: Person");
        let seen: Vec<(&str, u32, u32)> = tokens
            .iter()
            .map(|t| (t.text.as_str(), t.pos.line, t.pos.column))
            .collect();
        assert_eq!(
            seen,
            [
                ("type", 2, 1),
                ("Person", 2, 6),
                ("const", 3, 3),
                ("A", 3, 9),
                (":", 3, 10),
                ("Person", 3, 12)
            ]
        );
    }

    #[test]
    fn parses_the_baseline() {
        let source = "type Person\nconst Alice, Bob: Person\n\
                      rel knows(x: Person, y: Person) {\n    form english: x knows y\n}\n\
                      fact Alice knows Bob\nclaim C {\n    knows(Bob, Alice)\n}\n";
        let (module, diagnostics) = parse(source, Level::Formal);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(module.items.len(), 5);
    }

    #[test]
    fn rules_and_queries_are_ontology_declarations_and_claims_are_formal() {
        let source = "rule R(x: P) { p(x) implies q(x) }\nquery Q { q(x: P) }\n\
                      ?- q(A)\n?- p(x: m.P) and q(x)\n";
        let (module, diagnostics) = parse(source, Level::OntologyOnly);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(matches!(&module.items[0], Item::Rule { name, .. } if name.text == "R"));
        assert!(matches!(&module.items[1], Item::Query { name: Some(n), .. } if n.text == "Q"));
        assert!(
            matches!(&module.items[2], Item::Query { name: None, params, .. } if params.is_empty())
        );
        // The type is taken out of the pattern, and the variable stays.
        let Item::Query { params, body, .. } = &module.items[3] else {
            panic!("expected a query");
        };
        assert!(
            matches!(&params[..], [Param { name, ty: TypeRef::Named(ty) }]
            if name.text == "x" && ty.text == "m.P")
        );
        let Prop::And(_, parts) = &body[0] else {
            panic!("expected a conjunction");
        };
        let written: Vec<&str> = parts[0]
            .leaf()
            .expect("an atom")
            .tokens
            .iter()
            .map(|t| t.text.as_str())
            .collect();
        assert_eq!(written, ["p", "(", "x", ")"]);
        let rules = |source: &str| -> Vec<(&str, u32, u32)> {
            let (_, diagnostics) = parse(source, Level::OntologyOnly);
            diagnostics
                .iter()
                .map(|d| (d.rule, d.pos.line, d.pos.column))
                .collect()
        };
        assert_eq!(rules("claim C { p(A) }\n"), [("LEN-L0-001", 1, 1)]);
        assert_eq!(rules("? - p(A)\n"), [("LEN-SYNTAX-001", 1, 3)]);
        assert_eq!(rules("type rule\n"), [("LEN-NAME-003", 1, 6)]);
        assert_eq!(rules("private query Q { p(A) }\n"), [("LEN-VIS-003", 1, 1)]);
    }

    #[test]
    fn reads_the_module_statement() {
        let (module, diagnostics) = parse("// a note\nmodule a.b_c\ntype P\n", Level::Formal);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let name = module.name.expect("a name");
        assert_eq!(
            (name.text.as_str(), name.pos.line, name.pos.column),
            ("a.b_c", 2, 8)
        );
        assert_eq!(module.items.len(), 1);
        assert!(parse("type P\n", Level::Formal).0.name.is_none());
    }

    #[test]
    fn the_module_statement_is_first_and_written_once() {
        let rules = |source: &str| -> Vec<(&str, u32)> {
            let (_, diagnostics) = parse(source, Level::OntologyOnly);
            diagnostics.iter().map(|d| (d.rule, d.pos.line)).collect()
        };
        assert_eq!(rules("import m\nmodule a\n"), [("LEN-MODULE-003", 2)]);
        assert_eq!(rules("module a\nmodule b\n"), [("LEN-MODULE-003", 2)]);
        assert_eq!(rules("module\ntype P\n"), [("LEN-SYNTAX-001", 2)]);
        assert_eq!(rules("type module\n"), [("LEN-NAME-003", 1)]);
        // A statement out of place still names the module.
        let (module, _) = parse("type P\nmodule a\n", Level::Formal);
        assert_eq!(module.name.map(|name| name.text), Some("a".to_string()));
    }

    #[test]
    fn reads_every_import_statement() {
        let source = "import a.b\nimport a.c as d\nfrom m import x, y as z\n\
                      from m import *\nfrom m import * except x\nfrom m import * except (x, y)\n\
                      from m import r.f, r.*, r\nfrom m import * except (r.f)\n";
        let (module, diagnostics) = parse(source, Level::OntologyOnly);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let binds: Vec<&Binds> = module
            .items
            .iter()
            .map(|item| match item {
                Item::Import(import) => &import.binds,
                other => panic!("expected an import, found {other:?}"),
            })
            .collect();
        let excepted = |binds: &Binds| match binds {
            Binds::All { except } => except
                .iter()
                .map(|taken| match &taken.forms {
                    TakenForms::None => taken.name.text.clone(),
                    TakenForms::One(form) => format!("{}.{}", taken.name.text, form.text),
                    TakenForms::All => format!("{}.*", taken.name.text),
                })
                .collect::<Vec<_>>(),
            other => panic!("expected `*`, found {other:?}"),
        };
        assert!(matches!(binds[0], Binds::Module { alias: None }));
        assert!(matches!(binds[1], Binds::Module { alias: Some(alias) } if alias.text == "d"));
        assert!(matches!(binds[2], Binds::Names(names) if names.len() == 2));
        assert!(excepted(binds[3]).is_empty());
        assert_eq!(excepted(binds[4]), ["x"]);
        assert_eq!(excepted(binds[5]), ["x", "y"]);
        let Binds::Names(names) = binds[6] else {
            panic!("expected names, found {:?}", binds[6]);
        };
        assert!(matches!(&names[0].forms, TakenForms::One(form) if form.text == "f"));
        assert_eq!(names[1].forms, TakenForms::All);
        assert_eq!(names[2].forms, TakenForms::None);
        assert_eq!(excepted(binds[7]), ["r.f"]);
    }

    #[test]
    fn imports_come_first_and_visibility_is_checked_where_written() {
        let rules = |source: &str| -> Vec<(&str, u32, u32)> {
            let (_, diagnostics) = parse(source, Level::OntologyOnly);
            diagnostics
                .iter()
                .map(|d| (d.rule, d.pos.line, d.pos.column))
                .collect()
        };
        assert_eq!(rules("type P\nimport m\n"), [("LEN-IMPORT-007", 2, 1)]);
        assert_eq!(rules("private import m\n"), [("LEN-VIS-003", 1, 1)]);
        assert_eq!(rules("private from m import a\n"), [("LEN-VIS-003", 1, 1)]);
        assert_eq!(rules("private fact r(A)\n"), [("LEN-SPEC-001", 1, 1)]);
        assert_eq!(rules("internal type P\n"), [("LEN-VIS-004", 1, 1)]);
        assert_eq!(
            rules("rel r(x: P) {\n    internal form f: x holds\n}\n"),
            [("LEN-VIS-004", 2, 5)]
        );
        assert_eq!(rules("type internal\n"), [("LEN-NAME-003", 1, 6)]);
        assert_eq!(rules("type except\n"), [("LEN-NAME-003", 1, 6)]);
        // What is reported is still read.
        let (module, _) = parse("private fact r(A)\ninternal type P\n", Level::OntologyOnly);
        assert_eq!(module.items.len(), 2);
    }

    #[test]
    fn a_type_may_be_written_through_its_module() {
        let (module, diagnostics) = parse(
            "const A: m.P\nrel r(x: m.P, s: Rel(m.P, Q))\n",
            Level::OntologyOnly,
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(matches!(&module.items[0], Item::Const { ty, .. } if ty.text == "m.P"));
    }
}
