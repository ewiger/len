# Repository and related-system evidence

## Current LEN

The baseline is commit `22a54be92c2470285887af3edccb685e26e0fbeb`.
[LEN-0003](../../proposals/LEN-0003/index.hmd) specifies open nominal types,
constants, relations, one-atom claims, first-class relation references and no
L0 inference. It explicitly leaves generics, literals and claim instantiation
open. The Rust implementation agrees on those boundaries: `Type` originally
had only `Named` and `Rel`, `argument` accepted constants/relations, and `const`
parsed a name/type without a value.

[src/elaborator/formal.rs](../../../src/elaborator/formal.rs) checks the current
context/signature association. [src/horn/backend.rs](../../../src/horn/backend.rs)
is the real execution boundary: only the supported finite Horn fragment runs;
opaque FOL, Lean and Rust bodies are not verified just because they parse as LEN.
[src/cli/plan.rs](../../../src/cli/plan.rs) similarly distinguishes runnable work
from verbs with no behavior. The old sorting example includes opaque method and
evidence blocks; treating its successful outer check as completed functionality
would overstate the implementation.

The original crate had no bundled LEN standard library. Example library files
were discovered through `examples/.len/config.toml`; an installed binary did
not ship that module root. This branch adds `lib/std/knowledge` and embedded
source loading in `src/library.rs`, following the separation of source vocabulary
from primitive compiler machinery.

## Archived implementation

`archive/main` was inspected at
`954c825eea18419e9f49ad57557f93cf343a5229` without checking it out or modifying it.
Its Go parser in `internal/parser/declarations.go` handles `fn`, `struct`,
`trait`, `impl`, `spec` and `contract`. Its syntax reference and LIP-0001 grammar
describe indentation-based functions with contract/quasi clauses, and LIP-0002
describes structures/traits. These are historical implementations/designs, not
capabilities inherited by the present Rust checker.

The experiment recovers the usefulness of mapping signatures and typed contents
without copying the old contracts, executable expressions, trait system or
indentation grammar wholesale.

## HQL: actual source, not analogy alone

The clean local sibling checkout was inspected at
`a9de25b6dfd81b2718cbd1edf02fba73140777cb`. The public repository was also
consulted; the live website was unavailable through the web tool. The findings
below come from the source and tests, not assumptions about the website.

- [src/io.rs](https://github.com/ewiger/hql/blob/a9de25b6dfd81b2718cbd1edf02fba73140777cb/src/io.rs)
  defines endpoint values, including `Configured { id, ty }`. Constructing an
  endpoint performs no I/O; consuming operations perform it.
- [src/extensions/io.rs](https://github.com/ewiger/hql/blob/a9de25b6dfd81b2718cbd1edf02fba73140777cb/src/extensions/io.rs)
  checks the configured id, derives its transport type from configuration, and
  supplies an endpoint value. Named-id and configured-value paths share
  resource handling. Not every endpoint kind is valid for every consumer.
- [src/evaluation.rs](https://github.com/ewiger/hql/blob/a9de25b6dfd81b2718cbd1edf02fba73140777cb/src/evaluation.rs)
  seeds host I/O bindings as endpoint values. `src/environment.rs` reads endpoint
  configuration relative to the project/environment.
- [tests/transactions.rs](https://github.com/ewiger/hql/blob/a9de25b6dfd81b2718cbd1edf02fba73140777cb/tests/transactions.rs)
  compares `source(configured("ledger"))` with `source("ledger")`, including a
  value first bound to a name. Tests also cover refusal of incompatible sources
  and deferred environment lookup. These are implementations of a common
  consumer boundary, not universal interchangeability of resources.
- [src/library.rs](https://github.com/ewiger/hql/blob/a9de25b6dfd81b2718cbd1edf02fba73140777cb/src/library.rs)
  embeds `lib/std` sources with `include_str!`; the checker compiles written
  library modules. LEN now follows that mechanism for its own vocabulary.

The transferable principles are origin-independent typed objects, construction
separate from effects, explicit consumer requirements, and a standard library
written in the language. LEN does not copy HQL's transports, query machinery or
full runtime. Its configuration loader currently supplies checked object data;
adapters must still be connected to that data explicitly.

## Mathematical foundations used narrowly

[Goguen and Burstall's institutions](https://www.lfcs.inf.ed.ac.uk/reports/90/ECS-LFCS-90-106/)
separate signatures, sentences, models and satisfaction, requiring compatibility
under a change of notation. This motivates making preservation a substantive
obligation for a translation. A LEN `TruthMapping` or `Transformation` is not
automatically an institution morphism; the categorical laws are not implemented.

[Theorem Proving in Lean, Propositions and Proofs](https://leanprover.github.io/theorem_proving_in_lean4/Propositions-and-Proofs/)
explains proof terms inhabiting proposition types. This supports distinguishing
a checked constructive witness from a programming-language interface that
omits its correctness component. Failure to obtain a proof term is not itself
a proof of negation. The LEN witness vocabulary records these distinctions;
this branch does not embed Lean's kernel.

These foundations inform ontology relations and obligations. They are not used
to claim a universal truth algebra, unrestricted self-reflective consistency,
or a decision procedure for the meta-properties the ontology can describe.
