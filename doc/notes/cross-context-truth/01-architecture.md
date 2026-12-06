# Architecture and boundaries

## Design trajectory

The discussion began with first-order logic in Lean: shallow embedding into `Prop` versus deep embedding into explicit syntax and models. The continuous evidence square required a broader semantics than classical FOL. LEN consequently emerged as a frontend, rather than a theorem prover or a wrapper around Lean. A further correction was decisive: logical operators themselves originate in an ontology and become syntax at L1 through `form`.

## Layers

| Layer | Responsibility |
|---|---|
| L0 | Ontological categories, typed signatures, constants, declarations, assertions, claims |
| L1 | Ontology-defined surface grammar, compound expressions, binding and goals |
| IR | Canonical resolved symbols, typed applications, bindings, claim identities |
| Semantic context | Logic, interpretation, premises, implementation and resolver selection |
| Backend | Evaluation, execution, proof search, proof checking, model/counterexample search |
| Knowledge lifecycle | Evidence, witnesses, judgments, provenance and revision |

L1 is formalization syntax, not the compute runtime. Logic selection and backend selection are independent. Lean can realize classical, constructive, paraconsistent or graded semantics; Rust can evaluate computable fragments of the same systems. A backend may support several resolution capabilities.

## Twelve core keywords

| Keyword | Role |
|---|---|
| `module` | Namespace |
| `import` | Dependency and visibility |
| `private` | Restrict visibility |
| `type` | Ontological category |
| `rel` | Typed relationship without fixed Boolean codomain |
| `fn` | Typed mapping, not necessarily executable |
| `const` | Named element |
| `decl` | Named entity, potentially structured (precise distinction from const unresolved) |
| `claim` | Identifiable statement requiring justification |
| `fact` | Assertion, not necessarily objective truth or universal premise |
| `form` | Ontology-defined syntactic representation |
| `goal` | Resolution request |

No `rule` keyword: an assumed claim is a rule/premise in a selected context. `forall`, `exists`, `and`, `or`, `not`, `implies`, `interpret`, `implement` are intended to arise from forms, not reserved logical keywords. This is a design direction, not a claim about current implementation.

## Independence

A relation `mortal(Person)` can lower to `Person → Prop`, `Person → Evidence Bool`, or `Person → Evidence UnitInterval`. Its ontological signature is stable; its semantic codomain depends on context. An IR must preserve structural meaning without silently choosing classical implication, explosion, excluded middle, closed-world assumptions or evidence aggregation.

Claim ≠ formula ≠ valuation ≠ proof. One claim may have multiple formalizations; an identical formula can have different interpretations. Claims should have stable identities and separate revisions, not just formula hashes.

LEN is not unrestrictedly logic-neutral: generic applications and binders impose a structural vocabulary. Additional logics may need further structural primitives. The test is whether new logical operators can be introduced through ontologies without compiler changes.
