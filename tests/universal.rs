//! Universal L1 (LEN-0019): the connectives denote declared relations,
//! propositions are arguments, functions carry forms, scopes nest, a module
//! declares composite forms, and a goal with parameters requests values.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use len::core::{logic, Module, Prop, Shape, Term};
use len::elaborator::{check, NoImports};
use len::syntax::Level;
use serde_json::Value;

fn checked(source: &str) -> Module {
    let result = check(source, "example", Level::Formal, &NoImports);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    result.module
}

const BASE: &str = "type T\nconst A, B: T\nrel p(x: T)\nrel q(x: T)\n";

fn claim(module: &Module, name: &str) -> Prop {
    module
        .claims
        .iter()
        .find(|c| c.name == name)
        .and_then(|c| c.prop.clone())
        .unwrap_or_else(|| panic!("claim `{name}` has a proposition"))
}

#[test]
fn each_connective_is_a_relation_of_std_logic_applied() {
    let m = checked(&format!(
        "{BASE}claim N {{ not p(A) }}\nclaim C {{ p(A) and q(A) and p(B) }}\n\
         claim D {{ p(A) or q(A) }}\nclaim I {{ p(A) implies q(A) }}\n\
         claim U {{ forall x: T {{ p(x) }} }}\nclaim E {{ exists x: T {{ p(x) }} }}\n"
    ));
    let applied = |name: &str| match claim(&m, name) {
        Prop::Atom(app) => (app.relation, app.args.len()),
        other => panic!("`{name}` is not an application: {other:?}"),
    };
    assert_eq!(applied("N"), (logic::NEGATION.to_string(), 1));
    // A chain is one application to its members, in the order written.
    assert_eq!(applied("C"), (logic::CONJUNCTION.to_string(), 3));
    assert_eq!(applied("D"), (logic::DISJUNCTION.to_string(), 2));
    assert_eq!(applied("I"), (logic::IMPLICATION.to_string(), 2));
    assert_eq!(applied("U"), (logic::UNIVERSAL.to_string(), 1));
    assert_eq!(applied("E"), (logic::EXISTENTIAL.to_string(), 1));
    // A quantifier is its operator applied to a binder.
    let Prop::Atom(universal) = claim(&m, "U") else {
        unreachable!()
    };
    assert!(matches!(
        &universal.args[..],
        [Term::Prop(bound)] if matches!(bound.as_ref(), Prop::Bind(vars, _) if vars[0].0 == "x")
    ));
    assert!(matches!(claim(&m, "U").shape(), Shape::Forall(..)));
}

#[test]
fn the_text_of_a_proposition_is_what_it_was() {
    let m = checked(&format!(
        "{BASE}claim C {{\n    forall x: T, y: T {{\n        \
         (not p(x) and q(y)) or p(y) implies exists z: T {{ q(z) and (p(z) or q(x)) }}\n    }}\n}}\n"
    ));
    assert_eq!(
        claim(&m, "C").to_string(),
        "forall x: T, y: T { ((not p(x) and q(y)) or p(y)) implies \
         exists z: T { q(z) and (p(z) or q(x)) } }"
    );
}

#[test]
fn the_operators_are_structure_and_not_among_the_relations_of_a_proposition() {
    let m = checked(&format!(
        "{BASE}claim C {{ forall x: T {{ not p(x) or q(x) }} }}\n"
    ));
    assert_eq!(claim(&m, "C").relations(), ["p", "q"]);
}

#[test]
fn the_six_words_need_no_import_and_cannot_be_rebound() {
    // No module here imports `std.logic`.
    checked(&format!("{BASE}claim C {{ p(A) and not q(A) }}\n"));
    for word in ["and", "or", "not", "implies", "forall", "exists", "Prop"] {
        let source = format!("type {word}\n");
        let result = check(&source, "example", Level::Formal, &NoImports);
        assert!(
            result.diagnostics.iter().any(|d| d.rule == "LEN-NAME-003"),
            "`{word}`: {:?}",
            result.diagnostics
        );
    }
}

#[test]
fn std_logic_declares_the_six_operators_over_propositions() {
    let source = "module example\nimport std.logic as l\n\
                  type T\nrel holds(r: Rel(Prop, Prop))\nclaim C { holds(l.implication) }\n";
    let m = checked(source);
    assert_eq!(claim(&m, "C").to_string(), "holds(std.logic.implication)");
}

fn rules(source: &str) -> Vec<&'static str> {
    check(source, "example", Level::Formal, &NoImports)
        .diagnostics
        .iter()
        .map(|d| d.rule)
        .collect()
}

const MODAL: &str = "type T\nconst A: T\nrel p(x: T)\nrel q(x: T)\n\
    rel possibility(s: Prop) { form prefix: possibly s }\n\
    rel until(a: Prop, b: Prop) { form infix: a until b }\n";

#[test]
fn a_library_declares_an_operator_as_a_relation_over_propositions() {
    let m = checked(&format!(
        "{MODAL}claim One {{ possibly p(A) }}\n\
         claim Call {{ possibility(p(A) and q(A)) }}\n\
         claim Nested {{ possibly (p(A) until q(A)) }}\n\
         claim Outer {{ (possibly p(A)) until q(A) }}\n\
         claim Twice {{ possibly possibly p(A) }}\n\
         claim Bound {{ forall x: T {{ possibly (exists y: T {{ p(x) until q(y) }}) }} }}\n"
    ));
    let text = |name: &str| claim(&m, name).to_string();
    assert_eq!(text("One"), "possibility(p(A))");
    // Between the commas of a call an argument is any proposition.
    assert_eq!(text("Call"), "possibility(p(A) and q(A))");
    assert_eq!(text("Nested"), "possibility(until(p(A), q(A)))");
    assert_eq!(text("Outer"), "until(possibility(p(A)), q(A))");
    assert_eq!(text("Twice"), "possibility(possibility(p(A)))");
    assert_eq!(
        text("Bound"),
        "forall x: T { possibility(exists y: T { until(p(x), q(y)) }) }"
    );
    // The argument is a proposition, not asserted and not a name.
    let Prop::Atom(app) = claim(&m, "One") else {
        unreachable!()
    };
    assert!(matches!(&app.args[..], [Term::Prop(inner)] if inner.to_string() == "p(A)"));
    // A relation applied inside an argument is one of the proposition's.
    assert_eq!(
        claim(&m, "Nested").relations(),
        ["possibility", "until", "p", "q"]
    );
}

#[test]
fn a_capture_is_one_unary_so_an_operand_ends_at_a_connective() {
    let m = checked(&format!(
        "{MODAL}claim C {{ possibly p(A) and q(A) }}\nclaim N {{ possibly not p(A) }}\n"
    ));
    assert_eq!(claim(&m, "C").to_string(), "possibility(p(A)) and q(A)");
    assert_eq!(claim(&m, "N").to_string(), "possibility(not p(A))");
    // Two operators side by side have two readings, and neither is chosen.
    assert_eq!(
        rules(&format!("{MODAL}claim C {{ possibly p(A) until q(A) }}\n")),
        ["LEN-ATOM-002"]
    );
}

#[test]
fn a_claims_name_at_a_prop_parameter_stands_for_its_proposition() {
    // In whatever order the claims are written.
    let m = checked(&format!(
        "{MODAL}claim Outer {{ possibly Inner }}\nclaim Inner {{ p(A) }}\n\
         rel about(c: ClaimRef)\nclaim Named {{ about(Inner) }}\n"
    ));
    assert_eq!(claim(&m, "Outer").to_string(), "possibility(p(A))");
    // A `ClaimRef` names the declaration and keeps its identity.
    assert_eq!(claim(&m, "Named").to_string(), "about(Inner)");
    let names: Vec<&str> = m.claims.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Outer", "Inner", "Named"]);
    // Two claims that name each other have no proposition to stand for.
    assert_eq!(
        rules(&format!(
            "{MODAL}claim X {{ possibly Y }}\nclaim Y {{ possibly X }}\n"
        )),
        ["LEN-CLAIM-002"]
    );
    assert_eq!(
        rules(&format!(
            "{MODAL}rule R {{ p(A) implies q(A) }}\nclaim X {{ possibly R }}\n"
        )),
        ["LEN-GOAL-013"]
    );
}

#[test]
fn a_fact_and_a_query_hold_no_proposition_as_an_argument() {
    assert_eq!(
        rules(&format!("{MODAL}fact possibly p(A)\n")),
        ["LEN-SPEC-001"]
    );
    assert_eq!(
        rules(&format!("{MODAL}?- possibly p(x: T)\n")),
        ["LEN-QUERY-001"]
    );
    // A rule that applies an operator is declared, and `horn` does not read it.
    let source =
        format!("{MODAL}rule R {{ forall x: T {{ possibly p(x) implies q(x) }} }}\n?- q(A)\n");
    let result = check(&source, "example", Level::OntologyOnly, &NoImports);
    let found: Vec<(&str, &str)> = result
        .diagnostics
        .iter()
        .map(|d| (d.rule, d.message.as_str()))
        .collect();
    assert!(
        matches!(&found[..], [("LEN-QUERY-002", message)]
            if message.contains("applies `possibility` to a proposition")),
        "{found:?}"
    );
}

#[test]
fn a_parameter_of_type_prop_is_a_variable_proposition() {
    let m = checked(&format!(
        "{MODAL}claim Reflexive(s: Prop) {{ s implies possibly s }}\n"
    ));
    let prop = m.claims[0].proposition().expect("a proposition");
    assert_eq!(
        prop.to_string(),
        "forall s: Prop { s implies possibility(s) }"
    );
}

const ALGEBRA: &str = "type I\ntype N\nconst A, B: I\nconst X: N\n\
    fn meet(a: I, b: I) -> I { form symbolic: a ∩ b }\n\
    fn middle(i: I) -> N { form words: middle of i }\n\
    rel contains(i: I, x: N) { form symbolic: x ∈ i }\n\
    rel subset(a: I, b: I) { form symbolic: a ⊆ b }\n";

#[test]
fn a_function_carries_forms_and_a_formed_term_is_its_application() {
    let m = checked(&format!(
        "{ALGEBRA}claim Spelled {{ X ∈ (A ∩ B) }}\n\
         claim Called {{ contains(meet(A, B), X) }}\n\
         claim InCall {{ contains(A ∩ B, X) }}\n\
         claim Leading {{ (A ∩ B) ⊆ A }}\n\
         claim Nested {{ (middle of ((A ∩ B) ∩ A)) ∈ meet(A, B) }}\n\
         claim Bound {{ forall a, b: I, x: N {{ x ∈ (a ∩ b) implies x ∈ a }} }}\n"
    ));
    let text = |name: &str| claim(&m, name).to_string();
    assert_eq!(text("Spelled"), "contains(meet(A, B), X)");
    assert_eq!(claim(&m, "Spelled"), claim(&m, "Called"));
    assert_eq!(claim(&m, "Spelled"), claim(&m, "InCall"));
    assert_eq!(text("Leading"), "subset(meet(A, B), A)");
    assert_eq!(
        text("Nested"),
        "contains(meet(A, B), middle(meet(meet(A, B), A)))"
    );
    assert_eq!(
        text("Bound"),
        "forall a: I, b: I, x: N { contains(meet(a, b), x) implies contains(a, x) }"
    );
    assert_eq!(
        m.functions[0].forms[0].text(&m.functions[0].params),
        "a ∩ b"
    );
}

#[test]
fn a_formed_term_is_typed_and_nests_only_in_parentheses() {
    // Without parentheses the line has no single reading.
    assert_eq!(
        rules(&format!("{ALGEBRA}claim C {{ X ∈ A ∩ B }}\n")),
        ["LEN-ATOM-001"]
    );
    // The result of the function is checked against the slot it fills.
    assert_eq!(
        rules(&format!("{ALGEBRA}claim C {{ (A ∩ B) ∈ A }}\n")),
        ["LEN-TYPE-001"]
    );
    assert_eq!(
        rules(&format!("{ALGEBRA}claim C {{ X ∈ (X ∩ B) }}\n")),
        ["LEN-TYPE-001"]
    );
    assert_eq!(
        rules("type I\nfn meet(a: I, b: I) -> I { form rows: within(a) { b } }\n"),
        ["LEN-FORM-005"]
    );
    assert_eq!(
        rules("type I\nfn meet(a: I, b: I) -> I { form half: only a }\n"),
        ["LEN-FORM-001"]
    );
    // A pattern may spell a term and an atom, which are read in different
    // places, and two terms may not share one.
    assert_eq!(
        rules("type I\nfn f(a: I, b: I) -> I { form s: a + b }\nrel r(a: I, b: I) { form s: a + b }\n"),
        [] as [&str; 0]
    );
    assert_eq!(
        rules("type I\nfn f(a: I, b: I) -> I { form s: a + b }\nfn g(a: I, b: I) -> I { form s: a + b }\n"),
        ["LEN-FORM-002"]
    );
}

#[test]
fn an_expression_may_begin_with_a_parenthesis_that_its_form_spells() {
    let m = checked(
        "type P\nconst Ada, Bo: P\n\
         rel follows(a: P, b: P) { form edge: (a)-[:FOLLOWS]->(b) }\n\
         fact (Ada)-[:FOLLOWS]->(Bo)\n\
         rule Back { forall a, b: P { (a)-[:FOLLOWS]->(b) implies (b)-[:FOLLOWS]->(a) } }\n\
         ?- (Bo)-[:FOLLOWS]->(who: P)\n\
         claim Grouped { (follows(Ada, Bo)) and (follows(Bo, Ada) or follows(Ada, Ada)) }\n",
    );
    assert_eq!(m.facts[0].to_string(), "follows(Ada, Bo)");
    assert_eq!(m.queries[0].atoms[0].to_string(), "follows(Bo, who)");
    // Parentheses around a proposition are still grouping.
    assert_eq!(
        claim(&m, "Grouped").to_string(),
        "follows(Ada, Bo) and (follows(Bo, Ada) or follows(Ada, Ada))"
    );
}

const ROUTES: &str = "type P\nconst Zurich, Olten, Bern, Basel, Baden, Brugg: P\n\
    rel route(start: P, via: P, end: P) {\n    \
    form legs: leaving(start) { through(via) { end } }\n}\n";

#[test]
fn one_form_declares_every_level_of_a_nested_scope() {
    let m = checked(&format!(
        "{ROUTES}fact leaving(Zurich) {{\n    through(Olten) {{ Bern and Basel }}\n    \
         through(Baden) {{ Brugg }}\n}}\n\
         claim One {{ leaving(Zurich) {{ through(Olten) {{ Bern }} }} }}\n\
         ?- leaving(Zurich) {{ through(via: P) {{ Bern }} }}\n"
    ));
    let facts: Vec<String> = m.facts.iter().map(ToString::to_string).collect();
    assert_eq!(
        facts,
        [
            "route(Zurich, Olten, Bern)",
            "route(Zurich, Olten, Basel)",
            "route(Zurich, Baden, Brugg)"
        ]
    );
    assert_eq!(claim(&m, "One").to_string(), "route(Zurich, Olten, Bern)");
    assert_eq!(
        m.queries[0].atoms[0].to_string(),
        "route(Zurich, via, Bern)"
    );
    assert_eq!(
        m.relations[0].pattern_text(&m.relations[0].forms[0]),
        "leaving ( start ) { through ( via ) { end } }"
    );
}

#[test]
fn every_level_of_a_nested_scope_must_be_written() {
    // A row where a header is expected, and a header where a row is.
    assert_eq!(
        rules(&format!("{ROUTES}fact leaving(Zurich) {{ Bern }}\n")),
        ["LEN-FORM-004"]
    );
    assert_eq!(
        rules(&format!(
            "{ROUTES}fact leaving(Zurich) {{ through(Olten) {{ through(Bern) {{ Basel }} }} }}\n"
        )),
        ["LEN-FORM-004"]
    );
    assert_eq!(
        rules(
            "type P\nrel route(start: P, via: P, end: P) {\n    \
             form legs: leaving(start) { through(start, via) { end } }\n}\n"
        ),
        ["LEN-FORM-001"]
    );
}

const KIN: &str = "type Person\nconst Ann, Bob: Person\n\
    rel parent(a: Person, b: Person) { form of: a parent_of b }\n\
    rel happy(x: Person)\n\
    form sibling(x: Person, y: Person): x ~ y {\n\
    exists p: Person { (p parent_of x) and (p parent_of y) }\n}\n";

fn text(module: &Module, name: &str) -> String {
    claim(module, name).to_string()
}

#[test]
fn a_composite_form_is_its_body_with_the_arguments_in_place() {
    let m = checked(&format!(
        "{KIN}claim Formed {{ Ann ~ Bob }}\n\
         claim Written {{ exists p: Person {{ (p parent_of Ann) and (p parent_of Bob) }} }}\n"
    ));
    assert_eq!(claim(&m, "Formed"), claim(&m, "Written"));
    // The form introduces no relation: the proposition names only `parent`.
    assert_eq!(claim(&m, "Formed").relations(), ["parent"]);
    assert!(m.relations.iter().all(|r| r.name != "sibling"));
    let form = &m.composites[0];
    assert_eq!(form.name, "sibling");
    assert_eq!(form.form.text(&form.params), "x ~ y");
}

#[test]
fn an_expansion_renames_what_it_binds_away_from_an_argument() {
    let m = checked(&format!(
        "{KIN}claim C {{ forall p: Person {{ (p ~ Bob) implies happy(p) }} }}\n"
    ));
    assert_eq!(
        text(&m, "C"),
        "forall p: Person { exists p_1: Person { parent(p_1, p) and parent(p_1, Bob) } \
         implies happy(p) }"
    );
}

#[test]
fn a_composite_form_takes_propositions_and_uses_other_forms_in_any_order() {
    let m = checked(&format!(
        "{KIN}form grand(x: Person, z: Person): x >>> z {{ exists y: Person {{ x via y to z }} }}\n\
         form chain(x: Person, y: Person, z: Person): x via y to z {{\n\
         (x parent_of y) and (y parent_of z)\n}}\n\
         form unless(a: Prop, b: Prop): a unless b {{ (not b) implies a }}\n\
         claim G {{ Ann >>> Bob }}\n\
         claim U {{ happy(Ann) unless (Ann ~ Bob) }}\n"
    ));
    assert_eq!(
        text(&m, "G"),
        "exists y: Person { parent(Ann, y) and parent(y, Bob) }"
    );
    assert_eq!(
        text(&m, "U"),
        "not exists p: Person { parent(p, Ann) and parent(p, Bob) } implies happy(Ann)"
    );
}

#[test]
fn a_fact_asserts_each_atom_of_an_expansion_and_nothing_else() {
    let pair = "form pair(x: Person, y: Person): x & y { happy(x) and happy(y) }\n";
    let m = checked(&format!("{KIN}{pair}fact Ann & Bob\n"));
    let facts: Vec<String> = m.facts.iter().map(ToString::to_string).collect();
    assert_eq!(facts, ["happy(Ann)", "happy(Bob)"]);
    // An expansion that is not a conjunction of atoms over names is no fact.
    assert_eq!(rules(&format!("{KIN}fact Ann ~ Bob\n")), ["LEN-SPEC-001"]);
    let either = "form either(a: Prop, b: Prop): either a otherwise b { a or b }\n";
    assert_eq!(
        rules(&format!(
            "{KIN}{either}fact either happy(Ann) otherwise happy(Bob)\n"
        )),
        ["LEN-SPEC-001"]
    );
    // A query asks a conjunction of atoms, so the same limit holds there.
    assert_eq!(
        rules(&format!("{KIN}?- Ann ~ who: Person\n")),
        ["LEN-QUERY-001"]
    );
    let m = checked(&format!(
        "{KIN}{pair}fact Ann & Bob\n?- who: Person & Bob\n"
    ));
    let asked: Vec<String> = m.queries[0].atoms.iter().map(ToString::to_string).collect();
    assert_eq!(asked, ["happy(who)", "happy(Bob)"]);
}

#[test]
fn a_composite_form_is_checked_where_it_is_declared() {
    // A name the body leaves free.
    assert_eq!(
        rules(&format!(
            "{KIN}form free(x: Person): free x {{ parent(x, y) }}\n"
        )),
        ["LEN-NAME-001"]
    );
    // Two forms that expand into each other.
    assert_eq!(
        rules(&format!(
            "{KIN}form a(x: Person): loopa x {{ loopb x }}\n\
             form b(x: Person): loopb x {{ loopa x }}\n"
        )),
        ["LEN-FORM-006"]
    );
    // A body of two propositions.
    assert_eq!(
        rules(&format!(
            "{KIN}form two(x: Person): two x {{\n  happy(x)\n  happy(x)\n}}\n"
        )),
        ["LEN-FORM-007"]
    );
    // A parameter the pattern does not mention, and an argument of another type.
    assert_eq!(
        rules(&format!(
            "{KIN}form lost(x: Person, y: Person): lost x {{ happy(x) }}\n"
        )),
        ["LEN-FORM-001"]
    );
    assert_eq!(
        rules(&format!(
            "{KIN}type City\nconst Rome: City\nclaim C {{ Ann ~ Rome }}\n"
        )),
        ["LEN-TYPE-001"]
    );
    // A form is notation: it is written with its pattern, never called.
    assert_eq!(
        rules(&format!("{KIN}claim C {{ sibling(Ann, Bob) }}\n")),
        ["LEN-NAME-001"]
    );
    // A public form cannot expand to a relation an importer cannot name.
    assert_eq!(
        rules(&format!(
            "{KIN}private rel secret(x: Person)\nform leak(x: Person): leak x {{ secret(x) }}\n"
        )),
        ["LEN-VIS-002"]
    );
    checked(&format!(
        "{KIN}private rel secret(x: Person)\n\
         private form kept(x: Person): kept x {{ secret(x) }}\n"
    ));
}

#[test]
fn an_importer_gets_the_form_with_the_meaning_it_was_declared_with() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("universal-composite");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("kin")).expect("a directory");
    fs::write(dir.join("kin/mod.len"), format!("module kin\n{KIN}")).expect("a module");
    // The importer has a relation of its own called `parent`, and does not
    // import the library's: the form still means the library's.
    fs::write(
        dir.join("kin/use.len"),
        "module kin.use\nfrom kin import Person, sibling\n\
         rel parent(x: Person)\nconst Cy: Person\n\
         claim C { Cy ~ Cy }\n",
    )
    .expect("a module");
    let result = envelope(&dir, &["--modules", ".", "check", "kin/use.len"]);
    let file = &result["files"][0];
    assert_eq!(file["diagnostics"], serde_json::json!([]), "{file}");
    assert_eq!(
        file["elaborated"]["claims"]["C"],
        "exists p: kin.Person { kin.parent(p, Cy) and kin.parent(p, Cy) }"
    );
    let library = envelope(&dir, &["--modules", ".", "check", "kin/mod.len"]);
    assert_eq!(
        library["files"][0]["elaborated"]["forms"]["sibling"],
        serde_json::json!({ "pattern": "x ~ y",
            "expands": "exists p: Person { parent(p, x) and parent(p, y) }" })
    );
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("a directory");
    for entry in fs::read_dir(from).expect("a readable directory") {
        let path = entry.expect("an entry").path();
        let target = to.join(path.file_name().expect("a name"));
        if path.is_dir() {
            copy(&path, &target);
        } else {
            fs::copy(&path, &target).expect("a copy");
        }
    }
}

fn len(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_len"))
        .current_dir(dir)
        .args(args)
        .output()
        .expect("the len binary runs")
}

fn envelope(dir: &Path, args: &[&str]) -> Value {
    let output = len(dir, &[args, &["--envelope", "json"]].concat());
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "{args:?}: not JSON ({error}): {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

fn lean_installed() -> bool {
    Command::new("lean").arg("--version").output().is_ok()
}

/// A fresh project holding some examples, with the extensions it allows.
fn project(name: &str, examples: &[&str], extensions: &[&str]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("universal-{name}"));
    let _ = fs::remove_dir_all(&dir);
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    for example in examples {
        let target = dir.join(example);
        fs::create_dir_all(target.parent().expect("a folder")).expect("a directory");
        fs::copy(corpus.join(example), target).expect("a copy");
    }
    let init = len(&dir, &["init"]);
    assert!(init.status.success(), "{init:?}");
    let mut config = String::from("\n[extensions]\n");
    for extension in extensions {
        copy(
            &corpus.join("extensions").join(extension),
            &dir.join("extensions").join(extension),
        );
        config.push_str(&format!(
            "{extension} = {{ path = \"extensions/{extension}\" }}\n"
        ));
    }
    let path = dir.join(".len/config.toml");
    let text = fs::read_to_string(&path).unwrap_or_default();
    fs::write(&path, format!("{text}{config}")).expect("the configuration");
    dir
}

fn reasons(plan: &Value) -> Vec<String> {
    plan["plan"]["not_runnable"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|entry| entry["reason"].as_str().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn an_operator_a_module_declares_is_bound_by_an_extension_and_proved_by_lean() {
    let dir = project("modal", &["formal/modality.len"], &["modal"]);
    let plan = envelope(&dir, &["plan"]);
    // An operator no extension binds is reported before `lean` is looked for.
    let unbound: Vec<String> = reasons(&plan)
        .into_iter()
        .filter(|r| r.contains("`formal.modality.eventually` has no Lean binding"))
        .collect();
    assert_eq!(unbound.len(), 1, "{plan}");
    if !lean_installed() {
        eprintln!("skipped: `lean` is not on PATH");
        return;
    }
    assert_eq!(plan["plan"]["summary"]["run"], 2, "{plan}");
    let applied = envelope(&dir, &["apply", "--yes"]);
    assert_eq!(applied["exit"], 0, "{applied}");
    for ran in applied["ran"].as_array().expect("a list") {
        assert_eq!(ran["outcome"], "satisfied", "{ran}");
        assert_eq!(ran["summary"], "proved in Lean, using no axioms");
    }
    // The operator takes the translated proposition as its argument.
    let proof = applied["ran"][0]["artifact"].as_str().expect("a digest");
    let hex = proof.strip_prefix("sha256:").expect("a sha256 digest");
    let artifact =
        fs::read_to_string(dir.join(format!("len/artifacts/sha256/{}/{}", &hex[..2], &hex[2..])))
            .expect("the artifact");
    assert!(
        artifact.contains("∀ (s : Modal.Service), ((Modal.up s) → (Modal.Possibly (Modal.up s)))"),
        "{artifact}"
    );
    let record = fs::read_to_string(dir.join("len/goals/formal/modality/Excluded.record.yaml"))
        .expect("the record");
    assert!(
        record
            .contains("forall s: Service { necessity(up(s)) implies not possibility(not up(s)) }"),
        "{record}"
    );
    assert_eq!(envelope(&dir, &["plan"])["plan"]["summary"]["run"], 0);
}

#[test]
fn a_goal_with_parameters_is_checked_as_a_proposition_over_them() {
    let m = checked(&format!(
        "{KIN}goal Whether {{ Ann parent_of Bob }}\n\
         goal Which(who: Person) {{ Ann parent_of who }}\n\
         goal Shared(x: Person, y: Person) {{ x ~ y }}\n"
    ));
    let [whether, which, shared] = &m.requests[..] else {
        panic!("three goals: {:?}", m.requests)
    };
    assert!(whether.params.is_empty());
    assert_eq!(which.params[0].0, "who");
    assert_eq!(which.prop.to_string(), "parent(Ann, who)");
    assert_eq!(which.atoms.len(), 1);
    // A composite form expands in a goal as anywhere else.
    assert_eq!(
        shared.prop.to_string(),
        "exists p: Person { parent(p, x) and parent(p, y) }"
    );
    // A parameter is typed, and declared once.
    assert_eq!(
        rules(&format!(
            "{KIN}type City\ngoal G(c: City) {{ Ann parent_of c }}\n"
        )),
        ["LEN-TYPE-001"]
    );
    assert_eq!(
        rules(&format!(
            "{KIN}goal G(a: Person, a: Person) {{ Ann parent_of a }}\n"
        )),
        ["LEN-NAME-002"]
    );
}

#[test]
fn a_goal_with_parameters_records_the_answers_its_resolver_supplies() {
    let dir = project("descendants", &["formal/descendants.len"], &[]);
    let plan = envelope(&dir, &["plan"]);
    // `lean` finds no values, whether or not it is installed.
    assert_eq!(
        reasons(&plan),
        ["`lean` checks a proof and finds no values, and goal `ByProof` asks for `who`"],
        "{plan}"
    );
    assert_eq!(plan["plan"]["summary"]["run"], 5, "{plan}");
    let applied = envelope(&dir, &["apply", "--yes"]);
    assert_eq!(applied["exit"], 0, "{applied}");
    let ran = |goal: &str| {
        applied["ran"]
            .as_array()
            .expect("a list")
            .iter()
            .find(|ran| {
                ran["obligation"]
                    .as_str()
                    .unwrap_or_default()
                    .contains(goal)
            })
            .unwrap_or_else(|| panic!("`{goal}` ran: {applied}"))
            .clone()
    };
    // A goal without parameters is settled as before, and records no answer.
    let whether = ran("IsDescendant");
    assert_eq!(whether["kind"], "derivation");
    assert!(whether.get("answers").is_none(), "{whether}");
    // The answers are those the matching query prints, since the resolver
    // selects every fact and rule the query sees.
    let checked = envelope(&dir, &["check", "formal/descendants.len"]);
    let query = &checked["files"][0]["queries"][0];
    let printed: Vec<&str> = query["answers"]
        .as_array()
        .expect("answers")
        .iter()
        .map(|answer| answer["who"].as_str().expect("a name"))
        .collect();
    let which = ran("Descendants");
    let recorded: Vec<&str> = which["answers"]
        .as_array()
        .expect("answers")
        .iter()
        .map(|answer| answer["who"].as_str().expect("a name"))
        .collect();
    assert_eq!(recorded, ["Bob", "Carol", "Dan"]);
    assert_eq!(recorded, printed, "{query}");
    assert_eq!(which["outcome"], "satisfied");
    assert_eq!(which["kind"], "answers");
    assert_eq!(
        ran("Grandparents")["answers"],
        serde_json::json!([
            { "elder": "Alice", "between": "Bob", "child": "Carol" },
            { "elder": "Bob", "between": "Carol", "child": "Dan" }
        ])
    );
    // No answer is an unsatisfied run; a resolver that selects no rule
    // derives no `ancestor`, whatever the query in scope answers.
    for goal in ["Forebears", "WithoutRules"] {
        assert_eq!(ran(goal)["outcome"], "unsatisfied", "{goal}");
        assert!(ran(goal).get("answers").is_none(), "{goal}");
    }
    // The record holds the answers, and each answer has its derivation in
    // the artifact.
    let record =
        fs::read_to_string(dir.join("len/goals/formal/descendants/Descendants.record.yaml"))
            .expect("the record");
    assert!(
        record.contains("  answers:\n  - who: Bob\n  - who: Carol\n  - who: Dan\n"),
        "{record}"
    );
    let digest = which["artifact"].as_str().expect("a digest");
    let hex = digest.strip_prefix("sha256:").expect("a sha256 digest");
    let artifact: Value = serde_json::from_str(
        &fs::read_to_string(dir.join(format!("len/artifacts/sha256/{}/{}", &hex[..2], &hex[2..])))
            .expect("the artifact"),
    )
    .expect("JSON");
    let entries = artifact["answers"].as_array().expect("answers");
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[2]["values"]["who"], "Dan");
    assert_eq!(entries[2]["derivation"]["by"], "clause");
    // Answers are recorded and never asserted.
    let facts = checked["files"][0]["elaborated"]["facts"]
        .as_array()
        .expect("facts")
        .len();
    let after = envelope(&dir, &["check", "formal/descendants.len"]);
    assert_eq!(
        after["files"][0]["elaborated"]["facts"]
            .as_array()
            .expect("facts")
            .len(),
        facts
    );
    // The record is current until an input changes.
    assert_eq!(envelope(&dir, &["plan"])["plan"]["summary"]["run"], 0);
    let path = dir.join("formal/descendants.len");
    let source = fs::read_to_string(&path).expect("the example");
    fs::write(
        &path,
        source.replace(
            "fact parent(Carol, Dan)\n",
            "fact parent(Carol, Dan)\nfact parent(Dan, Alice)\n",
        ),
    )
    .expect("the example");
    assert_eq!(envelope(&dir, &["plan"])["plan"]["summary"]["run"], 5);
}
