# Relational L1 experiment

The branch implements the central hypothesis in an executable fragment:
**L0 supplies vocabulary, facts, rules and queries; L1 puts propositions
over it up for judgment and requests them; extensions implement the
vocabulary natively.**
[LEN-0017](../../proposals/LEN-0017/index.hmd) specifies forms, scopes, goals
and configured resolution.
[LEN-0018](../../proposals/LEN-0018/index.hmd) introduces compound
propositions, keeps `rule` as an ontology-level declaration that a resolver
selects, adds queries at L0, and adds extensions with a Lean backend. Both are breaking
replacements of the earlier L1 grammar. The [L0 assessment](assessment.md)
remains the historical measurement of the preceding experiment.

2026-11-30: an earlier draft of LEN-0018 removed `rule` and wrote a rule as a
claim that a resolver assumes, with `claim` at L0. The proposal as it stands
restores `rule`, adds `query` and `?-`, and moves `claim` to L1. This note
describes the language after that change.

## Keywords

| Level | Keywords |
| --- | --- |
| L0 ontology | `type`, `rel`, `fn`, `const`, `decl`, `fact`, `rule`, `query` (shorthand `?-`) |
| L1 mechanisms | `form`, `claim`, `goal` |
| Modules | `module`, `import` (`from`, `as`, `except`), `private`; `internal` reserved as in HQL |
| Proposition syntax | `and`, `or`, `not`, `implies`, `forall`, `exists` |

Every keyword of the earlier grammar (`formal`, `define`, `context`,
`method`, `evidence`, `model`, `policy`, `card`, `implement`, `interpret`,
`prove`, `disprove`, `evaluate`, `justify`, `conclude`, `needs`, `assume`)
is an ordinary name now. `rule` and `query` are keywords of L0, each with a
new body: a rule is one compound proposition, and a query is a conjunction
of atoms. Context-specific `use` was never reintroduced.

## Measured outcomes

| Experiment | Result | Evidence |
| --- | --- | --- |
| Named forms | Words such as `prove`, `verify`, `interpret`, `context` and `method` are ordinary names; forms can reorder parameters and use call notation | `old_domain_words_are_ordinary_vocabulary`, `forms_can_use_call_syntax_without_declaring_another_relation` |
| Scoped forms | Any positions can be fixed in a header; rows fill remaining typed arguments | `scope_binds_any_positions_and_only_fact_asserts` |
| Compound claims | Connectives, quantifiers and function application are typed; precedence is `not`, `and`, `or`, `implies`; parameters close universally | `compound_claims_are_typed_and_horn_reads_only_clauses`, `functions_apply_inside_propositions_only` |
| Rules | A rule is declared with its own identity (`RuleRef`) and applied by no resolver that does not select it with `uses_rule`; a claim is a premise only of a resolver that assumes it; one `horn` cannot read is not runnable | `a_rule_is_declared_with_its_own_identity`, `a_resolver_applies_the_rules_it_selects_and_no_others`, `a_claim_a_resolver_assumes_is_still_a_premise` |
| Queries | A query at L0 is answered from the facts and rules in scope, imported ones included, with no resolver; it is not a judgment and leaves no record | `a_query_applies_the_rules_in_scope_at_the_ontology_level`, `a_query_sees_imported_facts_and_public_rules`, `a_query_is_a_question_and_not_a_judgment` |
| Levels | An ontology-only run accepts a rule and reports `claim` and `goal` as `LEN-L0-001` | `l0_accepts_notation_but_gates_operational_mechanisms` |
| Goals over claims | A claim's name stands for its proposition, so `not C` requests a refutation | `goals_compose_claims_as_propositions` |
| Configured resolution | Typed resolver/backend objects select execution; TOML and inline declarations yield identical inputs | `toml_and_inline_resolver_objects_produce_identical_inputs_and_results` |
| Extension allow-list | An extension named in the ontology but not in `.len/config.toml` is never read | `opaque_resolvers_and_unconfigured_extensions_do_not_execute`, `an_extension_the_project_does_not_allow_is_never_read` |
| Bindings | An unbound symbol makes a goal not runnable, naming the symbol; a binding to a missing declaration is an error of `len extensions` | `a_missing_binding_makes_a_goal_not_runnable`, `len_extensions_lists_bindings_and_rejects_ones_the_module_lacks` |
| Lean | Three interval goals translate, are proved by Lean with no axioms, are cached, and rerun when a proof changes; a rejected proof is unsatisfied; `sorry` is inconclusive | `claims_are_translated_proved_cached_and_rechecked_when_a_proof_changes` |
| Horn extensions | Extension programs supply clauses, and bindings rename relations to native predicates | `selected_rules_and_extension_programs_derive_the_goal` |
| Knowledge transfer | Both checking and faithfulness must be explicit selected premises | `tests/knowledge.rs` |
| Documentation | `///` above a declaration documents it; `len check` and `len extensions` show it | `doc_comments_attach_to_the_declaration_below` |
| Lifecycle | Plan is read-only; apply records artifacts; unchanged runs stay cached; premise changes invalidate affected runs | `tests/lifecycle.rs` |

## A complete runnable example

[interval.len](../../../examples/mathematics/interval.len) declares intervals
and three claims, and says nothing about implementation.
[investigation.len](../../../examples/mathematics/investigation.len) composes
it with a `lean` backend, a context and the `intervals` extension.
[The extension](../../../examples/extensions/intervals/extension.toml) binds
seven declarations to Lean and supplies three proofs. Planning lists three
Lean runs. Applying proves `SubsetPreservesMembership`, refutes
`OverlappingIntervals` by proving its negation, and proves `BoundsOrdered`,
which applies the functions `lower` and `upper`. None of the claims is
implemented in the extension: each is translated through the bindings.

```text
$ len extensions
intervals  0.1.0  backend lean  extensions/intervals
  mathematics.interval: 7 of 7 declarations bound
    relation  contains    Intervals.contains
                          // A point lies within the interval, bounds included.
```

[contexts.len](../../../examples/formal/contexts.len) is the Horn example.
`Family` selects two ancestry rules and the parent facts, `Bare`
selects nothing, and `FamilyFol` names a backend this build lacks. Planning
reports two Horn runs and one non-runnable request.

## Expressibility versus computation

The vocabulary can describe methods, proof validity, contextual truth or
implementation. That does not decide those claims. `horn` computes a finite
positive Horn fixed point. `lean` checks a supplied proof and finds none
itself. A proof establishes the proposition under the extension's
definitions; whether those definitions are faithful to the ontology is a
separate claim, which LEN can state and does not check.

Results are goal records with artifacts and provenance. A Lean artifact is
the generated theorem with Lean's version and its axiom report. Records are
not new facts and not `Judgment` objects.

## Evolution III backlog

| Item | State |
| --- | --- |
| Remove `formal` | done |
| Review legacy keywords | done: the keyword table above |
| Module signature | done in part: `len extensions` lists a module's public declarations with kind and docs; a separate signature export is open |
| Extension manifest | done: `extension.toml` |
| Extension discovery | done in part: local directories allowed by `.len/config.toml`; registries and versions open |
| Function binding | done for Lean (translation); Rust invocation open, it needs value terms |
| Relation binding | done for Lean and Horn |
| Lean extension | done |
| Compound claims | done |
| Goal resolution | done: typed propositions submitted to the selected backend |
| Context selection | done in part: several resolvers can use different extensions for one module; comparing their results is open |
| Composition configuration | decided: a composition is an ordinary LEN module; no separate file format yet |
| Documentation comments | done: `///`, as in HQL |
| Introspection | done for the CLI (`len extensions`); LSP open |
| Truth interoperability | done in part: axioms and `sorry` are recorded; truth-value mapping open |
| Knowledge feedback | open: records are not yet judgments |
| Relational forms | done in part (LEN-0017); composite forms open |

## Boundaries intentionally retained

- A claim names one proposition. Facts are atoms over names; asserting a
  function application needs term equality, which LEN does not have.
- There are no literals in propositions, and no output-bearing goals.
- A scoped form has one row pattern and one scope level.
- An extension is a local directory. No package registry, version
  requirement or lock exists yet.
- No Rust backend: it would load a cdylib as HQL's packages do.

## Validation

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Validation on 2026-11-30: 110 tests passed, including the corpus, the
lifecycle and the Lean runs against Lean 4.36.0; formatting and Clippy
passed. The README example was checked, planned, applied and planned again
with no changes in a fresh project. No completeness or decidability claim
follows from these finite experiments.
