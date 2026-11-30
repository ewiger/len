//! Generic expressions, typed positive rules and relational requests.
use super::*;
use crate::core::{Request, Rule};
use crate::syntax::Expression;

impl Elaborator {
    pub(super) fn expression(
        &mut self,
        expr: &Expression,
        params: &[(String, Type)],
    ) -> Option<Vec<Atom>> {
        let Some(rows) = &expr.rows else {
            return self.atom(&expr.tokens, params).map(|a| vec![a]);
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
        let mut atoms = Vec::new();
        for row in rows {
            let mut args = vec![Vec::new(); relation.params.len()];
            for (index, tokens) in fixed
                .iter()
                .cloned()
                .chain(capture(form.scope.as_ref()?, &row.tokens)?)
            {
                args[index] = tokens;
            }
            let names = args
                .iter()
                .zip(&relation.params)
                .map(|(arg, (_, ty))| self.argument(arg, ty, params))
                .collect::<Option<Vec<_>>>()?;
            atoms.push(Atom {
                relation: relation.name.clone(),
                args: names,
            });
        }
        Some(atoms)
    }

    pub(super) fn relational_level(&mut self, syntax: &crate::syntax::Module) {
        for item in &syntax.items {
            match item {
                Item::Rule {
                    name,
                    params,
                    body,
                    head,
                    private,
                } => {
                    if !private {
                        self.hidden_types(params, "rule", &name.text);
                    }
                    let Some(params) = self.params(params) else {
                        continue;
                    };
                    let body = body
                        .iter()
                        .map(|e| self.expression(e, &params))
                        .collect::<Option<Vec<_>>>();
                    let head = self.expression(head, &params);
                    let (Some(body), Some(mut head)) = (body, head) else {
                        continue;
                    };
                    let body = body.into_iter().flatten().collect::<Vec<_>>();
                    if head.len() != 1 {
                        self.error(
                            "LEN-RULE-001",
                            name.pos,
                            "a rule has exactly one conclusion".into(),
                        );
                        continue;
                    }
                    let head = head.remove(0);
                    let unbound = params
                        .iter()
                        .find(|(var, _)| !body.iter().any(|a| a.args.contains(var)));
                    if let Some((var, _)) = unbound {
                        self.error(
                            "LEN-RULE-002",
                            name.pos,
                            format!("rule variable `{var}` must occur in a premise"),
                        );
                        continue;
                    }
                    self.module.rules.push(Rule {
                        name: name.text.clone(),
                        params,
                        body,
                        head,
                        private: *private,
                    });
                }
                Item::Goal { name, expressions } => {
                    let mut atoms = Vec::new();
                    let mut claim = None;
                    let mut valid = true;
                    for expr in expressions {
                        let written = expr
                            .tokens
                            .iter()
                            .map(|t| t.text.as_str())
                            .collect::<String>();
                        if expr.rows.is_none() {
                            if let Some((id, Entity::Claim(atom, schematic))) =
                                self.scope.lookup(&written)
                            {
                                if let Some(atom) = atom {
                                    // Claims with parameters are propositions, not ground requests.
                                    let ground = !schematic;
                                    if !ground {
                                        self.error("LEN-GOAL-001", name.pos, "a goal requires a ground claim; apply the relation with concrete arguments".into());
                                        valid = false;
                                    } else {
                                        if expressions.len() == 1 {
                                            claim = Some(id.to_string());
                                        }
                                        atoms.push(atom.clone());
                                    }
                                } else {
                                    valid = false;
                                }
                                continue;
                            }
                        }
                        match self.expression(expr, &[]) {
                            Some(found) => atoms.extend(found),
                            None => valid = false,
                        }
                    }
                    if valid {
                        self.module.requests.push(Request {
                            name: name.text.clone(),
                            atoms,
                            claim,
                        });
                    }
                }
                _ => {}
            }
        }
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
