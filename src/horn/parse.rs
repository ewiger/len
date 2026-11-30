//! The text form of Horn clauses, as written in a `define` or `formal` body.

use std::collections::BTreeSet;
use std::fmt;

use crate::horn::{Atom, Clause, Term};

/// What went wrong; see [`ParseError`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseErrorKind {
    /// The text is not a sequence of clauses.
    Syntax,
    /// The text uses something Horn clauses do not have: negation or a
    /// function symbol.
    Unsupported,
    /// A variable of a head does not occur in the body of its clause.
    RangeRestriction,
    /// A query that is one atom, with a variable in it.
    QueryNotGround,
    /// A query that is a clause or more than one atom.
    QueryNotSingleAtom,
}

/// An error in a body, with the position of the offending token.
///
/// `line` and `column` start at 1 and are relative to the text given to the
/// parser; `column` counts characters, not bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub kind: ParseErrorKind,
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl ParseError {
    /// True when the text is well-formed but is not a query this evaluator
    /// can run: a non-ground atom or a clause. Such a body is "not runnable
    /// on horn" rather than wrong.
    pub fn is_not_runnable(&self) -> bool {
        matches!(
            self.kind,
            ParseErrorKind::QueryNotGround | ParseErrorKind::QueryNotSingleAtom
        )
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for ParseError {}

/// Parses a sequence of clauses `head :- b1, b2.` and facts `atom.`.
///
/// An argument is a [`Term::Const`] when its name is in `constants` and a
/// [`Term::Var`] otherwise. `//` starts a comment that runs to the end of the
/// line. A fact written here becomes a clause with an empty body.
///
/// Every clause must be range-restricted: each variable of the head occurs
/// in the body. All errors found are returned, in source order; after an
/// error the parser resumes at the clause that follows the next `.`.
pub fn parse_program(
    text: &str,
    constants: &BTreeSet<String>,
) -> Result<Vec<Clause>, Vec<ParseError>> {
    let mut parser = Parser::new(text, constants);
    let mut clauses = Vec::new();
    let mut errors = Vec::new();
    while parser.peek().tok != Tok::Eof {
        match parser.clause() {
            Ok((clause, head_positions)) => {
                let before = errors.len();
                check_range_restriction(&clause, &head_positions, &mut errors);
                if errors.len() == before {
                    clauses.push(clause);
                }
            }
            Err(error) => {
                errors.push(error);
                parser.skip_clause();
            }
        }
    }
    if errors.is_empty() {
        Ok(clauses)
    } else {
        Err(errors)
    }
}

/// Parses a query: one ground atom, with an optional trailing `.`.
///
/// A well-formed body that is not such a query gets its own error kinds:
/// [`ParseErrorKind::QueryNotSingleAtom`] for a clause or several atoms, and
/// [`ParseErrorKind::QueryNotGround`] for an atom with a variable (see
/// [`ParseError::is_not_runnable`]).
pub fn parse_query(text: &str, constants: &BTreeSet<String>) -> Result<Atom, ParseError> {
    let mut parser = Parser::new(text, constants);
    let (atom, positions) = parser.atom()?;
    let not_single = |token: &Token| {
        token.error(
            ParseErrorKind::QueryNotSingleAtom,
            "a query is a single ground atom, not a clause or several atoms".to_string(),
        )
    };
    match parser.peek().tok {
        Tok::Neck | Tok::Comma => return Err(not_single(parser.peek())),
        Tok::Dot => parser.bump(),
        Tok::Eof => {}
        _ => return Err(parser.expected("`.` or the end of the query")),
    }
    match parser.peek().tok {
        Tok::Eof => {}
        Tok::Ident(_) => return Err(not_single(parser.peek())),
        _ => return Err(parser.expected("the end of the query")),
    }
    for (arg, &(line, column)) in atom.args.iter().zip(&positions) {
        if let Term::Var(name) = arg {
            return Err(ParseError {
                kind: ParseErrorKind::QueryNotGround,
                line,
                column,
                message: format!("a query is a single ground atom, and `{name}` is a variable"),
            });
        }
    }
    Ok(atom)
}

fn check_range_restriction(
    clause: &Clause,
    head_positions: &[(usize, usize)],
    errors: &mut Vec<ParseError>,
) {
    let mut reported: Vec<&str> = Vec::new();
    for (arg, &(line, column)) in clause.head.args.iter().zip(head_positions) {
        let Term::Var(name) = arg else { continue };
        let in_body = clause.body.iter().any(|atom| atom.args.contains(arg));
        if in_body || reported.contains(&name.as_str()) {
            continue;
        }
        reported.push(name);
        errors.push(ParseError {
            kind: ParseErrorKind::RangeRestriction,
            line,
            column,
            message: format!(
                "variable `{name}` of the head does not occur in the body (range restriction)"
            ),
        });
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Tok {
    Ident(String),
    LParen,
    RParen,
    Comma,
    /// The `.` that ends a clause; a `.` inside a dotted name is part of the
    /// identifier.
    Dot,
    /// `:-`
    Neck,
    /// Anything the language has no use for.
    Other(String),
    Eof,
}

#[derive(Clone, Debug)]
struct Token {
    tok: Tok,
    line: usize,
    column: usize,
}

impl Token {
    fn error(&self, kind: ParseErrorKind, message: String) -> ParseError {
        ParseError {
            kind,
            line: self.line,
            column: self.column,
            message,
        }
    }

    fn describe(&self) -> String {
        match &self.tok {
            Tok::Ident(name) => format!("`{name}`"),
            Tok::LParen => "`(`".to_string(),
            Tok::RParen => "`)`".to_string(),
            Tok::Comma => "`,`".to_string(),
            Tok::Dot => "`.`".to_string(),
            Tok::Neck => "`:-`".to_string(),
            Tok::Other(text) => format!("`{text}`"),
            Tok::Eof => "the end of the text".to_string(),
        }
    }
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_ident_continue(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn lex(text: &str) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let (mut i, mut line, mut column) = (0, 1, 1);
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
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
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
                column += 1;
            }
            continue;
        }
        let mut end = i + 1;
        let tok = match c {
            '(' => Tok::LParen,
            ')' => Tok::RParen,
            ',' => Tok::Comma,
            '.' => Tok::Dot,
            ':' if next == Some('-') => {
                end = i + 2;
                Tok::Neck
            }
            '\\' if next == Some('+') => {
                end = i + 2;
                Tok::Other("\\+".to_string())
            }
            _ if is_ident_start(c) => {
                loop {
                    while end < chars.len() && is_ident_continue(chars[end]) {
                        end += 1;
                    }
                    // A dot directly followed by a name continues a dotted name.
                    let dotted = chars.get(end) == Some(&'.')
                        && chars.get(end + 1).copied().is_some_and(is_ident_start);
                    if !dotted {
                        break;
                    }
                    end += 2;
                }
                Tok::Ident(chars[i..end].iter().collect())
            }
            _ if c.is_alphanumeric() => {
                while end < chars.len() && is_ident_continue(chars[end]) {
                    end += 1;
                }
                Tok::Other(chars[i..end].iter().collect())
            }
            _ => Tok::Other(c.to_string()),
        };
        tokens.push(Token { tok, line, column });
        column += end - i;
        i = end;
    }
    tokens.push(Token {
        tok: Tok::Eof,
        line,
        column,
    });
    tokens
}

/// The position of each argument of an atom, in order.
type Positions = Vec<(usize, usize)>;

struct Parser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    constants: &'a BTreeSet<String>,
}

impl<'a> Parser<'a> {
    fn new(text: &str, constants: &'a BTreeSet<String>) -> Self {
        Parser {
            tokens: lex(text),
            pos: 0,
            constants,
        }
    }

    /// The current token; the last token is always `Eof` and is never passed.
    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn peek_second(&self) -> &Token {
        &self.tokens[(self.pos + 1).min(self.tokens.len() - 1)]
    }

    fn bump(&mut self) {
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
    }

    fn expected(&self, what: &str) -> ParseError {
        let token = self.peek();
        token.error(
            ParseErrorKind::Syntax,
            format!("expected {what}, found {}", token.describe()),
        )
    }

    /// Skips the rest of a clause that failed to parse: up to and including
    /// the next `.`.
    fn skip_clause(&mut self) {
        loop {
            let tok = self.peek().tok.clone();
            if tok == Tok::Eof {
                return;
            }
            self.bump();
            if tok == Tok::Dot {
                return;
            }
        }
    }

    fn clause(&mut self) -> Result<(Clause, Positions), ParseError> {
        let (head, head_positions) = self.atom()?;
        let mut body = Vec::new();
        if self.peek().tok == Tok::Neck {
            self.bump();
            loop {
                body.push(self.atom()?.0);
                if self.peek().tok != Tok::Comma {
                    break;
                }
                self.bump();
            }
        }
        if self.peek().tok != Tok::Dot {
            return Err(self.expected(if body.is_empty() {
                "`:-` or `.`"
            } else {
                "`,` or `.`"
            }));
        }
        self.bump();
        Ok((Clause { head, body }, head_positions))
    }

    fn atom(&mut self) -> Result<(Atom, Positions), ParseError> {
        let token = self.peek();
        let negation = match &token.tok {
            Tok::Other(text) => matches!(text.as_str(), "!" | "~" | "\\+" | "\u{ac}"),
            Tok::Ident(name) => name == "not" && matches!(self.peek_second().tok, Tok::Ident(_)),
            _ => false,
        };
        if negation {
            return Err(token.error(
                ParseErrorKind::Unsupported,
                "negation is not supported in Horn clauses".to_string(),
            ));
        }
        let Tok::Ident(relation) = token.tok.clone() else {
            return Err(self.expected("an atom"));
        };
        self.bump();
        let mut args = Vec::new();
        let mut positions = Vec::new();
        if self.peek().tok != Tok::LParen {
            return Ok((Atom { relation, args }, positions));
        }
        self.bump();
        if self.peek().tok == Tok::RParen {
            self.bump();
            return Ok((Atom { relation, args }, positions));
        }
        loop {
            let token = self.peek().clone();
            let Tok::Ident(name) = token.tok.clone() else {
                return Err(self.expected("a constant or a variable"));
            };
            self.bump();
            if self.peek().tok == Tok::LParen {
                return Err(token.error(
                    ParseErrorKind::Unsupported,
                    format!("function symbols are not supported: `{name}(...)` as an argument"),
                ));
            }
            positions.push((token.line, token.column));
            args.push(if self.constants.contains(&name) {
                Term::Const(name)
            } else {
                Term::Var(name)
            });
            match self.peek().tok {
                Tok::Comma => self.bump(),
                Tok::RParen => {
                    self.bump();
                    break;
                }
                _ => return Err(self.expected("`,` or `)`")),
            }
        }
        Ok((Atom { relation, args }, positions))
    }
}
