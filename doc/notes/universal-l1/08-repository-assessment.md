# Repository assessment — 2026-12-06

## Evidence and limitations

Reviewed 2026-12-06. The first version of this assessment was written from raw files fetched from GitHub, without a commit hash and without running anything. It has been checked again on a full checkout at commit `44f9ec2`, the merge after the 0.2.0 release (`9e8c5e9`). `cargo test` passes 118 tests in 9 suites with Lean 4.36.0 on the path. The comparison below holds for that commit; two rows were corrected.

Sources:

- [Cargo.toml](../../../Cargo.toml): the crate `len-lang` 0.2.0
- [README.md](../../../README.md): architecture and extension manifest
- [the relational L1 assessment](../knowledge-ontology/relational-l1.md): migration and measured experiments
- [src/lean/mod.rs](../../../src/lean/mod.rs): structural translation and the generated theorem
- [std.resolution](../../../lib/std/resolution.len): resolver schema and relations
- [the extensions proposal](../../proposals/LEN-0018/index.hmd): the contract in force

## Comparison

| Universal L1 objective | Accessible state | Remaining boundary |
|---|---|---|
| Remove formal and domain-specific grammar | Done | No need to reintroduce embedding |
| Knowledge ontology, typed config/decl | Done | Record projection, general values |
| Named relation forms | Done for relations, word and symbol patterns alike | Forms on functions, compound expansions |
| Scoped relational specialization | Done, one header/row pattern and one level | Nested scopes, refinement, hygiene |
| Compound claims | Done; functions, quantifiers, connectives | General term values, equality, contextual operators |
| Generic goals | Done for proposition requests | Output-bearing goals and artifact generation |
| Resolver selection | Done via std.resolution and config allow-list | Comparing results, dependency scheduling |
| Module extension bindings | Done for Lean and Horn | Full standalone signature export, package distribution |
| Lean proofs | Done for supplied proof or default tactic | General proof search, richer translation, faithfulness |
| Rust callable extensions | Not built | Typed value transport, registration, invocation |
| Context truth interoperability | Partial; native outcomes and axioms recorded, and `std.knowledge.truth` declares domains and mappings that nothing reads | Truth values a backend computes, mappings a resolver applies |
| Knowledge feedback | Records and artifacts exist | Typed judgments, controlled fact reuse |
| Documentation | /// attached to declarations, CLI coverage | LSP and effective routing discoverability |
| Terraform-like orchestration | Plan/apply and stale records implemented | Cross-goal dependency graph and output reuse |

The relational L1 assessment reports 110 passing tests on 2026-11-30. On 2026-12-06 the suite at `44f9ec2` passes 118, including the Lean runs.

## What the actual code establishes

`src/lean/mod.rs` translates typed `Prop` and `Term` variants, maps symbols through selected extension bindings, adds facts/rules/assumed claims as hypotheses, and generates a theorem with imports and a supplied tactic body. It appends an axiom-report command. This is the concrete reverse-binding mechanism discussed earlier. The translator is not a general language interpreter. The logical connectives are hardcoded AST cases rather than ordinary user-defined ontology relations. Named types need bindings; Integer, Boolean and String have direct native translations. A missing binding is reported.

`std.resolution` defines Backend, Extension and Resolver as records and handles, resolves_with, premises, uses_rule, assumes and uses as relations. The explicit route takes precedence over default relation-based routing. This realizes control through composition in LEN rather than a separate investigation format. Project configuration authorizes extensions; the ontology selects them. The module signature is not itself tied to Lean.

## Beyond the original proposal

The implementation has made several concrete decisions beyond the discussion: rule is a first-class L0 declaration with RuleRef; query and ?- execute at L0; all claims are L1, including atomic claims. The generic resolver is a typed L0 object. Goals can request a negated claim, and plan/apply records inputs and artifacts. Documentation uses /// rather than the proposed #/## convention. The current examples reportedly prove two interval claims and refute overlap via a checked proof of its negation. This is not proof by failure.

## What is not yet universal

Universal syntax has only atomic forms and one-level scopes. Universal goal resolution is presently restricted to supported backends and proposition requests, not general output generation or native function invocation. Universal semantics across contexts is not established by having a common AST. Cross-context truth mapping remains open; records do not yet become typed epistemic judgments. The architecture is therefore ahead of the early Universal L1 design in execution, but still short of its full semantic and reflective ambition.
