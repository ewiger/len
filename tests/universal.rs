//! Universal L1 (LEN-0019): the connectives denote declared relations,
//! propositions are arguments, functions carry forms, scopes nest, a module
//! declares composite forms, and a goal with parameters requests values.

use len::core::{logic, Module, Prop, Shape, Term};
use len::elaborator::{check, NoImports};
use len::syntax::Level;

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
