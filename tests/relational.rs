use len::core::{
    backend::{Backend, Inputs, Outcome},
    Module,
};
use len::elaborator::{check, Loader, NoImports};
use len::syntax::Level;

const VOCAB: &str = r#"
import std.knowledge as k
import std.resolution as r
type Person
const Alice, Bob, Carol: Person
rel parent(x: Person, y: Person) {
    form reverse: y has_parent x
    form scope: children_of(x) { y }
}
rel ancestor(x: Person, y: Person)
fact children_of(Alice) { Bob }
fact parent(Bob, Carol)
rule Direct(x: Person, y: Person) { parent(x, y) implies ancestor(x, y) }
rule Transitive(x: Person, y: Person, z: Person) {
    parent(x, y) and ancestor(y, z) implies ancestor(x, z)
}
claim C { ancestor(Alice, Carol) }
goal G { C }
fact r.uses_rule(Family, Direct)
fact r.uses_rule(Family, Transitive)
fact r.premises(Family, parent)
fact r.handles(Family, ancestor)
"#;
const OBJECTS: &str = r#"
decl Horn: k.Adapter { name: "horn" }
decl Derive: k.Method { adapter: Horn operation: "derive" }
decl World: k.Context { description: "Family" }
decl Family: r.Resolver { method: Derive context: World }
"#;

fn checked(source: &str, loader: &dyn Loader) -> Module {
    let result = check(source, "example", Level::Formal, loader);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    result.module
}
fn module() -> Module {
    checked(&format!("{VOCAB}{OBJECTS}"), &NoImports)
}
fn run(module: &Module, goal: &str) -> Outcome {
    len::horn::HornBackend
        .run(&Inputs::for_goal(module, goal).unwrap())
        .unwrap()
        .outcome
}
fn rejects(source: &str, rule: &str) {
    let result = check(source, "example", Level::Formal, &NoImports);
    assert!(
        result.diagnostics.iter().any(|d| d.rule == rule),
        "{source}\n{:?}",
        result.diagnostics
    );
}

#[test]
fn typed_rules_compute_closure_and_claims_do_not_supply_premises() {
    let mut m = module();
    assert_eq!(run(&m, "G"), Outcome::Satisfied);
    m.facts.retain(|a| a.to_string() != "parent(Bob, Carol)");
    assert_eq!(run(&m, "G"), Outcome::Unsatisfied);
    assert!(m.claims[0].atom.is_some());
}

#[test]
fn scope_binds_any_positions_and_only_fact_asserts() {
    let source = r#"
type T
const A, B, C: T
rel tri(x: T, y: T, z: T) {
    form scoped: between(z, x) { y }
    form reverse: z after y after x
}
fact between(C, A) { B }
claim Named { C after B after A }
goal Wanted { between(C, A) { B } }
"#;
    let m = checked(source, &NoImports);
    assert_eq!(m.facts.len(), 1);
    assert_eq!(m.facts[0].to_string(), "tri(A, B, C)");
    assert_eq!(m.claims[0].atom.as_ref(), Some(&m.facts[0]));
    assert_eq!(m.requests[0].atoms, m.facts);
    rejects(&source.replace("fact between", "between"), "LEN-SYNTAX-001");
}

#[test]
fn scoped_rules_and_conjunctive_goals_execute() {
    let s = format!("{VOCAB}{OBJECTS}")
        .replace("parent(x, y) implies", "children_of(x) { y } implies")
        .replace(
            "goal G { C }",
            "goal G { ancestor(Alice, Bob) and ancestor(Alice, Carol) }",
        );
    assert_eq!(run(&checked(&s, &NoImports), "G"), Outcome::Satisfied);
    let missing = s.replace("ancestor(Alice, Bob) and", "ancestor(Carol, Alice) and");
    assert_eq!(
        run(&checked(&missing, &NoImports), "G"),
        Outcome::Unsatisfied
    );
}

#[test]
fn scope_rows_are_checked_and_nested_scopes_are_not_macros() {
    let base = "type T\ntype U\nconst A: T\nconst B: U\nrel p(x: T,y: T) { form s: at(x) { y } }\n";
    rejects(&format!("{base}fact at(A) {{ B }}"), "LEN-TYPE-001");
    rejects(
        &format!("{base}fact at(A) {{ at(A) {{ A }} }}"),
        "LEN-FORM-004",
    );
    rejects(
        "type T\nrel p(x:T,y:T) { form s: at(x) { x } }",
        "LEN-FORM-001",
    );
    rejects(
        "type T\nrel p(x:T,y:T) { form s: at(x) { missing } }",
        "LEN-FORM-001",
    );
}

#[test]
fn all_rule_variables_are_explicit_typed_and_range_restricted() {
    rejects("fact", "LEN-SYNTAX-001");
    rejects("rule R { implies", "LEN-SYNTAX-001");
    let base = "type T\ntype U\nconst A:T\nrel p(x:T)\nrel q(x:T)\n";
    rejects(
        &format!("{base}rule R(x:T,y:T) {{ p(x) implies q(y) }}"),
        "LEN-RULE-002",
    );
    rejects(
        &format!("{base}rule R(x:U) {{ p(x) implies q(x) }}"),
        "LEN-TYPE-001",
    );
    rejects(
        &format!("{base}rule R {{ p(x) implies q(x) }}"),
        "LEN-NAME-001",
    );
    rejects(
        &format!("{base}rule R(x:T) {{ p(x) and implies q(x) }}"),
        "LEN-SYNTAX-001",
    );
    rejects(&format!("{base}goal G {{ p(A) and }}"), "LEN-SYNTAX-001");
    rejects(
        &format!("{base}claim C(x:T) {{ p(x) }}\ngoal G {{ C }}"),
        "LEN-GOAL-001",
    );
    rejects(&format!("{base}goal G(x:T) {{ p(x) }}"), "LEN-SYNTAX-001");
}

#[test]
fn old_domain_words_are_ordinary_vocabulary() {
    let m=checked("type context\nconst method:context\nrel prove(c:context) { form command: verify c }\ngoal G { verify method }",&NoImports);
    assert_eq!(m.requests[0].atoms[0].to_string(), "prove(method)");
    for source in [
        "context C { logic: horn }",
        "formal C in K { p(A) }",
        "method M { input: P }",
        "goal G { prove C in K }",
    ] {
        let result = check(source, "example", Level::Formal, &NoImports);
        assert!(!result.diagnostics.is_empty(), "{source}");
    }
}

#[test]
fn forms_can_use_call_syntax_without_declaring_another_relation() {
    let m = checked(
        "type T\nconst A:T\nrel p(x:T) { form call: verify(x) }\ngoal G { verify(A) }",
        &NoImports,
    );
    assert_eq!(m.requests[0].atoms[0].to_string(), "p(A)");
}

#[test]
fn scope_ambiguity_and_private_forms_are_reported() {
    rejects(
        "type T\nrel p(x:T,y:T) { form a: in(x) { y } }\nrel q(x:T,y:T) { form b: in(y) { x } }",
        "LEN-FORM-002",
    );
    let host = Host {
        source: "type T\nconst A:T\nrel p(x:T) { private form hidden: at { x } }".into(),
        config: String::new(),
    };
    let result = check(
        "import family as f\ngoal G { at { f.A } }",
        "example",
        Level::Formal,
        &host,
    );
    assert!(result.diagnostics.iter().any(|d| d.rule == "LEN-FORM-004"));
}

#[test]
fn l0_accepts_notation_but_gates_operational_mechanisms() {
    let result=check("type T\nrel p(x:T) { form s: at { x } }\nrule R(x:T) { p(x) implies p(x) }\ngoal G { p(X) }","example",Level::OntologyOnly,&NoImports);
    assert_eq!(
        result
            .diagnostics
            .iter()
            .map(|d| d.rule)
            .collect::<Vec<_>>(),
        ["LEN-L0-001", "LEN-L0-001"]
    );
}

#[test]
fn no_resolver_and_ambiguous_resolvers_stay_explicitly_unrunnable() {
    let mut m = module();
    m.facts.retain(|a| !a.relation.ends_with(".handles"));
    assert!(Inputs::for_goal(&m, "G")
        .unwrap_err()
        .contains("no resolver"));
    let s=format!("{VOCAB}{OBJECTS}\ndecl Other:r.Resolver {{ method:Derive context:World }}\nfact r.handles(Other,ancestor)");
    assert!(Inputs::for_goal(&checked(&s, &NoImports), "G")
        .unwrap_err()
        .contains("ambiguous"));
    let s = format!("{s}\nfact r.resolves_with(G,Family)");
    assert_eq!(run(&checked(&s, &NoImports), "G"), Outcome::Satisfied);
    let s = format!("{s}\nfact r.resolves_with(G,Other)");
    assert!(Inputs::for_goal(&checked(&s, &NoImports), "G")
        .unwrap_err()
        .contains("ambiguous"));
}

#[test]
fn opaque_resolvers_and_unknown_operations_do_not_execute() {
    let s = format!("{VOCAB}{OBJECTS}").replace(
        "decl Family: r.Resolver { method: Derive context: World }",
        "const Family:r.Resolver",
    );
    assert!(Inputs::for_goal(&checked(&s, &NoImports), "G")
        .unwrap_err()
        .contains("no supplied object"));
    let s = format!("{VOCAB}{OBJECTS}").replace("operation: \"derive\"", "operation: \"build\"");
    assert!(Inputs::for_goal(&checked(&s, &NoImports), "G")
        .unwrap_err()
        .contains("unsupported operation"));
}

#[test]
fn native_program_and_query_are_consumed_as_typed_representation_contents() {
    let s = format!("{VOCAB}{OBJECTS}")
        + r#"
decl Program:k.Representation { language:"horn" source:"native(Alice)." }
decl Query:k.Representation { language:"horn" source:"native(Alice)." }
fact r.program(Family,Program)
fact r.query(G,Query)
"#;
    assert_eq!(run(&checked(&s, &NoImports), "G"), Outcome::Satisfied);
    assert_eq!(
        run(
            &checked(&s.replace("fact r.program(Family,Program)", ""), &NoImports),
            "G"
        ),
        Outcome::Unsatisfied
    );
    let bad = s.replace(
        "source:\"native(Alice).\" }\nfact r.program",
        "source:\"native(x).\" }\nfact r.program",
    );
    let inputs = Inputs::for_goal(&checked(&bad, &NoImports), "G").unwrap();
    assert!(len::horn::HornBackend.admits(&inputs).is_err());
}

#[test]
fn inputs_digest_tracks_rules_queries_and_consumed_configuration() {
    let s = format!("{VOCAB}{OBJECTS}");
    let digest = |source: &str| {
        Inputs::for_goal(&checked(source, &NoImports), "G")
            .unwrap()
            .digest("horn", "test")
    };
    let base = digest(&s);
    for changed in [
        s.replace("description: \"Family\"", "description: \"Revised\""),
        s.replace(
            "parent(x, y) and ancestor(y, z)",
            "parent(x, y) and parent(y, z)",
        ),
        s.replace("goal G { C }", "goal G { ancestor(Alice, Bob) }"),
    ] {
        assert_ne!(base, digest(&changed));
    }
    assert_eq!(
        base,
        digest(&(s.clone() + "\nfact ancestor(Carol,Alice)")),
        "unselected facts are not inputs"
    );
    let mut m = module();
    m.facts.reverse();
    m.rules.reverse();
    m.objects.reverse();
    assert_eq!(
        base,
        Inputs::for_goal(&m, "G").unwrap().digest("horn", "test")
    );
}

#[test]
fn cache_identity_includes_module_and_every_requested_atom_even_with_native_queries() {
    let source = format!("{VOCAB}{OBJECTS}").replace("goal G { C }", "goal G { ancestor(Alice, Bob) and ancestor(Alice, Carol) }")
        + "\ndecl Q:k.Representation { language:\"horn\" source:\"parent(Alice,Bob).\" }\nfact r.query(G,Q)";
    let mut m = checked(&source, &NoImports);
    let digest = |m: &Module| Inputs::for_goal(m, "G").unwrap().digest("horn", "1");
    let original = digest(&m);
    m.path = "another".into();
    assert_ne!(original, digest(&m));
    m.path = "example".into();
    m.requests[0].atoms[1].args.reverse();
    assert_ne!(original, digest(&m));
}

struct Host {
    source: String,
    config: String,
}
impl Loader for Host {
    fn load(&self, path: &str) -> Option<String> {
        (path == "family").then(|| self.source.clone())
    }
    fn configuration(&self, path: &str) -> Result<String, String> {
        len::objects::Configuration::from_toml(&self.config).map(|c| c.source(path))
    }
}

#[test]
fn toml_and_inline_resolver_objects_produce_identical_inputs_and_results() {
    let host = Host {
        source: String::new(),
        config: r#"
[objects."example.Horn"]
type="k.Adapter"
value={ name="horn" }
[objects."example.Derive"]
type="k.Method"
value={ adapter={"$ref"="Horn"}, operation="derive" }
[objects."example.World"]
type="k.Context"
value={ description="Family" }
[objects."example.Family"]
type="r.Resolver"
value={ method={"$ref"="Derive"}, context={"$ref"="World"} }
"#
        .into(),
    };
    let m = checked(VOCAB, &host);
    assert_eq!(
        Inputs::for_goal(&m, "G").unwrap(),
        Inputs::for_goal(&module(), "G").unwrap()
    );
    assert_eq!(run(&m, "G"), Outcome::Satisfied);
}

#[test]
fn imported_rules_forms_resolvers_and_claims_keep_their_identities() {
    let host = Host {
        source: format!("{VOCAB}{OBJECTS}"),
        config: String::new(),
    };
    let m = checked(
        "import family as f\ngoal G { f.C }\ngoal Rows { children_of(f.Alice) { f.Bob } }",
        &host,
    );
    assert_eq!(run(&m, "G"), Outcome::Satisfied);
    assert_eq!(
        m.requests[1].atoms[0].to_string(),
        "family.parent(family.Alice, family.Bob)"
    );
    let inputs = Inputs::for_goal(&m, "G").unwrap();
    assert_eq!(inputs.resolver, "family.Family");
    assert_eq!(inputs.context, "family.World");
    assert!(inputs.rules.iter().all(|r| r.name.starts_with("family.")));
}

#[test]
fn rule_and_goal_refs_name_declarations_without_running_them() {
    let s = format!("{VOCAB}{OBJECTS}\nrel policy(c:RuleRef,g:GoalRef)\nfact policy(Direct,G)");
    let m = checked(&s, &NoImports);
    assert_eq!(m.facts.last().unwrap().to_string(), "policy(Direct, G)");
    rejects(
        &(s + "\nconst Fake:k.Method\nfact policy(Fake,G)"),
        "LEN-TYPE-001",
    );
}
