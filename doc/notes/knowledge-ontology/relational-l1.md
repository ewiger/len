# Relational L1 experiment

The branch implements the central hypothesis in a finite, executable fragment:
**L0 supplies vocabulary; L1 composes, derives and requests relations.**
[LEN-0017](../../proposals/LEN-0017/index.hmd) specifies the new grammar and
runtime contract. This is a breaking replacement of the earlier L1 grammar.
The [L0 assessment](assessment.md) remains the historical measurement of the
preceding experiment; this report updates its rule, scope and execution gaps.

## Measured outcomes

| Experiment | Result | Evidence |
| --- | --- | --- |
| Named forms | Words such as `prove`, `verify`, `interpret`, `context` and `method` are ordinary names; forms can reorder parameters and use call notation | `old_domain_words_are_ordinary_vocabulary`, `forms_can_use_call_syntax_without_declaring_another_relation` |
| Scoped forms | Any positions can be fixed in a header; rows fill remaining typed arguments | `scope_binds_any_positions_and_only_fact_asserts` |
| Rules | Explicitly typed, positive clauses execute through the existing Horn engine; scoped forms also work in premises | `typed_rules_compute_closure_and_claims_do_not_supply_premises`, `scoped_rules_and_conjunctive_goals_execute` |
| Relational goals | Ground atoms, named ground claims and conjunctions resolve without specialized verbs | ancestry lifecycle and relational tests |
| Configured resolution | Typed resolver/method/adapter objects select execution; TOML and inline declarations yield identical inputs | `toml_and_inline_resolver_objects_produce_identical_inputs_and_results` |
| Native representations | Typed string contents reach the Horn parser as programs and queries | `native_program_and_query_are_consumed_as_typed_representation_contents` |
| Knowledge transfer | Both checking and faithfulness must be explicit selected premises; removing either prevents transfer | `tests/knowledge.rs` |
| Imports and visibility | Rules, forms, objects and claims retain identities through aliases; private forms remain unavailable | relational import/visibility tests |
| Lifecycle | Plan is read-only; apply records artifacts; unchanged runs stay cached; premise changes invalidate affected runs; edited/deleted records remain protected | `tests/lifecycle.rs` |

The implementation and assertions are in [tests/relational.rs](../../../tests/relational.rs),
[tests/lifecycle.rs](../../../tests/lifecycle.rs) and
[tests/knowledge.rs](../../../tests/knowledge.rs). The corpus includes negative
examples for obsolete syntax, unsafe variables, scoped argument types,
non-ground goals and declaration collisions. Positive snapshots cannot be
blessed while their source has errors.

## A complete runnable example

[contexts.len](../../../examples/formal/contexts.len) gives one vocabulary three
resolver configurations. `Family` selects facts and two typed ancestry rules;
`Bare` selects neither; `FamilyFol` requests an unavailable adapter. Planning
reports two Horn runs and one non-runnable request. Applying produces one
satisfied and one unsatisfied result, without asserting the claim body.

The standard library is compiled through ordinary imports and is bundled into
the binary. No project copies of `std` are required. To try the example in a
fresh directory, copy it to `formal/contexts.len`, run `len init`, then run
`len plan` and `len apply --yes`.

Native definitions and propositions now use `k.Representation` objects with
`language` and `source` fields, attached through `r.program` and `r.query`.
The migrated ancestry, layering, sorting and typestate examples preserve their
native expressions as data. Universal theorems, denials and Rust signatures
remain non-runnable with the installed ground Horn adapter. Merely accepting
their strings is not verification.

## Expressibility versus computation

The vocabulary can describe methods, proof validity, contextual truth,
translation or implementation guidance. This does not decide those claims or
execute the named methods. The current evaluator computes a finite positive
Horn fixed point over named objects. It cannot search for a new witness,
construct a program, decide arbitrary first-order propositions or establish
that an interpretation is faithful.

Scoped syntax only supplies arguments. It does not select a logic, install
premises, establish facts, execute a method or bind unknown output objects.
All row applications are type checked after matching. A scoped `fact` asserts
its rows; the same scope in a `goal` requests them. Nested and composite form
macros are explicitly rejected in this experiment.

Only `horn` / `derive` executes. Unknown adapter names are allowed as
configuration data and reported by planning. Native query mappings are
explicit author-supplied interpretations; successful native execution does
not independently prove their correspondence to the requested relation.

Results are goal records with evidence and provenance. They are not new LEN
facts or automatically constructed `Judgment` objects. Automatic judgment
construction and cross-goal result reuse remain separate runtime experiments.
No old `conclude` behavior silently assigns Boolean truth.

`decl` has a concrete role here: it supplies the resolver, method, adapter,
context and representation contents the runtime consumes. `const` provides
identity only and cannot substitute for those contents. Additional language
implementation hints can use user-defined schemas, but no consumer or special
grammar for them is claimed.

## Boundaries intentionally retained

- Claims still name one atom. Goals and rule premises support conjunction.
- Rule variables are explicit and must occur in a premise. No existential
  goals, unknown outputs, negation, function application or general quantifiers.
- Scoped forms have one row pattern and one scope level. No composite expansion
  or declaration-producing macro.
- The resolver's method, adapter and context are supplied by named object
  references. Arbitrary embedded records remain legal L0 data but are not
  interpreted as runtime object identities.
- No task dependency scheduler, remote process adapter, HMD code-cell loader,
  resource fetching, or empirical evidence weighing has been added.
- Goal records replace active claim-record generation. Historical records
  remain readable; they are not implicitly migrated or deleted.

## Validation

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo package --allow-dirty
```

Validation on 2026-11-30: 103 tests passed, including the corpus and lifecycle;
formatting and Clippy passed; the crate packaged and verified offline; the
strict MkDocs build passed. The README example was also checked, planned,
applied successfully and applied again with no changes in a fresh project.
No completeness or universal decidability claim follows from these finite
experiments.
