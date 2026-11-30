use len::core::{
    backend::{Backend, Inputs, Outcome},
    Module, Prop,
};
use len::elaborator::{check, Loader, NoImports};
use len::extension::NoExtensions;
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
claim Direct { forall x, y: Person { parent(x, y) implies ancestor(x, y) } }
claim Transitive {
    forall x, y, z: Person {
        parent(x, y) and ancestor(y, z) implies ancestor(x, z)
    }
}
claim C { ancestor(Alice, Carol) }
goal G { C }
fact r.assumes(Family, Direct)
fact r.assumes(Family, Transitive)
fact r.premises(Family, parent)
fact r.handles(Family, ancestor)
"#;
const OBJECTS: &str = r#"
decl Horn: r.Backend { name: "horn" }
decl World: k.Context { description: "Family" }
decl Family: r.Resolver { backend: Horn context: World }
"#;

fn checked(source: &str, loader: &dyn Loader) -> Module {
    let result = check(source, "example", Level::Formal, loader);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    result.module
}
fn module() -> Module {
    checked(&format!("{VOCAB}{OBJECTS}"), &NoImports)
}
fn inputs(module: &Module, goal: &str) -> Result<Inputs, String> {
    Inputs::for_goal(module, goal, &NoExtensions)
}
fn run(module: &Module, goal: &str) -> Outcome {
    len::horn::HornBackend
        .run(&inputs(module, goal).unwrap())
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
fn assumed_claims_compute_closure_and_unassumed_claims_supply_nothing() {
    let mut m = module();
    assert_eq!(run(&m, "G"), Outcome::Satisfied);
    m.facts.retain(|a| a.to_string() != "parent(Bob, Carol)");
    assert_eq!(run(&m, "G"), Outcome::Unsatisfied);
    let c = m.claims.iter().find(|c| c.name == "C").unwrap();
    assert!(c.atom.is_some());
    let s = format!("{VOCAB}{OBJECTS}").replace("fact r.assumes(Family, Transitive)", "");
    assert_eq!(run(&checked(&s, &NoImports), "G"), Outcome::Unsatisfied);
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
fn scoped_premises_and_conjunctive_goals_execute() {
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
fn compound_claims_are_typed_and_horn_reads_only_clauses() {
    rejects("fact", "LEN-SYNTAX-001");
    rejects("rule R { implies", "LEN-SYNTAX-001");
    let base = "type T\ntype U\nconst A:T\nrel p(x:T)\nrel q(x:T)\n";
    rejects(
        &format!("{base}claim C {{ forall x: U {{ p(x) implies q(x) }} }}"),
        "LEN-TYPE-001",
    );
    rejects(
        &format!("{base}claim C {{ p(x) implies q(x) }}"),
        "LEN-NAME-001",
    );
    rejects(
        &format!("{base}claim C {{ p(A) and implies q(A) }}"),
        "LEN-SYNTAX-001",
    );
    rejects(&format!("{base}goal G {{ p(A) and }}"), "LEN-SYNTAX-001");
    rejects(&format!("{base}claim C {{ p(A)\nq(A) }}"), "LEN-CLAIM-001");
    rejects(&format!("{base}goal G(x:T) {{ p(x) }}"), "LEN-SYNTAX-001");
    // Precedence: `not` binds tightest, then `and`, `or`, `implies`.
    let m = checked(
        &format!("{base}claim C {{ not p(A) and q(A) or p(A) implies q(A) }}"),
        &NoImports,
    );
    assert_eq!(
        m.claims[0].prop.as_ref().unwrap().to_string(),
        "((not p(A) and q(A)) or p(A)) implies q(A)"
    );
    // A claim with parameters names its universal closure.
    let m = checked(
        &format!("{base}claim C(x:T) {{ p(x) }}\ngoal G {{ C }}"),
        &NoImports,
    );
    assert_eq!(m.requests[0].prop.to_string(), "forall x: T { p(x) }");
    assert!(m.requests[0].atoms.is_empty());
    // Horn reads an assumed claim only when it is a range-restricted clause.
    let unsafe_claim = format!("{VOCAB}{OBJECTS}").replace(
        "forall x, y: Person { parent(x, y) implies ancestor(x, y) }",
        "forall x, y: Person { parent(x, x) implies ancestor(x, y) }",
    );
    let found = inputs(&checked(&unsafe_claim, &NoImports), "G").unwrap();
    let reason = len::horn::HornBackend.admits(&found).unwrap_err();
    assert!(reason.contains("range-restricted"), "{reason}");
}

#[test]
fn functions_apply_inside_propositions_only() {
    let base = "type Seq\nconst S: Seq\nrel sorts(i: Seq, o: Seq)\nfn sort(s: Seq) -> Seq\n";
    let m = checked(
        &format!("{base}claim Correct {{ forall s: Seq {{ sorts(s, sort(s)) }} }}"),
        &NoImports,
    );
    let prop = m.claims[0].prop.as_ref().unwrap();
    assert_eq!(prop.to_string(), "forall s: Seq { sorts(s, sort(s)) }");
    assert!(m.claims[0].atom.is_none());
    rejects(&format!("{base}fact sorts(S, sort(S))"), "LEN-SPEC-001");
    rejects(
        &format!("{base}claim C {{ sorts(S, nope(S)) }}"),
        "LEN-NAME-001",
    );
    rejects(
        &format!("{base}claim C {{ sorts(S, sort(S, S)) }}"),
        "LEN-ATOM-003",
    );
    let l0 = check(
        &format!("{base}claim C {{ sorts(S, sort(S)) }}\nclaim D {{ not sorts(S, S) }}"),
        "example",
        Level::OntologyOnly,
        &NoImports,
    );
    let rules: Vec<_> = l0.diagnostics.iter().map(|d| d.rule).collect();
    assert_eq!(rules, ["LEN-L0-001", "LEN-L0-001"]);
}

#[test]
fn goals_compose_claims_as_propositions() {
    let base = "type T\nconst A:T\nrel p(x:T)\nrel q(x:T)\nclaim P { p(A) }\n";
    let m = checked(&format!("{base}goal G {{ not P or q(A) }}"), &NoImports);
    assert_eq!(m.requests[0].prop.to_string(), "not p(A) or q(A)");
    assert_eq!(m.requests[0].claim, None);
    let m = checked(&format!("{base}goal G {{ P\nq(A) }}"), &NoImports);
    assert_eq!(m.requests[0].atoms.len(), 2);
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
        "type T\nrel p(x:T)\nrule R(x:T) { p(x) implies p(x) }",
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
    let result = check(
        "type T\nrel p(x:T) { form s: at { x } }\nclaim R { forall x:T { p(x) implies p(x) } }\ngoal G { p(X) }",
        "example",
        Level::OntologyOnly,
        &NoImports,
    );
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
    assert!(inputs(&m, "G").unwrap_err().contains("no resolver"));
    let s=format!("{VOCAB}{OBJECTS}\ndecl Other:r.Resolver {{ backend:Horn context:World }}\nfact r.handles(Other,ancestor)");
    assert!(inputs(&checked(&s, &NoImports), "G")
        .unwrap_err()
        .contains("ambiguous"));
    let s = format!("{s}\nfact r.resolves_with(G,Family)");
    assert_eq!(run(&checked(&s, &NoImports), "G"), Outcome::Satisfied);
    let s = format!("{s}\nfact r.resolves_with(G,Other)");
    assert!(inputs(&checked(&s, &NoImports), "G")
        .unwrap_err()
        .contains("ambiguous"));
}

#[test]
fn opaque_resolvers_and_unconfigured_extensions_do_not_execute() {
    let s = format!("{VOCAB}{OBJECTS}").replace(
        "decl Family: r.Resolver { backend: Horn context: World }",
        "const Family:r.Resolver",
    );
    assert!(inputs(&checked(&s, &NoImports), "G")
        .unwrap_err()
        .contains("no supplied object"));
    // Naming an extension in the ontology loads nothing: the project must
    // allow it.
    let s = format!("{VOCAB}{OBJECTS}")
        + "decl Native: r.Extension { name: \"native\" }\nfact r.uses(Family, Native)";
    let reason = inputs(&checked(&s, &NoImports), "G").unwrap_err();
    assert!(reason.contains("not configured"), "{reason}");
}

#[test]
fn inputs_digest_tracks_premises_requests_and_consumed_configuration() {
    let s = format!("{VOCAB}{OBJECTS}");
    let digest = |source: &str| {
        inputs(&checked(source, &NoImports), "G")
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
    m.claims.reverse();
    m.objects.reverse();
    assert_eq!(base, inputs(&m, "G").unwrap().digest("horn", "test"));
}

#[test]
fn cache_identity_includes_module_and_the_requested_proposition() {
    let source = format!("{VOCAB}{OBJECTS}").replace(
        "goal G { C }",
        "goal G { ancestor(Alice, Bob) and ancestor(Alice, Carol) }",
    );
    let mut m = checked(&source, &NoImports);
    let digest = |m: &Module| inputs(m, "G").unwrap().digest("horn", "1");
    let original = digest(&m);
    m.path = "another".into();
    assert_ne!(original, digest(&m));
    m.path = "example".into();
    if let Prop::And(parts) = &mut m.requests[0].prop {
        parts.reverse();
    }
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
type="r.Backend"
value={ name="horn" }
[objects."example.World"]
type="k.Context"
value={ description="Family" }
[objects."example.Family"]
type="r.Resolver"
value={ backend={"$ref"="Horn"}, context={"$ref"="World"} }
"#
        .into(),
    };
    let m = checked(VOCAB, &host);
    assert_eq!(inputs(&m, "G").unwrap(), inputs(&module(), "G").unwrap());
    assert_eq!(run(&m, "G"), Outcome::Satisfied);
}

#[test]
fn imported_claims_forms_resolvers_and_premises_keep_their_identities() {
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
    let found = inputs(&m, "G").unwrap();
    assert_eq!(found.resolver, "family.Family");
    assert_eq!(found.context, "family.World");
    assert_eq!(
        found.proposition.to_string(),
        "family.ancestor(family.Alice, family.Carol)"
    );
    assert!(found
        .assumed
        .iter()
        .all(|(id, _)| id.starts_with("family.")));
    assert_eq!(
        found.assumed[0].1.to_string(),
        "forall x: family.Person, y: family.Person { family.parent(x, y) implies family.ancestor(x, y) }"
    );
}

#[test]
fn claim_and_goal_refs_name_declarations_without_running_them() {
    let s = format!("{VOCAB}{OBJECTS}\nrel policy(c:ClaimRef,g:GoalRef)\nfact policy(Direct,G)");
    let m = checked(&s, &NoImports);
    assert_eq!(m.facts.last().unwrap().to_string(), "policy(Direct, G)");
    rejects(
        &(s + "\nconst Fake:k.Context\nfact policy(Fake,G)"),
        "LEN-TYPE-001",
    );
}

#[test]
fn doc_comments_attach_to_the_declaration_below() {
    let m = checked(
        "type T\n/// What p means.\n/// Two lines.\nrel p(x: T)\n\n/// Not attached.\n\nclaim C { forall x: T { p(x) } }",
        &NoImports,
    );
    assert_eq!(
        m.docs.get("p").map(String::as_str),
        Some("What p means.\nTwo lines.")
    );
    assert!(!m.docs.contains_key("C"));
}
