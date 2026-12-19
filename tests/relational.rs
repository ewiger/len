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
rule Direct { forall x, y: Person { parent(x, y) implies ancestor(x, y) } }
rule Transitive {
    forall x, y, z: Person {
        parent(x, y) and ancestor(y, z) implies ancestor(x, z)
    }
}
claim C { ancestor(Alice, Carol) }
goal G { C }
fact r.uses_rule(Family, Direct)
fact r.uses_rule(Family, Transitive)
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
fn a_rule_is_declared_with_its_own_identity() {
    let m = module();
    let names: Vec<&str> = m.rules.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Direct", "Transitive"]);
    assert_eq!(
        m.rules[0].proposition().unwrap().to_string(),
        "forall x: Person, y: Person { parent(x, y) implies ancestor(x, y) }"
    );
    // The claim is the only thing put up for judgment.
    let claims: Vec<&str> = m.claims.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(claims, ["C"]);
    // A rule states an implication, and a goal does not request a rule.
    rejects(
        &format!("{VOCAB}{OBJECTS}rule Bare {{ ancestor(Alice, Bob) }}"),
        "LEN-RULE-001",
    );
    rejects(
        &format!("{VOCAB}{OBJECTS}goal Wrong {{ Direct }}"),
        "LEN-GOAL-013",
    );
}

#[test]
fn a_resolver_applies_the_rules_it_selects_and_no_others() {
    let mut m = module();
    assert_eq!(run(&m, "G"), Outcome::Satisfied);
    m.facts.retain(|a| a.to_string() != "parent(Bob, Carol)");
    assert_eq!(run(&m, "G"), Outcome::Unsatisfied);
    let c = m.claims.iter().find(|c| c.name == "C").unwrap();
    assert!(c.atom.is_some());
    // Declared, but not selected: the rule supplies nothing.
    let s = format!("{VOCAB}{OBJECTS}").replace("fact r.uses_rule(Family, Transitive)", "");
    let unselected = checked(&s, &NoImports);
    assert_eq!(unselected.rules.len(), 2);
    let found = inputs(&unselected, "G").unwrap();
    let selected: Vec<&str> = found.rules.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(selected, ["Direct"]);
    assert_eq!(run(&unselected, "G"), Outcome::Unsatisfied);
    // A rule is selected as a rule, and a claim assumed as a claim.
    rejects(
        &format!("{VOCAB}{OBJECTS}fact r.assumes(Family, Direct)"),
        "LEN-TYPE-001",
    );
    rejects(
        &format!("{VOCAB}{OBJECTS}fact r.uses_rule(Family, C)"),
        "LEN-TYPE-001",
    );
}

#[test]
fn a_claim_a_resolver_assumes_is_still_a_premise() {
    let s = format!("{VOCAB}{OBJECTS}")
        .replace("rule Transitive {", "claim Transitive {")
        .replace(
            "fact r.uses_rule(Family, Transitive)",
            "fact r.assumes(Family, Transitive)",
        );
    let m = checked(&s, &NoImports);
    let found = inputs(&m, "G").unwrap();
    assert_eq!(found.rules.len(), 1);
    assert_eq!(found.assumed.len(), 1);
    assert_eq!(run(&m, "G"), Outcome::Satisfied);
    // Declaring the claim does not make it a premise.
    let unassumed = s.replace("fact r.assumes(Family, Transitive)", "");
    assert_eq!(
        run(&checked(&unassumed, &NoImports), "G"),
        Outcome::Unsatisfied
    );
}

const FAMILY: &str = r#"
type Person
type City
const Alice, Bob, Carol: Person
const Minsk: City
rel parent(x: Person, y: Person)
rel ancestor(x: Person, y: Person)
rel lives(x: Person, c: City)
fact parent(Alice, Bob)
fact parent(Bob, Carol)
fact lives(Bob, Minsk)
rule Direct { forall x, y: Person { parent(x, y) implies ancestor(x, y) } }
rule Through(x: Person, z: Person) {
    forall y: Person { parent(x, y) and ancestor(y, z) implies ancestor(x, z) }
}
"#;

fn ontology(source: &str, loader: &dyn Loader) -> Module {
    let result = check(source, "example", Level::OntologyOnly, loader);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    result.module
}

#[test]
fn a_query_applies_the_rules_in_scope_at_the_ontology_level() {
    let m = ontology(
        &format!(
            "{FAMILY}query Descendants {{ ancestor(Alice, x: Person) }}\n\
             ?- ancestor(Alice, Carol)\n?- ancestor(Carol, Alice)\n\
             ?- ancestor(Alice, x: Person) and lives(x, c: City)\n"
        ),
        &NoImports,
    );
    let answered = len::horn::answer(&m);
    let rows = |index: usize| -> Vec<String> {
        answered[index]
            .answers
            .iter()
            .map(|row| row.join(" "))
            .collect()
    };
    assert_eq!(answered[0].name, "Descendants");
    assert_eq!(rows(0), ["Bob", "Carol"]);
    // A query without variables holds or is not derived.
    assert_eq!(answered[1].name, "?1");
    assert!(answered[1].holds());
    assert!(!answered[2].holds());
    // A variable only takes names of its type: `c` is a city.
    assert_eq!(answered[3].variables, ["x", "c"]);
    assert_eq!(rows(3), ["Bob Minsk"]);
    // No rule, no closure: only the given facts answer.
    let bare = ontology(
        &format!("{FAMILY}?- ancestor(Alice, Bob)\n").replace("rule Direct", "private rule Unused"),
        &NoImports,
    );
    assert!(len::horn::answer(&bare)[0].holds());
    let none = ontology(
        "type T\nconst A: T\nrel p(x: T)\nrel q(x: T)\nfact p(A)\n?- q(A)\n?- p(x: T)\n",
        &NoImports,
    );
    let answered = len::horn::answer(&none);
    assert!(!answered[0].holds());
    assert_eq!(answered[1].answers, [["A"]]);
}

#[test]
fn a_query_sees_imported_facts_and_public_rules() {
    let host = Host {
        source: FAMILY.replace("rule Direct", "private rule Direct"),
        config: String::new(),
    };
    let m = ontology(
        "import family as f\n?- f.parent(f.Alice, x: f.Person)\n\
         ?- f.ancestor(f.Alice, x: f.Person)\n",
        &host,
    );
    let answered = len::horn::answer(&m);
    assert_eq!(answered[0].answers, [["family.Bob"]]);
    // `Through` is public, and the private `Direct` it builds on is not
    // visible here, so nothing is derived.
    assert!(!answered[1].holds());
    let host = Host {
        source: FAMILY.into(),
        config: String::new(),
    };
    let m = ontology(
        "import family as f\n?- f.ancestor(f.Alice, x: f.Person)\n",
        &host,
    );
    assert_eq!(
        len::horn::answer(&m)[0].answers,
        [["family.Bob"], ["family.Carol"]]
    );
}

#[test]
fn a_query_is_a_question_and_not_a_judgment() {
    rejects(
        &format!("{FAMILY}?- not ancestor(Alice, Bob)"),
        "LEN-QUERY-001",
    );
    rejects(
        &format!("{FAMILY}?- ancestor(Alice, Bob) implies ancestor(Bob, Alice)"),
        "LEN-QUERY-001",
    );
    rejects(
        &format!("{FAMILY}?- ancestor(Alice, c: City)"),
        "LEN-TYPE-001",
    );
    // Without a type, a name is a constant, and an unknown one is an error.
    rejects(&format!("{FAMILY}?- ancestor(Alice, who)"), "LEN-NAME-001");
    rejects(
        &format!("{FAMILY}query Q {{ ancestor(Alice, Bob) }}\ngoal G {{ Q }}"),
        "LEN-GOAL-013",
    );
    // A rule the native engine cannot read is named where the query stands.
    let result = check(
        &format!(
            "{FAMILY}rule Open {{ forall x: Person {{ parent(x, x) implies not ancestor(x, x) }} }}\n\
             ?- ancestor(Alice, Bob)"
        ),
        "example",
        Level::OntologyOnly,
        &NoImports,
    );
    let found: Vec<_> = result
        .diagnostics
        .iter()
        .map(|d| (d.rule, d.severity))
        .collect();
    assert_eq!(found, [("LEN-QUERY-002", len::core::Severity::Warning)]);
    assert!(len::horn::answer(&result.module)[0].holds());
    // A query leaves no request behind: nothing is planned or recorded.
    let m = checked(&format!("{FAMILY}?- ancestor(Alice, Bob)"), &NoImports);
    assert!(m.requests.is_empty());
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
    // A goal names only what is declared: a parameter (LEN-0019) or a name.
    rejects(&format!("{base}goal G {{ p(x) }}"), "LEN-NAME-001");
    rejects(&format!("{base}goal G(x:T {{ p(x) }}"), "LEN-SYNTAX-001");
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
        "type T\nrel p(x:T) { form s: at { x } }\nrule R { forall x:T { p(x) implies p(x) } }\nclaim C { forall x:T { p(x) } }\ngoal G { p(X) }",
        "example",
        Level::OntologyOnly,
        &NoImports,
    );
    // The rule is ontology; the claim and the goal are formal reasoning.
    assert_eq!(
        result
            .diagnostics
            .iter()
            .map(|d| (d.rule, d.pos.line))
            .collect::<Vec<_>>(),
        [("LEN-L0-001", 4), ("LEN-L0-001", 5)]
    );
    assert_eq!(result.module.rules.len(), 1);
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
    m.rules.reverse();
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
    if let Prop::Atom(conjunction) = &mut m.requests[0].prop {
        conjunction.args.reverse();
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
        "import family as f\nfrom family import parent.scope\ngoal G { f.C }\ngoal Rows { children_of(f.Alice) { f.Bob } }",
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
    assert!(found.assumed.is_empty());
    assert_eq!(found.rules.len(), 2);
    assert!(found.rules.iter().all(|(id, _)| id.starts_with("family.")));
    // Without the `from` statement the scope matches no form, and the
    // diagnostic names the form that was not taken.
    let missing = check(
        "import family as f\ngoal Rows { children_of(f.Alice) { f.Bob } }",
        "example",
        Level::Formal,
        &host,
    );
    let [diagnostic] = &missing.diagnostics[..] else {
        panic!("expected one diagnostic: {:?}", missing.diagnostics);
    };
    assert_eq!(diagnostic.rule, "LEN-FORM-004");
    assert!(
        diagnostic
            .message
            .ends_with("write `from family import parent.scope`"),
        "{}",
        diagnostic.message
    );
    assert_eq!(
        diagnostic.fields,
        [("form", "family.parent.scope".to_string())]
    );
    assert_eq!(
        found.rules[0].1.to_string(),
        "forall x: family.Person, y: family.Person { family.parent(x, y) implies family.ancestor(x, y) }"
    );
}

#[test]
fn claim_rule_and_goal_refs_name_declarations_without_running_them() {
    let s = format!(
        "{VOCAB}{OBJECTS}\nrel policy(c:ClaimRef,g:GoalRef)\nfact policy(C,G)\n\
         rel reviewed(by:Person, applied:RuleRef)\nfact reviewed(Alice, Direct)"
    );
    let m = checked(&s, &NoImports);
    assert_eq!(
        m.facts.last().unwrap().to_string(),
        "reviewed(Alice, Direct)"
    );
    rejects(&(s.clone() + "\nfact reviewed(Alice, C)"), "LEN-TYPE-001");
    rejects(
        &(s + "\nconst Fake:k.Context\nfact policy(Fake,G)"),
        "LEN-TYPE-001",
    );
}

const NOTATION: &str = "type T\nconst A: T\n\
    rel p(x: T, y: T) { form says: x to y\n private form short: x @ y }\n\
    rel q(x: T, y: T) { form says: x from y }\n\
    fn f(x: T) -> T { form of: next x }\n\
    form twice(x: T): x both { p(x, x) and q(x, x) }\n\
    rel preferred(notation: FormRef)\n";

#[test]
fn a_form_has_an_identity_that_a_form_ref_holds() {
    let m = checked(
        &format!(
            "{NOTATION}fact preferred(p.says)\nfact preferred(q.says)\n\
             fact preferred(f.of)\nfact preferred(twice)\nfact preferred(p.short)\n\
             ?- preferred(q.says)\n?- preferred(n: FormRef)\n"
        ),
        &NoImports,
    );
    let facts: Vec<String> = m.facts.iter().map(ToString::to_string).collect();
    assert_eq!(
        facts,
        [
            "preferred(p.says)",
            "preferred(q.says)",
            "preferred(f.of)",
            "preferred(twice)",
            "preferred(p.short)"
        ]
    );
    let answered = len::horn::answer(&m);
    assert!(answered[0].holds());
    assert_eq!(answered[1].answers.len(), 5);
    // The name of a form is not the relation it spells, and no form is a
    // value of another type.
    rejects(&format!("{NOTATION}fact preferred(p.nope)"), "LEN-NAME-001");
    rejects(&format!("{NOTATION}fact preferred(p)"), "LEN-TYPE-001");
    rejects(&format!("{NOTATION}fact p(A, p.says)"), "LEN-TYPE-001");
    rejects(
        &format!(
            "{NOTATION}rule R {{ forall x: T {{ p(x, x) implies q(x, x) }} }}\nfact preferred(R)"
        ),
        "LEN-TYPE-001",
    );
}

#[test]
fn an_imported_form_keeps_its_identity_and_a_private_one_stays_hidden() {
    let host = Host {
        source: NOTATION.into(),
        config: String::new(),
    };
    let m = checked(
        "import family as n\nfrom family import q as other\n\
         fact n.preferred(n.p.says)\nfact n.preferred(other.says)\n\
         fact n.preferred(n.f.of)\nfact n.preferred(n.twice)\n",
        &host,
    );
    let facts: Vec<String> = m.facts.iter().map(ToString::to_string).collect();
    assert_eq!(
        facts,
        [
            "family.preferred(family.p.says)",
            "family.preferred(family.q.says)",
            "family.preferred(family.f.of)",
            "family.preferred(family.twice)"
        ]
    );
    let result = check(
        "import family as n\nfact n.preferred(n.p.short)",
        "example",
        Level::Formal,
        &host,
    );
    assert!(result
        .diagnostics
        .iter()
        .any(|d| d.rule == "LEN-IMPORT-002"));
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
