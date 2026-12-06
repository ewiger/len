# Open decisions and verification criteria

These are outstanding specification tasks, not settled design.

- Define exact `const`/`decl` distinction and structured declaration grammar.
- Specify form grammar, capture categories, scoped block expansion, precedence, associativity, imports and ambiguity diagnostics.
- Define binder hygiene, alpha-equivalence, reification typing and object/meta boundaries. A meta-level relation application must not accidentally assert its represented formula.
- Specify how relation applications denote compound formulas, how forms for functions differ, and whether reification is explicit or inferred.
- Define explicit goal/context/resolver associations; goal modes and success criteria; how context metadata is elaborated without circular semantic dependencies.
- Define admissibility of facts and assumed claims. Classical contradictory premises must not silently enter a proof context.
- Define truth-domain, implication, consequence/designated values, equality and quantifier semantics for continuous evidence logic. Do not conflate graded evidence with model truth.
- Specify evidence provenance, independent-source aggregation, retractions, revisions and cross-context translation. A proof can be transferred only under justified semantic correspondence.
- Decide whether LEN supports executable definitions itself later; initial proposal uses signatures and native extensions.
- Define type representation mappings, totality/partiality, resource limits, backend trust, proof certificates and semantic equivalence obligations.
- Define portable IR serialization, stable IDs, revision hashes, reproducibility and extension versioning. Avoid unrestricted procedural macros initially.

## Decisive tests

1. Add `possibly` through a relation and `form` without editing the compiler's logical operator enum or parser precedence table.
2. Parse three `interprets` forms into equivalent canonical applications.
3. Verify variable shadowing and alpha-equivalence in nested binders; reject unbound variables.
4. Interpret the same formula in classical and continuous evidence contexts without changing its IR.
5. Show both support and refutation without deriving unrelated propositions by explosion in the evidence context.
6. Distinguish asserted fact, assumed claim, proven claim, countermodel, failed search and backend error.
7. Run Rust sorting and prove its Lean model separately; do not claim implementation verification without correspondence evidence.
8. Change a context or premise set and invalidate only dependent judgments, preserving original claim identity.

## Compact design statement

L0 defines the vocabulary. L1 turns that vocabulary into a language. The typed IR preserves its structure. Semantic contexts assign meaning. Backends resolve goals. Knowledge retains the resulting witnesses and evidence across contexts and revisions.
