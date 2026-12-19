//! Generic expressions, compound propositions (L1) and relational requests.
use super::*;
use crate::core::{Application, FormKind, Prop, Request, Term};
use crate::syntax::{Expression, Prop as Written, Quantifier};

/// How the tokens of an argument were delimited, which decides how much of
/// the proposition grammar an argument at a `Prop` parameter may use.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Slot {
    /// An argument of a canonical call, between commas: any proposition.
    Call,
    /// A capture of a form: one `unary`, so that forms need no precedence.
    Capture,
}

/// The arguments one row of a scope completes, by parameter index.
type Captured = Vec<(usize, Vec<Token>)>;

impl Elaborator {
    /// The parameters of what a form applies: a relation, a function, or the
    /// composite form itself.
    pub(super) fn form_params(&self, form: &Form) -> Option<&[(String, Type)]> {
        match form.kind {
            FormKind::Relation => self.relations.get(&form.relation).map(|r| &r.params[..]),
            FormKind::Function => self.functions.get(&form.relation).map(|f| &f.params[..]),
            FormKind::Composite => self.composites.get(&form.relation).map(|c| &c.params[..]),
        }
    }

    /// The captures of a pattern of a form in some tokens, if it matches.
    /// Matching is structural: no name is resolved and no type is checked.
    pub(super) fn captures(
        &self,
        form: &Form,
        pattern: &[Piece],
        tokens: &[Token],
    ) -> Option<Captured> {
        let params = self.form_params(form)?;
        capture(
            pattern,
            &|index| params.get(index).is_some_and(|(_, ty)| *ty == Type::Prop),
            tokens,
        )
    }

    /// The forms without a scope that match some tokens, each with its
    /// captures: those of the module's own, or else the imported ones. A
    /// form of the module's own wins over an imported one, as a name does.
    fn matching(&self, tokens: &[Token], term: bool) -> Vec<(Form, Captured)> {
        let among = |forms: &[Form]| -> Vec<(Form, Captured)> {
            forms
                .iter()
                .filter(|form| form.scope.is_empty() && form.spells_term() == term)
                .filter_map(|form| {
                    self.captures(form, &form.pattern, tokens)
                        .map(|found| (form.clone(), found))
                })
                .collect()
        };
        let own = among(&self.forms);
        if own.is_empty() {
            among(&self.imported_forms)
        } else {
            own
        }
    }

    /// The forms that would match had an import taken them: public forms of
    /// declarations this module knows through its imports, for which
    /// `matches` holds. Each comes with its identity and the statement that
    /// takes it.
    fn not_taken(&self, matches: impl Fn(&Form) -> bool) -> Vec<(String, String)> {
        let relations = self.relations.values().flat_map(|r| r.forms.iter());
        let functions = self.functions.values().flat_map(|f| f.forms.iter());
        let composites = self.composites.values().map(|c| &c.form);
        let mut found: Vec<(String, String)> = relations
            .chain(functions)
            .chain(composites)
            .filter(|form| matches(form))
            .filter_map(|form| {
                let (module, declaration) = form.relation.rsplit_once('.')?;
                let entry = match form.kind {
                    FormKind::Composite => declaration.to_string(),
                    _ => format!("{declaration}.{}", form.name),
                };
                Some((form.qualified(), format!("from {module} import {entry}")))
            })
            .collect();
        found.sort();
        found
    }

    /// Whether some form without a scope matches the tokens as an atom.
    pub(super) fn any_form_matches(&self, tokens: &[Token]) -> bool {
        !self.matching(tokens, false).is_empty()
    }

    /// Matches a formed expression against the forms in scope. Exactly one
    /// must match; the arguments come back in signature order.
    pub(super) fn formed(
        &mut self,
        tokens: &[Token],
        term: bool,
    ) -> Option<(Form, Vec<Vec<Token>>)> {
        let first = tokens.first()?;
        let mut matches = self.matching(tokens, term);
        let text = tokens
            .iter()
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        match matches.len() {
            1 => {}
            0 => {
                let what = if term { "function form" } else { "form" };
                let mut message = format!("`{text}` matches no {what} in scope");
                // A form of an imported declaration that no import took.
                let offered = self.not_taken(|form| {
                    form.scope.is_empty()
                        && form.spells_term() == term
                        && self.captures(form, &form.pattern, tokens).is_some()
                });
                if let Some((form, statement)) = offered.first() {
                    message.push_str(&format!(
                        ": the form `{form}` matches and is not imported; write `{statement}`"
                    ));
                }
                self.error("LEN-ATOM-001", first.pos, message);
                if let Some((form, _)) = offered.first() {
                    self.field("form", form);
                }
                return None;
            }
            _ => {
                let candidates = matches
                    .iter()
                    .map(|(form, _)| form.qualified())
                    .collect::<Vec<_>>()
                    .join(", ");
                let message = format!("`{text}` matches more than one form: {candidates}");
                self.error("LEN-ATOM-002", first.pos, message);
                self.field("candidates", &candidates);
                return None;
            }
        }
        let (form, found) = matches.remove(0);
        let arity = self.form_params(&form)?.len();
        let mut args = vec![Vec::new(); arity];
        for (index, tokens) in found {
            args[index] = tokens;
        }
        Some((form, args))
    }

    /// The arguments each innermost row of a scope completes, when the
    /// header and every level of rows match the form.
    fn scope_rows(&self, form: &Form, expr: &Expression) -> Option<Vec<Captured>> {
        fn level(
            this: &Elaborator,
            form: &Form,
            depth: usize,
            expr: &Expression,
            fixed: &[(usize, Vec<Token>)],
            out: &mut Vec<Captured>,
        ) -> bool {
            let pattern = if depth == 0 {
                &form.pattern
            } else {
                &form.scope[depth - 1]
            };
            let Some(found) = this.captures(form, pattern, &expr.tokens) else {
                return false;
            };
            let mut all = fixed.to_vec();
            all.extend(found);
            if depth == form.scope.len() {
                if expr.rows.is_some() {
                    return false;
                }
                out.push(all);
                return true;
            }
            let Some(rows) = &expr.rows else {
                return false;
            };
            rows.iter()
                .all(|row| level(this, form, depth + 1, row, &all, out))
        }
        let mut out = Vec::new();
        level(self, form, 0, expr, &[], &mut out).then_some(out)
    }

    /// The applications a scope spells: one per innermost row.
    fn scoped(&mut self, expr: &Expression, params: &[(String, Type)]) -> Option<Vec<Application>> {
        let pos = expr.tokens.first()?.pos;
        let among = |forms: &[Form]| -> Vec<(Form, Vec<Captured>)> {
            forms
                .iter()
                .filter(|form| form.kind == FormKind::Relation && !form.scope.is_empty())
                .filter_map(|form| self.scope_rows(form, expr).map(|rows| (form.clone(), rows)))
                .collect()
        };
        let mut matches = among(&self.forms);
        if matches.is_empty() {
            matches = among(&self.imported_forms);
        }
        match matches.len() {
            1 => {}
            0 => {
                let mut message = String::from("scope and rows match no declared scoped form");
                // A scoped form of an imported declaration that no import took.
                let offered = self.not_taken(|form| {
                    form.kind == FormKind::Relation
                        && !form.scope.is_empty()
                        && self.scope_rows(form, expr).is_some()
                });
                if let Some((form, statement)) = offered.first() {
                    message.push_str(&format!(
                        ": the form `{form}` matches and is not imported; write `{statement}`"
                    ));
                }
                self.error("LEN-FORM-004", pos, message);
                if let Some((form, _)) = offered.first() {
                    self.field("form", form);
                }
                return None;
            }
            _ => {
                self.error(
                    "LEN-ATOM-002",
                    pos,
                    "scope matches more than one declared form".into(),
                );
                return None;
            }
        }
        let (form, rows) = matches.remove(0);
        let relation = self.relations.get(&form.relation)?.clone();
        let mut apps = Vec::new();
        let mut complete = true;
        for row in rows {
            let mut args = vec![Vec::new(); relation.params.len()];
            for (index, tokens) in row {
                args[index] = tokens;
            }
            let terms = args
                .iter()
                .zip(&relation.params)
                .map(|(arg, (_, ty))| self.term(arg, ty, params, Slot::Capture))
                .collect::<Vec<_>>()
                .into_iter()
                .collect::<Option<Vec<_>>>();
            match terms {
                Some(args) => apps.push(Application {
                    relation: relation.name.clone(),
                    args,
                }),
                None => complete = false,
            }
        }
        complete.then_some(apps)
    }

    /// The proposition one written expression spells: an atom for a relation
    /// call or a form, the conjunction of its rows for a scope, or the
    /// proposition a name stands for.
    pub(super) fn leaf(
        &mut self,
        expr: &Expression,
        params: &[(String, Type)],
        claims: bool,
    ) -> Option<Prop> {
        if expr.rows.is_some() {
            let mut apps = self.scoped(expr, params)?;
            return Some(if apps.len() == 1 {
                Prop::Atom(apps.remove(0))
            } else {
                Prop::and(apps.into_iter().map(Prop::Atom).collect())
            });
        }
        if claims {
            if let Some(prop) = self.claim_reference(expr)? {
                return Some(prop);
            }
        }
        // A parameter of type `Prop` stands for a proposition.
        if let [name] = &expr.tokens[..] {
            if params
                .iter()
                .any(|(n, ty)| *n == name.text && *ty == Type::Prop)
            {
                return Some(Prop::Var(name.text.clone()));
            }
        }
        self.application(&expr.tokens, params)
    }

    /// The atoms of an expression that may only name declarations: a fact.
    pub(super) fn expression(
        &mut self,
        expr: &Expression,
        params: &[(String, Type)],
    ) -> Option<Vec<Atom>> {
        let prop = self.leaf(expr, params, false)?;
        if let Some(atoms) = prop.ground_atoms() {
            return Some(atoms);
        }
        let pos = expr.tokens.first().map(|t| t.pos).unwrap_or_default();
        let message = if prop.applies_function() {
            "function application is part of a proposition, and a fact applies a relation to names"
        } else if prop.mentions_proposition() {
            "a proposition as an argument is part of a proposition, and a fact applies a \
             relation to names"
        } else {
            "a fact asserts atoms"
        };
        let message = format!(
            "{message}: this says `{prop}`, which is not a conjunction of atoms over names"
        );
        self.error("LEN-SPEC-001", pos, message);
        None
    }

    /// Elaborates a written proposition. A leaf that names a claim stands for
    /// the claim's proposition when `claims` is set, as in a goal and in an
    /// argument at a `Prop` parameter.
    pub(super) fn proposition(
        &mut self,
        written: &Written,
        params: &[(String, Type)],
        claims: bool,
    ) -> Option<Prop> {
        Some(match written {
            Written::Leaf(expr) => self.leaf(expr, params, claims)?,
            Written::Not(_, inner) => Prop::not(self.proposition(inner, params, claims)?),
            Written::And(_, parts) | Written::Or(_, parts) => {
                let parts = parts
                    .iter()
                    .map(|p| self.proposition(p, params, claims))
                    .collect::<Vec<_>>()
                    .into_iter()
                    .collect::<Option<Vec<_>>>()?;
                if matches!(written, Written::And(..)) {
                    Prop::and(parts)
                } else {
                    Prop::or(parts)
                }
            }
            Written::Implies(_, a, b) => {
                let a = self.proposition(a, params, claims);
                let b = self.proposition(b, params, claims);
                Prop::implies(a?, b?)
            }
            Written::Quantified {
                quantifier,
                binders,
                body,
                ..
            } => {
                let bound = self.params(binders)?;
                let mut inner = params.to_vec();
                for (name, ty) in &bound {
                    inner.retain(|(n, _)| n != name);
                    inner.push((name.clone(), ty.clone()));
                }
                let body = self.proposition(body, &inner, claims)?;
                match quantifier {
                    Quantifier::Forall => Prop::forall(bound, body),
                    Quantifier::Exists => Prop::exists(bound, body),
                }
            }
        })
    }

    /// `Some(prop)` when the expression is the bare name of a claim, `None`
    /// when it is not a claim's name, and an error when the claim's body did
    /// not elaborate.
    fn claim_reference(&mut self, expr: &Expression) -> Option<Option<Prop>> {
        if expr.rows.is_some() {
            return Some(None);
        }
        let written = expr
            .tokens
            .iter()
            .map(|t| t.text.as_str())
            .collect::<String>();
        let pos = expr.tokens.first().map(|t| t.pos).unwrap_or_default();
        if let Some((_, Entity::Rule | Entity::Query)) = self.scope.lookup(&written) {
            let message = if self.in_goal {
                format!(
                    "`{written}` is not a claim: a goal requests propositions put up for \
                     judgment, and a rule or a query is not one"
                )
            } else {
                format!(
                    "`{written}` is not a claim: only a claim's name stands for its \
                     proposition, and a rule or a query is not one"
                )
            };
            self.error("LEN-GOAL-013", pos, message);
            self.field("name", &written);
            return None;
        }
        let Some((id, Entity::Claim)) = self.scope.lookup(&written) else {
            return Some(None);
        };
        let id = id.to_string();
        // An imported claim carries its proposition. One of the module's own
        // has it once its body is read, in whatever order they are written.
        if let Some(claim) = self.module.claims.iter().find(|c| c.name == id) {
            return claim.proposition().map(Some);
        }
        if let Some(prop) = self.imported_claims.get(&id) {
            return Some(Some(prop.clone()));
        }
        if self.settling {
            let message = format!(
                "claim `{written}` is named as a proposition by a claim or a rule that it \
                 names in turn: write one of the propositions out"
            );
            self.error("LEN-CLAIM-002", pos, message);
            self.field("claim", &written);
        } else {
            self.blocked = true;
        }
        None
    }

    pub(super) fn relational_level(&mut self, syntax: &crate::syntax::Module) {
        self.in_goal = true;
        for item in &syntax.items {
            let Item::Goal { name, params, body } = item else {
                continue;
            };
            let Some(params) = self.params(params) else {
                continue;
            };
            let props = body
                .iter()
                .map(|p| self.proposition(p, &params, true))
                .collect::<Vec<_>>();
            let Some(mut props) = props.into_iter().collect::<Option<Vec<_>>>() else {
                continue;
            };
            let claim = match body.as_slice() {
                [Written::Leaf(expr)] if expr.rows.is_none() => {
                    let written = expr
                        .tokens
                        .iter()
                        .map(|t| t.text.as_str())
                        .collect::<String>();
                    match self.scope.lookup(&written) {
                        Some((id, Entity::Claim)) => Some(id.to_string()),
                        _ => None,
                    }
                }
                _ => None,
            };
            let prop = if props.len() == 1 {
                props.remove(0)
            } else {
                Prop::and(props)
            };
            if self.level == Level::OntologyOnly {
                continue;
            }
            self.module.requests.push(Request {
                name: name.text.clone(),
                atoms: if params.is_empty() {
                    prop.ground_atoms().unwrap_or_default()
                } else {
                    prop.atoms().unwrap_or_default()
                },
                params,
                prop,
                claim,
            });
        }
        self.in_goal = false;
    }

    /// One argument: a name, checked against its parameter's type; a
    /// function applied to arguments, by its call or by one of its forms,
    /// whose result must have that type; or, at a `Prop` parameter, a
    /// proposition.
    pub(super) fn term(
        &mut self,
        arg: &[Token],
        expected: &Type,
        params: &[(String, Type)],
        slot: Slot,
    ) -> Option<Term> {
        let first = arg.first()?;
        if *expected == Type::Prop {
            let written = match crate::syntax::parse_argument(arg, slot == Slot::Capture) {
                Ok(written) => written,
                Err(diagnostic) => {
                    self.diagnostics.push(diagnostic);
                    return None;
                }
            };
            // A claim's name stands for its proposition, except in the body
            // of a form, which is read before any claim is.
            let claims = self.expanding.is_empty();
            let prop = self.proposition(&written, params, claims)?;
            return Some(Term::Prop(Box::new(prop)));
        }
        if let Some(inner) = parenthesised(arg) {
            return self.term(inner, expected, params, Slot::Call);
        }
        let (name, function, args) = if let Some((name, args)) = split_canonical(arg) {
            let Some((_, Entity::Function(function))) = self
                .scope
                .lookup(&name)
                .map(|(id, e)| (id.to_string(), e.clone()))
            else {
                let written = Name {
                    text: name.clone(),
                    pos: first.pos,
                };
                if !self.unbound(&written) {
                    self.error(
                        "LEN-NAME-001",
                        first.pos,
                        format!("`{name}` is not a function"),
                    );
                    self.field("name", &name);
                }
                return None;
            };
            if args.len() != function.params.len() || args.iter().any(Vec::is_empty) {
                let message = format!(
                    "`{name}` takes {} arguments, found {}",
                    function.params.len(),
                    args.len()
                );
                self.error("LEN-ATOM-003", first.pos, message);
                return None;
            }
            (name, function, args)
        } else if is_name(arg) {
            let id = self.argument(arg, expected, params)?;
            return Some(if params.iter().any(|(n, _)| *n == id) {
                Term::Var(id)
            } else {
                Term::Const(id)
            });
        } else {
            let (form, args) = self.formed(arg, true)?;
            let function = self.functions.get(&form.relation)?.clone();
            (function.name.clone(), function, args)
        };
        if function.result != *expected {
            let message = format!(
                "`{name}(..)` is of type `{}`, expected `{expected}`",
                function.result
            );
            self.error("LEN-TYPE-001", first.pos, message);
            self.field("name", &name);
            self.field("expected", &expected.to_string());
            self.field("found", &function.result.to_string());
            return None;
        }
        let terms = args
            .iter()
            .zip(&function.params)
            .map(|(arg, (_, ty))| self.term(arg, ty, params, Slot::Capture))
            .collect::<Vec<_>>()
            .into_iter()
            .collect::<Option<Vec<_>>>()?;
        Some(Term::Apply(function.name.clone(), terms))
    }
}

fn symbol(token: &Token, text: &str) -> bool {
    token.kind == TokenKind::Symbol && token.text == text
}

/// Whether the tokens are one name, possibly written through its module, or
/// one literal.
fn is_name(tokens: &[Token]) -> bool {
    match tokens {
        [one] => one.kind != TokenKind::Symbol,
        _ => {
            tokens.len() % 2 == 1
                && tokens.iter().enumerate().all(|(i, t)| {
                    if i % 2 == 0 {
                        t.kind == TokenKind::Ident
                    } else {
                        symbol(t, ".")
                    }
                })
        }
    }
}

/// The index after the parenthesis that closes the one at `open`.
pub(super) fn closing(tokens: &[Token], open: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        if symbol(token, "(") {
            depth += 1;
        } else if symbol(token, ")") {
            depth -= 1;
            if depth == 0 {
                return Some(index + 1);
            }
        }
    }
    None
}

/// The tokens inside the parentheses, when one pair encloses all of them.
fn parenthesised(tokens: &[Token]) -> Option<&[Token]> {
    let first = tokens.first()?;
    (symbol(first, "(") && tokens.len() > 2 && closing(tokens, 0) == Some(tokens.len()))
        .then(|| &tokens[1..tokens.len() - 1])
}

/// Where a term that starts at `at` may end, shortest first: a name, a name
/// applied to arguments, or a term in parentheses.
fn term_ends(tokens: &[Token], at: usize) -> Vec<usize> {
    let mut ends = Vec::new();
    let Some(first) = tokens.get(at) else {
        return ends;
    };
    if symbol(first, "(") {
        ends.extend(closing(tokens, at));
        return ends;
    }
    if first.kind == TokenKind::Symbol {
        return ends;
    }
    let mut end = at + 1;
    if first.kind == TokenKind::Ident {
        while tokens.get(end).is_some_and(|t| symbol(t, "."))
            && tokens
                .get(end + 1)
                .is_some_and(|t| t.kind == TokenKind::Ident)
        {
            end += 2;
        }
    }
    ends.push(end);
    if first.kind == TokenKind::Ident && tokens.get(end).is_some_and(|t| symbol(t, "(")) {
        ends.extend(closing(tokens, end));
    }
    ends
}

/// Where a proposition that starts at `at` may end, shortest first: after
/// any token at which every parenthesis and brace opened since is closed.
fn proposition_ends(tokens: &[Token], at: usize) -> Vec<usize> {
    let mut ends = Vec::new();
    let mut depth = 0i32;
    for (index, token) in tokens.iter().enumerate().skip(at) {
        if symbol(token, "(") || symbol(token, "{") {
            depth += 1;
        } else if symbol(token, ")") || symbol(token, "}") {
            depth -= 1;
        }
        if depth < 0 {
            break;
        }
        if depth == 0 {
            ends.push(index + 1);
        }
    }
    ends
}

/// Matches a pattern against tokens. A word of the pattern is one literal
/// token. A parameter takes a term: a name, a name applied to arguments, or
/// a term in parentheses; a parameter for which `proposition` holds takes a
/// proposition instead. The first way of dividing the tokens that fits the
/// whole pattern is the match.
pub(super) fn capture(
    pattern: &[Piece],
    proposition: &dyn Fn(usize) -> bool,
    tokens: &[Token],
) -> Option<Vec<(usize, Vec<Token>)>> {
    fn step(
        pattern: &[Piece],
        proposition: &dyn Fn(usize) -> bool,
        tokens: &[Token],
        at: usize,
        found: &mut Vec<(usize, Vec<Token>)>,
    ) -> bool {
        let Some((piece, rest)) = pattern.split_first() else {
            return at == tokens.len();
        };
        match piece {
            Piece::Word(word) => {
                tokens
                    .get(at)
                    .is_some_and(|t| t.text == *word && t.kind != TokenKind::Str)
                    && step(rest, proposition, tokens, at + 1, found)
            }
            Piece::Param(index) => {
                let ends = if proposition(*index) {
                    proposition_ends(tokens, at)
                } else {
                    term_ends(tokens, at)
                };
                for end in ends {
                    found.push((*index, tokens[at..end].to_vec()));
                    if step(rest, proposition, tokens, end, found) {
                        return true;
                    }
                    found.pop();
                }
                false
            }
        }
    }
    let mut found = Vec::new();
    step(pattern, proposition, tokens, 0, &mut found).then_some(found)
}
