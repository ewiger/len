# Cross-context truth and evidence

## Semantic distinction

For a claim S, formalization yields a symbolic expression φ. A context C fixes its interpretation, and evidence E may inform a judgment. Write v_C(S; E) when context and evidence matter. Truth in a model, derivability from premises and evidential judgment are distinct; a proof is not automatically a calibrated confidence score.

## Continuous evidence square (established design)

v(S) = (S⁺, S⁻) ∈ [0,1]².

Positive and negative evidence are independent; neither is necessarily a probability and their sum need not equal one. The Boolean Belnap-Dunn/FDE values are corners:

| Value | Pair | Meaning |
|---|---|---|
| N | (0,0) | Neither supported nor refuted |
| T | (1,0) | Supported only |
| F | (0,1) | Refuted only |
| B | (1,1) | Both supported and refuted |

Knowledge order: a ≤ₖ b iff a⁺ ≤ b⁺ and a⁻ ≤ b⁻.
Truth order: a ≤ₜ b iff a⁺ ≤ b⁺ and a⁻ ≥ b⁻.

Knowledge increases from N toward B, truth from F toward T. Classical values are the two opposite corners T and F; they do not form a subalgebra under knowledge join.

## Proposed min/max algebra

| Operation | Positive | Negative |
|---|---|---|
| not a | a⁻ | a⁺ |
| a and b | min(a⁺,b⁺) | max(a⁻,b⁻) |
| a or b | max(a⁺,b⁺) | min(a⁻,b⁻) |
| knowledge join | max(a⁺,b⁺) | max(a⁻,b⁻) |
| knowledge meet | min(a⁺,b⁺) | min(a⁻,b⁻) |
| forall x P(x) | infₓ P⁺(x) | supₓ P⁻(x) |
| exists x P(x) | supₓ P⁺(x) | infₓ P⁻(x) |

Generic product over a lattice L: truth ordering uses the dual of L in the negative coordinate. Arbitrary quantification requires a complete lattice or appropriate bounds. Boolean, finite chains, rational intervals (finite evaluation, not generally complete), real unit interval are candidate carriers. Min/max is one proposed choice, not a uniquely determined evidence semantics.

Implication is unresolved: material implication `not A or B` does not retain all classical inference properties in FDE. Specify consequence/designated values, equality, quantifier domains and implication explicitly. Standard classical FOL usually assumes nonempty domains; Lean types can be empty.

Illustrative diagnostics: net support p−n, conflict min(p,n), ignorance 1−max(p,n). These discard information or impose a particular interpretation and are not probabilities. Keep the full pair.

## Evidence versus logic

Logical connectives compose statements. Knowledge join combines information states, but does not necessarily measure cumulative confidence from independent witnesses. A separate judgment policy should handle source quality, dependency, duplication, provenance and revision. Retraction may decrease the knowledge order; monotonic joins alone cannot express all revision.

## LEN ontology sketch

```len
type EvidenceValue
type UnitInterval
fn positive(v: EvidenceValue) -> UnitInterval
fn negative(v: EvidenceValue) -> UnitInterval
fn valuation(c: ClaimRef, ctx: Context) -> EvidenceValue
rel knowledge_leq(a: EvidenceValue,b: EvidenceValue) { form symbolic: a ⊑ b }
rel truth_leq(a: EvidenceValue,b: EvidenceValue) { form symbolic: a ≤ b }
rel supports(e: Evidence,c: ClaimRef)
rel refutes(e: Evidence,c: ClaimRef)
```

## Lean model

```lean
import Mathlib
structure Evidence (L : Type*) where
  pos : L
  neg : L
variable {L : Type*} [Lattice L]
def negE (a : Evidence L) : Evidence L := ⟨a.neg,a.pos⟩
def conjE (a b : Evidence L) : Evidence L := ⟨a.pos ⊓ b.pos,a.neg ⊔ b.neg⟩
def disjE (a b : Evidence L) : Evidence L := ⟨a.pos ⊔ b.pos,a.neg ⊓ b.neg⟩
def mergeE (a b : Evidence L) : Evidence L := ⟨a.pos ⊔ b.pos,a.neg ⊔ b.neg⟩
def consensusE (a b : Evidence L) : Evidence L := ⟨a.pos ⊓ b.pos,a.neg ⊓ b.neg⟩
```

Lean can prove properties of this object logic using its foundational logic. Never translate contradictory object-level evidence to both P and ¬P as Lean axioms. Instead represent positive and negative support as separate propositions or values. For non-decidable qualitative evidence use `Prop × Prop` and quantify over the respective support propositions.

Lean native FOL is appropriate for ordinary proofs; Mathlib `FirstOrder.Language`, `Term`, `Formula`, `Sentence`, `Theory`, `Structure` and realization support deep embedding and classical model theory. Its ordinary realization into Prop is not the graded semantics. Lean is constructive by default; use classical reasoning explicitly where required. None of its proof-search tactics is a terminating complete decision procedure for unrestricted FOL.
