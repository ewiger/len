# Goals, truth and knowledge feedback

A fact asserts an atom; a claim names a proposition for investigation; a goal requests an outcome. The same expression can be used with different intentions. A relation called proves or interprets is not automatically an instruction to invoke a tool.

```len
goal VerifyProof { Proof establishes Correctness in Lean }
goal FindProof(p: Witness) { p establishes Correctness in Lean }
```

Reviewed 2026-12-06: neither line is current syntax. `establishes` takes an interpretation, not a claim, and has no form; a goal with parameters is `LEN-SYNTAX-001`. Second example is an exploratory output-bearing goal, distinct from proving an existential proposition. Ground checking, searching for bindings, generating artifacts, proof discovery and checking are different tasks. A generic goal should eventually support them without a separate grammar verb for each. The runtime needs explicit resolver selection, capabilities, inputs, outputs, failure semantics and provenance.

## Witnesses

A witness is an object, not necessarily a truth value. Candidate witness, checked witness, proof of negation, invalid witness, empirical evidence and unresolved search are distinct. A proof may establish a native interpretation without showing its faithfulness to the intended claim. A policy may license transfer only given both checking and faithfulness as premises. The policy does not prove either premise.

Formal sketch: w ⊩_C P. For a context transformation T and witness transformation F, investigate conditions under which w ⊩_C P implies F(w) ⊩_D T(P). Not all transformations preserve truth, information or derivability. Institution theory offers a relevant model of signatures, sentences, models and satisfaction, but does not automatically solve this problem.

## Cross-context truth

Truth interoperability is a central purpose, not incidental configuration. Native Boolean results, constructive proof terms, Prolog failure, empirical support and four-valued information states are not equivalent. A compiler success establishes compilation, not universal correctness. Failed proof search is not falsity. Separate semantic truth, derivability, verification, evidence, confidence and consistency.

```len
type TruthDomain
type TruthValue
type TruthMapping
rel belongs(v: TruthValue, d: TruthDomain)
rel maps_truth(m: TruthMapping, source: TruthValue, target: TruthValue)
rel preserves_truth(m: TruthMapping)
rel preserves_entailment(m: TruthMapping)
rel preserves_information(m: TruthMapping)
```

Reviewed 2026-12-06: this vocabulary is bundled as [std.knowledge.truth](../../../lib/std/knowledge/truth.len), with differences: each `preserves_*` relation takes the claim it is assumed under, a mapping has `mapping_source`, `mapping_target` and `mapping_fragment`, and a context is given its domain with `truth_domain`. It is descriptive: no backend reads it yet.

Mappings may be partial, lossy, directional, assumption-dependent or applicable only to a fragment. Belnap states capture support/opposition, not evidence strength; the earlier continuous pair v(S)=(S+,S-) in [0,1]^2 is another research direction, not a universal algebra (reviewed 2026-12-06: the cross-context truth proposal adopts the pair as LEN's built-in family of truth domains, with the four Belnap values as its corners). Do not equate `truth: witnessed` with semantic truth.

Knowledge feedback: results should eventually produce typed judgments, witnesses and evidence with provenance and revision. Do not promote records automatically to facts. HMD supplies explanation and storage; HQL queries reports. Plan/apply and input digests should preserve reproducibility. Goal dependencies and reuse of prior results remain a separate operational question.
