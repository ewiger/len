//! The formal level: contexts (LEN-0005), the verbs of meaning, and goals with
//! their obligations (LEN-0006, LEN-0012).
//!
//! Bodies written in a context's object language are kept as source text and
//! not read: no frontend exists yet. What is checked is everything the host
//! grammar says about them: which context, which symbol or claim, and whether
//! the context's signature covers it.

use std::collections::HashSet;

use crate::core::{
    Atom, Body, Context, Definition, FactPattern, Formal, Goal, Obligation, Pos, Type, Verbatim,
    LANGUAGE_FIELDS,
};
use crate::syntax::{
    Constraint, ContextDecl, ContextEntry, FactSelection, GoalDecl, Item, Name, WORK_VERBS,
};

use super::{Elaborator, Entity};

/// The `formal` declarations written, as claim and context, valid or not.
type Written = HashSet<(String, String)>;

/// A goal in the tree of goals of a module.
struct Node<'a> {
    decl: &'a GoalDecl,
    path: String,
    parent: Option<usize>,
    children: Vec<usize>,
    /// The paths of the goals it needs, once resolved.
    needs: Vec<String>,
}

impl Elaborator {
    /// Reports an error with named values.
    fn report(
        &mut self,
        rule: &'static str,
        pos: Pos,
        message: String,
        fields: &[(&'static str, &str)],
    ) {
        self.error(rule, pos, message);
        for (name, value) in fields {
            self.field(name, value);
        }
    }

    // As at the ontology level, the order of declarations means nothing:
    // contexts are read first, then what is said in them, then the goals.
    pub(super) fn formal_level(&mut self, syntax: &crate::syntax::Module) {
        for item in &syntax.items {
            if let Item::Context(decl) = item {
                self.context(decl);
            }
        }
        let mut written = Written::new();
        for item in &syntax.items {
            match item {
                Item::Assume { context, body, .. } => self.assume(context, body),
                Item::Define {
                    symbol,
                    params,
                    context,
                    body,
                    ..
                } => self.define(symbol, params.as_deref(), context, body),
                Item::Formal {
                    pos,
                    claim,
                    context,
                    body,
                } => self.formal(*pos, claim, context, body, &mut written),
                _ => {}
            }
        }
        let mut unchecked: Vec<(Pos, String)> = Vec::new();
        let mut goals = Vec::new();
        for item in &syntax.items {
            match item {
                Item::Goal(decl) => goals.push(decl),
                Item::Unread { keyword, pos } => unchecked.push((*pos, keyword.clone())),
                _ => {}
            }
        }
        self.goals(&goals, &written, &mut unchecked);
        unchecked.sort();
        self.module.unchecked = unchecked.into_iter().map(|(_, keyword)| keyword).collect();
    }

    fn context(&mut self, decl: &ContextDecl) {
        if !self.bind(&decl.name, Entity::Context) {
            return;
        }
        let name = decl.name.text.as_str();
        let mut context = Context {
            name: name.to_string(),
            ..Context::default()
        };
        let (mut language_at, mut truth_at) = (decl.name.pos, decl.name.pos);
        for entry in &decl.entries {
            match entry {
                ContextEntry::Field { key, value } => {
                    let field = key.text.as_str();
                    let slot = if LANGUAGE_FIELDS.contains(&field) {
                        context.language.as_ref().map(|(first, _)| first.clone())
                    } else {
                        match field {
                            "truth" => context.truth.as_ref().map(|_| field.to_string()),
                            "semantics" => context.semantics.as_ref().map(|_| field.to_string()),
                            _ => None,
                        }
                    };
                    if let Some(first) = slot {
                        let message = if first == field {
                            format!("context `{name}` states `{field}` twice")
                        } else {
                            format!("context `{name}` states both `{first}` and `{field}`")
                        };
                        self.report(
                            "LEN-CONTEXT-007",
                            key.pos,
                            message,
                            &[("context", name), ("field", field)],
                        );
                        continue;
                    }
                    if LANGUAGE_FIELDS.contains(&field) {
                        context.language = Some((field.to_string(), value.text.clone()));
                        language_at = value.pos;
                    } else if field == "truth" {
                        context.truth = Some(value.text.clone());
                        truth_at = value.pos;
                    } else if field == "semantics" {
                        context.semantics = Some(value.text.clone());
                    } else {
                        context.fields.push((field.to_string(), value.text.clone()));
                    }
                }
                ContextEntry::Use(names) => {
                    for used in names {
                        self.used(&mut context, used);
                    }
                }
                ContextEntry::Assume(body) => context.assumptions.push(body.clone()),
                ContextEntry::Facts(_) => {}
            }
        }
        // `facts:` is read after every `use`, wherever each is written.
        for entry in &decl.entries {
            if let ContextEntry::Facts(selections) = entry {
                for selection in selections {
                    self.selection(&mut context, selection);
                }
            }
        }
        match (context.language.clone(), context.known_language()) {
            (None, _) => {
                let message = format!("context `{name}` names no `logic`");
                self.report(
                    "LEN-CONTEXT-006",
                    decl.name.pos,
                    message,
                    &[("context", name)],
                );
            }
            (Some((field, language)), None) => {
                let message = format!("`{language}` is not a {field} known to this build");
                self.report(
                    "LEN-CONTEXT-001",
                    language_at,
                    message,
                    &[("context", name), ("logic", &language)],
                );
            }
            (Some((_, language)), Some(known)) => match context.truth.clone() {
                None => context.truth = Some(known.truths[0].to_string()),
                Some(truth) if !known.truths.contains(&truth.as_str()) => {
                    let message = format!(
                        "`{language}` does not admit the truth values `{truth}`; it admits `{}`",
                        known.truths.join("`, `")
                    );
                    self.report(
                        "LEN-CONTEXT-002",
                        truth_at,
                        message,
                        &[("context", name), ("logic", &language), ("truth", &truth)],
                    );
                }
                Some(_) => {}
            },
        }
        self.module.contexts.push(context);
    }

    /// One name of a `use` list: a declaration of the ontology level.
    fn used(&mut self, context: &mut Context, used: &Name) {
        let known = matches!(
            self.scope.get(&used.text),
            Some(
                Entity::Type(_)
                    | Entity::Const(_)
                    | Entity::Relation(_)
                    | Entity::Function(_)
                    | Entity::Claim(_)
            )
        );
        if !known {
            if self.unbound(used) {
                return;
            }
            let message = format!("`{}` is not a declaration of the ontology level", used.text);
            self.report(
                "LEN-CONTEXT-003",
                used.pos,
                message,
                &[("context", &context.name), ("name", &used.text)],
            );
        } else if !context.uses.contains(&used.text) {
            context.uses.push(used.text.clone());
        }
    }

    /// One selection of `facts:`.
    fn selection(&mut self, context: &mut Context, selection: &FactSelection) {
        let (relation, args) = match selection {
            FactSelection::All(_) => {
                context.all_facts = true;
                return;
            }
            FactSelection::Pattern { relation, args } => (relation, args),
        };
        let name = relation.text.as_str();
        let Some(Entity::Relation(declared)) = self.scope.get(name).cloned() else {
            if self.unbound(relation) {
                return;
            }
            let message = format!("`{name}` is not a relation");
            self.report(
                "LEN-CONTEXT-004",
                relation.pos,
                message,
                &[("context", &context.name), ("name", name)],
            );
            return;
        };
        if !context.uses.iter().any(|used| used == name) {
            let message = format!(
                "context `{}` selects facts of `{name}`, which it does not `use`",
                context.name
            );
            self.report(
                "LEN-CONTEXT-005",
                relation.pos,
                message,
                &[("context", &context.name), ("relation", name)],
            );
            return;
        }
        if args.len() != declared.params.len() {
            let message = format!(
                "`{name}` takes {} arguments, found {}",
                declared.params.len(),
                args.len()
            );
            self.report("LEN-ATOM-003", relation.pos, message, &[("relation", name)]);
            return;
        }
        let mut complete = true;
        for (arg, (_, expected)) in args.iter().zip(&declared.params) {
            let Some(arg) = arg else { continue };
            let found = match self.scope.get(&arg.text) {
                Some(Entity::Const(ty)) => Type::Named(ty.clone()),
                Some(Entity::Relation(relation)) => relation.signature(),
                Some(Entity::Function(function)) => function.signature(),
                Some(Entity::Claim(_)) => Type::ClaimRef,
                Some(Entity::Type(_)) => Type::TypeRef,
                _ => {
                    complete = false;
                    if self.unbound(arg) {
                        continue;
                    }
                    let message = format!("`{}` is not a constant or a relation", arg.text);
                    self.report(
                        "LEN-CONTEXT-004",
                        arg.pos,
                        message,
                        &[("context", &context.name), ("name", &arg.text)],
                    );
                    continue;
                }
            };
            if found != *expected {
                let message = format!("`{}` is of type `{found}`, expected `{expected}`", arg.text);
                self.report(
                    "LEN-TYPE-001",
                    arg.pos,
                    message,
                    &[
                        ("name", &arg.text),
                        ("expected", &expected.to_string()),
                        ("found", &found.to_string()),
                    ],
                );
                complete = false;
            }
        }
        if complete {
            // A pattern names declarations by their identity, as a fact does.
            context.facts.push(FactPattern {
                relation: declared.name.clone(),
                args: args
                    .iter()
                    .map(|arg| arg.as_ref().and_then(|name| self.scope.id(&name.text)))
                    .collect(),
            });
        }
    }

    /// The index of the context a verb of meaning names.
    fn context_of(&mut self, context: &Name) -> Option<usize> {
        let found = self
            .module
            .contexts
            .iter()
            .position(|c| c.name == context.text);
        if found.is_none() {
            let message = format!("`{}` is not a context", context.text);
            self.report(
                "LEN-FORMAL-001",
                context.pos,
                message,
                &[("context", &context.text)],
            );
        }
        found
    }

    fn assume(&mut self, context: &Name, body: &Verbatim) {
        if let Some(index) = self.context_of(context) {
            self.module.contexts[index].assumptions.push(body.clone());
        }
    }

    fn define(&mut self, symbol: &Name, params: Option<&[Name]>, context: &Name, body: &Body) {
        let found = self.context_of(context);
        let declared = matches!(
            self.scope.get(&symbol.text),
            Some(Entity::Type(_) | Entity::Const(_) | Entity::Relation(_) | Entity::Function(_))
        );
        if !declared && !self.unbound(symbol) {
            let message = format!(
                "`{}` is not a type, a constant, a relation or a function",
                symbol.text
            );
            self.report(
                "LEN-FORMAL-002",
                symbol.pos,
                message,
                &[("name", &symbol.text)],
            );
        }
        let (Some(index), true) = (found, declared) else {
            return;
        };
        let known = self.module.contexts[index].known_language();
        if !self.module.contexts[index].uses.contains(&symbol.text) {
            let message = format!(
                "context `{}` does not `use` `{}`",
                context.text, symbol.text
            );
            self.report(
                "LEN-FORMAL-003",
                symbol.pos,
                message,
                &[("symbol", &symbol.text), ("context", &context.text)],
            );
            return;
        }
        if let (Some(_), Some(language)) = (params, known.filter(|language| !language.schematic)) {
            let message = format!(
                "`{}` takes a schematic parameter, which `{}` does not admit",
                symbol.text, language.name
            );
            self.report(
                "LEN-FORMAL-006",
                symbol.pos,
                message,
                &[
                    ("symbol", &symbol.text),
                    ("context", &context.text),
                    ("logic", language.name),
                ],
            );
            return;
        }
        self.module.definitions.push(Definition {
            symbol: symbol.text.clone(),
            params: params
                .unwrap_or_default()
                .iter()
                .map(|param| param.text.clone())
                .collect(),
            context: context.text.clone(),
            body: body.clone(),
        });
    }

    fn formal(
        &mut self,
        pos: Pos,
        claim: &Name,
        context: &Name,
        body: &Body,
        written: &mut Written,
    ) {
        let found = self.context_of(context);
        let atom = match self.scope.get(&claim.text) {
            Some(Entity::Claim(atom)) => Some(atom.clone()),
            _ => {
                if !self.unbound(claim) {
                    let message = format!("`{}` is not a claim", claim.text);
                    self.report(
                        "LEN-FORMAL-002",
                        claim.pos,
                        message,
                        &[("name", &claim.text)],
                    );
                }
                None
            }
        };
        let (Some(index), Some(atom)) = (found, atom) else {
            return;
        };
        let fields = [
            ("claim", claim.text.as_str()),
            ("context", context.text.as_str()),
        ];
        if !written.insert((claim.text.clone(), context.text.clone())) {
            let message = format!(
                "claim `{}` already has a `formal` in context `{}`",
                claim.text, context.text
            );
            self.report("LEN-FORMAL-005", pos, message, &fields);
            return;
        }
        if atom.is_some_and(|atom| !self.interprets(index, &atom)) {
            let message = format!(
                "context `{}` uses nothing that claim `{}` is about",
                context.text, claim.text
            );
            self.report("LEN-FORMAL-004", claim.pos, message, &fields);
            return;
        }
        self.module.formals.push(Formal {
            claim: claim.text.clone(),
            context: context.text.clone(),
            body: body.clone(),
        });
    }

    /// Whether a context interprets anything a claim's atom is about: its
    /// relation, one of its arguments, or a type in the relation's signature.
    fn interprets(&self, context: usize, atom: &Atom) -> bool {
        fn type_names(ty: &Type, names: &mut Vec<String>) {
            match ty {
                Type::Named(name) => names.push(name.clone()),
                Type::Rel(args) => args.iter().for_each(|arg| type_names(arg, names)),
                Type::Fn(args, result) => {
                    args.iter().for_each(|arg| type_names(arg, names));
                    type_names(result, names);
                }
                Type::ClaimRef | Type::TypeRef | Type::String | Type::Integer | Type::Boolean => {}
            }
        }
        let mut about = vec![atom.relation.clone()];
        about.extend(atom.args.iter().cloned());
        if let Some(relation) = self.relations.get(&atom.relation) {
            for (_, ty) in &relation.params {
                type_names(ty, &mut about);
            }
        }
        self.module.contexts[context].uses.iter().any(|used| {
            // A declaration imported under another name is still that
            // declaration: the atom names it by its identity.
            let declared = self.scope.id(used);
            about
                .iter()
                .any(|name| name == used || Some(name) == declared.as_ref())
        })
    }

    fn goals(
        &mut self,
        decls: &[&GoalDecl],
        written: &Written,
        unchecked: &mut Vec<(Pos, String)>,
    ) {
        let mut nodes: Vec<Node> = Vec::new();
        let mut top = Vec::new();
        for decl in decls {
            if let Some(index) = self.enter(decl, None, &top, &mut nodes) {
                top.push(index);
            }
        }
        self.dependencies(&top, &mut nodes);
        for index in top {
            let goal = self.goal(index, &nodes, false, written, unchecked);
            self.module.goals.push(goal);
        }
    }

    /// Adds a goal and the goals it holds to the tree, unless a goal of the
    /// same name is already at its level.
    fn enter<'a>(
        &mut self,
        decl: &'a GoalDecl,
        parent: Option<usize>,
        top: &[usize],
        nodes: &mut Vec<Node<'a>>,
    ) -> Option<usize> {
        let path = match parent {
            Some(parent) => format!("{}.{}", nodes[parent].path, decl.name.text),
            None => decl.name.text.clone(),
        };
        let siblings = parent.map_or(top, |parent| nodes[parent].children.as_slice());
        if siblings
            .iter()
            .any(|&s| nodes[s].decl.name.text == decl.name.text)
        {
            let message = format!("goal `{path}` is declared twice");
            self.report("LEN-GOAL-008", decl.name.pos, message, &[("goal", &path)]);
            return None;
        }
        // A goal at the top level is a declaration of the module.
        if parent.is_none() && !self.bind(&decl.name, Entity::Goal) {
            return None;
        }
        let index = nodes.len();
        nodes.push(Node {
            decl,
            path,
            parent,
            children: Vec::new(),
            needs: Vec::new(),
        });
        for held in &decl.goals {
            if let Some(child) = self.enter(held, Some(index), top, nodes) {
                nodes[index].children.push(child);
            }
        }
        Some(index)
    }

    /// Resolves every `needs`, and reports the one that closes a cycle of
    /// holding and needing.
    fn dependencies<'a>(&mut self, top: &[usize], nodes: &mut [Node<'a>]) {
        // An edge leads from a goal to a goal that must be met before it is.
        let mut edges: Vec<Vec<usize>> = nodes.iter().map(|node| node.children.clone()).collect();
        let mut needs: Vec<(Pos, usize, &'a Name)> = Vec::new();
        for (index, node) in nodes.iter().enumerate() {
            let decl: &'a GoalDecl = node.decl;
            needs.extend(decl.needs.iter().map(|name| (name.pos, index, name)));
        }
        needs.sort_by_key(|(pos, index, _)| (*pos, *index));
        for (_, from, name) in needs {
            let Some(to) = resolve(nodes, top, from, &name.text) else {
                let message = format!("`{}` is not a goal", name.text);
                self.report(
                    "LEN-GOAL-006",
                    name.pos,
                    message,
                    &[("goal", &nodes[from].path), ("needs", &name.text)],
                );
                continue;
            };
            if reaches(&edges, to, from) {
                let message = format!(
                    "goal `{}` needs `{}`, which holds or needs it",
                    nodes[from].path, nodes[to].path
                );
                self.report(
                    "LEN-GOAL-007",
                    name.pos,
                    message,
                    &[("goal", &nodes[from].path), ("needs", &nodes[to].path)],
                );
                continue;
            }
            edges[from].push(to);
            let needed = nodes[to].path.clone();
            if !nodes[from].needs.contains(&needed) {
                nodes[from].needs.push(needed);
            }
        }
    }

    /// Checks a goal's obligations and those of the goals it holds.
    /// `using` says whether a holding goal already states what is used.
    fn goal(
        &mut self,
        index: usize,
        nodes: &[Node],
        using: bool,
        written: &Written,
        unchecked: &mut Vec<(Pos, String)>,
    ) -> Goal {
        let node = &nodes[index];
        let using = using || uses_something(&node.decl.constraints);
        let obligations = node
            .decl
            .obligations
            .iter()
            .map(|obligation| self.obligation(&node.path, obligation, using, written, unchecked))
            .collect();
        let goals = node
            .children
            .iter()
            .map(|&child| self.goal(child, nodes, using, written, unchecked))
            .collect();
        Goal {
            name: node.decl.name.text.clone(),
            path: node.path.clone(),
            needs: node.needs.clone(),
            constraints: constraints(&node.decl.constraints),
            obligations,
            goals,
        }
    }

    fn obligation(
        &mut self,
        goal: &str,
        obligation: &crate::syntax::Obligation,
        using: bool,
        written: &Written,
        unchecked: &mut Vec<(Pos, String)>,
    ) -> Obligation {
        let verb = obligation.verb.text.as_str();
        let target = &obligation.target;
        let named = |word: &'static str| {
            obligation
                .clauses
                .iter()
                .filter(move |clause| clause.word.text == word)
                .flat_map(|clause| &clause.names)
        };
        let context = named("in").next();
        let checked = WORK_VERBS.contains(&verb);
        if checked {
            let mut truth = None;
            let mut known_context = false;
            if let Some(context) = context {
                match self.module.contexts.iter().find(|c| c.name == context.text) {
                    Some(found) => {
                        truth = found.truth.clone();
                        known_context = true;
                    }
                    None => {
                        let message = format!("`{}` is not a context", context.text);
                        self.report(
                            "LEN-GOAL-003",
                            context.pos,
                            message,
                            &[("goal", goal), ("context", &context.text)],
                        );
                    }
                }
            }
            // The names that must be claims: the target of a proof or of a
            // conclusion, and what a justification speaks for or against.
            let claims: Vec<&Name> = match verb {
                "prove" | "disprove" | "conclude" => vec![target],
                "justify" => {
                    let sided: Vec<&Name> = named("for").chain(named("against")).collect();
                    if sided.is_empty() {
                        vec![target]
                    } else {
                        sided
                    }
                }
                _ => Vec::new(),
            };
            let mut known_claims = true;
            for claim in claims {
                if !matches!(self.scope.get(&claim.text), Some(Entity::Claim(_))) {
                    known_claims = false;
                    if self.unbound(claim) {
                        continue;
                    }
                    let message = format!("`{}` is not a claim", claim.text);
                    self.report(
                        "LEN-GOAL-002",
                        claim.pos,
                        message,
                        &[("goal", goal), ("claim", &claim.text)],
                    );
                }
            }
            // A justification weighs evidence. So does a conclusion drawn
            // from justifications; one that names none is drawn from the
            // proof of the claim, which a boolean context can hold.
            let uses =
                using || named("using").next().is_some() || uses_something(&obligation.constraints);
            let weighs = verb == "justify" || (verb == "conclude" && uses);
            if let (true, Some(context)) = (weighs && truth.as_deref() == Some("boolean"), context)
            {
                let message = format!(
                    "`{verb}` weighs evidence, and context `{}` is `boolean`",
                    context.text
                );
                self.report(
                    "LEN-GOAL-005",
                    context.pos,
                    message,
                    &[("goal", goal), ("verb", verb), ("context", &context.text)],
                );
            }
            match (verb, context) {
                ("prove" | "disprove", Some(context))
                    if known_claims
                        && known_context
                        && !written.contains(&(target.text.clone(), context.text.clone())) =>
                {
                    let message = format!(
                        "claim `{}` has no `formal` in context `{}`",
                        target.text, context.text
                    );
                    self.report(
                        "LEN-GOAL-004",
                        obligation.verb.pos,
                        message,
                        &[
                            ("goal", goal),
                            ("claim", &target.text),
                            ("context", &context.text),
                        ],
                    );
                }
                ("conclude", None) => {
                    let message = format!("`conclude {}` names no context", target.text);
                    self.report(
                        "LEN-GOAL-012",
                        obligation.verb.pos,
                        message,
                        &[("goal", goal), ("claim", &target.text)],
                    );
                }
                ("justify", _)
                    if !using
                        && named("using").next().is_none()
                        && !uses_something(&obligation.constraints) =>
                {
                    let message = format!("justification `{}` uses nothing", target.text);
                    self.report(
                        "LEN-GOAL-011",
                        obligation.verb.pos,
                        message,
                        &[("goal", goal), ("target", &target.text)],
                    );
                }
                _ => {}
            }
        } else {
            unchecked.push((obligation.verb.pos, verb.to_string()));
        }
        Obligation {
            verb: verb.to_string(),
            label: obligation.label.as_ref().map(|label| label.text.clone()),
            target: target.text.clone(),
            context: context.map(|context| context.text.clone()),
            clauses: obligation
                .clauses
                .iter()
                .filter(|clause| clause.word.text != "in")
                .map(|clause| {
                    let names = clause.names.iter().map(|name| name.text.clone()).collect();
                    (clause.word.text.clone(), names)
                })
                .collect(),
            constraints: constraints(&obligation.constraints),
            checked,
        }
    }
}

fn constraints(written: &[Constraint]) -> Vec<(String, String)> {
    written
        .iter()
        .map(|constraint| (constraint.key.text.clone(), constraint.value.text.clone()))
        .collect()
}

/// Whether a block of constraints names something with `using`.
fn uses_something(written: &[Constraint]) -> bool {
    written
        .iter()
        .any(|constraint| constraint.key.text == "using" && !constraint.value.text.is_empty())
}

/// The goal a name after `needs` refers to. The first segment is looked up
/// among the goals at the level of the goal that needs it, then at each level
/// that holds that one; further segments name held goals.
fn resolve(nodes: &[Node], top: &[usize], from: usize, name: &str) -> Option<usize> {
    let mut segments = name.split('.');
    let first = segments.next()?;
    let mut level = nodes[from].parent;
    let mut found = loop {
        let goals = level.map_or(top, |holder| nodes[holder].children.as_slice());
        if let Some(&goal) = goals.iter().find(|&&g| nodes[g].decl.name.text == first) {
            break goal;
        }
        level = nodes[level?].parent;
    };
    for segment in segments {
        found = *nodes[found]
            .children
            .iter()
            .find(|&&g| nodes[g].decl.name.text == segment)?;
    }
    Some(found)
}

/// Whether `to` can be reached from `from` along the edges.
fn reaches(edges: &[Vec<usize>], from: usize, to: usize) -> bool {
    let mut seen = vec![false; edges.len()];
    let mut stack = vec![from];
    while let Some(at) = stack.pop() {
        if at == to {
            return true;
        }
        if !std::mem::replace(&mut seen[at], true) {
            stack.extend(&edges[at]);
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use crate::core::{Body, Level};
    use crate::elaborator::{check, NoImports};

    const ONTOLOGY: &str = "\
type Person
const Alice, Carol: Person
rel parent(x: Person, y: Person)
rel ancestor(x: Person, y: Person)
rel transitive(r: Rel(Person, Person))
claim Ancestry { ancestor(Alice, Carol) }
claim Transitivity { transitive(ancestor) }
context Fol {
    logic: fol
    use Person, parent, ancestor
}
context Review {
    logic: belnap
    use Person, ancestor
}
formal Ancestry in Fol { ancestor(Alice, Carol) }
";

    /// The rules reported for the ontology above followed by `rest`, with the
    /// line of each counted from the first line of `rest`.
    fn rules(rest: &str) -> Vec<(&'static str, u32)> {
        let offset = u32::try_from(ONTOLOGY.lines().count()).expect("a small count");
        check(
            &format!("{ONTOLOGY}{rest}"),
            "test",
            Level::Formal,
            &NoImports,
        )
        .diagnostics
        .iter()
        .map(|d| (d.rule, d.pos.line.saturating_sub(offset)))
        .collect()
    }

    #[test]
    fn a_context_is_elaborated_with_its_defaults() {
        let source = format!(
            "{ONTOLOGY}context Horn {{\n    logic: horn\n    semantics: least_fixed_point\n    \
             use Person, parent, ancestor\n    facts: parent(*, Carol)\n    surface: closed\n    \
             assume {{ parent(Alice, Carol). }}\n}}\nassume in Horn {{ p. }}\n\
             define ancestor in Horn {{ ancestor(x, y) :- parent(x, y). }}\n"
        );
        let checked = check(&source, "test", Level::Formal, &NoImports);
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        let module = checked.module;
        let truths: Vec<Option<&str>> =
            module.contexts.iter().map(|c| c.truth.as_deref()).collect();
        assert_eq!(
            truths,
            [Some("boolean"), Some("four_valued"), Some("boolean")]
        );
        let horn = &module.contexts[2];
        assert_eq!(horn.semantics.as_deref(), Some("least_fixed_point"));
        assert_eq!(horn.facts[0].to_string(), "parent(*, Carol)");
        assert_eq!(horn.fields, [("surface".to_string(), "closed".to_string())]);
        let assumed: Vec<&str> = horn.assumptions.iter().map(|a| a.text.as_str()).collect();
        assert_eq!(assumed, ["parent(Alice, Carol).", "p."]);
        assert_eq!(module.definitions[0].symbol, "ancestor");
        let Body::Text(body) = &module.formals[0].body else {
            panic!("expected a body");
        };
        assert_eq!(body.text, "ancestor(Alice, Carol)");
        assert!(module.unchecked.is_empty());
    }

    #[test]
    fn context_rejections() {
        assert_eq!(
            rules("context K {\n logic: modal\n}\n"),
            [("LEN-CONTEXT-001", 2)]
        );
        assert_eq!(
            rules("context K {\n logic: horn\n truth: witnessed\n}\n"),
            [("LEN-CONTEXT-002", 3)]
        );
        assert_eq!(
            rules("context K {\n code: rust\n use Fol, Nobody\n}\n"),
            [("LEN-CONTEXT-003", 3), ("LEN-CONTEXT-003", 3)]
        );
        assert_eq!(
            rules("context K {\n logic: fol\n facts: kin(*)\n use parent\n facts: parent(*, Bob)\n}\n"),
            [("LEN-CONTEXT-004", 3), ("LEN-CONTEXT-004", 5)]
        );
        assert_eq!(
            rules("context K {\n logic: fol\n facts: parent(*, *), all\n}\n"),
            [("LEN-CONTEXT-005", 3)]
        );
        assert_eq!(
            rules("context K {\n logic: fol\n use parent\n facts: parent(*)\n facts: parent(parent, *)\n}\n"),
            [("LEN-ATOM-003", 4), ("LEN-TYPE-001", 5)]
        );
        assert_eq!(
            rules("context K {\n truth: boolean\n}\n"),
            [("LEN-CONTEXT-006", 1)]
        );
        assert_eq!(
            rules("context K {\n logic: fol\n code: rust\n truth: boolean\n truth: boolean\n}\n"),
            [("LEN-CONTEXT-007", 3), ("LEN-CONTEXT-007", 5)]
        );
        assert_eq!(
            rules("context Fol {\n logic: fol\n}\n"),
            [("LEN-NAME-002", 1)]
        );
    }

    #[test]
    fn meaning_rejections() {
        assert_eq!(
            rules("formal Ancestry in K { a }\ndefine parent in K { a }\nassume in K { a }\n"),
            [
                ("LEN-FORMAL-001", 1),
                ("LEN-FORMAL-001", 2),
                ("LEN-FORMAL-001", 3)
            ]
        );
        assert_eq!(
            rules("formal Nothing in Fol { a }\ndefine Ancestry in Fol { a }\n"),
            [("LEN-FORMAL-002", 1), ("LEN-FORMAL-002", 2)]
        );
        assert_eq!(
            rules("define transitive in Fol { a }\n"),
            [("LEN-FORMAL-003", 1)]
        );
        assert_eq!(
            rules("type Q\nrel q(x: Q)\nconst A: Q\nclaim C { q(A) }\nformal C in Fol { q(A) }\n"),
            [("LEN-FORMAL-004", 5)]
        );
        // A claim about a relation the context uses is in its signature.
        assert_eq!(rules("formal Transitivity in Fol { a }\n"), []);
        assert_eq!(
            rules("formal Ancestry in Review { a }\nformal Ancestry in Fol { b }\n"),
            [("LEN-FORMAL-005", 2)]
        );
        assert_eq!(
            rules("define ancestor(r) in Fol { a }\ndefine ancestor(r) in Review { a }\n"),
            [("LEN-FORMAL-006", 1)]
        );
    }

    #[test]
    fn obligation_rejections() {
        assert_eq!(
            rules("goal G {\n prove Nothing in Fol\n justify J for Nothing using E\n}\n"),
            [("LEN-GOAL-002", 2), ("LEN-GOAL-002", 3)]
        );
        assert_eq!(
            rules("goal G {\n prove Ancestry in K\n evaluate E in K\n}\n"),
            [("LEN-GOAL-003", 2), ("LEN-GOAL-003", 3)]
        );
        assert_eq!(
            rules("goal G {\n prove Ancestry in Review\n disprove Transitivity in Fol\n prove Ancestry\n}\n"),
            [("LEN-GOAL-004", 2), ("LEN-GOAL-004", 3)]
        );
        assert_eq!(
            rules("goal G {\n conclude Ancestry in Fol using J\n justify J for Ancestry in Fol using E\n conclude Ancestry in Review\n conclude Ancestry in Fol\n}\n"),
            [("LEN-GOAL-005", 2), ("LEN-GOAL-005", 3)]
        );
        assert_eq!(
            rules("goal G {\n justify Ancestry\n justify J for Ancestry { reason: \"so\" }\n}\n"),
            [("LEN-GOAL-011", 2), ("LEN-GOAL-011", 3)]
        );
        // What a holding goal uses, the obligations of a held goal use.
        assert_eq!(
            rules("goal G {\n using E\n goal H {\n  justify Ancestry\n }\n}\n"),
            []
        );
        assert_eq!(
            rules("goal G {\n conclude Ancestry\n}\n"),
            [("LEN-GOAL-012", 2)]
        );
        assert_eq!(rules("goal Fol {\n}\n"), [("LEN-NAME-002", 1)]);
    }

    #[test]
    fn goals_hold_and_need_goals() {
        let source = format!(
            "{ONTOLOGY}goal A {{\n needs B.Inner, C\n goal Inner {{\n  needs C\n  \
             implement P: Ancestry in Nowhere\n }}\n}}\ngoal B {{\n goal Inner {{\n  \
             needs Inner.Leaf\n  goal Leaf {{}}\n }}\n}}\ngoal C {{}}\nevidence E {{}}\n"
        );
        let checked = check(&source, "test", Level::Formal, &NoImports);
        assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
        let goals = &checked.module.goals;
        assert_eq!(goals[0].needs, ["B.Inner", "C"]);
        assert_eq!(goals[0].goals[0].path, "A.Inner");
        assert_eq!(goals[0].goals[0].needs, ["C"]);
        assert_eq!(goals[1].goals[0].needs, ["B.Inner.Leaf"]);
        let implement = &goals[0].goals[0].obligations[0];
        assert!(!implement.checked);
        assert_eq!(implement.label.as_deref(), Some("P"));
        assert_eq!(checked.module.unchecked, ["implement", "evidence"]);
    }

    #[test]
    fn goal_rejections() {
        assert_eq!(
            rules("goal G {\n needs H, G.Inner.Nothing\n goal Inner {}\n}\n"),
            [("LEN-GOAL-006", 2), ("LEN-GOAL-006", 2)]
        );
        assert_eq!(rules("goal G {\n needs G\n}\n"), [("LEN-GOAL-007", 2)]);
        // A held goal that needs its holder closes a cycle; so does the last
        // `needs` of a ring, and only that one.
        assert_eq!(
            rules("goal G {\n goal Inner {\n  needs G\n }\n}\n"),
            [("LEN-GOAL-007", 3)]
        );
        assert_eq!(
            rules("goal A {\n needs B\n}\ngoal B {\n needs C\n}\ngoal C {\n needs A\n}\n"),
            [("LEN-GOAL-007", 8)]
        );
        assert_eq!(
            rules("goal A {\n needs B.Inner\n}\ngoal B {\n goal Inner {\n  needs A\n }\n}\n"),
            [("LEN-GOAL-007", 6)]
        );
        assert_eq!(
            rules("goal G {\n goal H {}\n goal H {}\n}\ngoal G {}\ngoal H {}\n"),
            [("LEN-GOAL-008", 3), ("LEN-GOAL-008", 5)]
        );
    }
}
