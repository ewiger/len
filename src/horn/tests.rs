use std::collections::BTreeSet;

use crate::horn::{
    evaluate, parse_program, parse_query, prove, Atom, Clause, Derivation, Justification, Origin,
    Outcome, ParseErrorKind, Program, Term,
};

const ANCESTOR: &str = "\
// the closure of `parent`
ancestor(x, y) :- parent(x, y).
ancestor(x, z) :- parent(x, y), ancestor(y, z).
";

fn constants(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn people() -> BTreeSet<String> {
    constants(&["Alice", "Bob", "Carol"])
}

fn atom(relation: &str, args: &[&str]) -> Atom {
    Atom::new(
        relation,
        args.iter()
            .map(|arg| Term::Const(arg.to_string()))
            .collect(),
    )
}

fn family() -> Program {
    Program {
        clauses: parse_program(ANCESTOR, &people()).expect("the clauses parse"),
        facts: vec![
            atom("parent", &["Alice", "Bob"]),
            atom("parent", &["Bob", "Carol"]),
        ],
    }
}

fn given(fact: Atom) -> Derivation {
    Derivation {
        atom: fact,
        by: Justification::Fact,
        premises: Vec::new(),
    }
}

fn by_clause(program: &Program, index: usize, head: Atom, premises: Vec<Derivation>) -> Derivation {
    Derivation {
        atom: head,
        by: Justification::Clause {
            index,
            clause: program.clauses[index].clone(),
        },
        premises,
    }
}

#[test]
fn parses_clauses_facts_and_dotted_names() {
    let clauses = parse_program(
        "family.ancestor(x, Alice) :- family.parent(x, Alice). // trailing\nraining.\nedge(Alice, Bob).",
        &people(),
    )
    .unwrap();
    assert_eq!(clauses.len(), 3);
    assert_eq!(
        clauses[0],
        Clause {
            head: Atom::new(
                "family.ancestor",
                vec![Term::Var("x".into()), Term::Const("Alice".into())]
            ),
            body: vec![Atom::new(
                "family.parent",
                vec![Term::Var("x".into()), Term::Const("Alice".into())]
            )],
        }
    );
    assert_eq!(clauses[1].to_string(), "raining.");
    assert_eq!(clauses[2].to_string(), "edge(Alice, Bob).");
    assert!(clauses[2].head.is_ground());
    assert_eq!(parse_program("  // nothing\n", &people()), Ok(Vec::new()));
}

#[test]
fn proves_ancestor_with_the_expected_steps() {
    let program = family();
    let query = parse_query("ancestor(Alice, Carol).", &people()).unwrap();
    let Outcome::Proved(derivation) = prove(&program, &query) else {
        panic!("ancestor(Alice, Carol) is derivable");
    };
    let expected = by_clause(
        &program,
        1,
        atom("ancestor", &["Alice", "Carol"]),
        vec![
            given(atom("parent", &["Alice", "Bob"])),
            by_clause(
                &program,
                0,
                atom("ancestor", &["Bob", "Carol"]),
                vec![given(atom("parent", &["Bob", "Carol"]))],
            ),
        ],
    );
    assert_eq!(derivation, expected);
    assert_eq!(
        derivation.to_string(),
        "\
ancestor(Alice, Carol)  [clause 1: ancestor(x, z) :- parent(x, y), ancestor(y, z).]
  parent(Alice, Bob)  [fact]
  ancestor(Bob, Carol)  [clause 0: ancestor(x, y) :- parent(x, y).]
    parent(Bob, Carol)  [fact]"
    );
    assert_eq!(
        derivation.to_json(),
        concat!(
            r#"{"atom":{"relation":"ancestor","args":["Alice","Carol"]},"by":"clause","clause_index":1,"#,
            r#""clause":"ancestor(x, z) :- parent(x, y), ancestor(y, z).","premises":["#,
            r#"{"atom":{"relation":"parent","args":["Alice","Bob"]},"by":"fact","clause_index":null,"clause":null,"premises":[]},"#,
            r#"{"atom":{"relation":"ancestor","args":["Bob","Carol"]},"by":"clause","clause_index":0,"#,
            r#""clause":"ancestor(x, y) :- parent(x, y).","premises":["#,
            r#"{"atom":{"relation":"parent","args":["Bob","Carol"]},"by":"fact","clause_index":null,"clause":null,"premises":[]}"#,
            r#"]}]}"#
        )
    );
}

#[test]
fn model_is_sorted_and_records_origins() {
    let model = evaluate(&family());
    assert_eq!(
        model.to_string(),
        "\
ancestor(Alice, Bob)  [clause 0: parent(Alice, Bob)]
ancestor(Alice, Carol)  [clause 1: parent(Alice, Bob), ancestor(Bob, Carol)]
ancestor(Bob, Carol)  [clause 0: parent(Bob, Carol)]
parent(Alice, Bob)  [fact]
parent(Bob, Carol)  [fact]"
    );
    assert_eq!(model.len(), 5);
    assert!(model.facts().windows(2).all(|w| w[0].atom < w[1].atom));
    let fact = model.get(&atom("ancestor", &["Alice", "Carol"])).unwrap();
    assert_eq!(
        fact.origin,
        Origin::Derived {
            clause: 1,
            premises: vec![3, 2]
        }
    );
    assert!(model.to_json().starts_with(
        r#"{"facts":[{"atom":{"relation":"ancestor","args":["Alice","Bob"]},"by":"clause","clause_index":0,"premises":[{"relation":"parent","args":["Alice","Bob"]}]},"#
    ));
}

#[test]
fn nothing_is_derived_from_nothing() {
    let query = parse_query("ancestor(Alice, Carol)", &people()).unwrap();
    let outcome = prove(&Program::default(), &query);
    let Outcome::NotDerived { model } = &outcome else {
        panic!("there is nothing to derive it from");
    };
    assert!(model.is_empty());
    assert_eq!(model.to_string(), "");
    assert_eq!(model.to_json(), r#"{"facts":[]}"#);
    assert_eq!(outcome.to_string(), "not derived");
    assert_eq!(
        outcome.to_json(),
        r#"{"outcome":"not_derived","model":{"facts":[]}}"#
    );
}

#[test]
fn the_converse_is_not_derived() {
    let query = parse_query("ancestor(Carol, Alice).", &people()).unwrap();
    let Outcome::NotDerived { model } = prove(&family(), &query) else {
        panic!("ancestor(Carol, Alice) does not follow");
    };
    assert_eq!(model.len(), 5);
    assert!(!model.contains(&query));
}

#[test]
fn recursion_terminates_on_cyclic_facts() {
    let mut program = family();
    program.facts.push(atom("parent", &["Carol", "Alice"]));
    let model = evaluate(&program);
    // Three parent facts, and every person is an ancestor of every person.
    assert_eq!(model.len(), 3 + 9);
    let goal = atom("ancestor", &["Alice", "Alice"]);
    let Outcome::Proved(derivation) = prove(&program, &goal) else {
        panic!("the cycle makes Alice her own ancestor");
    };
    assert_eq!(derivation.atom, goal);
    assert_eq!(derivation.premises.len(), 2);
}

#[test]
fn left_recursion_and_text_facts() {
    let names = constants(&["a", "b", "c", "d"]);
    let clauses = parse_program(
        "edge(a, b). edge(b, c). edge(c, d).
         path(x, y) :- edge(x, y).
         path(x, z) :- path(x, y), path(y, z).",
        &names,
    )
    .unwrap();
    let program = Program {
        clauses,
        facts: Vec::new(),
    };
    let model = evaluate(&program);
    assert_eq!(model.len(), 3 + 6);
    let edge = model.get(&atom("edge", &["a", "b"])).unwrap();
    assert_eq!(
        edge.origin,
        Origin::Derived {
            clause: 0,
            premises: Vec::new()
        }
    );
    let Outcome::Proved(derivation) = prove(&program, &atom("path", &["a", "d"])) else {
        panic!("path(a, d) is derivable");
    };
    assert!(matches!(
        derivation.by,
        Justification::Clause { index: 4, .. }
    ));
}

#[test]
fn given_facts_win_and_duplicates_collapse() {
    let mut program = family();
    program.facts.push(atom("ancestor", &["Alice", "Bob"]));
    program.facts.push(atom("parent", &["Alice", "Bob"]));
    let model = evaluate(&program);
    assert_eq!(model.len(), 5);
    let fact = model.get(&atom("ancestor", &["Alice", "Bob"])).unwrap();
    assert_eq!(fact.origin, Origin::Given);
}

#[test]
fn evaluation_ignores_what_is_not_ground() {
    let program = Program {
        clauses: vec![Clause {
            head: Atom::new("p", vec![Term::Var("x".into())]),
            body: vec![atom("q", &["a"])],
        }],
        facts: vec![
            atom("q", &["a"]),
            Atom::new("q", vec![Term::Var("y".into())]),
        ],
    };
    assert!(!program.clauses[0].is_range_restricted());
    assert_eq!(evaluate(&program).to_string(), "q(a)  [fact]");
}

#[test]
fn range_restriction_is_an_error() {
    let errors = parse_program(
        "ancestor(x, y) :- parent(x, y).\nancestor(x, w) :- parent(x, y).\nloose(v).",
        &people(),
    )
    .unwrap_err();
    assert_eq!(errors.len(), 2);
    assert_eq!(errors[0].kind, ParseErrorKind::RangeRestriction);
    assert_eq!((errors[0].line, errors[0].column), (2, 13));
    assert!(errors[0].message.contains("`w`"));
    assert_eq!(errors[1].kind, ParseErrorKind::RangeRestriction);
    assert_eq!((errors[1].line, errors[1].column), (3, 7));
}

#[test]
fn parse_errors_carry_positions() {
    let errors = parse_program(
        "ancestor(x, y) :- parent(x, y)\n  ancestor(x, z).\nok(Alice).\np(Alice) :- q(Alice), .\n",
        &people(),
    )
    .unwrap_err();
    assert_eq!(errors.len(), 2);
    assert_eq!(errors[0].kind, ParseErrorKind::Syntax);
    assert_eq!((errors[0].line, errors[0].column), (2, 3));
    assert_eq!(
        errors[0].to_string(),
        "2:3: expected `,` or `.`, found `ancestor`"
    );
    assert_eq!(errors[1].kind, ParseErrorKind::Syntax);
    assert_eq!((errors[1].line, errors[1].column), (4, 23));

    let errors = parse_program("p(Alice) :- q(Alice)", &people()).unwrap_err();
    assert_eq!((errors[0].line, errors[0].column), (1, 21));
    assert!(errors[0].message.contains("the end of the text"));

    let errors = parse_program("p(Alice) :- q(42).", &people()).unwrap_err();
    assert_eq!(errors[0].kind, ParseErrorKind::Syntax);
    assert_eq!((errors[0].line, errors[0].column), (1, 15));
}

#[test]
fn negation_and_function_symbols_are_unsupported() {
    for (text, column) in [
        ("p(x) :- q(x), not r(x).", 15),
        ("p(x) :- q(x), !r(x).", 15),
        ("p(x) :- q(x), \\+ r(x).", 15),
        ("p(x) :- q(f(x)).", 11),
    ] {
        let errors = parse_program(text, &people()).unwrap_err();
        assert_eq!(errors.len(), 1, "{text}");
        assert_eq!(errors[0].kind, ParseErrorKind::Unsupported, "{text}");
        assert_eq!((errors[0].line, errors[0].column), (1, column), "{text}");
    }
    // `not` alone is an ordinary relation name.
    assert!(parse_program("p(x) :- not(x).", &people()).is_ok());
}

#[test]
fn queries_that_are_not_runnable() {
    let people = people();
    assert_eq!(
        parse_query(" ancestor(Alice, Carol) ", &people),
        Ok(atom("ancestor", &["Alice", "Carol"]))
    );

    let error = parse_query("ancestor(Alice, who).", &people).unwrap_err();
    assert_eq!(error.kind, ParseErrorKind::QueryNotGround);
    assert_eq!((error.line, error.column), (1, 17));
    assert!(error.is_not_runnable());

    let clause = "ancestor(x, z) :- ancestor(x, y), ancestor(y, z).";
    let error = parse_query(clause, &people).unwrap_err();
    assert_eq!(error.kind, ParseErrorKind::QueryNotSingleAtom);
    assert_eq!((error.line, error.column), (1, 16));
    assert!(error.is_not_runnable());

    for text in [
        "parent(Alice, Bob), parent(Bob, Carol).",
        "parent(Alice, Bob).\nparent(Bob, Carol).",
    ] {
        let error = parse_query(text, &people).unwrap_err();
        assert_eq!(error.kind, ParseErrorKind::QueryNotSingleAtom, "{text}");
    }

    for text in ["", "ancestor(Alice, .", "ancestor(Alice, Carol) )"] {
        let error = parse_query(text, &people).unwrap_err();
        assert_eq!(error.kind, ParseErrorKind::Syntax, "{text}");
        assert!(!error.is_not_runnable());
    }
}

#[test]
fn output_is_byte_identical_across_runs() {
    let run = || {
        let constants = people();
        let mut program = Program {
            clauses: parse_program(ANCESTOR, &constants).unwrap(),
            facts: vec![
                atom("parent", &["Bob", "Carol"]),
                atom("parent", &["Carol", "Alice"]),
                atom("parent", &["Alice", "Bob"]),
            ],
        };
        let query = parse_query("ancestor(Carol, Carol).", &constants).unwrap();
        let proved = prove(&program, &query);
        program.facts.truncate(1);
        let open = prove(&program, &query);
        let model = evaluate(&program);
        [
            proved.to_string(),
            proved.to_json(),
            open.to_string(),
            open.to_json(),
            model.to_string(),
            model.to_json(),
        ]
    };
    let first = run();
    assert_eq!(first, run());
    assert!(first[0].starts_with("proved\nancestor(Carol, Carol)  [clause 1: "));
    assert!(first[2].starts_with("not derived\nancestor(Bob, Carol)  [clause 0: "));
}

#[test]
fn json_strings_are_escaped() {
    let model = evaluate(&Program {
        clauses: Vec::new(),
        facts: vec![atom("says", &["a \"b\"\\\n\u{1}"])],
    });
    assert_eq!(
        model.to_json(),
        r#"{"facts":[{"atom":{"relation":"says","args":["a \"b\"\\\n\u0001"]},"by":"fact","clause_index":null,"premises":[]}]}"#
    );
}
