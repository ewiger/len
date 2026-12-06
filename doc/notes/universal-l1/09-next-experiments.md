# Next experiments and acceptance criteria

Prioritize missing capabilities, not more domain keywords. These are recommendations derived from the discussion and repository comparison, not finalized decisions.

Reviewed 2026-12-06: where each experiment is now decided.

| Experiment | Carried by |
|---|---|
| A. Native Rust value execution | the open question on Rust in [the extensions proposal](../../proposals/LEN-0018/index.hmd) and [the Rust backend issue](../../issues/0018-a-rust-backend.hmd) |
| B. Universal forms beyond single atoms | [Universal L1](../../proposals/LEN-0019/index.hmd) |
| C. Output-bearing goals | [Universal L1](../../proposals/LEN-0019/index.hmd) |
| D. Cross-context results | [Cross-context truth](../../proposals/LEN-0020/index.hmd) |
| E. Human control and discoverability | not yet in a proposal |
| F. Reflective knowledge and data model | not yet in a proposal, except decimal values, which the truth proposal needs |

## A. Native Rust value execution

Use one small module with scalar/record values. Export checked signatures, register Rust functions and ground predicates, validate argument/result types, reject missing/ambiguous bindings, and distinguish failure from refutation. Demonstrate a returned value in a later expression. Avoid designing general ABI/package infrastructure first; follow HQL's established approach where applicable. Add native code authorization/versioning before unrestricted dynamic loading.

## B. Universal forms beyond single atoms

Test composite forms expanding to multiple typed relations and nested argument-binding scopes. Specify variable hygiene, deterministic expansion, collision handling, explicit assertion/goal boundaries and diagnostics. Compare expanded AST with canonical syntax. No special interpret/prove/verify keyword should be necessary. Clarify whether logical connectives are fixed grammar, context-dependent semantic operators or user-defined syntax over a core; do not silently conflate these.

## C. Output-bearing goals

Separate checking an existing witness from requesting a witness or artifact. Support typed unknowns and output bindings, distinguish existential proof from computational construction, and make dependencies and reuse explicit. Example: request a witness of a claim, then verify that witness in a second goal. No automatic fact insertion.

## D. Cross-context results

Use the same ontology with two legitimate realizations and a proposition whose outcomes differ. Retain native interpretation, assumptions, proof/evidence, backend version and artifact. Introduce typed judgments from records only via explicit validated conversion. Investigate mappings preserving truth, falsity, entailment or information; do not force a common Boolean or confidence score. Test a failed proof, valid refutation, unsupported binding and infrastructure failure as distinct states.

## E. Human control and discoverability

Expose module signature and binding coverage; show exact provider, resolver, context, native symbol and source location for each goal/declaration. Add LSP support when available. Keep documentation informational. Preserve project authorization separate from composition selection; ambiguous providers must error. A separate composition file is unnecessary until real use cases demonstrate it.

## F. Reflective knowledge and data model

Investigate unified declaration references, record-to-relation projection, typed collection values and literal terms as needed by experiments. Preserve distinction between structural check and semantic proof. Integrate HMD card/resource provenance and HQL querying without building another storage/query language. Treat faithfulness claims, proof transfer and model adequacy as meaningful examples rather than ancestry or trivial transitivity.

## Minimal completion criteria for the next milestone

- One Rust extension provides callable functions and predicate decisions without a foreign-language block in LEN.
- One Lean module realization answers a newly composed claim via the existing translation path.
- One composite/scoped form demonstrates knowledge vocabulary used as syntax without implicit assertion.
- One output-producing goal feeds a subsequent investigation with typed identity and provenance.
- One cross-context comparison produces explicitly distinguished results, not an unjustified shared truth value.
- Every extension and goal route is discoverable, and the implementation report distinguishes tested behavior from proposed capability.
