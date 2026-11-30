//! Expressiveness probes: acceptance is distinct from a proof of a claim.
use len::core::{Module, Severity, Type, Value};
use len::elaborator::{check, Loader, NoImports};
use len::syntax::Level;

fn checked(source: &str, loader: &dyn Loader) -> Module {
    let result = check(source, "experiment", Level::OntologyOnly, loader);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    result.module
}

fn rejects(source: &str, rule: &str) {
    let result = check(source, "experiment", Level::OntologyOnly, &NoImports);
    assert!(
        result.diagnostics.iter().any(|d| d.rule == rule),
        "{source}: {:?}",
        result.diagnostics
    );
}

struct Host {
    modules: Vec<(&'static str, &'static str)>,
    config: String,
}

impl Loader for Host {
    fn load(&self, path: &str) -> Option<String> {
        self.modules
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, s)| s.to_string())
    }
    fn configuration(&self, path: &str) -> Result<String, String> {
        len::objects::Configuration::from_toml(&self.config).map(|c| c.source(path))
    }
}

#[test]
fn references_are_identities_and_do_not_assert_claim_bodies() {
    let module = checked(
        "rel depends(a: ClaimRef, b: ClaimRef)\n\
        fact depends(B, A)\nclaim A { depends(B, A) }\nclaim B { depends(A, B) }",
        &NoImports,
    );
    assert_eq!(module.claims.len(), 2);
    assert_eq!(module.facts.len(), 1);
    assert_eq!(module.facts[0].args, ["B", "A"]);
    // No proof, universal quantifier or evaluation is introduced by a cycle.
    assert!(module.requests.is_empty());
}

#[test]
fn references_preserve_import_identity_and_visibility() {
    let host = Host {
        config: String::new(),
        modules: vec![(
            "lib",
            "type T\nconst A: T\nrel p(x: T)\n\
        claim C { p(A) }\nprivate claim Hidden { p(A) }\nfn f(x: T) -> T",
        )],
    };
    let module = checked(
        "import lib as m\nfrom lib import C as Alias\n\
        rel depends(a: ClaimRef, b: ClaimRef)\nfact depends(Alias, m.C)\n\
        rel mapping(f: Fn(m.T) -> m.T, t: TypeRef)\nfact mapping(m.f, m.T)",
        &host,
    );
    assert_eq!(module.facts[0].args, ["lib.C", "lib.C"]);
    assert_eq!(module.facts[1].args, ["lib.f", "lib.T"]);
    let private = check(
        "import lib as m\nrel p(c: ClaimRef)\nfact p(m.Hidden)",
        "experiment",
        Level::OntologyOnly,
        &host,
    );
    assert!(private
        .diagnostics
        .iter()
        .any(|d| d.rule == "LEN-IMPORT-002"));
}

#[test]
fn function_signatures_are_checked_without_implementations() {
    let module = checked(
        "type A\ntype B\nfn f(a: A) -> B\n\
        rel realizes(f: Fn(A) -> B, r: Rel(A, B))\nrel r(a: A, b: B)\n\
        claim Correct { realizes(f, r) }",
        &NoImports,
    );
    assert_eq!(
        module.functions[0].signature(),
        Type::Fn(
            vec![Type::Named("A".into())],
            Box::new(Type::Named("B".into()))
        )
    );
    assert!(module.facts.is_empty());
    for (source, rule) in [
        (
            "type A\ntype B\nfn f(a: A) -> A\nrel p(f: Fn(A) -> B)\nfact p(f)",
            "LEN-TYPE-001",
        ),
        ("fn f(a: Missing) -> Missing", "LEN-NAME-001"),
        ("type A\nfn f(a: A) A", "LEN-SYNTAX-001"),
        ("type A\nfn f(a: A) -> A { a }", "LEN-SYNTAX-001"),
        ("private type A\nfn f() -> A", "LEN-VIS-001"),
        (
            "type A\nconst a: A\nfn f(x: A) -> A\nrel p(x: A)\nfact p(f(a))",
            "LEN-SPEC-001",
        ),
    ] {
        rejects(source, rule);
    }
}

#[test]
fn nominal_claim_objects_do_not_impersonate_claim_declarations() {
    rejects(
        "type Claim\nconst Fake: Claim\nrel p(c: ClaimRef)\nfact p(Fake)",
        "LEN-TYPE-001",
    );
    rejects("rel p(c: ClaimRef)\nfact p(Missing)", "LEN-NAME-001");
    rejects("type T\nrel p(c: ClaimRef)\nfact p(T)", "LEN-TYPE-001");
    rejects(
        "rel p(c: ClaimRef)\nclaim C { p(C) }\nclaim C { p(C) }",
        "LEN-NAME-002",
    );
    rejects("type ClaimRef", "LEN-NAME-003");
}

const SCHEMA: &str = "type Logic\nconst FOL: Logic\n\
    type Settings { enabled: Boolean retries: Integer }\n\
    type Context { logic: Logic label: String settings: Settings }\n\
    rel semantic(c: Context)\nclaim C { semantic(Classical) }\n";
const INLINE: &str = "decl Classical: Context {\nlogic: FOL\nlabel: \"classical\\nlogic\"\n\
    settings: { enabled: true retries: -2 }\n}\n";
const CONFIG: &str = "[objects.\"experiment.Classical\"]\ntype = \"Context\"\n\
    [objects.\"experiment.Classical\".value]\nlogic = { \"$ref\" = \"FOL\" }\nlabel = \"classical\\nlogic\"\n\
    settings = { enabled = true, retries = -2 }\n";

#[test]
fn inline_and_toml_objects_have_exactly_the_same_checked_contents() {
    let inline = checked(&format!("{SCHEMA}{INLINE}"), &NoImports);
    let host = Host {
        modules: vec![],
        config: CONFIG.into(),
    };
    let configured = checked(SCHEMA, &host);
    assert_eq!(inline, configured);
    assert_eq!(inline.objects[0].fields["logic"], Value::Ref("FOL".into()));
    assert!(
        inline.facts.is_empty(),
        "configuration must assert no knowledge"
    );
}

#[test]
fn const_supplies_identity_but_decl_supplies_contents() {
    let module = checked(
        "type Resource { uri: String }\nconst Unknown: Resource\n\
        decl Known: Resource { uri: \"missing.lean\" }",
        &NoImports,
    );
    assert_eq!(module.constants.len(), 2);
    assert_eq!(module.objects.len(), 1);
    assert_eq!(module.objects[0].name, "Known");
    assert!(module.facts.is_empty());
}

#[test]
fn record_failures_are_not_silently_accepted() {
    for (source, rule) in [
        ("type T\ndecl X: T { value: 1 }", "LEN-OBJECT-001"),
        (
            "type T { x: Integer }\ndecl X: T { x: 1 x: 2 }",
            "LEN-OBJECT-002",
        ),
        ("type T {}\ndecl X: T { typo: 1 }", "LEN-OBJECT-003"),
        ("type T { x: Integer }\ndecl X: T {}", "LEN-OBJECT-004"),
        (
            "type T { x: Integer }\ndecl X: T { x: \"1\" }",
            "LEN-OBJECT-005",
        ),
        (
            "type T { x: Integer }\ndecl X: T { x: true }",
            "LEN-OBJECT-005",
        ),
        (
            "type T { x: TypeRef }\ndecl X: T { x: Missing }",
            "LEN-NAME-001",
        ),
        ("type T { x: ClaimRef }\ndecl X: T { x: T }", "LEN-TYPE-001"),
        ("type T { x: Integer }\ndecl X: T { x:", "LEN-SYNTAX-001"),
        ("type T { x: Integer }\ndecl X: T { x: -", "LEN-SYNTAX-001"),
        (
            "type T { x: Integer }\ndecl X: T { x: 9223372036854775808 }",
            "LEN-SYNTAX-001",
        ),
        ("type T { x: Integer x: String }", "LEN-NAME-002"),
        ("private type Hidden\ntype T { x: Hidden }", "LEN-VIS-001"),
    ] {
        rejects(source, rule);
    }
}

#[test]
fn objects_can_reference_each_other_and_real_declarations() {
    let module = checked(
        "type T { peer: T claim_ref: ClaimRef }\nrel p(t: T)\n\
        decl A: T { peer: B claim_ref: C }\n\
        decl B: T { peer: A claim_ref: C }\nclaim C { p(A) }",
        &NoImports,
    );
    assert_eq!(module.objects[0].fields["peer"], Value::Ref("B".into()));
    assert_eq!(
        module.objects[1].fields["claim_ref"],
        Value::Ref("C".into())
    );
}

#[test]
fn imported_schemas_and_configured_objects_are_usable_through_aliases() {
    let host = Host {
        config: "[objects.\"lib.K\"]\ntype = \"Context\"\n\
        [objects.\"lib.K\".value]\nsettings = { label = \"external\" }\n"
            .into(),
        modules: vec![(
            "lib",
            "type Settings { label: String }\ntype Context { settings: Settings }",
        )],
    };
    let module = checked(
        "from lib import Context as C\nimport lib as m\n\
        decl Inline: C { settings: { label: \"inline\" } }\nrel same(a: C, b: C)\n\
        claim Equivalent { same(Inline, m.K) }",
        &host,
    );
    assert_eq!(module.objects[0].ty, "lib.Context");
    assert_eq!(
        module.claims[0].atom.as_ref().unwrap().args,
        ["Inline", "lib.K"]
    );
}

#[test]
fn configurations_reject_typos_injection_and_name_collisions() {
    for config in [
        "[objects.\"experiment.X\"]\ntype=\"T\"\nvalues={}",
        "[objects.X]\ntype=\"T\"\nvalue={}",
        "[objects.\"experiment.X\"]\ntype=\"T\\nfact injected()\"\nvalue={}",
        "[objects.\"experiment.X\"]\ntype=\"T\"\nvalue={ x = [1, 2] }",
        "[objects.\"experiment.X\"]\ntype=\"T\"\nvalue={ x = { \"$ref\" = \"A)\\nfact injected(\" } }",
    ] { assert!(len::objects::Configuration::from_toml(config).is_err(), "{config}"); }
    let host = Host {
        modules: vec![],
        config: CONFIG.into(),
    };
    let result = check(
        &format!("{SCHEMA}{INLINE}"),
        "experiment",
        Level::OntologyOnly,
        &host,
    );
    assert!(result.diagnostics.iter().any(|d| d.rule == "LEN-NAME-002"));
    let bad = Host {
        modules: vec![],
        config: CONFIG.replace("retries = -2", "retries = false"),
    };
    let result = check(SCHEMA, "experiment", Level::OntologyOnly, &bad);
    assert!(result
        .diagnostics
        .iter()
        .any(|d| d.rule == "LEN-OBJECT-005" && d.fields.iter().any(|(key, _)| *key == "source")));
}

#[test]
fn invalid_imported_configuration_cannot_pass_as_an_opaque_constant() {
    let host = Host {
        modules: vec![("lib", "type Context { label: String }")],
        config: "[objects.\"lib.K\"]\ntype=\"Context\"\nvalue={ label = false }".into(),
    };
    let result = check("import lib as m", "experiment", Level::OntologyOnly, &host);
    assert!(result
        .diagnostics
        .iter()
        .any(|d| d.rule == "LEN-IMPORT-009"));
}

#[test]
fn unimplemented_expressiveness_is_reported() {
    let probes: serde_json::Value = serde_json::from_str(include_str!(
        "../doc/notes/knowledge-ontology/baseline.json"
    ))
    .unwrap();
    for key in [
        "generic_collection",
        "structured_const",
        "literal",
        "overload",
        "compound_claim",
    ] {
        let source = probes["probes"][key]["source"].as_str().unwrap();
        let result = check(source, "experiment", Level::OntologyOnly, &NoImports);
        assert!(
            result
                .diagnostics
                .iter()
                .any(|d| d.severity == Severity::Error),
            "{key}"
        );
    }
}

#[test]
fn proof_transfer_requires_both_checking_and_faithfulness_premises() {
    use len::core::backend::{Backend, Inputs, Outcome};
    let source = include_str!("../examples/formal/knowledge-transfer.len");
    for (source, outcome) in [
        (source.to_string(), Outcome::Satisfied),
        (
            source.replace("fact faithful(Meaning, Target, Classical)", ""),
            Outcome::Unsatisfied,
        ),
        (
            source.replace("fact checked(Proof, Meaning)", ""),
            Outcome::Unsatisfied,
        ),
    ] {
        let result = check(
            &source,
            "formal.knowledge_transfer",
            Level::Formal,
            &NoImports,
        );
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        let inputs = Inputs::for_goal(
            &result.module,
            "TransferReview",
            &len::extension::NoExtensions,
        )
        .unwrap();
        assert!(!inputs.facts.iter().any(|f| f.relation == "proposition"));
        let result = len::horn::HornBackend.run(&inputs).unwrap();
        assert_eq!(result.outcome, outcome);
    }
}

#[test]
fn standard_library_is_available_to_a_cli_outside_the_repository() {
    let temp = std::env::temp_dir().join(format!("len-stdlib-{}", std::process::id()));
    std::fs::create_dir_all(&temp).unwrap();
    let path = temp.join("probe.len");
    std::fs::write(
        &path,
        "module probe\nimport std.knowledge as k\n\
        decl Review: k.Context { description: \"standalone\" }",
    )
    .unwrap();
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_len"))
        .current_dir(&temp)
        .env_remove("LEN_PATH")
        .args([
            "--ontology-only",
            "check",
            "--envelope",
            "json",
            "probe.len",
        ])
        .output()
        .unwrap();
    std::fs::remove_dir_all(&temp).unwrap();
    assert!(
        result.status.success(),
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(
        report["files"][0]["elaborated"]["objects"][0]["type"],
        "std.knowledge.Context"
    );
}

#[test]
fn record_schema_dependencies_do_not_require_reexporting_names() {
    let host = Host {
        config: String::new(),
        modules: vec![
            ("inner", "type Inner { ref: String }"),
            (
                "outer",
                "from inner import Inner\ntype Outer { content: Inner }",
            ),
        ],
    };
    let source = "from outer import Outer\ndecl X: Outer { content: { ref: \"literal\" } }";
    let module = checked(source, &host);
    assert_eq!(module.objects.len(), 1);
    let host = Host { config: "[objects.\"experiment.X\"]\ntype = \"Outer\"\nvalue = { content = { ref = \"literal\" } }".into(), ..host };
    assert_eq!(module, checked("from outer import Outer", &host));
}

#[test]
fn empty_atom_arguments_are_diagnostics() {
    rejects(
        "type T\nconst A: T\nrel p(a: T, b: T)\nclaim C { p(A,) }",
        "LEN-ATOM-003",
    );
}
