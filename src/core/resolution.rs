//! Runtime interpretation of the ordinary `std.resolution` vocabulary.
//! The parser and type checker know none of these relation or object names.
use std::collections::{BTreeMap, BTreeSet};

use super::{
    backend::{Inputs, UsedExtension},
    Atom, Module, Object, Prop, Request, Value,
};
use crate::extension::Registry;

#[derive(Default)]
struct World {
    objects: BTreeMap<String, Object>,
    /// Claim propositions, closed over their parameters.
    claims: BTreeMap<String, Prop>,
    /// Rule propositions, closed over their parameters. A private rule of
    /// an imported module is not among them.
    rules: BTreeMap<String, Prop>,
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
        out.facts.extend(module.facts.iter().map(|a| Atom {
            relation: qualified(path, &a.relation),
            args: a.args.iter().map(|arg| qualified(path, arg)).collect(),
        }));
        for claim in &module.claims {
            if let Some(prop) = claim.proposition() {
                let prop = match path {
                    Some(path) => prop.qualified(path),
                    None => prop,
                };
                out.claims.insert(qualified(path, &claim.name), prop);
            }
        }
        for rule in module.rules.iter().filter(|r| root || !r.private) {
            if let Some(prop) = rule.proposition() {
                let prop = match path {
                    Some(path) => prop.qualified(path),
                    None => prop,
                };
                out.rules.insert(qualified(path, &rule.name), prop);
            }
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
        let relations = request.prop.relations();
        let candidates = if explicit.is_empty() {
            self.facts
                .iter()
                .filter(|a| a.relation == "std.resolution.handles")
                .filter_map(|a| a.args.first().cloned())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .filter(|id| {
                    let handles = self.links("handles", id);
                    relations.iter().all(|r| handles.contains(r))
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

/// Every rule a module can see, by identity, with its proposition: its own
/// and the public ones of the modules it imports, directly or not. This is
/// what a query applies; a resolver applies the ones it selects.
pub fn rules_in_scope(module: &Module) -> Vec<(String, Prop)> {
    world(module).rules.into_iter().collect()
}

/// Every fact a module can see: its own and those of the modules it imports.
pub fn facts_in_scope(module: &Module) -> Vec<Atom> {
    world(module).facts
}

pub fn resolver_for(module: &Module, request: &Request) -> Result<String, String> {
    world(module).resolver(request)
}

fn identity(module: &str, id: &str) -> String {
    if id.contains('.') {
        id.to_string()
    } else {
        format!("{module}.{id}")
    }
}

pub fn inputs(module: &Module, goal: &str, registry: &dyn Registry) -> Result<Inputs, String> {
    let request = module
        .requests
        .iter()
        .find(|r| r.name == goal)
        .ok_or_else(|| format!("unknown goal `{goal}`"))?;
    let world = world(module);
    let resolver_id = world.resolver(request)?;
    let resolver = world.object(&resolver_id, "std.resolution.Resolver")?;
    let backend = world.object(field(resolver, "backend")?, "std.resolution.Backend")?;
    let context = world.object(field(resolver, "context")?, "std.knowledge.Context")?;
    let engine = field(backend, "name")?;
    let premises = world.links("premises", &resolver_id);
    let facts = world
        .facts
        .iter()
        .filter(|a| premises.contains(&a.relation))
        .cloned()
        .collect::<Vec<_>>();
    let mut assumed = world
        .links("assumes", &resolver_id)
        .iter()
        .map(|id| {
            world
                .claims
                .get(id)
                .map(|prop| (id.clone(), prop.clone()))
                .ok_or_else(|| format!("assumed claim `{id}` did not elaborate"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    assumed.sort_by(|a, b| a.0.cmp(&b.0));
    let mut rules = world
        .links("uses_rule", &resolver_id)
        .iter()
        .map(|id| {
            world
                .rules
                .get(id)
                .map(|prop| (id.clone(), prop.clone()))
                .ok_or_else(|| format!("rule `{id}` is unavailable"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    rules.sort_by(|a, b| a.0.cmp(&b.0));
    // The exact configuration objects consumed by this run enter its digest.
    let mut consumed = vec![resolver, backend, context];
    let mut extensions = Vec::new();
    let mut proof = None;
    for id in world.links("uses", &resolver_id) {
        let object = world.object(&id, "std.resolution.Extension")?;
        consumed.push(object);
        let name = field(object, "name")?;
        let extension = registry.extension(name)?;
        if extension.backend != engine {
            return Err(format!(
                "extension `{name}` is for backend `{}`, and resolver `{resolver_id}` uses \
                 `{engine}`",
                extension.backend
            ));
        }
        let goal_id = identity(&module.path, goal);
        let claim_id = request.claim.as_deref().map(|c| identity(&module.path, c));
        let supplied = extension.proofs.get(&goal_id).or_else(|| {
            claim_id
                .as_ref()
                .and_then(|claim| extension.proofs.get(claim))
        });
        if let Some(text) = supplied {
            if proof.replace(text.clone()).is_some() {
                return Err(format!("goal `{goal}` has proofs in several extensions"));
            }
        }
        let mut bindings = Vec::new();
        for (module, table) in &extension.modules {
            for (kind, name, native) in table.entries() {
                bindings.push((
                    kind.to_string(),
                    format!("{module}.{name}"),
                    native.to_string(),
                ));
            }
        }
        bindings.sort();
        extensions.push(UsedExtension {
            name: extension.name,
            version: extension.version,
            sources: extension.sources,
            bindings,
            tactic: extension.tactic,
        });
    }
    extensions.sort_by(|a, b| a.name.cmp(&b.name));
    let mut fields = consumed
        .iter()
        .map(|o| {
            (
                o.name.clone(),
                serde_json::to_string(&o.fields).expect("object values serialize"),
            )
        })
        .collect::<Vec<_>>();
    fields.sort();
    Ok(Inputs {
        module: module.path.clone(),
        goal: goal.into(),
        resolver: resolver_id,
        context: context.name.clone(),
        backend: engine.to_string(),
        parameters: request
            .params
            .iter()
            .map(|(name, ty)| (name.clone(), ty.to_string()))
            .collect(),
        proposition: request.prop.clone(),
        requested: request.atoms.clone(),
        fields,
        constants: world.constants.into_iter().collect(),
        facts,
        rules,
        assumed,
        extensions,
        proof,
    })
}
