# Cross-context truth

LEN as an ontology-driven language frontend with a logic-independent intermediate representation and multiple semantic backends.

The central idea: L0 defines an ontology; through `form`, that ontology becomes part of L1 syntax. The compiler owns structural representation, not the mathematical meaning of the resulting expressions. Semantic contexts select interpretations, premises, implementations and resolvers. A claim can retain its identity across contexts, proofs, computations and evidence revisions.

## Reading order

1. `01-architecture.md` - boundaries, keyword inventory and design decisions.
2. `02-ontology-and-forms.md` - syntax, forms, binding, reification and examples.
3. `03-cross-context-semantics.md` - FOL, bilattices, continuous evidence and judgments.
4. `04-backends-and-verification.md` - Lean, Rust, extension contracts and sorting example.
5. `05-ir-and-implementation.md` - IR, parser, resolver protocol and milestones.
6. `06-open-decisions.md` - unresolved semantics, risks and acceptance tests.

## Status and provenance

These notes compactify the conversation, not the current repository. The twelve-keyword inventory, extension mechanism, contextual scoping, distinction between interpretation and implementation, ontology-defined forms and continuous evidence square derive from the discussed design. Detailed grammar, data structures, backend interfaces and algebraic policies are proposals. The prior dialogue reported the `interprets` form example as recovered; this archive preserves it as reported, without independently verifying the earlier transcript. No code has been compiled or repository inspected for this packaging task.

## Review against the source

Reviewed on 2026-12-06 against the checkout at commit `44f9ec2` (LEN 0.2.0, 118 tests passing). These notes were written without the repository, and several of their sketches contradict decisions the code has since taken. The notes are kept as the record of the discussion. The decisions are in two proposals: [Universal L1: the ontology defines the syntax](../../proposals/LEN-0019/index.hmd) for forms, operators and goals, and [Cross-context truth: the evidence square](../../proposals/LEN-0020/index.hmd) for truth values, contexts and mappings. Where a note and a proposal disagree, the proposal wins.

| These notes say | The source and the proposals in force say |
|---|---|
| Twelve keywords, with no `rule` and no `query`; `claim` among the ontology keywords | Eight ontology keywords including `rule` and `query`, and `claim` at L1. Removing `rule` was tried and rejected in [the extensions proposal](../../proposals/LEN-0018/index.hmd), under "Alternatives considered" |
| The distinction between `const` and `decl` is unresolved | Resolved: `const` gives an identity without contents, `decl` supplies the contents of a typed object |
| `forall`, `exists`, `and`, `or`, `not`, `implies` arise from forms and are not reserved | They are reserved words with a fixed grammar. Universal L1 keeps that and gives each a declaration in `std.logic` |
| A form carries `{ precedence: 60 associativity: left }` | The block after a form's pattern is the row pattern of a scoped form. Universal L1 declares no precedence |
| Forms on `fn`; a `Formula` type; a `Binder` type | A form stands only on `rel` today. Universal L1 adds forms on functions and the type `Prop`; `Formula` is already a constant name in the examples. Declared binders stay an open question |
| `goal SortCorrect` on a line of its own | A goal has a name and a body: `goal Name { proposition }` |
| A flat `[bindings]` table that also binds a claim to a theorem | Bindings sit under `[modules."name".types]`, `.functions`, `.relations` and `.constants`. A claim is never implemented by an extension: it is translated, and its proof is listed under `[proofs]` |
| `std.syntax`, `std.formalization`, `std.logic.fol` and further library modules | The bundled library is `std.knowledge`, `std.knowledge.inquiry`, `std.knowledge.truth` and `std.resolution`. The reference types are compiler primitives |
| `assumes(ctx, claim)` admits a premise to a context | `std.resolution.assumes(resolver, claim)` is what a run reads. `std.knowledge.assumes(ctx, claim)` exists and is descriptive |
| A backend returns `Proved`, `Refuted`, `Evaluated`, `Executed` or `Unknown` | A run is `satisfied`, `unsatisfied` or `inconclusive`. A refutation is a satisfied goal for the negation. The truth proposal adds `evaluated` |
| Fourteen crates | One crate, `len-lang`, laid out as HQL is |
| Min and max over the pair, with implication, quantifiers and aggregation open | Adopted for `not`, `and` and `or`. The other three stay open in the truth proposal |
