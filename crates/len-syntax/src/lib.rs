//! Lexer, parser and syntax tree of LEN, and the level gate (LEN-0002, LEN-0003).
//!
//! The parser reads the ontology level in full. Formal-level constructs are
//! delimited by the host grammar (a line, plus a balanced brace block) and kept
//! as opaque items: under an ontology-only run each one is reported, and at the
//! formal level they are accepted unchecked until their own crates exist.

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
        tokens.push(Token { kind, text, pos });
    }
    tokens
}

/// Keywords of the ontology level.
pub const ONTOLOGY_KEYWORDS: &[&str] = &[
    "import", "from", "as", "type", "const", "rel", "form", "fact", "claim", "private", "rule",
    "query",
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
    ONTOLOGY_KEYWORDS.contains(&word) || is_formal_keyword(word)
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
    /// `from m import a as b`: the names taken, each with an optional alias.
    /// `None` for `import m`, which binds qualified names.
    pub names: Option<Vec<(Name, Option<Name>)>>,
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
    },
    Const {
        names: Vec<Name>,
        ty: Name,
        private: bool,
    },
    Rel {
        name: Name,
        params: Vec<Param>,
        forms: Vec<FormDecl>,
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
    /// A formal-level construct, delimited and not read.
    Formal {
        keyword: String,
        pos: Pos,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Module {
    pub items: Vec<Item>,
}

/// Parses a module at the given level.
pub fn parse(source: &str, level: Level) -> (Module, Vec<Diagnostic>) {
    let mut parser = Parser {
        tokens: lex(source),
        at: 0,
        level,
        diagnostics: Vec::new(),
    };
    let mut module = Module::default();
    while parser.at < parser.tokens.len() {
        if let Some(item) = parser.item() {
            module.items.push(item);
        }
    }
    (module, parser.diagnostics)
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
                    format!("`{}` is a keyword and cannot name {what}", name.text),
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

    fn item(&mut self) -> Option<Item> {
        let first = self.peek()?.clone();
        let line = first.pos.line;
        if first.kind != TokenKind::Ident && !first.is("?") {
            self.syntax("expected a declaration");
            self.skip_item(line);
            return None;
        }
        let private = first.is("private");
        if private {
            self.at += 1;
        }
        let keyword = self.peek()?.clone();
        let word = keyword.text.as_str();
        if is_formal_keyword(word) {
            return self.formal(&keyword);
        }
        let item = match word {
            "import" | "from" => self.import(),
            "type" => self.type_decl(private),
            "const" => self.const_decl(private),
            "rel" => self.rel(private),
            "fact" => {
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

    fn index_of(&self, token: &Token) -> usize {
        self.tokens
            .iter()
            .position(|t| t.pos == token.pos)
            .unwrap_or(self.at)
    }

    fn formal(&mut self, keyword: &Token) -> Option<Item> {
        let word = keyword.text.clone();
        self.skip_item(keyword.pos.line);
        match self.level {
            Level::OntologyOnly => {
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
            Level::Formal => Some(Item::Formal {
                keyword: word,
                pos: keyword.pos,
            }),
        }
    }

    fn import(&mut self) -> Option<Item> {
        let keyword = self.peek()?.clone();
        self.at += 1;
        let mut module = vec![self.name("a module path")?];
        while self.eat(".") {
            module.push(self.name("a module name")?);
        }
        if keyword.is("import") {
            return Some(Item::Import(Import {
                pos: keyword.pos,
                module,
                names: None,
            }));
        }
        if !self.expect("import") {
            return None;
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
            names: Some(names),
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
        Some(Item::Type { name, private })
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
        let ty = self.name("a type")?;
        Some(Item::Const { names, ty, private })
    }

    fn type_ref(&mut self) -> Option<TypeRef> {
        let name = self.name("a type")?;
        if name.text == "Rel" && self.eat("(") {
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
            return Some(TypeRef::Rel(args, name.pos));
        }
        Some(TypeRef::Named(name))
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
}
