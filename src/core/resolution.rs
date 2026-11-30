//! Runtime interpretation of the ordinary `std.resolution` vocabulary.
//! The parser and type checker know none of these relation or object names.
use std::collections::{BTreeMap, BTreeSet};

use super::{backend::Inputs, Atom, Body, Module, Object, Request, Rule, Type, Value, Verbatim};

#[derive(Default)]
struct World {
    objects: BTreeMap<String, Object>,
    rules: BTreeMap<String, Rule>,
    facts: Vec<Atom>,
    constants: BTreeSet<String>,
}

fn qualified(path: Option<&str>, name: &str) -> String {
    match path {
        Some(path) if !name.contains('.') => format!("{path}.{name}"),
        _ => name.into(),
    }
}

fn world(module: &Module) -> World {
    fn ty(typ: &Type, path: Option<&str>) -> Type {
        match typ {
            Type::Named(name) => Type::Named(qualified(path, name)),
            Type::Rel(args) => Type::Rel(args.iter().map(|t| ty(t, path)).collect()),
            Type::Fn(args, result) => Type::Fn(
                args.iter().map(|t| ty(t, path)).collect(),
                Box::new(ty(result, path)),
            ),
            _ => typ.clone(),
        }
    }
    fn value(v: &Value, path: Option<&str>) -> Value {
        match v {
            Value::Ref(id) => Value::Ref(qualified(path, id)),
            Value::Record(fields) => Value::Record(
                fields
                    .iter()
                    .map(|(k, v)| (k.clone(), value(v, path)))
                    .collect(),
            ),
            _ => v.clone(),
        }
    }
    fn atom(a: &Atom, path: Option<&str>, vars: &BTreeSet<String>) -> Atom {
        Atom {
            relation: qualified(path, &a.relation),
            args: a
                .args
                .iter()
                .map(|a| {
                    if vars.contains(a) {
                        a.clone()
                    } else {
                        qualified(path, a)
                    }
                })
                .collect(),
        }
    }
    fn visit(module: &Module, root: bool, visited: &mut BTreeSet<String>, out: &mut World) {
        if !visited.insert(module.path.clone()) {
            return;
        }
        let path = (!root).then_some(module.path.as_str());
        for dep in &module.dependencies {
            visit(dep, false, visited, out);
        }
        for object in &module.objects {
            let name = qualified(path, &object.name);
            out.objects.insert(
                name.clone(),
                Object {
                    name,
                    ty: qualified(path, &object.ty),
                    fields: object
                        .fields
                        .iter()
                        .map(|(k, v)| (k.clone(), value(v, path)))
                        .collect(),
                },
            );
        }
        for (name, _, _) in &module.constants {
            out.constants.insert(qualified(path, name));
        }
        out.facts
            .extend(module.facts.iter().map(|a| atom(a, path, &BTreeSet::new())));
        for rule in &module.rules {
            let vars = rule.params.iter().map(|(n, _)| n.clone()).collect();
            let mut rule = rule.clone();
            rule.name = qualified(path, &rule.name);
            rule.params = rule
                .params
                .iter()
                .map(|(n, t)| (n.clone(), ty(t, path)))
                .collect();
            rule.body = rule.body.iter().map(|a| atom(a, path, &vars)).collect();
            rule.head = atom(&rule.head, path, &vars);
            out.rules.insert(rule.name.clone(), rule);
        }
    }
    let mut out = World::default();
    visit(module, true, &mut BTreeSet::new(), &mut out);
    out.facts.sort_by_key(ToString::to_string);
    out.facts.dedup();
    out
}

impl World {
    fn links(&self, relation: &str, subject: &str) -> Vec<String> {
        let relation = format!("std.resolution.{relation}");
        self.facts
            .iter()
            .filter(|a| a.relation == relation && a.args.first().is_some_and(|s| s == subject))
            .filter_map(|a| a.args.get(1).cloned())
            .collect()
    }
    fn object(&self, id: &str, ty: &str) -> Result<&Object, String> {
        let object = self
            .objects
            .get(id)
            .ok_or_else(|| format!("`{id}` has no supplied object contents"))?;
        if object.ty != ty {
            return Err(format!("`{id}` must have type `{ty}`"));
        }
        Ok(object)
    }
    fn resolver(&self, request: &Request) -> Result<String, String> {
        let explicit = self.links("resolves_with", &request.name);
        let candidates = if explicit.is_empty() {
            self.facts
                .iter()
                .filter(|a| a.relation == "std.resolution.handles")
                .filter_map(|a| a.args.first().cloned())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .filter(|id| {
                    let handles = self.links("handles", id);
                    request.atoms.iter().all(|a| handles.contains(&a.relation))
                })
                .collect::<Vec<_>>()
        } else {
            explicit
        };
        match candidates.as_slice() {
            [id] => Ok(id.clone()),
            [] => Err(format!(
                "no resolver is declared for goal `{}`",
                request.name
            )),
            _ => Err(format!(
                "goal `{}` has ambiguous resolvers: {}",
                request.name,
                candidates.join(", ")
            )),
        }
    }
}

fn field<'a>(object: &'a Object, name: &str) -> Result<&'a str, String> {
    match object.fields.get(name) {
        Some(Value::Ref(value) | Value::String(value)) => Ok(value),
        _ => Err(format!("`{}` has no `{name}` value", object.name)),
    }
}

fn text(source: &str) -> Body {
    Body::Text(Verbatim {
        text: source.into(),
        ..Verbatim::default()
    })
}

pub fn resolver_for(module: &Module, request: &Request) -> Result<String, String> {
    world(module).resolver(request)
}

pub fn inputs(module: &Module, goal: &str) -> Result<Inputs, String> {
    let request = module
        .requests
        .iter()
        .find(|r| r.name == goal)
        .ok_or_else(|| format!("unknown goal `{goal}`"))?;
    let world = world(module);
    let resolver_id = world.resolver(request)?;
    let resolver = world.object(&resolver_id, "std.resolution.Resolver")?;
    let method = world.object(field(resolver, "method")?, "std.knowledge.Method")?;
    let adapter = world.object(field(method, "adapter")?, "std.knowledge.Adapter")?;
    let context = world.object(field(resolver, "context")?, "std.knowledge.Context")?;
    let language = field(adapter, "name")?;
    let operation = field(method, "operation")?;
    if operation != "derive" {
        return Err(format!(
            "method `{}` requests unsupported operation `{operation}`",
            method.name
        ));
    }
    let premises = world.links("premises", &resolver_id);
    let facts = world
        .facts
        .iter()
        .filter(|a| premises.contains(&a.relation))
        .cloned()
        .collect::<Vec<_>>();
    let mut rules = world
        .links("uses_rule", &resolver_id)
        .iter()
        .map(|id| {
            world
                .rules
                .get(id)
                .cloned()
                .ok_or_else(|| format!("rule `{id}` is unavailable"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    rules.sort_by(|a, b| a.name.cmp(&b.name));
    // The exact configuration objects consumed by this run enter its digest.
    let mut fields = [resolver, method, adapter, context]
        .iter()
        .map(|o| {
            (
                o.name.clone(),
                serde_json::to_string(&o.fields).expect("object values serialize"),
            )
        })
        .collect::<Vec<_>>();
    let mut definitions = Vec::new();
    for id in world.links("program", &resolver_id) {
        let repr = world.object(&id, "std.knowledge.Representation")?;
        if field(repr, "language")? != language {
            return Err(format!(
                "representation `{id}` does not use adapter language `{language}`"
            ));
        }
        definitions.push((id, Vec::new(), text(field(repr, "source")?)));
    }
    let queries = world.links("query", &request.name);
    let (formal, query) = match queries.as_slice() {
        [] => (text(""), Some(request.atoms.clone())),
        [id] => {
            let repr = world.object(id, "std.knowledge.Representation")?;
            if field(repr, "language")? != language {
                return Err(format!(
                    "query `{id}` does not use adapter language `{language}`"
                ));
            }
            fields.push(("query-representation".into(), id.clone()));
            (text(field(repr, "source")?), None)
        }
        _ => {
            return Err(format!(
                "goal `{goal}` has multiple native query representations"
            ))
        }
    };
    fields.sort();
    let mut constants = world.constants.clone();
    constants.extend(facts.iter().flat_map(|a| a.args.iter().cloned()));
    constants.extend(request.atoms.iter().flat_map(|a| a.args.iter().cloned()));
    Ok(Inputs {
        module: module.path.clone(),
        verb: "resolve".into(),
        goal: goal.into(),
        resolver: resolver_id,
        context: context.name.clone(),
        requested: request.atoms.clone(),
        language: ("logic".into(), language.into()),
        truth: None,
        semantics: None,
        uses: premises,
        assumptions: Vec::new(),
        fields,
        constants: constants.into_iter().collect(),
        facts,
        definitions,
        formal,
        rules,
        query,
    })
}
