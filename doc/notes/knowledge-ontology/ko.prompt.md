Below is a prompt for an autonomous development agent. The emphasis is deliberately on discovering the expressive limits of LEN's existing ontological primitives, rather than designing another layer of syntax. The proposed branch should be an experiment in using LEN to describe knowledge itself.

# LEN - Knowledge Ontology

## Mission

Create a feature branch named `feat/knowledge-ontology` in the LEN repository:

[https://github.com/ewiger/len](https://github.com/ewiger/len)

The objective of this branch is to investigate, design and implement a comprehensive ontology of knowledge using primarily the existing ontological capabilities of LEN (L0).

The central research question is:

**How much of a knowledge system can be expressed using LEN itself, without introducing additional language constructs, dedicated keywords or specialized compiler machinery?**

This is not primarily a task of extending the grammar. It is a task of discovering the expressive potential of the language and developing its foundational knowledge ontology.

Work independently. Investigate the existing implementation, specifications, architectural decisions, archived versions and examples. Make justified design decisions, document unresolved questions, and implement representative, meaningful examples.

Do not assume that all existing language constructs deserve to remain. Equally, do not remove constructs simply to reduce the number of keywords. Establish what purpose each construct serves and whether that purpose can be achieved through the language's existing abstractions.

---

## 1. Central vision

LEN is intended to be an open-ended language for describing knowledge, relationships between knowledge objects, and relationships between different representations of knowledge.

Its central philosophical and architectural principle is:

> We can formulate claims not only about the world but also about our models of the world.

A language that can describe mathematical objects, physical phenomena, computational systems or abstract concepts should also be capable of describing:

- Propositions about those objects.
- Interpretations of those propositions.
- Relationships between propositions.
- Evidence supporting or opposing propositions.
- Proofs and witnesses.
- Models and their assumptions.
- Transformations between models.
- Consistency and completeness.
- Verification and validation.
- Knowledge revision.
- Relationships between different formal systems.

The important observation is that these do not necessarily require specialized language constructs.

They are themselves subjects of knowledge.

Consequently, they should be expressible through an ontology consisting of types, relations, functions, constants, claims and other existing foundational primitives.

LEN should be capable of describing the structure of knowledge using the same language mechanisms with which it describes any other domain.

---

## 2. Review the existing architectural direction

LEN currently distinguishes two conceptual levels:

**L0 - Ontological level**

The level at which concepts, types, relations, functions and claims are introduced independently of their particular formal representation.

**L1 - Formal level**

The level at which those concepts and claims receive precise formal interpretations and can participate in formal reasoning, proof, computation or investigation.

Retain this distinction as the starting point.

However, this branch should specifically investigate how much knowledge can already be expressed at L0.

Do not assume that every concept involving logic, proof, formalization or epistemology must itself belong to L1.

For example, declaring a relation between two claims does not require implementing a theorem prover:

```
type Claim

rel entails(a: Claim, b: Claim)
rel contradicts(a: Claim, b: Claim)
rel equivalent(a: Claim, b: Claim)
```

These are ontological declarations about knowledge.

Determining whether any of those relations actually holds is a separate problem.

This distinction between expressing a concept and establishing an instance of that concept is fundamental.

---

## 3. Prefer ontology over grammar

The previous development direction introduced or explored constructs such as:

```
context
method
evidence
define
formal
interpret
implement
goal
evaluate
prove
justify
conclude
theory
```

Some of these may ultimately be useful language constructs. Others may merely represent objects, relations or configuration that have unnecessarily become part of the grammar.

Investigate each of them critically.

For example, instead of introducing a dedicated declaration syntax for evidence:

```
evidence SortCases {
    source: "../fixtures/sort-cases.csv"
    observed: input, output
}
```

Consider whether evidence can simply be a typed object:

```
type Evidence
type Claim

const SortCases: Evidence

rel supports(e: Evidence, c: Claim)
rel contradicts(e: Evidence, c: Claim)
```

The contents, provenance and storage location of `SortCases` can potentially be supplied through configuration, HyperMarkDown, external files or another supported data source.

The ontology expresses what the evidence is and how it relates to knowledge.

The language does not necessarily need to own the evidence storage format.

Apply the same reasoning to contexts, witnesses, methods, formalizations, interpretations, reports, judgments and transformations.

**The default approach should be to model a concept using LEN before introducing a keyword for it.**

Do not confuse the importance of a concept with the necessity of giving it dedicated syntax.

---

## 4. Foundational language primitives

Investigate the role of the following existing or previously explored primitives:

```
type
rel
fn
const
claim
```

These are likely sufficient to describe a substantial amount of the knowledge ontology.

Other existing constructs should be evaluated against actual use cases and architectural requirements.

### Types

Types introduce domains of objects.

```
type Claim
type Evidence
type Context
type Witness
type Interpretation
```

### Relations

Relations introduce properties and relationships between objects.

```
rel supports(e: Evidence, c: Claim)

rel equivalent(a: Claim, b: Claim)

rel establishes(w: Witness, c: Claim)
```

A relation does not intrinsically designate inputs and outputs.

For example:

```
rel sorted(s: Seq)
```

is a property of a sequence, whereas:

```
rel sorts(input: Seq, output: Seq)
```

is a relationship between two sequences.

Neither requires an explicit Boolean return type at the ontological level.

The relation's truth, satisfaction, provability or computational decidability depends on its interpretation.

### Functions

Functions introduce mappings between objects.

```
fn sort(input: Seq) -> Seq

fn evidence(c: Claim) -> Set(Evidence)

fn dependencies(c: Claim) -> Set(Claim)
```

Restore or retain functions where they provide meaningful ontological expressiveness.

A function declaration does not necessarily imply that an executable implementation already exists.

Functions can mathematically be characterized through relations with appropriate properties, but explicit function signatures may make the ontology considerably more natural and useful.

Investigate the distinction without prematurely introducing general-purpose programming language machinery.

### Claims

Claims assert propositions about objects, relations, functions or other knowledge objects.

```
claim Correctness {
    realizes(sort, sorts)
}
```

A claim should possess a stable identity.

That identity should be preserved when the claim is represented, interpreted, investigated or revised.

The language should eventually make claims accessible as objects that can participate in other relations.

---

## 5. Develop a foundational knowledge ontology

Create a coherent standard-library-oriented ontology of knowledge.

The following is an initial conceptual sketch, not a finalized specification.

```
module std.knowledge

type Proposition
type Claim

type Theory
type Model

type Context
type Interpretation
type Formalization

type Evidence
type Witness
type Proof
type Counterexample

type Method
type Transformation

type Judgment
type Question
type Answer
```

Investigate whether all these types are necessary, whether some should be derived from others, and whether existing LEN type mechanisms can express their relationships.

Do not mechanically create one type for every word associated with epistemology.

In particular, investigate the distinctions between:

- Proposition and claim.
- Evidence and witness.
- Witness and proof.
- Interpretation and formalization.
- Model and context.
- Question and proof obligation.
- Judgment and truth value.
- Theory and collection of claims.

Some concepts may be specializations of others. Some may be different roles played by the same object.

For example, a mathematical proof could be evidence in one context and a definitive witness in another.

Do not assume a rigid inheritance hierarchy before understanding those relationships.

---

## 6. Model relationships between claims

This is one of the most important starting points for the branch.

```
type Claim
type Context

rel consistent(c: Collection(Claim))

rel contradicts(a: Claim, b: Claim)

rel entails(a: Claim, b: Claim)

rel equivalent(a: Claim, b: Claim)
```

Investigate when those relations require an explicit context:

```
rel consistent(
    claims: Collection(Claim),
    ctx: Context
)

rel contradicts(
    a: Claim,
    b: Claim,
    ctx: Context
)

rel entails(
    a: Claim,
    b: Claim,
    ctx: Context
)

rel equivalent(
    a: Claim,
    b: Claim,
    ctx: Context
)
```

Explore additional relationships where they are mathematically or epistemologically meaningful.

```
rel independent(a: Claim, b: Claim)

rel stronger(a: Claim, b: Claim)

rel weaker(a: Claim, b: Claim)

rel compatible(a: Claim, b: Claim)

rel depends_on(a: Claim, b: Claim)
```

Do not assume that all of these relationships have universal, context-independent definitions.

For example:

- Entailment depends on semantics or an inference system.
- Consistency may refer to satisfiability or absence of derivable contradiction.
- Equivalence may refer to logical equivalence, observational equivalence or another specified notion.
- Independence must be understood relative to premises or a theory.

The ontology must make those distinctions possible.

Also investigate relationships between a single claim and a collection of claims:

```
rel entails(
    premises: Collection(Claim),
    conclusion: Claim,
    ctx: Context
)

rel independent(
    claim: Claim,
    premises: Collection(Claim),
    ctx: Context
)
```

Determine whether existing relation overloading, generic types or other mechanisms are sufficient to express these naturally.

---

## 7. Theory as an object, not a syntactical container

A previous proposal introduced:

```
theory Sorting {
    // Types, relations and claims.
}
```

However, LEN already has modules, namespaces, imports and visibility.

There is currently no compelling reason to introduce another organizational construct merely to package declarations together.

A theory should have actual semantic meaning beyond grouping source code.

Investigate theories as first-class objects that can be constructed, compared and investigated.

```
type Theory
type Claim

rel contains(t: Theory, c: Claim)

rel consistent(t: Theory, ctx: Context)

rel complete(t: Theory, ctx: Context)

rel extends(a: Theory, b: Theory)

rel equivalent(a: Theory, b: Theory, ctx: Context)

rel conservative_extension(a: Theory, b: Theory)
```

Potential operations might include:

```
fn claims(t: Theory) -> Set(Claim)

fn dependencies(t: Theory) -> Set(Theory)

fn merge(a: Theory, b: Theory) -> Theory

fn fragment(t: Theory, claims: Set(Claim)) -> Theory
```

These are exploratory signatures. In particular, the meaning of a theory, its closure, its signature, its assumptions and the validity of its fragments require careful investigation.

A module is a source-code organizational mechanism.

A theory is an object of mathematical or epistemological investigation.

A theory may contain claims originating from several modules. A module may contribute knowledge to several theories.

Do not introduce a `theory` keyword unless a genuine syntactical or semantic requirement emerges.

---

## 8. Context as a first-class typed object

Contexts remain fundamental to LEN.

However, their importance does not imply that they require a dedicated declaration grammar.

Investigate a design in which a context is a typed object:

```
type Context

const Classical: Context
const Constructive: Context
const Computational: Context
```

A context may describe:

- A formal language.
- A logical system.
- A semantic interpretation.
- An inference system.
- A computational environment.
- A set of premises or assumptions.
- A native truth domain.
- A truth interpretation or interoperability policy.
- A backend or tool adapter.
- Relevant versions and dependencies.

Determine which of these genuinely belong to a context and which should be separate, related objects.

For example:

```
type Logic
type Language
type TruthDomain
type Adapter

rel uses_logic(c: Context, l: Logic)

rel uses_language(c: Context, l: Language)

rel truth_domain(c: Context, t: TruthDomain)

rel uses_adapter(c: Context, a: Adapter)
```

These relations may eventually prove more expressive than a rigid context declaration.

Avoid hardcoding the assumption that a context must use either `logic` or `code` as mutually exclusive fields. Investigate whether a single context can combine several relevant systems.

Also distinguish the semantic context from the execution environment.

A particular Lean version is not itself a logic. A Rust toolchain configuration is not itself a truth domain.

### Module visibility

Remove the conceptual dependency between context and module visibility unless a genuine semantic requirement is identified.

The previous syntax included:

```
context Spec {
    logic: fol
    truth: boolean

    use Seq, sorted, permutation, sorts
}
```

The `use` clause is questionable because symbol visibility is already governed by modules, imports and existing visibility rules.

A context should describe how knowledge is interpreted.

A module should describe which names are accessible.

Do not duplicate module resolution through a separate contextual visibility mechanism.

---

## 9. Learn from HQL endpoints

Investigate the existing implementation and documentation of HQL:

[https://github.com/ewiger/hql](https://github.com/ewiger/hql)

[https://hql-lang.org/](https://hql-lang.org/)

Pay particular attention to endpoints, configuration, named resources, resource resolution and the distinction between constructing an endpoint and using it.

HQL has an important architectural property: endpoint definitions can originate from different sources, while operations consume them through a common abstraction.

Conceptually, an endpoint may be:

- Constructed directly in the language.
- Supplied by the host.
- Loaded from configuration.
- Referenced by name.

LEN contexts, methods, evidence and other knowledge objects could follow a similar pattern.

The language should not care unnecessarily about whether an object originated from a configuration file or an inline declaration.

Investigate the actual HQL source code rather than relying solely on this description.

Do not blindly reproduce HQL architecture. Identify the transferable design principles and apply them appropriately to LEN.

---

## 10. Configuration and inline declarations

A large amount of LEN's infrastructure could be expressed as typed configuration objects.

Possible examples include:

```
Context
Method
Evidence
Witness
Adapter
BindingMap
TruthDomain
TruthMapping
ExecutionEnvironment
```

Consider externally configured contexts.

```
contexts:
  Classical:
    logic: fol
    truth: boolean

  Constructive:
    logic: type_theory
    backend: lean

  Computational:
    language: rust
    toolchain: "1.98"
```

Similarly, evidence could originate from configuration:

```
evidence:
  SortCases:
    source: "../fixtures/sort-cases.csv"
    format: csv
    observed:
      - input
      - output
```

Witnesses could reference external artifacts:

```
witnesses:
  SortProof:
    source: "../fixtures/Sort.lean"
    context: Constructive
```

These examples describe possible object initialization, not epistemological conclusions.

Loading a witness from configuration must not automatically establish the proposition it is intended to witness.

Loading evidence must not automatically establish its validity or relevance.

Configuration provides objects and metadata. Knowledge relations describe what is known about them.

### Inline `decl`

Explore a general-purpose declaration mechanism named `decl`, short for declare, analogous to `rel` being short for relation.

The purpose of `decl` would be to instantiate or supply structured typed objects directly in LEN when external configuration is inconvenient.

For example:

```
decl Classical: Context {
    logic: fol
    truth: boolean
}
```

```
decl SortCases: Evidence {
    source: "../fixtures/sort-cases.csv"
    format: csv
}
```

```
decl SortProof: Witness {
    source: "../fixtures/Sort.lean"
    context: Constructive
}
```

```
decl Build: Method {
    adapter: rustc
    operation: build
}
```

The advantage of `decl` is that it could replace several specialized declaration grammars through one general mechanism.

Do not treat `decl` as a mechanism exclusively for contexts or evidence. Investigate it as a general mechanism for declaring structured ontological objects.

Its data syntax could be inspired by JSON, YAML, TOML or existing LEN structured values.

Explore the relationship between:

```
type Context

const Classical: Context
```

and:

```
decl Classical: Context {
    logic: fol
    truth: boolean
}
```

Determine whether `decl` introduces a genuinely useful capability or whether existing typed constant declarations already provide the required semantics.

In particular, investigate:

- Typed structured values.
- Object identity.
- Field validation.
- References to other declarations.
- Configuration resolution.
- Inline versus external initialization.
- Mutability or revision semantics.
- Provenance.
- Serialization.

Do not introduce arbitrary object-oriented programming machinery merely to support structured configuration.

The desired property is that inline and externally configured objects participate in the same underlying ontology.

---

## 11. Foreign-language bindings are infrastructure

LEN is not intended to become a language for writing language bindings.

Mapping:

```
LEN Seq -> Rust Vec<i32>
LEN Seq -> Lean List Int
LEN Seq -> Python list[int]
```

is primarily an interoperability problem.

It resembles existing interface definition languages, foreign function interfaces, schema mappings and adapter systems.

Do not make solving general-purpose language interoperability the central research problem of LEN.

Binding maps can potentially be represented as ordinary data:

```
type BindingMap
type Binding
type Symbol
type Context

rel binds(
    binding: Binding,
    symbol: Symbol,
    ctx: Context
)
```

For example, a possible inline configuration might be:

```
decl RustBindings: BindingMap {
    context: Rust

    types: {
        Seq: "Vec<i32>"
        Element: "i32"
    }

    functions: {
        sort: "algorithms::quicksort"
    }

    relations: {
        sorted: "is_sorted"
    }
}
```

Or the same information could be loaded from configuration:

```
bindings:
  RustBindings:
    context: Rust

    types:
      Seq: "Vec<i32>"
      Element: "i32"

    functions:
      sort: "algorithms::quicksort"

    relations:
      sorted: "is_sorted"
```

These are proposed data structures rather than dedicated language grammar.

Investigate what minimum information an adapter actually requires.

Do not assume LEN must parse Rust, Lean, Python or other arbitrary foreign languages.

External expressions may be represented as:

- Strings.
- Raw source fragments.
- References to external files.
- References to named declarations.
- References to HyperMarkDown code cells.
- Structured adapter-specific data.

Native language tools should remain responsible for parsing, elaboration, type checking and execution of native expressions.

---

## 12. Binding is not interpretation

This distinction is essential.

Consider an ontological type:

```
type Nat
```

Possible external bindings include:

```
Lean: Nat
Rust: u64
Python: int
```

The names may be technically mapped, but the representations differ semantically.

A Rust `u64` cannot represent every mathematical natural number. A Python integer can represent negative integers.

Successful signature matching does not establish semantic equivalence.

Investigate an ontology for expressing such relationships.

```
type Representation
type Transformation
type Property

rel represents(
    representation: Representation,
    concept: Concept
)

rel equivalent(
    a: Representation,
    b: Representation
)

rel faithful(
    representation: Representation,
    concept: Concept
)

rel preserves(
    transformation: Transformation,
    property: Property
)

rel lossless(t: Transformation)

rel bounded(r: Representation)
```

The main purpose of LEN is not to create the binding itself.

The interesting purpose is to describe and investigate what the binding preserves, what it loses, and under what assumptions it is valid.

Distinguish at least:

1. Symbol correspondence.
2. Signature compatibility.
3. Representation compatibility.
4. Semantic correspondence.
5. Preservation of guarantees.

The first two or three can often be handled by ordinary adapters.

The latter two are substantial knowledge problems.

---

## 13. Reconsider `define`, `formal` and `interpret`

Previous LEN examples included:

```
define sorts in Spec {
    // Native expression
}

formal SortExists in Spec {
    // Native proposition
}
```

Both constructs associate existing ontological declarations with contextual representations.

The distinction between them is currently questionable.

The word `define` suggests introducing or defining something that may already have been introduced at the ontological level.

The word `formal` is ambiguous. It does not communicate what operation is actually occurring.

The word `interpret` is conceptually more appropriate when giving an existing symbol meaning within a context.

However, do not automatically introduce or restore `interpret` as a keyword.

First investigate whether interpretations can simply be typed knowledge objects.

```
type Interpretation
type Claim
type Context

rel interprets(
    interpretation: Interpretation,
    claim: Claim,
    context: Context
)
```

Potential object declaration:

```
decl ClassicalSortExists: Interpretation {
    subject: SortExists
    context: Classical

    expression: """
        forall i: Seq {
            exists o: Seq {
                sorts(i, o)
            }
        }
    """
}
```

This could equally originate from external configuration or a HyperMarkDown card.

The relationship between an ontological claim and its contextual interpretation should remain explicit.

A contextual expression must not become an anonymous block of foreign-language text with no traceable connection to a claim.

### Contextual scoping

One previously explored syntax was:

```
interpret in Lean {
    Seq = "List Int"

    sorted(s) = "List.Sorted (· ≤ ·) s"

    SortExists = """
        (i : Seq) -> Sigma (o : Seq), sorts i o
    """
}
```

The useful property here is the contextual scope: the context does not need to be repeated for every declaration.

However, if this construct merely reproduces a binding map, it may provide little value beyond ordinary configuration.

Investigate whether any meaningful contextual scoping semantics remain after binding configuration is removed from the language grammar.

Do not prioritize selecting between `in`, `with`, `interpret` or other keywords.

First establish what operation needs to be represented.

---

## 14. Truth and interoperability across contexts

This is one of the most important research areas of the branch.

LEN must be capable of representing knowledge originating from different formal and computational systems.

These systems may have fundamentally different notions of:

- Truth.
- Satisfaction.
- Derivability.
- Provability.
- Decidability.
- Inhabitation.
- Computational success.
- Empirical support.
- Confidence.
- Inconsistency.
- Unknown or unresolved propositions.

A context's internal semantics need not be identical to the common representation LEN uses to reason about contextual results.

The motivation for representing truth explicitly is, in significant part, interoperability.

### Investigate truth as ontology

Start with possible abstractions such as:

```
type TruthDomain
type TruthValue
type TruthMapping

type Context
type Proposition
type Judgment
```

```
rel belongs(v: TruthValue, d: TruthDomain)

rel truth_domain(c: Context, d: TruthDomain)

rel evaluates_to(
    proposition: Proposition,
    value: TruthValue,
    context: Context
)

rel maps_truth(
    mapping: TruthMapping,
    source: TruthValue,
    target: TruthValue
)
```

These declarations are exploratory. A truth domain may need substantially more structure than a collection of values.

For example, investigate whether a domain defines:

- Negation.
- Conjunction.
- Disjunction.
- Entailment.
- Ordering.
- Designated values.
- Information ordering.
- Appropriate inference rules.

Do not assume that every domain admits the same operations.

### Preserve distinctions

The following results do not have identical meanings:

| Native result                           | Possible knowledge interpretation                              |
| --------------------------------------- | -------------------------------------------------------------- |
| Classical proposition evaluates to true | Semantic truth under a specified interpretation                |
| Lean accepts a proof                    | Formal derivability or verified proof inhabitation             |
| Lean cannot establish a proposition     | Unresolved proof obligation                                    |
| Rust compilation succeeds               | Compilation and applicable type constraints satisfied          |
| Rust assertion succeeds                 | A particular computation satisfies an assertion                |
| Tests pass                              | Empirical or computational support                             |
| A valid counterexample exists           | Refutation of an applicable universal proposition              |
| Prolog query fails                      | Context-dependent failure, not automatically classical falsity |

Do not collapse these into a common Boolean without preserving their meaning and provenance.

In particular, reconsider:

```
truth: witnessed
```

A witness is not necessarily a truth value.

Witnessed, proven, empirically supported and unresolved may describe epistemic or verification statuses rather than semantic truth.

Investigate how these dimensions can be represented independently.

### Cross-context truth mapping

Investigate whether truth mappings should be modeled as relations, functions, transformations or some combination thereof.

```
type TruthMapping

rel source(mapping: TruthMapping, ctx: Context)

rel target(mapping: TruthMapping, ctx: Context)

rel preserves_truth(mapping: TruthMapping)

rel preserves_falsity(mapping: TruthMapping)

rel preserves_entailment(mapping: TruthMapping)

rel preserves_information(mapping: TruthMapping)
```

A mapping may be:

- Partial.
- Lossy.
- Non-injective.
- Dependent on assumptions.
- Applicable only to certain propositions or fragments.
- Valid in one direction but not the reverse.

There may be no meaningful universal translation between some domains.

That itself is knowledge LEN should be capable of expressing.

Do not impose Boolean, four-valued, fuzzy or probabilistic logic as a universal epistemological algebra.

Investigate what can be expressed about those systems and their relationships using the ontology.

---

## 15. Witnesses, proofs and evidence

The ontology of witnesses is another major research area.

Consider:

```
type Witness
type Proof
type Evidence
type Counterexample

type Claim
type Context
```

```
rel witnesses(
    witness: Witness,
    claim: Claim,
    context: Context
)

rel establishes(
    witness: Witness,
    claim: Claim,
    context: Context
)

rel supports(
    evidence: Evidence,
    claim: Claim
)

rel refutes(
    evidence: Evidence,
    claim: Claim,
    context: Context
)
```

Investigate whether `witnesses` and `establishes` should be distinct relations.

An object may be submitted as a candidate witness without having been successfully verified.

Consider the difference between:

- An object intended to establish a claim.
- A verified witness.
- An invalid witness.
- Evidence supporting a claim.
- Evidence establishing a claim under specified assumptions.
- A proof of the negation of a claim.
- A counterexample to a universal claim.

Absence of a witness must not automatically imply falsity.

Failure to prove a claim must not automatically imply proof of its negation.

Evidence against a claim is not necessarily a conclusive refutation.

### Witness structure

Investigate whether witnesses require explicit relationships to interpretations:

```
rel establishes(
    witness: Witness,
    interpretation: Interpretation
)
```

A proof may establish a particular formal proposition without automatically establishing that the proposition faithfully represents its underlying ontological claim.

This introduces two distinct questions:

1. Does the witness establish the formal interpretation?
2. Does the formal interpretation faithfully represent the original claim?

The second question is itself a potential claim.

---

## 16. Methods as typed objects

Previous LEN examples declared methods using dedicated syntax:

```
method Build {
    input: Program
    output: Binary
    implementation: tool::rustc::build
}
```

Investigate whether this requires a dedicated keyword.

A method might instead be a typed object:

```
type Method
type Adapter
type Artifact

rel accepts(m: Method, input: Type)

rel produces(m: Method, output: Type)

rel implemented_by(m: Method, a: Adapter)
```

Or a parameterized type:

```
type Method(I, O)
```

For example:

```
decl Build: Method(Program, Binary) {
    adapter: rustc
    operation: build
}
```

```
decl CheckProof: Method(Proof, VerificationReport) {
    adapter: lean
    operation: check
}
```

The same objects might originate from configuration.

Distinguish a method from a mathematical function where relevant:

- Methods may perform effects.
- Methods may fail.
- Methods may depend on external state.
- Methods may require resources.
- Methods may return reports rather than mathematical values.
- Methods may be reproducible only under particular environmental assumptions.

These distinctions should be modeled rather than assumed away.

Investigate whether the existing `evaluate` mechanism is sufficient for invoking methods and recording their results.

Do not redesign the entire execution and goal subsystem unless required by the knowledge ontology experiment.

---

## 17. Judgments as first-class knowledge

A judgment could be understood as a contextual statement about what has been established.

Investigate:

```
type Judgment
type Claim
type Context
type Witness
type Evidence
type Method
```

```
rel concerns(j: Judgment, c: Claim)

rel made_in(j: Judgment, ctx: Context)

rel justified_by(j: Judgment, e: Evidence)

rel established_by(j: Judgment, w: Witness)

rel produced_by(j: Judgment, m: Method)
```

Explore relationships such as:

```
rel contradicts(a: Judgment, b: Judgment)

rel supersedes(a: Judgment, b: Judgment)

rel invalidates(a: Judgment, b: Judgment)

rel depends_on(a: Judgment, b: Judgment)
```

Determine how judgments relate to truth values without conflating truth with provenance, confidence or verification status.

A judgment should potentially retain information about:

- The subject of the judgment.
- The context.
- The interpretation.
- The method used.
- The evidence or witness.
- Assumptions.
- Result.
- Confidence, where meaningful.
- Provenance.
- Revision.
- Validity conditions.

Do not assume every judgment must possess all these attributes.

Investigate whether the existing type system can express optional or specialized structures.

---

## 18. Verification, validation and understanding

The knowledge ontology should eventually distinguish at least three intellectual operations.

### Verification

Does a representation, implementation, proof or other artifact satisfy its applicable formal requirements?

### Validation

Does the specification or model adequately represent the intended problem or observed phenomenon?

### Understanding

Does a representation capture the relevant structure, explanation or generalization needed to answer the actual question?

Investigate relations such as:

```
type Specification
type Model
type Artifact
type Question
type Representation

rel conforms(
    artifact: Artifact,
    specification: Specification
)

rel satisfies(
    artifact: Artifact,
    specification: Specification
)

rel represents(
    model: Model,
    phenomenon: Phenomenon
)

rel answers(
    representation: Representation,
    question: Question
)

rel explains(
    representation: Representation,
    phenomenon: Phenomenon
)
```

Do not reduce all of these relationships to a generic `correct` predicate.

A program may satisfy a specification while the specification fails to capture the intended problem.

A mathematical derivation may be valid without being an adequate explanation of the phenomenon under investigation.

A representation may be correct but unnecessarily complex, incomplete or irrelevant to the question.

Investigate how LEN can describe these differences without requiring dedicated keywords for every intellectual operation.

---

## 19. Transformation and preservation

A major opportunity for LEN is representing knowledge transformations.

```
type Representation
type Transformation
type Property

rel transforms(
    t: Transformation,
    source: Representation,
    target: Representation
)

rel preserves(t: Transformation, p: Property)

rel loses(t: Transformation, p: Property)

rel introduces(t: Transformation, p: Property)
```

Potential examples include:

- Formalization.
- Abstraction.
- Refinement.
- Generalization.
- Specialization.
- Translation.
- Compilation.
- Proof extraction.
- Proof erasure.
- Compression.
- Model reduction.
- Approximation.

These operations may preserve different properties.

| Transformation   | Potentially preserved property                     |
| ---------------- | -------------------------------------------------- |
| Translation      | Semantic meaning                                   |
| Compilation      | Program behavior under specified assumptions       |
| Proof extraction | Computational content                              |
| Abstraction      | Selected structural properties                     |
| Model reduction  | Relevant observable behavior                       |
| Compression      | Information under a specified reconstruction model |
| Generalization   | Selected relationships across a wider domain       |

These are not universal guarantees.

The ontology should make it possible to express claims about which properties a particular transformation preserves.

For example:

```
claim TranslationPreservesTruth {
    preserves(Translation, Truth)
}
```

Such a claim may then itself become the subject of a proof, counterexample, judgment or further interpretation.

This is one of the central manifestations of LEN's reflective nature.

---

## 20. Use the sorting example as a serious case study

Revisit the existing sorting example in the repository.

Do not simplify it by merely removing comments, contexts or important distinctions.

Its current complexity exposes genuine architectural problems.

Start with a clear ontology:

```
module formal.sorting_program

type Element
type Seq

const Shuffled, Ordered: Seq

rel sorted(s: Seq)

rel permutation(a: Seq, b: Seq)

rel sorts(input: Seq, output: Seq)

fn sort(input: Seq) -> Seq

claim SortExists {
    total(sorts)
}

claim SortCorrect {
    realizes(sort, sorts)
}

claim OneCaseSorts {
    sorts(Shuffled, Ordered)
}
```

The relation `sorts` describes valid input-output pairs.

The function `sort` describes a mapping.

`SortExists` states that an appropriate output exists for every input.

`SortCorrect` states that the particular function realizes the sorting relation.

These claims must not be conflated.

A faulty implementation of `sort` does not disprove the existence of a sorting algorithm.

A proof of existence does not automatically verify an independently written Rust implementation.

### Three representations

A classical representation might be:

```
∀ i : Seq, ∃ o : Seq, sorts(i, o)
```

A constructive representation might be:

```
Π (i : Seq), Σ (o : Seq), sorts(i, o)
```

A computational interface might be:

```
fn sort(input: &[i32]) -> Vec<i32>;
```

These are different formal objects.

The first asserts existence.

The second describes a construction accompanied by a correctness witness.

The third describes an executable interface without the sorting correctness guarantee.

The Rust signature is not an equivalent interpretation of the existence claim.

Use the knowledge ontology to express the relationships between these objects.

Investigate whether the language can describe:

```
claim ConstructiveImpliesExistence {
    entails(
        ConstructiveSortExists,
        ClassicalSortExists,
        RelevantContext
    )
}
```

and:

```
claim ExtractionPreservesComputation {
    preserves(
        ProofExtraction,
        ComputationalBehavior
    )
}
```

These examples are conceptual. Determine the correct types and contextual conditions.

Do not assert cross-context equivalence without defining or establishing the relevant translation.

### Standard questionnaire

Use the following questions to structure the case study.

| Question                                             | Subject of investigation   |
| ---------------------------------------------------- | -------------------------- |
| What is sorting?                                     | Ontology                   |
| What does correctness mean?                          | Specification              |
| Does a correct output exist?                         | Existence                  |
| Can we construct a program?                          | Implementation             |
| Is the program well-typed?                           | Compilation                |
| Does it work for a particular input?                 | Concrete verification      |
| Does empirical evidence support correctness?         | Evidence                   |
| Is it correct for every possible input?              | Universal correctness      |
| Does a proof apply to this implementation?           | Preservation of guarantees |
| Does the specification capture the intended problem? | Validation                 |

The goal is not to prescribe a fixed workflow. It is to identify the different knowledge relationships involved in answering these questions.

---

## 21. Develop additional substantive case studies

Avoid trivial demonstrations of ancestry, simple transitivity or elementary Prolog rules.

They do not demonstrate why LEN needs to exist.

Use examples that expose meaningful relationships between knowledge objects.

### Case study A - Numerical representation

Compare mathematical natural numbers with machine integers.

Investigate:

- Representable domains.
- Partial mappings.
- Overflow.
- Preservation of arithmetic operations.
- Loss of information.
- Conditions under which a computation faithfully represents mathematics.

### Case study B - Scientific model

Describe a physical phenomenon, a mathematical model, a numerical simulation and empirical observations.

Investigate:

- Model assumptions.
- Simulation verification.
- Empirical validation.
- Prediction.
- Approximation.
- Conflicting observations.
- Revision of the model.

### Case study C - Program correctness

Describe a mathematical specification, a constructive proof, an extracted program and an independently implemented program.

Investigate:

- Signature compatibility.
- Semantic correspondence.
- Proof preservation.
- Computational equivalence.
- Counterexamples.
- Verification of implementation.

### Case study D - Conflicting knowledge

Represent several claims supported by different evidence and interpreted under different assumptions.

Investigate:

- Consistency.
- Contradiction.
- Context dependence.
- Revision.
- Unresolved judgments.
- Distinctions between semantic truth and epistemic status.

### Case study E - Knowledge about knowledge

Construct an ontology describing LEN's own knowledge representation.

Investigate claims about:

- The completeness of a formalization.
- The consistency of a collection of claims.
- The faithfulness of a representation.
- The preservation properties of a translation.
- The adequacy of a verification method.
- The limitations of a context.

This case study is particularly important because it tests the reflective capability of LEN directly.

---

## 22. Relationship with HyperMarkDown

LEN is not expected to carry the entire human-readable narrative of knowledge.

HyperMarkDown provides a rich environment for:

- Exposition.
- Mathematical notation.
- Definitions in natural language.
- Motivation.
- Evidence.
- References.
- Source code.
- Executable cells.
- Alternative explanations.
- Questions and answers.
- Knowledge reports.

Many LEN fragments will ultimately appear inside or alongside HyperMarkDown cards.

Consequently, do not optimize LEN examples exclusively for standalone readability by introducing narrative-oriented language constructs.

A HyperMarkDown card may explain what is being investigated in natural language, provide mathematical formulas for human readers, and include LEN declarations for machine-readable knowledge.

For example, a card might explain the mathematical distinction between existence and construction, include a Lean proof, reference a Rust implementation and supply LEN claims about the relationships between them.

The unit of human knowledge representation may be a card.

The ontological objects referenced by that card should remain independently identifiable and queryable.

Investigate how configuration and structured card metadata can provide LEN objects without requiring redundant declarations.

Do not make LEN responsible for the storage and presentation responsibilities already covered by HyperMarkDown.

---

## 23. Relationship with HQL

HQL may eventually provide query, analysis and reporting capabilities over LEN knowledge objects.

The ontology should therefore make knowledge structurally accessible.

Potential reports include:

- Claims without formal interpretations.
- Claims without supporting evidence.
- Unverified witnesses.
- Contradictory judgments.
- Contextual representation coverage.
- Unresolved semantic correspondence claims.
- Stale proofs or evidence.
- Dependencies between claims.
- Theory consistency assessments.
- Known limitations of transformations.
- Knowledge revision history.

The emphasis is on exposing meaningful typed knowledge objects rather than forcing HQL to parse opaque source-code blocks.

Do not introduce HQL integration as a prerequisite for completing this branch.

Instead, ensure that the resulting ontology has a structure that could naturally support future querying and reporting.

---

## 24. Reflection and bootstrapping

One of the most ambitious goals of LEN is to become capable of describing aspects of its own knowledge model.

For example:

```
type Type
type Relation
type Function
type Claim
type Declaration
```

```
rel declares(d: Declaration, t: Type)

rel has_signature(r: Relation, s: Signature)

rel references(c: Claim, d: Declaration)

rel depends_on(a: Declaration, b: Declaration)

rel interprets(i: Interpretation, d: Declaration)
```

Investigate whether existing LEN declarations can become accessible as ontological objects.

For example, can a relation itself participate as an argument to another relation?

```
rel transitive(r: Relation)

rel symmetric(r: Relation)

rel total(r: Relation)
```

Can a named claim be passed as an argument?

```
rel contradicts(a: Claim, b: Claim)
```

Can a collection of declarations be investigated?

```
rel consistent(declarations: Collection(Declaration))
```

Determine the minimum reflection mechanisms necessary to support these capabilities.

Distinguish:

- Referring to a declaration as an object.
- Inspecting its structure.
- Quantifying over declarations.
- Applying a relation dynamically.
- Reasoning about propositions.
- Evaluating propositions.
- Self-referential claims.

These are different capabilities with different semantic and implementation requirements.

Do not assume that first-class references to claims automatically require unrestricted higher-order logic.

Likewise, do not introduce unrestricted self-reference without investigating consistency and paradoxes.

Identify precisely where L0 is sufficient and where additional formal machinery becomes necessary.

---

## 25. Generic types and standard data structures

The ontology will likely require collections and structured objects.

Investigate support for types such as:

```
Set(Claim)

List(Evidence)

Map(Context, Interpretation)

Collection(Declaration)
```

Do not automatically introduce native set, map or list manipulation syntax.

Distinguish:

- The ability to describe a collection type.
- The ability to instantiate a structured value.
- The ability to relate collections.
- The ability to execute algorithms over collections.
- The ability to serialize collections.
- The ability to query collections.

A substantial amount of collection knowledge may itself be expressed using LEN.

For example:

```
rel member(x: T, s: Set(T))

rel subset(a: Set(T), b: Set(T))

fn union(a: Set(T), b: Set(T)) -> Set(T)
```

Investigate what minimum generic type and structured value machinery is required by the knowledge ontology.

Avoid transforming LEN into a general-purpose programming language.

Collections and structured values should increase ontological expressiveness rather than introduce unnecessary computational machinery.

---

## 26. Investigate existing mathematical foundations

Research relevant established work where it directly informs the ontology.

Potential areas include:

- Model theory.
- Institution theory.
- Logical frameworks.
- Type theory.
- Constructive mathematics.
- Curry-Howard correspondence.
- Epistemic logic.
- Proof theory.
- Multi-valued and paraconsistent logics.
- Knowledge representation.
- Ontology languages.
- Formal concept analysis.
- Belief revision.
- Formal specification and refinement.
- Semantic interoperability.

Do not import entire mathematical frameworks indiscriminately.

Identify the concepts, distinctions and relationships that are relevant to LEN.

Clearly distinguish established mathematical definitions from experimental LEN abstractions.

The purpose is to develop a precise ontology, not to accumulate terminology.

---

## 27. Experimental syntax policy

Use the existing LEN grammar wherever possible.

When an example cannot be expressed, classify the limitation.

Is it:

1. A missing standard-library type?
2. A missing relation?
3. A missing generic type mechanism?
4. A missing structured value mechanism?
5. A missing reflection capability?
6. A missing semantic operation?
7. An interoperability limitation?
8. A genuine grammar limitation?

Only the last category necessarily suggests introducing syntax.

The proposed `decl` construct should receive special attention because it may provide a general-purpose solution to several existing specialized declaration mechanisms.

Nevertheless, do not introduce it before evaluating existing typed constant and value declaration mechanisms.

Avoid introducing separate keywords for:

```
theory
context
evidence
witness
judgment
interpretation
binding
method
transformation
report
```

unless there is a demonstrated requirement that cannot reasonably be addressed through types, relations and general declarations.

Review existing keywords such as:

```
define
formal
interpret
```

and determine whether they express genuinely different language-level operations.

It is acceptable for this branch to conclude that some constructs should remain, others should be deprecated, and some should be replaced by standard ontology.

Document the reasoning.

---

## 28. Implementation approach

Proceed independently through several research and implementation iterations.

### Iteration 1 - Repository and architecture audit

Review:

- Current LEN grammar.
- Existing type system.
- Relation declarations.
- Function support.
- Claim representation.
- Module system.
- Contexts.
- Formalization mechanisms.
- Evidence and methods.
- Goals and investigation operations.
- Standard library.
- Archived implementations.
- Architectural decision records.
- Existing examples and fixtures.

Identify which knowledge concepts are already expressible.

### Iteration 2 - Knowledge ontology design

Develop a coherent ontology using existing language constructs.

Create standard-library modules or experimental modules organized by meaningful responsibilities.

Potential organization:

```
knowledge/
    core.len
    proposition.len
    theory.len
    logic.len
    context.len
    interpretation.len
    truth.len
    evidence.len
    witness.len
    judgment.len
    transformation.len
    verification.len
    validation.len
    reflection.len
```

This is a suggested organizational structure, not a mandatory taxonomy.

Prefer existing repository conventions.

### Iteration 3 - Expressiveness experiments

Implement the substantive case studies.

For every example, determine:

- What can be expressed directly in L0.
- What requires L1 semantics.
- What requires external configuration.
- What requires runtime or adapter support.
- What cannot currently be expressed.

Do not conceal limitations through pseudo-implementations.

### Iteration 4 - Structured declaration and configuration experiment

Investigate externally configured typed objects.

Experiment with `decl` if necessary.

Demonstrate equivalent inline and external representations of contexts, evidence, witnesses and methods.

Avoid introducing separate configuration languages for each object category.

### Iteration 5 - Minimal implementation changes

Implement missing capabilities only where justified by the experiments.

Prioritize:

- First-class references to declarations.
- Typed structured values.
- Necessary generic type support.
- Configuration-backed objects.
- Ontological consistency.
- Clear validation diagnostics.

Do not build a general-purpose inference engine, theorem prover or multilingual compiler unless a narrowly scoped change is necessary and justified.

### Iteration 6 - Documentation and assessment

Document the ontology, design decisions, examples and unresolved questions.

Produce a clear assessment of how much can be expressed with L0.

---

## 29. Required deliverables

The feature branch should contain the following.

### Knowledge ontology

A coherent collection of LEN modules describing the foundational concepts and relationships of knowledge.

### Working examples

Representative examples that exercise the ontology and demonstrate actual expressive capabilities.

Clearly separate executable examples from conceptual syntax sketches.

### Expressiveness assessment

Produce a detailed report with a matrix such as:

| Knowledge concept           | Expressible in current L0 | Requires extension | Requires L1 | Requires adapter |
| --------------------------- | ------------------------- | ------------------ | ----------- | ---------------- |
| Claim relationships         | <br>                      | <br>               | <br>        | <br>             |
| Theory composition          | <br>                      | <br>               | <br>        | <br>             |
| Context representation      | <br>                      | <br>               | <br>        | <br>             |
| Evidence provenance         | <br>                      | <br>               | <br>        | <br>             |
| Witness references          | <br>                      | <br>               | <br>        | <br>             |
| Truth mappings              | <br>                      | <br>               | <br>        | <br>             |
| Semantic correspondence     | <br>                      | <br>               | <br>        | <br>             |
| Transformation preservation | <br>                      | <br>               | <br>        | <br>             |
| Structured configuration    | <br>                      | <br>               | <br>        | <br>             |
| Reflective declarations     | <br>                      | <br>               | <br>        | <br>             |

Populate the matrix with actual findings.

### Grammar assessment

Identify existing keywords that may be:

- Essential.
- Useful syntactic conveniences.
- Redundant with typed declarations.
- Premature abstractions.
- Candidates for deprecation.
- Dependent on unresolved semantic requirements.

### Configuration design

Document how contexts, evidence, witnesses, methods, bindings and other objects can be loaded externally or declared inline.

### Architectural decisions

Document important decisions and alternatives, including the rationale for adding or declining syntax.

### Tests

Add parser, type-checking and semantic tests appropriate to the implemented capabilities.

Test invalid references, incompatible types, malformed declarations and other relevant failure cases.

### Open research questions

Document limitations that cannot responsibly be resolved in this branch.

---

## 30. Non-goals

This branch is not intended to:

- Invent a new general-purpose programming language.
- Reimplement Prolog.
- Implement a universal theorem prover.
- Implement a universal FFI.
- Parse every foreign programming language.
- Introduce a separate keyword for every epistemological concept.
- Reproduce HyperMarkDown's narrative and storage responsibilities.
- Reproduce HQL's querying and execution capabilities.
- Establish that all formal systems can be translated into one universal logic.
- Claim semantic equivalence from signature compatibility.
- Introduce another namespace mechanism merely to group claims.

Do not confuse a declaration of a relation with an implementation capable of deciding that relation.

For example:

```
rel consistent(t: Theory)
```

expresses the concept of consistency.

It does not imply that LEN can decide consistency for every theory.

That distinction is essential throughout the branch.

---

## 31. Success criteria

The branch succeeds if it demonstrates, with substantive examples, that LEN can describe a significant part of the ontology of knowledge using a small and coherent collection of existing language primitives.

The result should clarify:

1. Which epistemological concepts can be represented directly.
2. Which relationships between knowledge objects are expressible.
3. How claims become first-class objects.
4. How knowledge can be investigated across contexts.
5. How contextual truth and epistemic judgments relate.
6. How evidence, witnesses and interpretations can originate from configuration.
7. Which existing syntax is actually necessary.
8. Which extensions to L0 are genuinely justified.
9. Where L1 formal reasoning becomes necessary.
10. What distinguishes LEN from existing relational knowledge systems.

A successful branch does not necessarily contain more language features than the current implementation.

It may contain fewer dedicated language constructs, a substantially richer standard ontology and a much clearer account of what LEN is intended to express.

The central ambition is not merely to represent knowledge.

It is to make knowledge itself available as a domain of inquiry.

**Use the power of LEN to describe LEN's own knowledge model. Before extending the language, investigate whether the language can already express the extension as knowledge.**

## **The central architectural direction**

The prompt deliberately separates the following responsibilities:

**L0 - Ontological primitives**

type

rel

fn

const

claim

decl?

Small, open-ended language foundation

**Knowledge ontology expressed in LEN**

Claim

Theory

Context

Interpretation

TruthDomain

TruthMapping

Evidence

Witness

Judgment

Method

Transformation

Representation

Types, relationships and claims rather than dedicated grammar

**Configuration**

Typed objects, contexts, evidence, bindings and resources

**L1 and adapters**

Interpretation, formal reasoning, verification and computation

**HyperMarkDown**

Human-readable knowledge

**HQL**

Knowledge queries and reports

I intentionally left `decl` as an experimental construct rather than a finalized keyword. I like its potential as a general mechanism for supplying structured typed objects, but the agent should first establish whether it offers something that `const` and existing value declarations cannot.

The most important deliverable is the **L0 expressiveness assessment**. It should reveal the actual boundaries of the language rather than produce another speculative grammar redesign.

The code examples are design candidates, not assertions about currently supported LEN syntax. The agent is explicitly tasked with validating them against the repository, implementing justified missing capabilities, and distinguishing ontological expressibility from computational decidability.