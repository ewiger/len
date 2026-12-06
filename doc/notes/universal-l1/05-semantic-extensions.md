# Evolution III: semantic extensions

The decisive HQL analogy: functions have signatures in HQL; native Rust implementations live in extensions, rather than embedded Rust grammar. Reference: https://hql-lang.org/draft/book/33-packages-and-extensions/ . LEN should generalize from one function to module-wide realization. Modules already contain the interface; no trait/theory/interface container is necessary. Multiple extensions may realize the same canonical declarations, with contexts/resolvers selecting them.

Binding is engineering, not semantic equivalence. Lean Nat, Rust u64, Python int have different domains. A binding map can be ordinary configuration or a typed object. Native code stays in native files. No universal foreign-language parser. Coverage and faithfulness are distinct.

## Interval example

```len
module mathematics.interval
type Number
type Interval
fn lower(i: Interval) -> Number
fn upper(i: Interval) -> Number
rel contains(i: Interval, x: Number)
rel subset(a: Interval, b: Interval)
claim SubsetPreservesMembership {
    forall a, b: Interval, x: Number {
        subset(a,b) and contains(a,x) implies contains(b,x)
    }
}
```

```lean
namespace Intervals
abbrev Number := Nat
structure Interval where
  lower : Number
  upper : Number
def contains (i : Interval) (x : Number) : Prop :=
  i.lower ≤ x ∧ x ≤ i.upper
def subset (a b : Interval) : Prop :=
  b.lower ≤ a.lower ∧ a.upper ≤ b.upper
end Intervals
```

Manifest sketch, aligned with current documented layout:

```toml
[extension]
name = "intervals"
version = "0.1.0"
backend = "lean"
sources = ["Intervals.lean"]
[modules."mathematics.interval".types]
Number = "Intervals.Number"
Interval = "Intervals.Interval"
[modules."mathematics.interval".functions]
lower = "Intervals.Interval.lower"
upper = "Intervals.Interval.upper"
[modules."mathematics.interval".relations]
contains = "Intervals.contains"
subset = "Intervals.subset"
[proofs]
"mathematics.interval.SubsetPreservesMembership" = { file = "proofs/Subset.lean" }
```

LEN translates the AST, looking up canonical declaration identities in the manifest; Lean does not call back into LEN. The generated theorem imports the native module and substitutes bound symbols, translates forall/and/implies into Lean, adds selected premises as hypotheses, and checks a supplied proof script. Native definitions are available to Lean normally. New claims reuse existing vocabulary bindings; no per-claim foreign statement is needed. A proof script is an answer, not an implementation of the claim. A historical proposal to bind claims directly to theorems was superseded by translation plus supplied proofs.

```lean
-- illustrative generated theorem body
intro a b x h
exact ⟨Nat.le_trans h.1.1 h.2.1, Nat.le_trans h.2.2 h.1.2⟩
```

## Rust

Start with typed scalar/record values, simple function registration and ground predicate checking. Example: Document(content:String), Digest(algorithm:String,value:String), fn digest(Document)->Digest, rel matches(Document,Digest). Native SHA-256 code returns a typed value; matches returns a decision under its declared semantics. No method/witness ceremony for a normal function call. The proposed Rust SDK macro and ABI were sketches, not implemented.

Relations may later expose check, solve, prove, refute capabilities, not necessarily every mode. Rust may be in-process; Lean may be a subprocess. One logical extension interface need not imply one physical ABI. Prefer minimal working adapters over universal FFI. Cross-backend nominal value transport is not automatic. Native functions returning values, relation decisions/bindings and claim judgments require distinct result types. Infrastructure errors are not refutations.

Possible future whole-module Lean interface: generate a structure containing a carrier type, operations and obligations, e.g. combine and associativity. This is stronger than symbol registration and requires a supported semantic translation; arbitrary meta-relations cannot be translated by name alone.
