# L0 expressiveness assessment

This experiment starts at `22a54be92c2470285887af3edccb685e26e0fbeb` on
`feat/knowledge-ontology`. The principal finding is that knowledge relationships
are largely expressible as ordinary typed relations. The important initial
gaps were **references to actual claims and types**, **mapping signatures**, and
**typed object contents supplied either inline or from configuration**.

The branch implements those bounded capabilities and a bundled LEN standard
library. It does not make consistency, semantic equivalence, faithfulness or
universal program correctness decidable. A clean `check` establishes structural
well-formedness, not the propositions in the checked file.

## Evidence and reproduction

[baseline.json](baseline.json) records eleven probes run against the original
binary, including the source and diagnostic rules. The original suite passed
before implementation. These probes confirm that `Rel(Seq, Seq)` arguments and
ordinary `Context` constants already worked, whereas actual claim/type arguments,
`fn`, `decl`, record initializers, generics, overloads and compound claim bodies
did not. Do not interpret a conceptual example in [the prompt](ko.prompt.md) as
baseline syntax.

The implementation is exercised by:

- [knowledge tests](../../../tests/knowledge.rs): identities, aliases, invalid
  references and signatures, record contents, configuration equivalence,
  malformed declarations, import failures and retained expressiveness limits.
- [standard-library tests](../../../src/library.rs): every bundled module is
  compiled through the ordinary checker in ontology-only mode.
- [the example corpus](../../../tests/examples.rs): checked JSON snapshots of
  the eight ontology experiments and the formal transfer experiment.

Validation on 2026-11-30: 102 tests passed (including the original corpus and
lifecycle tests), all 17 new example snapshots have no diagnostics or unchecked
constructs, formatting and Clippy passed, and the actual crate package built
successfully offline with its bundled LEN library. A CLI test imports the
library from a temporary directory outside the repository with no `LEN_PATH`.
The package was verified locally, not published.

From the repository root:

```sh
cargo test --locked
cargo run -- check examples/formal/knowledge
cargo run -- check --envelope json examples/formal/knowledge/inline.len
cargo run -- check --envelope json examples/formal/knowledge/configured.len
```

2026-11-30: LEN-0018 made `claim` a formal-level keyword, so these files
moved from `examples/ontology/knowledge` and are checked at the formal
level; the earlier `--ontology-only` check of them now reports each claim
as `LEN-L0-001`.

Planning needs a project working directory: run it from `examples/`
as `../target/debug/len plan formal/knowledge-transfer.len`. The integration
test runs the same Horn backend directly without writing records.

## Expressiveness matrix

“L1” means the semantics needed to establish the property, not a requirement
to declare its name. Adapter requirements depend on the chosen interpretation.

| Concept | Original L0 | This branch / required extension | Requires L1 to establish | Requires adapter or host |
| --- | --- | --- | --- | --- |
| Relationships between claims | Only substitute `const` objects, not actual claims | `ClaimRef` accepts actual declarations, including imports | Entailment, contradiction, independence | For external logics |
| Theory membership and composition | Nominal `Theory`, membership and merge relations | Working vocabulary; membership names real claims | Closure, conservative extension, consistency, completeness | For an implemented investigation |
| Context representation | Ordinary type and constant work | Typed contents via `decl`; multiple language/logic relations | Semantics of each context | Mapping a context object to an executable backend remains future work |
| Evidence provenance | Nominal evidence/provenance objects and links | Same objects may have validated contents and resource references | Relevance, validity, strength of support | Read data, authenticate provenance, run statistics |
| Witness references | Nominal candidates possible | References to actual claim/interpretation objects | Checking a witness and interpretation faithfulness are separate | Native proof checker or other verifier |
| Truth domains and mappings | Values, domains, mappings and operation relations | Working vocabulary; no universal truth algebra | Preservation of truth, inference or information | Domain-specific mapping implementation |
| Semantic correspondence | Relation declaration possible | Explicit context and preservation claims | Binding/signature agreement is insufficient | Native tools plus semantic obligations |
| Transformation preservation | Transformation/property objects possible | Preservation claims can themselves be referenced | Preservation under stated assumptions | For compilation, extraction, numerical evaluation |
| Mathematical functions | Graphs through relations only | Uninterpreted `fn`; structural `Fn(A) -> B` signature | Mapping interpretation and correctness | To execute a function |
| Structured configuration | `const` supplies only nominal identity | Record schemas, `decl`, nested values and `.len/config.toml` use one checker | None for field/reference validation | Resource resolution and execution |
| Reflective declarations | Typed relation references through `Rel(...)` | `ClaimRef`, `TypeRef`, function references | Reasoning about declarations | Host API for inspection/query; no L0 evaluator |
| Collections | Nominal containers plus membership relations | No generic `Set(T)`, `List(T)`, `Map(K,V)` | Extensionality, closure, cardinality | Algorithms/serialization of general collections are absent |
| Optionality and subtyping | Absent | Still absent; use related role objects or separate schemas | Depends on chosen interpretation | No automatic coercions |
| Foreign expressions | Opaque L1 bodies and external artifact paths | Strings/resources can also be object contents | Native elaboration and semantic correspondence | Rust/Lean/etc.; only Horn executes here |

The current implementation can describe a rich finite graph of knowledge
objects and claims about that graph. It cannot conclude that graph edges hold
merely because their names are declared or a file type-checks.

## What changed at the language boundary

### Declaration identity

`ClaimRef` is the intrinsic type of a named claim declaration. It is not an
ordinary type identified by the spelling `Claim`; declaring `type Claim` creates
an independent domain and does not grant its constants access to real claims.
`TypeRef` likewise refers to actual type declarations. Both complement the
existing structural `Rel(...)` reference type.

```len
rel depends_on(a: ClaimRef, b: ClaimRef)
claim A { depends_on(A, B) }
claim B { depends_on(B, A) }
```

Claims are prebound before their bodies are checked. Forward and cyclic
references therefore work without evaluating either claim. A parameterized
claim reference denotes the declaration/template, not a universally quantified
proposition or an instantiated claim. No application syntax for claim templates
has been added.

Identity remains `(module path, name)`, with qualified names on import and local
names within the declaring module. Import aliases preserve identity. Renaming
or moving a declaration changes that identity; a persistent revision/UUID system
has not been implemented.

There is no new truth predicate, quotation operator, dynamic relation
application, declaration enumeration or unrestricted reflection calculus.
Self-reference is a data edge. Its consistency under any future truth semantics
requires a separate design.

### Mapping signatures

```len
type Seq
fn sort(input: Seq) -> Seq
rel sorts(input: Seq, output: Seq)
rel realizes(f: Fn(Seq) -> Seq, r: Rel(Seq, Seq))
claim Correct { realizes(sort, sorts) }
```

The function signature distinguishes a proposed mapping from the relation of
allowed input/output pairs. The checker validates inputs and result types,
including imported types, without requiring an implementation. It does not
evaluate `sort`, accept `sort(x)` as an L0 term, prove totality, or verify that an
external implementation realizes the mapping. Partial encodings remain
relations in the numerical example.

### Typed contents and `decl`

The clarified purpose of `decl` is **on-the-fly configuration**, usable when an
object is not supplied by `.len/config.toml`. It is implemented as such, not as
an evidence/context keyword or a shorthand that silently asserts facts.

```len
type Resource { uri: String format: String }
const Unspecified: Resource
decl ProofSource: Resource {
    uri: "fixtures/Sort.lean"
    format: "lean"
}
```

Both declarations introduce a nominal object; `decl` additionally supplies
checked contents. Current `const` cannot supply these values, validate fields,
or retain structured data. This is a demonstrated gap rather than an assumed
one. Extending `const` with an initializer could provide the same capability;
there is no expressiveness theorem making the spelling `decl` indispensable.
Its value here is a distinct, general configuration supply operation, matching
the user's clarified intent. See [configuration.md](configuration.md) for the
shared representation and actual limitations.

Record schemas extend `type`; they do not add methods, inheritance or object
execution. Strings, signed 64-bit integers and booleans are configuration
scalars. `Boolean` here is a data type, not LEN's universal truth domain.
Literals remain unavailable in ordinary L0 atoms. Field contents do not become
facts automatically: field `artifact` and relation `witness_artifact` have
different roles until a host explicitly projects one into the other.

## Standard library

The vocabulary lives in [lib/std/knowledge](../../../lib/std/knowledge/mod.len),
not in the example module roots. [src/library.rs](../../../src/library.rs)
embeds its LEN source in the Rust crate and CLI, and the ordinary checker
compiles imported modules once per check session. All bundled modules are also
validated by tests. This is not precompiled native theorem-prover machinery.

```len
module investigation
import std.knowledge as k
import std.knowledge.inquiry as q
import std.knowledge.truth as t

decl Review: k.Context { description: "review of candidate evidence" }
```

These imports work without `LEN_PATH`, a repository checkout or a project
module root. The crate package includes the LEN sources. `std` is the bundled
namespace; project loaders and configuration cannot override its imports.
No implicit prelude hides where ontology names come from.

| Module | Responsibility |
| --- | --- |
| `std.knowledge` | Propositions, theories, contexts, interpretations, representations, transformations, methods, resources, bindings and validation relationships |
| `std.knowledge.inquiry` | Evidence and witness roles, judgments, provenance, epistemic status and revision |
| `std.knowledge.truth` | Native truth domains, optional operations/orderings and contextual mappings |

No arbitrary epistemological vocabulary was made a compiler keyword. The
standard library supplies the domain model; the compiler supplies identity,
types, values and module checking.

## Ontological distinctions

- **Proposition and claim:** `Proposition` is a separately named content
  object, while `ClaimRef` denotes an authored declaration. `expresses` may
  relate multiple claims to a proposition; the checker does not discover
  logical equivalence or identify proposition contents.
- **Theory and module:** a theory has explicit claim membership, possibly
  across modules. Modules control names. `merged` records a relationship;
  it neither computes a union nor adds its closure as premises.
- **Context and environment:** a context may relate to several logics,
  languages and adapters. A compiler release is execution metadata, not a
  logic. The small Context record has descriptive contents, not a closed
  list of all possible semantic dimensions.
- **Interpretation and binding:** a binding resource maps symbols or native
  interfaces. An interpretation links a claim, context and representation.
  Faithfulness is a further claim. Formalization is a role of an interpretation,
  not a required separate inheritance branch.
- **Evidence and witness:** these have distinct roles and may reference the
  same artifact. `candidate_for` is not `establishes`. Proof and counterexample
  roles are relations rather than subtypes. Neither missing evidence nor an
  unsuccessful search implies falsity.
- **Judgment and truth:** judgments can retain method, evidence, interpretation,
  provenance and revision independently of a semantic value. Optional
  information is represented through absent relations, not nullable record
  fields. No default closed-world meaning is assigned to that absence.
- **Question and obligation:** a question is an ontology object. A goal's
  obligation requests work. Merely describing a question does not schedule it.
- **Verification, validation and understanding:** artifact conformance,
  model adequacy, answering a question and explaining a phenomenon are distinct
  relations; none is reduced to one `correct` predicate.

## Case-study results

The six domain files contain real checked LEN, not pseudocode. Their claims
remain open. (When written they were L0; since LEN-0018, 2026-11-30, a claim
is formal-level, and the files live under `examples/formal/knowledge`.) Authored facts describing sample evidence/judgments are explicitly
marked and are not generated tool outcomes.

| Study | L0 demonstration | L1 question | Configuration/adapter boundary | Remaining limitation |
| --- | --- | --- | --- | --- |
| [Sorting](../../../examples/formal/knowledge/sorting.len) | Existence, function realization, one concrete case, constructive interpretation, evidence and extraction guarantees have different identities | Totality, realization, faithfulness and preservation | Lean term, Rust code, input values and runs | No Seq values or executable function application |
| [Numerical representation](../../../examples/formal/knowledge/numerical.len) | Partial Nat/U64 encoding, bounded representation, overflow assumptions, information loss | Range coverage and arithmetic preservation under no-overflow assumptions | Numeric bounds, implementation and arithmetic checker | No literal arithmetic or bound solver |
| [Scientific model](../../../examples/formal/knowledge/science.len) | Phenomenon, model, numerical representation, competing observations and revision | Simulation verification versus empirical adequacy and explanation | Measurements, calibration, solver, uncertainty estimates | No statistical inference or model-fitting runtime |
| [Program correctness](../../../examples/formal/knowledge/program.len) | Constructive term, extraction and independent implementation are separate; a counterexample is a candidate artifact | Proof preservation and semantic correspondence | Native proof and compilation tools | Signature compatibility cannot establish correctness |
| [Conflicting knowledge](../../../examples/formal/knowledge/conflict.len) | Separate assumptions, opposing evidence, judgments, partial mapping and information states | Whether the interpretations conflict and a mapping preserves information | Context-specific evaluation and reports | No automatic four-valued algebra; no missing-edge-to-false rule |
| [Knowledge about knowledge](../../../examples/formal/knowledge/reflection.len) | Actual type, relation and claim references; theory membership and claims about consistency, faithfulness and method adequacy | Consistency, completeness and preservation | Structural inspection through the core/envelope; future HQL queries | No dynamic application, enumeration or metatheory decision procedure |

Sorting answers the prompt's questionnaire without conflating stages: ontology
(`sorts`), specification (`SortingSpec`), existence (`SortExists`), mapping
(`sort`), compilation (authored `Compiles` judgment), concrete verification
(`OneCaseSorts`), evidence (`CasesSupportCorrectness`), universal correctness
(`SortCorrect`), proof applicability (`ExtractionPreservesSorting`) and
validation (`SpecificationAdequate`). The body of each formal representation
still needs an appropriate L1 implementation. The Rust signature is not
installed as an equivalent interpretation of existence.

The [formal transfer example](../../../examples/formal/knowledge-transfer.len)
does execute a narrowly scoped investigation. Its Horn policy licenses a
transfer only when both witness checking and interpretation faithfulness are
explicit premises. The test proves the positive case and fails to derive it
when either premise is removed. This establishes the finite policy consequence,
**not** the premise of faithfulness or universal semantic transfer. Claim
reference arguments are opaque Horn constants; their claim bodies never become
premises through referencing them.

## Grammar assessment

| Construct | Assessment and action |
| --- | --- |
| `type`, `rel`, `const`, `claim`, `fact` | Retained foundations. `fact` remains necessary to distinguish an authored assertion from an open claim |
| `fn` | Restored for typed mapping signatures; executable expressions/bodies deliberately absent |
| `decl` | Implemented experimentally as general inline configuration with typed contents, sharing TOML validation |
| `module`, imports, `private` | Retained name/visibility infrastructure, independent of knowledge contexts |
| `form` | Useful notation convenience, not additional epistemic semantics |
| `context` | Current L1 backend configuration remains supported; semantic contexts can already be L0 objects. Removing the keyword now would break the runnable Horn path without a replacement adapter |
| Context `use` | Retained as an interpreted signature/fact-selection boundary, not a second namespace. A name must first resolve through modules. Its current heuristic for relevance is weaker than semantic interpretation |
| `define` | Retained for native symbol meaning and Horn clauses, now also accepts function symbols. An Interpretation object describes this association but does not yet execute it |
| `formal` | Retained for the proposition submitted to an L1 backend. Its claim-target validation differs from `define` today |
| `interpret` | Not a current keyword; no new one added. Interpretation data is ordinary ontology |
| `assume` | Retained as explicit L1 premises; Horn currently refuses assumption bodies |
| `goal`, work verbs | Existing execution/lifecycle mechanism retained. Only supported verbs/backends actually run; `evaluate` is not a generic Method executor |
| `evidence`, `method`, `model`, `policy`, `card` | Parsed as opaque formal nouns today. Candidates for replacement by typed objects, not removed while existing examples depend on them |
| `rule`, `query`, `internal` | Existing reserved/incomplete features; not promoted by this experiment. 2026-11-30: LEN-0018 made `rule` and `query` (with `?-`) ontology-level declarations; `internal` stays reserved |
| `theory`, `witness`, `judgment`, `transformation`, `report`, `binding` | No dedicated grammar added; represented in the ontology or by host/reporting infrastructure |

The original hardcoded L1 language/truth table still admits `witnessed` for
type-theory/Rust contexts. The new ontology does not endorse that as a universal
truth value. Migrating existing planning/record semantics requires a separate
compatibility decision.

## Decisions, costs and open questions

1. **Reference types are justified.** Duplicate nominal constants cannot preserve
   the identity of an actual declaration. References add that bridge without
   requiring proposition evaluation.
2. **`decl` is justified as a working experiment.** `const` has no value model.
   Record schemas and contents are the substantive capability; choosing between
   `decl` and a future `const = ...` is a design decision, not a mathematical
   expressiveness distinction.
3. **Standard ontology belongs in compiled LEN library modules.** It must be
   usable by installed binaries and hosts without example configuration. The
   three-module vocabulary is experimental, but the source-loading mechanism
   is real and tested.
4. **No generic collection syntax yet.** The case studies use nominal theories
   and explicit membership without pretending to have extensional sets. A
   future generic type mechanism should specify instantiation and variance
   before adding standard container spellings.
5. **No general inference engine.** Existing Horn machinery demonstrates a
   bounded policy. Rich semantic relations remain objects of investigation.
6. **Invalid imported modules must fail the importer.** The audit found that
   imported diagnostics were discarded. `LEN-IMPORT-009` now prevents a broken
   configured object from being exported as if it had checked successfully.
7. **Compatibility is explicit.** `fn`, `decl`, reference types and configuration
   scalar names become reserved. Existing corpus behavior remains covered; this
   is a feature-branch experiment, not a claim of a completed stable language.

Open work includes optional/default/union fields, general collections, numeric
value domains, schema evolution, declaration revision identity, native body
inspection, generalized claim instances, higher-order semantic disciplines,
automatic projection of object contents into a query model, and a runtime bridge
from typed context/method objects to adapters. Configuration diagnostic positions
currently identify generated `decl` lines rather than original TOML spans.

Resource URIs and binding strings are retained without opening or validating
their targets. Descriptive claims about preservation still require witnesses
and valid translations. None of these limitations prevents describing the
knowledge problem at L0; each limits what the current implementation can
establish, compute or automatically inspect.
