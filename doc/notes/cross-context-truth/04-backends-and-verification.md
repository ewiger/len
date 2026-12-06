# Formalization, computation and extensions

## Meta-ontology

```len
module std.formalization
import std.syntax
type Context
type Logic
type Interpretation
type Implementation
type Resolver
type Witness
rel uses_logic(c: Context,l: Logic) { form statement: c uses logic l }
rel interprets(i: Interpretation,c: ClaimRef,ctx: Context) {
    form statement: i interprets c in ctx
    form imperative: interpret c as i in ctx
    form scoped: interpret(ctx) { c as i }
}
rel implements(i: Implementation,f: FunctionRef,ctx: Context) {
    form statement: i implements f in ctx
    form imperative: implement f as i in ctx
    form scoped: implement(ctx) { f as i }
}
rel assumes(ctx: Context,c: ClaimRef) { form statement: ctx assumes c }
rel establishes(w: Witness,c: ClaimRef) { form statement: w establishes c }
```

Interpretation assigns mathematical meaning; implementation provides executable realization. Signature matching does not establish semantic equivalence. Context admits premises explicitly, not all imported claims. A goal requests resolution; proof failure is not falsity.

## Sorting: all twelve keywords

```len
module algorithms.sorting
import std.logic.fol
import std.logic.quantification
import std.formalization
type Number
type Seq
const empty: Seq
fn sort(input: Seq) -> Seq
rel sorted(s: Seq) { form textual: s is sorted }
rel permutation(a: Seq,b: Seq) { form textual: a is permutation of b }
private rel internal_check(s: Seq)
fact sorted(empty)
claim SortCorrect {
    forall input: Seq {
        sort(input) is sorted and sort(input) is permutation of input
    }
}
decl Verification: Context
decl ClassicalFOL: Logic
fact Verification uses logic ClassicalFOL
goal SortCorrect
```

Goal-to-context association remains to be specified.

```lean
import Mathlib
namespace Sorting
abbrev Seq := List Nat
def sorted (xs : Seq) : Prop := xs.Pairwise (· ≤ ·)
def permutation (xs ys : Seq) : Prop := xs.Perm ys
def sort (xs : Seq) : Seq := xs.mergeSort
-- Proof obligation: ∀ input, sorted (sort input) ∧ permutation (sort input) input
end Sorting
```

```rust
pub type Seq = Vec<u64>;
pub fn sort(mut input: Seq) -> Seq { input.sort(); input }
pub fn sorted(input: &[u64]) -> bool { input.windows(2).all(|w| w[0] <= w[1]) }
```

The Lean proof obligation concerns the Lean realization, not the Rust implementation. Nat vs u64 and owned vs borrowed sequences require explicit representation/adapter contracts. Verification ladder: implementation existence → signature conformance → execution → property tests → proof of model → verified correspondence to executable implementation. Each produces distinct evidence.

## Extension layout

```text
sorting/
  sorting.len
  .len/config.toml
  extensions/lean/extension.toml
  extensions/lean/lakefile.toml
  extensions/lean/Sorting.lean
  extensions/rust/extension.toml
  extensions/rust/Cargo.toml
  extensions/rust/src/lib.rs
```

Proposed manifest refinement:

```toml
[extension]
name = "sorting-lean"
backend = "lean"
sources = ["Sorting.lean"]
[bindings]
"algorithms.sorting.Seq" = "Sorting.Seq"
"algorithms.sorting.sort" = "Sorting.sort"
"algorithms.sorting.sorted" = "Sorting.sorted"
"algorithms.sorting.permutation" = "Sorting.permutation"
"algorithms.sorting.SortCorrect" = "Sorting.sort_correct"
```

The final symbol is illustrative and requires an actual theorem. Rust manifest similarly maps symbols to `crate::Seq`, `crate::sort`, `crate::sorted`. Project allowlist:

```toml
[extensions]
sorting-lean = { path = "extensions/lean" }
sorting-rust = { path = "extensions/rust" }
```

Ontology selects capabilities via `std.resolution.uses`:

```len
rel uses(r: Resolver,e: Extension) { form statement: r uses e }
decl LeanResolver: Resolver
decl LeanExtension: Extension
fact LeanResolver uses LeanExtension
```

Configuration grants availability; ontology selects usage. Resolver mediates Rust↔Lean requests initially instead of direct native calls. Persistent backend processes can amortize startup. Track context, premises, dependencies, backend version, evidence and witness identity.

## Cross-context example

```len
type System
const platform: System
rel secure(s: System)
claim PlatformSecure { secure(platform) }
decl Classical: Context
decl Evidential: Context
decl ClassicalInterpretation: Interpretation
decl EvidenceInterpretation: Interpretation
fact interpret PlatformSecure as ClassicalInterpretation in Classical
fact interpret PlatformSecure as EvidenceInterpretation in Evidential
goal PlatformSecure
```

Classical resolution may produce a proof or countermodel; evidential resolution might produce (0.8,0.3). These are distinct context-specific results, not automatically interchangeable.
