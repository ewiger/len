//! Lexer, parser and syntax tree of LEN, and the level gate (LEN-0002, LEN-0003).
//!
//! The parser reads the ontology level in full. Of the formal level it reads
//! contexts, the verbs of meaning (`define`, `formal`, `assume`) and goal
//! blocks (LEN-0005, LEN-0006). A body written in a context's object language
//! is delimited by balanced braces and kept as source text. The other formal
//! nouns are delimited (a line, plus a balanced brace block) and kept as
//! opaque items. Under an ontology-only run every formal-level construct is
//! reported instead.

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

/// Splits a source into tokens. Any character is a token of some kind, because
/// object-language bodies may use symbols the host grammar does not know.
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
    "module", "import", "from", "as", "except", "type", "const", "rel", "form", "fact", "claim",
    "private", "internal", "rule", "query", "fn", "decl",
];
/// Formal-level nouns: things that exist once declared (LEN-0006).
pub const FORMAL_NOUNS: &[&str] = &[
    "context", "evidence", "method", "model", "policy", "goal", "card",
];
/// Verbs of meaning: complete when checked, written outside goal blocks.
pub const MEANING_VERBS: &[&str] = &["define", "formal", "assume"];
/// Verbs of work: desired, written only inside a `goal` block.
pub const WORK_VERBS: &[&str] = &[
    "prove",
    "disprove",
    "derive",
    "verify",
    "justify",
    "validate",
    "discover",
    "explain",
    "estimate",
    "compare",
    "evaluate",
    "observe",
    "conclude",
    "challenge",
    "review",
    "revise",
    "resolve",
    "decide",
    "act",
    "accept",
    "reject",
    "retract",
];

/// Whether a word is reserved at both levels and so cannot name a declaration.
pub fn is_reserved(word: &str) -> bool {
    ONTOLOGY_KEYWORDS.contains(&word)
        || is_formal_keyword(word)
        || matches!(
            word,
            "ClaimRef" | "TypeRef" | "String" | "Integer" | "Boolean" | "true" | "false"
        )
}

fn is_formal_keyword(word: &str) -> bool {
    FORMAL_NOUNS.contains(&word) || MEANING_VERBS.contains(&word) || WORK_VERBS.contains(&word)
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
    /// `from m import a as b`: the names taken, each with an optional alias.
    Names(Vec<(Name, Option<Name>)>),
    /// `from m import * except (a, b)`: every public name but those listed.
    All { except: Vec<Name> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormDecl {
    pub pos: Pos,
    pub name: Name,
    pub pattern: Vec<Token>,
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
        private: bool,
    },
    /// The tokens of the atom, to be read after name resolution, because the
    /// forms in scope decide the parse.
    Fact {
        pos: Pos,
        atom: Vec<Token>,
    },
    Claim {
        name: Name,
        params: Vec<Param>,
        /// One token sequence for each line of the body.
        atoms: Vec<Vec<Token>>,
        private: bool,
    },
    Context(ContextDecl),
    /// `define symbol in Context { … }`.
    Define {
        pos: Pos,
        symbol: Name,
        /// The schematic parameters of `define symbol(r) in Context`.
        params: Option<Vec<Name>>,
        context: Name,
        body: Body,
    },
    /// `formal Claim in Context { … }`.
    Formal {
        pos: Pos,
        claim: Name,
        context: Name,
        body: Body,
    },
    /// `assume in Context { … }`.
    Assume {
        pos: Pos,
        context: Name,
        body: Verbatim,
    },
    Goal(GoalDecl),
    /// A formal-level construct that is delimited and not read.
    Unread {
        keyword: String,
        pos: Pos,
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

/// Source text kept exactly as written: an object-language body, or a value
/// the host grammar does not read. The position is that of its first token.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Verbatim {
    pub pos: Pos,
    pub text: String,
}

/// The body of a `define` or a `formal`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    /// A brace block in the context's object language, without its braces.
    Text(Verbatim),
    /// `from "path"`: a reference to an external artifact, quotes included.
    External(Verbatim),
}

/// One selection of `facts:` in a context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FactSelection {
    /// `all`: every fact over the relations the context uses.
    All(Pos),
    /// `relation(*, Constant)`: `None` stands for `*`.
    Pattern {
        relation: Name,
        args: Vec<Option<Name>>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContextEntry {
    /// `key: value`, such as `logic: fol`. The value is not read here.
    Field { key: Name, value: Verbatim },
    /// `use A, B`.
    Use(Vec<Name>),
    /// `facts: selection, selection`.
    Facts(Vec<FactSelection>),
    /// `assume { … }`.
    Assume(Verbatim),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextDecl {
    pub name: Name,
    pub entries: Vec<ContextEntry>,
}

/// One line of a constraint block: `using J1, J2` or `reason: "…"`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Constraint {
    pub key: Name,
    pub value: Verbatim,
}

/// A word and the names after it on an obligation's line: `in Genealogy`,
/// `for Membership`, `using J1, J2`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clause {
    pub word: Name,
    pub names: Vec<Name>,
}

/// A verb applied to a target inside a goal block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Obligation {
    pub verb: Name,
    /// `P1` in `prove P1: C1 in Genealogy`.
    pub label: Option<Name>,
    pub target: Name,
    pub clauses: Vec<Clause>,
    /// The lines of the obligation's own block.
    pub constraints: Vec<Constraint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoalDecl {
    pub name: Name,
    /// The goals named after `needs`.
    pub needs: Vec<Name>,
    /// Constraints written on the goal itself.
    pub constraints: Vec<Constraint>,
    pub obligations: Vec<Obligation>,
    /// The goals this one holds.
    pub goals: Vec<GoalDecl>,
}

/// The constraints a goal block may state for all of its obligations.
const GOAL_CONSTRAINTS: &[&str] = &["using", "backend", "budget"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Module {
    /// The name the source states with `module a.b` (LEN-0016). A `.len` file
    /// states one; the cells of a card do not.
    pub name: Option<Name>,
    pub items: Vec<Item>,
}

/// Parses a module at the given level.
pub fn parse(source: &str, level: Level) -> (Module, Vec<Diagnostic>) {
    let mut parser = Parser {
        chars: source.chars().collect(),
        tokens: lex(source),
        at: 0,
        level,
        diagnostics: Vec::new(),
    };
    let mut module = Module::default();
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

struct Parser {
    chars: Vec<char>,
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

    /// The tokens up to the end of the current line, continuing across lines
    /// while a parenthesis is open, and stopping before `stop`.
    fn line_tokens(&mut self, stop: Option<&str>) -> Vec<Token> {
        let Some(first) = self.peek() else {
            return Vec::new();
        };
        let line = first.pos.line;
        let mut depth = 0i32;
        let mut out = Vec::new();
        while let Some(t) = self.peek() {
            if depth <= 0 && (t.pos.line != line || stop.is_some_and(|s| t.is(s))) {
                break;
            }
            if t.is("(") {
                depth += 1;
            } else if t.is(")") {
                depth -= 1;
            }
            out.push(t.clone());
            self.at += 1;
        }
        out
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
        if is_formal_keyword(word) {
            return self.formal(&keyword);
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
                let atom = self.line_tokens(None);
                if atom.is_empty() {
                    self.syntax("expected an atom after `fact`");
                    None
                } else {
                    Some(Item::Fact {
                        pos: keyword.pos,
                        atom,
                    })
                }
            }
            "claim" => self.claim(private),
            "rule" => {
                self.diagnostics.push(Diagnostic::error(
                    "LEN-RULE-001",
                    keyword.pos,
                    "`rule` is reserved and not yet specified",
                ));
                None
            }
            // Queries are specified for cells (LEN-0004) and not read yet.
            "query" | "?" => None,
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

    fn formal(&mut self, keyword: &Token) -> Option<Item> {
        let word = keyword.text.clone();
        match self.level {
            Level::OntologyOnly => {
                self.skip_item(keyword.pos.line);
                self.diagnostics.push(
                    Diagnostic::error(
                        "LEN-L0-001",
                        keyword.pos,
                        format!("`{word}` is a formal-level construct; this run is ontology-only"),
                    )
                    .with("construct", word),
                );
                None
            }
            Level::Formal if WORK_VERBS.contains(&word.as_str()) => {
                self.skip_item(keyword.pos.line);
                self.diagnostics.push(
                    Diagnostic::error(
                        "LEN-GOAL-001",
                        keyword.pos,
                        format!(
                            "`{word}` is work to be done and is written only inside a `goal` block"
                        ),
                    )
                    .with("verb", word),
                );
                None
            }
            Level::Formal => {
                let start = self.at;
                let item = match word.as_str() {
                    "context" => self.context(),
                    "define" => self.define(keyword.pos),
                    "formal" => self.formal_decl(keyword.pos),
                    "assume" => self.assume(keyword.pos),
                    "goal" => self.goal().map(Item::Goal),
                    _ => {
                        self.skip_item(keyword.pos.line);
                        Some(Item::Unread {
                            keyword: word,
                            pos: keyword.pos,
                        })
                    }
                };
                if item.is_none() {
                    // One diagnostic was reported; the rest of the item is
                    // passed over as a balanced block.
                    self.at = start;
                    self.skip_item(keyword.pos.line);
                }
                item
            }
        }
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

    /// One or more references separated by commas. The first is on `line`.
    fn paths(&mut self, line: u32, what: &str) -> Option<Vec<Name>> {
        if !self.on_line(line) {
            self.syntax(format!("expected {what}"));
            return None;
        }
        let mut names = vec![self.path(what)?];
        while self.eat(",") {
            names.push(self.path(what)?);
        }
        Some(names)
    }

    /// The source text of the tokens `from..to`, as written.
    fn verbatim(&self, from: usize, to: usize) -> Verbatim {
        if from >= to {
            return Verbatim {
                pos: self.here(),
                text: String::new(),
            };
        }
        let last = &self.tokens[to - 1];
        let end = last.offset + last.text.chars().count();
        Verbatim {
            pos: self.tokens[from].pos,
            text: self.chars[self.tokens[from].offset..end].iter().collect(),
        }
    }

    /// A brace block kept as source text, without its braces. Only braces
    /// delimit it, so the object language inside is free to use anything else.
    fn block(&mut self) -> Option<Verbatim> {
        if !self.expect("{") {
            return None;
        }
        let from = self.at;
        let mut depth = 1u32;
        while let Some(t) = self.peek() {
            if t.kind == TokenKind::Symbol {
                match t.text.as_str() {
                    "{" => depth += 1,
                    "}" => depth -= 1,
                    _ => {}
                }
            }
            if depth == 0 {
                let body = self.verbatim(from, self.at);
                self.at += 1;
                return Some(body);
            }
            self.at += 1;
        }
        self.syntax("expected `}` to close the block");
        None
    }

    /// The rest of `line` as source text, continuing while a bracket it
    /// opened is open, and stopping before the bracket that closes the block
    /// around it.
    fn rest_of_line(&mut self, line: u32) -> Verbatim {
        let from = self.at;
        let mut depth = 0u32;
        while let Some(t) = self.peek() {
            if depth == 0 && t.pos.line != line {
                break;
            }
            if t.kind == TokenKind::Symbol {
                match t.text.as_str() {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" if depth == 0 => break,
                    ")" | "]" | "}" => depth -= 1,
                    _ => {}
                }
            }
            self.at += 1;
        }
        self.verbatim(from, self.at)
    }

    fn context(&mut self) -> Option<Item> {
        self.at += 1;
        let name = self.declared_name("a context")?;
        if !self.expect("{") {
            return None;
        }
        let mut entries = Vec::new();
        loop {
            let Some(key) = self.peek().cloned() else {
                self.syntax("expected `}` to close the context");
                return None;
            };
            if key.is("}") {
                self.at += 1;
                break;
            }
            if key.kind != TokenKind::Ident {
                self.syntax("expected a field of the context");
                return None;
            }
            self.at += 1;
            let line = key.pos.line;
            match key.text.as_str() {
                "use" if !self.peek_is(":") => {
                    entries.push(ContextEntry::Use(self.paths(line, "a name to use")?));
                }
                "assume" if self.peek_is("{") => {
                    entries.push(ContextEntry::Assume(self.block()?));
                }
                "facts" => {
                    if !self.expect(":") {
                        return None;
                    }
                    entries.push(ContextEntry::Facts(self.selections(line)?));
                }
                _ => {
                    if !self.expect(":") {
                        return None;
                    }
                    let value = self.rest_of_line(line);
                    if value.text.is_empty() {
                        self.syntax(format!("expected a value for `{}`", key.text));
                        return None;
                    }
                    let key = Name {
                        text: key.text,
                        pos: key.pos,
                    };
                    entries.push(ContextEntry::Field { key, value });
                }
            }
        }
        Some(Item::Context(ContextDecl { name, entries }))
    }

    /// The selections after `facts:`: `all`, or patterns such as
    /// `member(*, CERN)`, separated by commas.
    fn selections(&mut self, line: u32) -> Option<Vec<FactSelection>> {
        if !self.on_line(line) {
            self.syntax("expected a selection of facts");
            return None;
        }
        let mut selections = Vec::new();
        loop {
            let relation = self.path("a selection of facts")?;
            if relation.text == "all" && !self.peek_is("(") {
                selections.push(FactSelection::All(relation.pos));
            } else {
                if !self.expect("(") {
                    return None;
                }
                let mut args = Vec::new();
                if !self.peek_is(")") {
                    loop {
                        if self.eat("*") {
                            args.push(None);
                        } else {
                            args.push(Some(self.path("a constant or `*`")?));
                        }
                        if !self.eat(",") {
                            break;
                        }
                    }
                }
                if !self.expect(")") {
                    return None;
                }
                selections.push(FactSelection::Pattern { relation, args });
            }
            if !self.eat(",") {
                break;
            }
        }
        Some(selections)
    }

    /// `in Context`, then a brace block or `from "artifact"`.
    fn in_context(&mut self) -> Option<(Name, Body)> {
        if !self.expect("in") {
            return None;
        }
        let context = self.name("a context")?;
        if !self.eat("from") {
            return Some((context, Body::Text(self.block()?)));
        }
        match self.peek() {
            Some(t) if t.kind == TokenKind::Str => {
                let artifact = Verbatim {
                    pos: t.pos,
                    text: t.text.clone(),
                };
                self.at += 1;
                Some((context, Body::External(artifact)))
            }
            _ => {
                self.syntax("expected a quoted path after `from`");
                None
            }
        }
    }

    fn define(&mut self, pos: Pos) -> Option<Item> {
        self.at += 1;
        let symbol = self.path("a symbol")?;
        let params = if self.eat("(") {
            let mut params = Vec::new();
            if !self.peek_is(")") {
                loop {
                    params.push(self.name("a parameter")?);
                    if !self.eat(",") {
                        break;
                    }
                }
            }
            if !self.expect(")") {
                return None;
            }
            Some(params)
        } else {
            None
        };
        let (context, body) = self.in_context()?;
        Some(Item::Define {
            pos,
            symbol,
            params,
            context,
            body,
        })
    }

    fn formal_decl(&mut self, pos: Pos) -> Option<Item> {
        self.at += 1;
        let claim = self.path("a claim")?;
        let (context, body) = self.in_context()?;
        Some(Item::Formal {
            pos,
            claim,
            context,
            body,
        })
    }

    fn assume(&mut self, pos: Pos) -> Option<Item> {
        self.at += 1;
        if !self.expect("in") {
            return None;
        }
        let context = self.name("a context")?;
        let body = self.block()?;
        Some(Item::Assume { pos, context, body })
    }

    fn goal(&mut self) -> Option<GoalDecl> {
        self.at += 1;
        let name = self.declared_name("a goal")?;
        if !self.expect("{") {
            return None;
        }
        let mut goal = GoalDecl {
            name,
            needs: Vec::new(),
            constraints: Vec::new(),
            obligations: Vec::new(),
            goals: Vec::new(),
        };
        loop {
            let Some(first) = self.peek().cloned() else {
                self.syntax("expected `}` to close the goal");
                return None;
            };
            if first.is("}") {
                self.at += 1;
                break;
            }
            if first.kind != TokenKind::Ident {
                self.syntax("expected an obligation");
                return None;
            }
            let line = first.pos.line;
            let word = first.text.as_str();
            if word == "goal" {
                goal.goals.push(self.goal()?);
            } else if word == "needs" {
                self.at += 1;
                goal.needs.extend(self.paths(line, "a goal")?);
            } else if GOAL_CONSTRAINTS.contains(&word) {
                self.at += 1;
                goal.constraints.push(self.constraint(&first));
            } else if is_reserved(word) && !WORK_VERBS.contains(&word) {
                // Declarations and verbs of meaning say what is; a goal block
                // holds only what is desired.
                self.diagnostics.push(
                    Diagnostic::error(
                        "LEN-GOAL-009",
                        first.pos,
                        format!("`{word}` is a declaration and is written outside goal blocks"),
                    )
                    .with("goal", goal.name.text.clone())
                    .with("construct", word),
                );
                self.skip_item(line);
            } else if let Some(obligation) = self.obligation(&goal.name)? {
                goal.obligations.push(obligation);
            }
        }
        Some(goal)
    }

    /// The value of a constraint whose key was just read.
    fn constraint(&mut self, key: &Token) -> Constraint {
        self.eat(":");
        Constraint {
            key: Name {
                text: key.text.clone(),
                pos: key.pos,
            },
            value: self.rest_of_line(key.pos.line),
        }
    }

    /// One obligation of a goal block. The inner `None` is an obligation that
    /// was reported and passed over.
    fn obligation(&mut self, goal: &Name) -> Option<Option<Obligation>> {
        let verb = self.name("a verb")?;
        let line = verb.pos.line;
        let ident_next = |parser: &Self| {
            parser
                .peek()
                .is_some_and(|t| t.pos.line == line && t.kind == TokenKind::Ident)
        };
        let mut label = None;
        if ident_next(self)
            && self
                .tokens
                .get(self.at + 1)
                .is_some_and(|t| t.pos.line == line && t.is(":"))
        {
            label = self.name("a name");
            self.at += 1;
        }
        if !ident_next(self) {
            self.diagnostics.push(
                Diagnostic::error(
                    "LEN-GOAL-010",
                    verb.pos,
                    format!("`{}` has no target", verb.text),
                )
                .with("goal", goal.text.clone())
                .with("verb", verb.text.clone()),
            );
            self.skip_item(line);
            return Some(None);
        }
        let target = self.path("a target")?;
        let mut clauses = Vec::new();
        while self.on_line(line) && !self.peek_is("{") && !self.peek_is("}") {
            let word = self.name("a constraint such as `in` or `using`")?;
            let names = self.paths(line, "a name")?;
            clauses.push(Clause { word, names });
        }
        let mut constraints = Vec::new();
        if self.eat("{") {
            loop {
                let Some(key) = self.peek().cloned() else {
                    self.syntax("expected `}` to close the obligation");
                    return None;
                };
                if key.is("}") {
                    self.at += 1;
                    break;
                }
                if key.kind != TokenKind::Ident {
                    self.syntax("expected a constraint");
                    return None;
                }
                self.at += 1;
                constraints.push(self.constraint(&key));
            }
        }
        Some(Some(Obligation {
            verb,
            label,
            target,
            clauses,
            constraints,
        }))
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
                        except.push(self.name("a name to leave out")?);
                        if !self.eat(",") {
                            break;
                        }
                    }
                    if !self.expect(")") {
                        return None;
                    }
                } else {
                    except.push(self.name("a name to leave out")?);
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
            let name = self.name("a name to import")?;
            let alias = if self.eat("as") {
                Some(self.declared_name("an alias")?)
            } else {
                None
            };
            names.push((name, alias));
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
        Some(Item::Fn {
            name,
            params,
            result,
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
        let mut forms = Vec::new();
        if self.eat("{") {
            while !self.peek_is("}") {
                let Some(start) = self.peek().cloned() else {
                    self.syntax("expected `}` to close the relation");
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
                let pattern = self.line_tokens(Some("}"));
                forms.push(FormDecl {
                    pos: start.pos,
                    name: form_name,
                    pattern,
                    private: form_private,
                });
            }
            self.at += 1;
        }
        Some(Item::Rel {
            name,
            params,
            forms,
            private,
        })
    }

    fn claim(&mut self, private: bool) -> Option<Item> {
        self.at += 1;
        let name = self.declared_name("a claim")?;
        let params = if self.peek_is("(") {
            self.params()?
        } else {
            Vec::new()
        };
        if !self.expect("{") {
            return None;
        }
        let mut atoms = Vec::new();
        while !self.peek_is("}") {
            if self.peek().is_none() {
                self.syntax("expected `}` to close the claim");
                return None;
            }
            atoms.push(self.line_tokens(Some("}")));
        }
        self.at += 1;
        Some(Item::Claim {
            name,
            params,
            atoms,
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
        let (module, diagnostics) = parse(source, Level::OntologyOnly);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(module.items.len(), 5);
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
                      from m import *\nfrom m import * except x\nfrom m import * except (x, y)\n";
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
            Binds::All { except } => except.iter().map(|n| n.text.clone()).collect::<Vec<_>>(),
            other => panic!("expected `*`, found {other:?}"),
        };
        assert!(matches!(binds[0], Binds::Module { alias: None }));
        assert!(matches!(binds[1], Binds::Module { alias: Some(alias) } if alias.text == "d"));
        assert!(matches!(binds[2], Binds::Names(names) if names.len() == 2));
        assert!(excepted(binds[3]).is_empty());
        assert_eq!(excepted(binds[4]), ["x"]);
        assert_eq!(excepted(binds[5]), ["x", "y"]);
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

    #[test]
    fn gates_formal_constructs() {
        let source = "context K {\n    logic: fol\n}\ngoal G {\n    prove C in K\n}\n";
        let (_, diagnostics) = parse(source, Level::OntologyOnly);
        let seen: Vec<(&str, u32)> = diagnostics.iter().map(|d| (d.rule, d.pos.line)).collect();
        assert_eq!(seen, [("LEN-L0-001", 1), ("LEN-L0-001", 4)]);
        let (module, diagnostics) = parse(source, Level::Formal);
        assert!(diagnostics.is_empty());
        assert_eq!(module.items.len(), 2);
    }

    #[test]
    fn rejects_a_verb_outside_a_goal() {
        let (_, diagnostics) = parse("prove C in K\n", Level::Formal);
        assert_eq!(diagnostics[0].rule, "LEN-GOAL-001");
    }

    fn formal_items(source: &str) -> Vec<Item> {
        let (module, diagnostics) = parse(source, Level::Formal);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        module.items
    }

    #[test]
    fn parses_a_context() {
        let source = "context K {\n    logic: fol   // first order\n    use A, m.b\n    \
                      facts: r(*, A), all\n    toolchain: \"1.98\"\n    \
                      assume {\n        forall x: P { r(x, x) }\n    }\n}\n";
        let [Item::Context(context)] = &formal_items(source)[..] else {
            panic!("expected one context");
        };
        assert_eq!(context.name.text, "K");
        let [ContextEntry::Field { key, value }, ContextEntry::Use(used), ContextEntry::Facts(facts), ContextEntry::Field {
            value: toolchain, ..
        }, ContextEntry::Assume(assumed)] = &context.entries[..]
        else {
            panic!("unexpected entries: {:?}", context.entries);
        };
        assert_eq!((key.text.as_str(), value.text.as_str()), ("logic", "fol"));
        assert_eq!((value.pos.line, value.pos.column), (2, 12));
        let used: Vec<&str> = used.iter().map(|n| n.text.as_str()).collect();
        assert_eq!(used, ["A", "m.b"]);
        assert!(matches!(
            &facts[..],
            [FactSelection::Pattern { relation, args }, FactSelection::All(_)]
                if relation.text == "r" && args[0].is_none() && args[1].is_some()
        ));
        assert_eq!(toolchain.text, "\"1.98\"");
        assert_eq!(assumed.text, "forall x: P { r(x, x) }");
        assert_eq!((assumed.pos.line, assumed.pos.column), (7, 9));
    }

    #[test]
    fn keeps_a_body_as_written() {
        let source =
            "define a in K {\n    a(x, y) :- p(x, y).\n    a(x, z)  :-  p(x, y), a(y, z).\n}\n\
                      formal C in K from \"C.lean\"\nassume in K { [1, 2) }\ndefine t(r) in K {}\n";
        let items = formal_items(source);
        let [Item::Define {
            symbol,
            params: None,
            context,
            body: Body::Text(body),
            ..
        }, Item::Formal {
            claim,
            body: Body::External(artifact),
            ..
        }, Item::Assume { body: assumed, .. }, Item::Define {
            params: Some(params),
            body: Body::Text(empty),
            ..
        }] = &items[..]
        else {
            panic!("unexpected items: {items:?}");
        };
        assert_eq!((symbol.text.as_str(), context.text.as_str()), ("a", "K"));
        assert_eq!(
            body.text,
            "a(x, y) :- p(x, y).\n    a(x, z)  :-  p(x, y), a(y, z)."
        );
        assert_eq!((body.pos.line, body.pos.column), (2, 5));
        assert_eq!(
            (claim.text.as_str(), artifact.text.as_str()),
            ("C", "\"C.lean\"")
        );
        assert_eq!(assumed.text, "[1, 2)");
        assert_eq!(params[0].text, "r");
        assert_eq!(empty.text, "");
    }

    #[test]
    fn parses_a_goal() {
        let source = "goal G {\n    needs A, B.C\n    budget 10m\n    \
                      goal H {\n        justify J1 for C { using R\n reason: \"so\" }\n    }\n    \
                      prove P1: C in K {\n        backend lean\n    }\n    \
                      challenge C using E\n}\n";
        let [Item::Goal(goal)] = &formal_items(source)[..] else {
            panic!("expected one goal");
        };
        let needs: Vec<&str> = goal.needs.iter().map(|n| n.text.as_str()).collect();
        assert_eq!(needs, ["A", "B.C"]);
        assert_eq!(goal.constraints[0].key.text, "budget");
        assert_eq!(goal.constraints[0].value.text, "10m");
        let justify = &goal.goals[0].obligations[0];
        assert_eq!(justify.target.text, "J1");
        assert_eq!(justify.clauses[0].word.text, "for");
        assert_eq!(justify.clauses[0].names[0].text, "C");
        let written: Vec<(&str, &str)> = justify
            .constraints
            .iter()
            .map(|c| (c.key.text.as_str(), c.value.text.as_str()))
            .collect();
        assert_eq!(written, [("using", "R"), ("reason", "\"so\"")]);
        let prove = &goal.obligations[0];
        assert_eq!(prove.label.as_ref().map(|l| l.text.as_str()), Some("P1"));
        assert_eq!(prove.target.text, "C");
        assert_eq!(prove.clauses[0].names[0].text, "K");
        assert_eq!(prove.constraints[0].value.text, "lean");
        assert_eq!(goal.obligations[1].clauses[0].word.text, "using");
    }

    #[test]
    fn a_broken_formal_item_is_one_diagnostic() {
        let source = "context K {\n    logic fol\n    use A\n}\ntype P\n";
        let (module, diagnostics) = parse(source, Level::Formal);
        let seen: Vec<(&str, u32)> = diagnostics.iter().map(|d| (d.rule, d.pos.line)).collect();
        assert_eq!(seen, [("LEN-SYNTAX-001", 2)]);
        assert_eq!(module.items.len(), 1);
        let (_, diagnostics) = parse("goal G {\n    prove\n    type P\n}\n", Level::Formal);
        let seen: Vec<&str> = diagnostics.iter().map(|d| d.rule).collect();
        assert_eq!(seen, ["LEN-GOAL-010", "LEN-GOAL-009"]);
    }
}
