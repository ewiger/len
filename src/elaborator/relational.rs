//! Generic expressions, compound propositions (L1) and relational requests.
use super::*;
use crate::core::{Application, Prop, Request, Term};
use crate::syntax::{Expression, Prop as Written, Quantifier};

impl Elaborator {
    /// The applications an expression spells: one for a relation call or a
    /// form, one per row for a scope.
    pub(super) fn applications(
        &mut self,
        expr: &Expression,
        params: &[(String, Type)],
    ) -> Option<Vec<Application>> {
        let Some(rows) = &expr.rows else {
            return self.application(&expr.tokens, params).map(|a| vec![a]);
        };
        let pos = expr.tokens.first()?.pos;
        let matching = |forms: &[Form]| {
            forms
                .iter()
                .filter(|form| {
                    let Some(pattern) = &form.scope else {
                        return false;
                    };
                    capture(&form.pattern, &expr.tokens).is_some()
                        && rows.iter().all(|row| {
                            row.rows.is_none() && capture(pattern, &row.tokens).is_some()
                        })
                })
                .cloned()
                .collect::<Vec<_>>()
        };
        let mut matches = matching(&self.forms);
        if matches.is_empty() {
            matches = matching(&self.imported_forms);
        }
        let form = match matches.as_slice() {
            [form] => form.clone(),
            [] => {
                self.error(
                    "LEN-FORM-004",
                    pos,
                    "scope and rows match no declared scoped form".into(),
                );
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
        };
        let relation = self.relations.get(&form.relation)?.clone();
        let fixed = capture(&form.pattern, &expr.tokens)?;
        let mut apps = Vec::new();
        for row in rows {
            let mut args = vec![Vec::new(); relation.params.len()];
            for (index, tokens) in fixed
                .iter()
                .cloned()
                .chain(capture(form.scope.as_ref()?, &row.tokens)?)
            {
                args[index] = tokens;
            }
            let terms = args
                .iter()
                .zip(&relation.params)
                .map(|(arg, (_, ty))| self.term(arg, ty, params))
                .collect::<Option<Vec<_>>>()?;
            apps.push(Application {
                relation: relation.name.clone(),
                args: terms,
            });
        }
        Some(apps)
    }

    /// The atoms of an expression that may only name declarations: a fact.
    pub(super) fn expression(
        &mut self,
        expr: &Expression,
        params: &[(String, Type)],
    ) -> Option<Vec<Atom>> {
        let apps = self.applications(expr, params)?;
        let mut atoms = Vec::new();
        for app in apps {
            match app.atom() {
                Some(atom) => atoms.push(atom),
                None => {
                    let pos = expr.tokens.first().map(|t| t.pos).unwrap_or_default();
                    self.error(
                        "LEN-SPEC-001",
                        pos,
                        "function application is part of a proposition; a fact applies a \
                         relation to names"
                            .into(),
                    );
                    return None;
                }
            }
        }
        Some(atoms)
    }

    /// Elaborates a written proposition. A leaf that names a claim stands for
    /// the claim's proposition when `claims` is set, as in a goal.
    pub(super) fn proposition(
        &mut self,
        written: &Written,
        params: &[(String, Type)],
        claims: bool,
    ) -> Option<Prop> {
        Some(match written {
            Written::Leaf(expr) => {
                if claims {
                    if let Some(prop) = self.claim_reference(expr)? {
                        return Some(prop);
                    }
                }
                let mut apps = self.applications(expr, params)?;
                if apps.len() == 1 {
                    Prop::Atom(apps.remove(0))
                } else {
                    Prop::And(apps.into_iter().map(Prop::Atom).collect())
                }
            }
            Written::Not(_, inner) => Prop::Not(Box::new(self.proposition(inner, params, claims)?)),
            Written::And(_, parts) | Written::Or(_, parts) => {
                let parts = parts
                    .iter()
                    .map(|p| self.proposition(p, params, claims))
                    .collect::<Vec<_>>()
                    .into_iter()
                    .collect::<Option<Vec<_>>>()?;
                if matches!(written, Written::And(..)) {
                    Prop::And(parts)
                } else {
                    Prop::Or(parts)
                }
            }
            Written::Implies(_, a, b) => {
                let a = self.proposition(a, params, claims);
                let b = self.proposition(b, params, claims);
                Prop::Implies(Box::new(a?), Box::new(b?))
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
                let body = Box::new(self.proposition(body, &inner, claims)?);
                match quantifier {
                    Quantifier::Forall => Prop::Forall(bound, body),
                    Quantifier::Exists => Prop::Exists(bound, body),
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
        if let Some((_, Entity::Rule | Entity::Query)) = self.scope.lookup(&written) {
            let pos = expr.tokens.first().map(|t| t.pos).unwrap_or_default();
            let message = format!(
                "`{written}` is not a claim: a goal requests propositions put up for judgment, \
                 and a rule or a query is not one"
            );
            self.error("LEN-GOAL-013", pos, message);
            self.field("name", &written);
            return None;
        }
        let Some((id, Entity::Claim)) = self.scope.lookup(&written) else {
            return Some(None);
        };
        let id = id.to_string();
        // The module's own claims are elaborated before goals; imported ones
        // carry their proposition.
        let prop = self
            .module
            .claims
            .iter()
            .find(|c| c.name == id)
            .and_then(Claim::proposition)
            .or_else(|| self.imported_claims.get(&id).cloned());
        prop.map(Some)
    }

    pub(super) fn relational_level(&mut self, syntax: &crate::syntax::Module) {
        for item in &syntax.items {
            let Item::Goal { name, body } = item else {
                continue;
            };
            let props = body
                .iter()
                .map(|p| self.proposition(p, &[], true))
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
                Prop::And(props)
            };
            if self.level == Level::OntologyOnly {
                continue;
            }
            self.module.requests.push(Request {
                name: name.text.clone(),
                atoms: prop.ground_atoms().unwrap_or_default(),
                prop,
                claim,
            });
        }
    }

    /// One argument: a name, checked against its parameter's type, or a
    /// function applied to arguments, whose result must have that type.
    pub(super) fn term(
        &mut self,
        arg: &[Token],
        expected: &Type,
        params: &[(String, Type)],
    ) -> Option<Term> {
        if let Some((name, args)) = split_canonical(arg) {
            let first = arg.first()?;
            let Some((id, Entity::Function(function))) = self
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
                .map(|(arg, (_, ty))| self.term(arg, ty, params))
                .collect::<Vec<_>>()
                .into_iter()
                .collect::<Option<Vec<_>>>()?;
            return Some(Term::Apply(id, terms));
        }
        let id = self.argument(arg, expected, params)?;
        Some(if params.iter().any(|(n, _)| *n == id) {
            Term::Var(id)
        } else {
            Term::Const(id)
        })
    }
}

/// A parameter occupies one identifier (possibly qualified). Punctuation is
/// literal syntax; slots never consume arbitrary expressions or braces.
pub(super) fn capture(pattern: &[Piece], tokens: &[Token]) -> Option<Vec<(usize, Vec<Token>)>> {
    let mut at = 0;
    let mut found = Vec::new();
    for piece in pattern {
        let token = tokens.get(at)?;
        match piece {
            Piece::Word(word) if token.text == *word && token.kind != TokenKind::Str => at += 1,
            Piece::Word(_) => return None,
            Piece::Param(index) => {
                if token.kind != TokenKind::Ident {
                    return None;
                }
                let start = at;
                at += 1;
                while tokens.get(at).is_some_and(|t| t.text == ".") {
                    if tokens.get(at + 1)?.kind != TokenKind::Ident {
                        return None;
                    }
                    at += 2;
                }
                found.push((*index, tokens[start..at].to_vec()));
            }
        }
    }
    (at == tokens.len()).then_some(found)
}
