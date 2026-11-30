I think the knowledge ontology experiment fundamentally changes what L1 needs to be.

Previously, L1 had to introduce concepts such as contexts, methods, evidence, interpretations and formalizations because L0 could not adequately represent them. That is no longer the case.

L0 can now describe those concepts as ordinary typed objects and relations. Consequently, L1 should not introduce a parallel ontology through specialized keywords.

Instead, I would investigate three responsibilities for L1:

- **Expression:** Giving L0 relations more natural and domain-specific syntactic forms.
- **Semantics:** Establishing how expressions are interpreted, composed and reasoned about.
- **Investigation:** Resolving goals by obtaining evidence, witnesses, computations or proofs.

The first responsibility is particularly interesting because it could allow LEN to acquire new syntax through its own declarations, rather than through modifications to the compiler.

## **1. Turn relations into syntax**

We already explored this mechanism in the earlier design:

```
rel member(x: Element, s: Set) {
    form english: x belongs_to s
    form symbolic: x ∈ s
    form inverse: s contains x
}
```

All these forms represent the same relational application:

```
member(x, s)
```

This is more than operator overloading. A relation can have several syntactic representations, including representations that reverse the order of its arguments.

Now apply this to the knowledge ontology.

```
rel entails(a: ClaimRef, b: ClaimRef) {
    form logical: a entails b
    form symbolic: a ⊨ b
}

rel contradicts(a: ClaimRef, b: ClaimRef) {
    form english: a contradicts b
}

rel supports(e: Evidence, c: ClaimRef) {
    form english: e supports c
}

rel establishes(w: Witness, c: ClaimRef) {
    form english: w establishes c
}
```

We could then express knowledge naturally:

```
claim Consistency {
    ModelA contradicts ModelB
}

claim EvidenceRelevant {
    Experiment supports Hypothesis
}

claim ProofValid {
    Proof establishes Hypothesis
}
```

There is no specialized epistemological grammar here. The ontology supplies the vocabulary and its syntactic forms.

But this only scratches the surface of what such a mechanism could accomplish.

## **2. Go beyond infix notation: relational scopes**

The really interesting experiment would be to allow a relation to establish a syntactic scope in which some of its arguments are already supplied.

Consider:

```
rel interprets(
    interpretation: Interpretation,
    claim: ClaimRef,
    context: Context
)
```

Normally, we write:

```
fact interprets(I1, SortExists, Classical)
fact interprets(I2, SortCorrect, Classical)
fact interprets(I3, SortExists, Constructive)
```

But suppose we partially bind the context:

```
interprets(_, _, Classical)
```

The remaining signature is effectively:

\\[ Interpretation\times ClaimRef\to Prop \\]

What if LEN could introduce a syntactic scope around this partially bound relation?

```
interpret(Classical) {
    I1 for SortExists
    I2 for SortCorrect
}

interpret(Constructive) {
    I3 for SortExists
}
```

The word `interpret` would not necessarily be a compiler keyword. It could be a named form of the `interprets` relation.

Conceptually, the form declaration might look like this:

```
rel interprets(i: Interpretation, c: ClaimRef, ctx: Context) {
    form statement:
        i interprets c in ctx

    form scoped:
        interpret(ctx) {
            i for c
        }
}
```

This introduces something more powerful than ordinary infix notation: **a reusable scoped representation of a relation.**

The context parameter is bound once and inherited by the expressions inside the block.

Importantly, the block should not implicitly turn these relations into established facts. That requires an assertion mechanism such as `fact`, or another explicitly defined semantic operation.

## **3. A universal mechanism: relational specialization**

I would investigate a general mathematical mechanism underneath this syntax.

Given an n-ary relation:

\\[ R\subseteq A_1\times A_2\times\cdots\times A_n \\]

We can specialize it by fixing one or more arguments.

For example:

\\[ R_c(a,b)=R(a,b,c) \\]

The specialized relation has fewer free arguments, but its meaning is derived from the original relation.

This could become the foundation of contextual scopes.

Original ontological relation

\\[ interprets(i,c,ctx) \\]

Specialized relation

\\[ interprets\_{Classical}(i,c) \\]

The language does not need to understand the concept of interpretation intrinsically. It only needs to understand parameter binding, relation signatures and syntactic forms.

The same mechanism could apply to almost any domain.

### **Evidence scope**

```
rel supports(
    evidence: Evidence,
    claim: ClaimRef,
    context: Context
)
```

```
supports(ExperimentalReview) {
    MeasurementA -> Prediction
    MeasurementB -> Calibration
}
```

### **Theory scope**

```
rel contains(t: Theory, c: ClaimRef)
```

```
contains(SortingTheory) {
    SortExists
    SortCorrect
    SortTerminates
}
```

### **Transformation scope**

```
rel preserves(t: Transformation, p: Property)
```

```
preserves(ProofExtraction) {
    ComputationalBehavior
    Termination
}
```

There is no need to introduce separate grammatical constructs for interpretations, theories, evidence or transformations.

They are all different forms of the same underlying mechanism.

## **4. The connection to HQL receiver types**

There is a conceptual connection to receiver types in HQL.

A function with an explicit first argument:

```
f(a: A, b: B) -> C
```

may be represented through receiver-oriented notation:

```
a.f(b)
```

One argument becomes structurally distinguished in the syntax.

But relations do not have a natural first argument or receiver. Any argument could become the receiving object.

For example:

```
rel establishes(
    w: Witness,
    c: ClaimRef,
    ctx: Context
)
```

We could have several forms:

```
Proof establishes Correctness in Lean
```

```
Correctness established_by Proof in Lean
```

```
in(Lean) {
    Proof establishes Correctness
}
```

```
establishes(Proof) {
    Correctness in Lean
    Termination in Lean
}
```

All represent applications of the same underlying relation.

In this sense, LEN could generalize the receiver concept into **arbitrary argument binding and syntactic projection**.

| Mechanism           | What becomes implicit                                    |
| ------------------- | -------------------------------------------------------- |
| Receiver function   | One distinguished argument                               |
| Infix relation      | Argument positions expressed through notation            |
| Partial application | Selected bound arguments                                 |
| Relational scope    | Bound arguments shared across multiple expressions       |
| Named form          | A particular syntactic representation of the application |

This is related to existing work on mixfix notation. Agda, for example, supports operators consisting of several named parts interspersed with argument positions, as well as syntax declarations with variable-binding scopes.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://agda.readthedocs.io\&sz=32)

Agda 2.9.0 documentation+1



LEN's experiment would be to extend this idea specifically around typed relational knowledge and reusable scopes.

## **5. A more radical experiment: forms as refinements**

Perhaps a syntactic form should not be limited to rearranging the arguments of one relation.

Consider:

```
rel interprets(i: Interpretation, c: ClaimRef, ctx: Context)

rel faithful(i: Interpretation)

rel complete(i: Interpretation)
```

We might want a more specialized expression:

```
faithful_interpretation(i, c, ctx)
```

With the intended expansion:

```
interprets(i, c, ctx) and faithful(i)
```

Or a scope:

```
interpret(Classical) {
    faithful I1 for SortExists
    partial I2 for SortCorrect
}
```

This would mean that syntax may represent a structured combination of relations, rather than merely a different spelling of an atomic relation.

There is an important distinction here:

| Form             | Expansion                                  |
| ---------------- | ------------------------------------------ |
| Simple form      | One relational application                 |
| Specialized form | One application with bound arguments       |
| Scoped form      | Multiple applications sharing arguments    |
| Composite form   | An expression containing several relations |
| Binding form     | An expression introducing scoped variables |

These could be progressively implemented rather than introduced simultaneously.

The first three would already provide a substantial syntactical extension without requiring a complicated macro system.

Composite forms and binding forms would begin to introduce more substantial L1 machinery.

## **6. Can&#x20;**`formal`**&#x20;and&#x20;**`interpret`**&#x20;disappear as keywords?**

Let us take the existing ontology seriously.

```
type Interpretation
type Representation
type Context

rel interprets(i: Interpretation, c: ClaimRef, ctx: Context)

rel represents(r: Representation, c: ClaimRef)

rel uses(i: Interpretation, r: Representation)
```

We can supply the interpretation objects from configuration:

```
decl ClassicalExistence: Interpretation {
    // Typed configuration
}

decl ConstructiveExistence: Interpretation {
    // Typed configuration
}
```

Then express their relationships:

```
fact ClassicalExistence interprets SortExists in Classical

fact ConstructiveExistence interprets SortExists in Lean
```

And formulate questions about those relationships:

```
claim ClassicalFaithful {
    faithful(ClassicalExistence)
}

claim ConstructiveFaithful {
    faithful(ConstructiveExistence)
}
```

The external representations might contain strings, resource references or native source artifacts.

Consequently, a specialized `formal` keyword is not inherently necessary for representing the existence of a formalization.

The remaining question is whether the old `formal` construct performs an additional semantic operation, such as submitting a native proposition to a proof backend.

If it does, that operation must be preserved somewhere. Replacing its syntax with an ontological relation does not automatically reproduce its execution semantics.

That is the distinction I would make throughout the L1 redesign.

## **7. Context as a scope over expressions**

There is another potentially useful construct:

```
in(Classical) {
    claim SortExistence {
        total(sorts)
    }

    claim Correctness {
        realizes(sort, sorts)
    }
}
```

But what does this scope actually mean?

There are several possibilities:

| Interpretation of the scope | Meaning                                          |
| --------------------------- | ------------------------------------------------ |
| Argument binding            | Context supplied to contextual relations         |
| Semantic scope              | Expressions interpreted using a specified logic  |
| Assumption scope            | Expressions investigated under selected premises |
| Execution scope             | Operations delegated to a particular adapter     |
| Notation scope              | Particular syntactic forms made available        |

These are not necessarily the same thing.

I would avoid making `in(Context)` automatically perform all five operations.

The most promising approach is to begin with argument binding as a universal mechanism and then investigate which additional scope semantics L1 needs.

For example:

```
claim Correspondence {
    equivalent(ClassicalExistence, ConstructiveExistence)
}
```

Could be syntactically specialized:

```
in(ComparisonContext) {
    claim Correspondence {
        ClassicalExistence equivalent ConstructiveExistence
    }
}
```

Its underlying relational expression would remain:

```
equivalent(
    ClassicalExistence,
    ConstructiveExistence,
    ComparisonContext
)
```

No additional context keyword would be needed merely to express that relationship.

## **8. But where does actual reasoning happen?**

This is where the definition of L1 becomes important.

Syntactic forms alone do not introduce reasoning. They translate one representation into another.

For reasoning, LEN needs some notion of what follows from what.

Consider the ontology:

```
rel candidate_for(w: Witness, i: Interpretation)
rel checked(w: Witness, i: Interpretation)
rel interprets(i: Interpretation, c: ClaimRef, ctx: Context)
rel faithful(i: Interpretation)

rel establishes(w: Witness, c: ClaimRef, ctx: Context)
```

A possible inference policy might be expressed as:

```
rule {
    checked(w, i)
    and interprets(i, c, ctx)
    and faithful(i)

    implies establishes(w, c, ctx)
}
```

Using named forms:

```
rule {
    w checked_against i
    and i faithfully_interprets c in ctx

    implies w establishes c in ctx
}
```

This is a meaningful case study for LEN because it expresses reasoning about knowledge itself.

The policy does not prove faithfulness. It does not verify the witness. It specifies the conditions under which a checked witness can be taken as establishing an underlying claim.

The branch already contains a limited Horn-based experiment of this kind: transfer is permitted when witness checking and interpretation faithfulness are explicit premises.&#x20;

Pasted text(2).txt



I would build on that experiment rather than start a new general-purpose logic engine.

### **Reasoning can itself be contextual**

A rule may be sound in one context and inappropriate in another.

For example:

```
rel sound(rule: RuleRef, ctx: Context)
```

Potentially, inference policies themselves could become first-class knowledge objects.

This would allow LEN to investigate not only propositions but also the validity of the inference mechanisms used to establish them.

`RuleRef` is not currently implemented, but it is a natural extension to investigate alongside `ClaimRef`, `TypeRef`, relation references and function references.

## **9. Do we already have everything we need for&#x20;**`goal`**?**

Almost everything necessary to **describe** a goal could already be represented through L0.

But we do not have everything necessary to resolve a goal.

That is an important distinction.

Suppose we introduce the following ontology:

```
type Goal
type Method
type Context
type Result
type Witness

rel concerns(g: Goal, c: ClaimRef)

rel depends_on(g: Goal, prerequisite: Goal)

rel uses(g: Goal, m: Method)

rel investigated_in(g: Goal, ctx: Context)

rel produces(g: Goal, r: Result)

rel resolves(r: Result, g: Goal)

rel establishes(w: Witness, c: ClaimRef, ctx: Context)
```

We can describe goals as ordinary objects:

```
decl ProveSorting: Goal {
    description: "Establish sorting correctness"
}

fact concerns(ProveSorting, SortCorrect)

fact uses(ProveSorting, LeanChecker)

fact investigated_in(ProveSorting, Constructive)
```

We can describe dependencies:

```
fact depends_on(ProveSorting, ValidateSpecification)
```

We can describe possible results:

```
claim GoalResolved {
    resolves(SortingProofResult, ProveSorting)
}
```

However, nothing here causes Lean to execute.

Nothing schedules the goal, searches for a witness, records a result or updates the investigation status.

L0 can describe these operations without performing them.

## **10. Goal as the boundary between knowledge and action**

This may be the reason why `goal` deserves special treatment.

The difference between a `claim` and a `goal` is not necessarily the underlying proposition.

It is the intention attached to that proposition.

```
claim SortCorrect {
    realizes(sort, sorts)
}
```

This asserts something to be investigated.

```
goal EstablishCorrectness {
    SortCorrect
}
```

This requests that something be done about it.

I would investigate `goal` as a general mechanism for requesting the establishment of a relational expression.

For instance:

```
goal CheckInterpretation {
    faithful(ClassicalExistence)
}
```

```
goal VerifyProof {
    checked(SortProof, ConstructiveExistence)
}
```

```
goal EstablishClaim {
    establishes(SortProof, SortExists, Constructive)
}
```

We have not introduced `prove`, `verify`, `interpret` or `justify` as separate execution keywords.

The relation describes the desired outcome.

The goal requests its establishment.

### **Goal resolution**

A resolver could be associated with particular relations or signatures.

```
type Resolver
type Method

rel resolves_with(g: Goal, m: Method)

rel handles(r: Resolver, m: Method)
```

The concrete resolver configuration may be externally supplied:

```
resolvers:
  LeanProofChecker:
    adapter: lean
    operation: check

  RustCompiler:
    adapter: rustc
    operation: build

  EmpiricalReview:
    adapter: hql
    operation: evaluate_evidence
```

These are proposed configuration structures, not currently supported LEN syntax.

The central idea is that a goal should express what must be established, whereas a resolver supplies a way of attempting to establish it.

## **11. One generic goal mechanism instead of many investigation verbs**

Consider the existing operations:

```
implement
evaluate
prove
justify
conclude
```

They all request different types of work.

But perhaps the desired result can be expressed through a relation from the ontology.

| Existing operation | Desired relational outcome                   |
| ------------------ | -------------------------------------------- |
| `implement`        | `realizes(program, function)`                |
| `evaluate`         | `produces(method, result)`                   |
| `prove`            | `establishes(proof, claim, context)`         |
| `verify`           | `conforms(artifact, specification)`          |
| `justify`          | `supports(evidence, claim)`                  |
| `conclude`         | A contextual judgment exists                 |
| `interpret`        | `interprets(representation, claim, context)` |

That suggests a powerful unification:

```
goal BuildProgram {
    Program realizes sort
}

goal CheckProgram {
    Binary conforms BuildRequirements
}

goal VerifyProof {
    Proof establishes SortCorrect in Lean
}

goal ValidateModel {
    Model adequately_represents Phenomenon
}
```

The vocabulary originates from the ontology.

The `goal` construct supplies the operational intention.

A resolver or method provides the implementation.

**L0 relation**\
`establishes(w, c, ctx)`

Defines what kind of relationship we are discussing

**L1 goal**\
`Proof establishes Correctness in Lean`

Specifies the desired outcome

**Resolution**

Find a method, run a checker, search or request a witness

**Established**

**Refuted**

**Unresolved**

**New knowledge**

Judgment, witness, evidence, provenance and context

This is where LEN's strange loop becomes operational.

The system describes knowledge, investigates that knowledge and produces new knowledge about it.

## **12. What is still missing from goals?**

There is one particularly important capability: expressing an unknown object that we want to obtain.

Consider:

```
goal FindProof {
    establishes(Proof, SortCorrect, Lean)
}
```

Does `Proof` already exist, or are we asking the system to find or construct it?

Those are different questions.

We need some distinction between checking a concrete relational application and searching for a satisfying assignment.

For example, exploratory syntax might be:

```
goal FindProof(p: Witness) {
    p establishes SortCorrect in Lean
}
```

Or:

```
goal FindProof {
    exists p: Witness {
        p establishes SortCorrect in Lean
    }
}
```

The first could represent an output-bearing investigation. The second expresses an existential proposition to establish.

They should not be assumed equivalent.

This opens the question of goal results:

\\[ Goal(P(x))\longrightarrow Witness(x) \\]

A goal might resolve by producing a binding for an unknown object, a proof of a proposition, a counterexample, an empirical report or some other judgment.

This is one area where the relational programming heritage of LEN becomes particularly valuable, but we would be applying it to knowledge investigation rather than elementary database-style inference.

## **13. Cross-language interoperability**

The same model could accommodate external languages without LEN becoming a binding language.

```
goal CheckProof {
    Proof establishes Correctness in Lean
}
```

```
goal CheckImplementation {
    Program conforms Specification in Rust
}
```

```
goal EvaluateEvidence {
    Observations support Hypothesis in StatisticalReview
}
```

Each context may use a different execution mechanism.

The common elements are:

- Typed objects.
- Relational expressions.
- Desired outcomes.
- Contextual semantics.
- Resolution methods.
- Returned knowledge.

The important part is that the goal result must preserve its native meaning.

A successful Rust build cannot automatically establish a mathematical correctness claim. An unsuccessful Lean proof search cannot automatically establish falsity.

Truth translation and goal resolution therefore need to cooperate, but they should remain distinguishable operations.

## **14. What L1 could become**

I would now organize the L1 investigation around the following capabilities.

| Capability           | Responsibility                        |
| -------------------- | ------------------------------------- |
| `form`               | Alternative syntactic representations |
| Argument binding     | Specialization of relations           |
| Scoped forms         | Shared parameters across expressions  |
| Composition          | Combining relational expressions      |
| Quantification       | Introducing and binding variables     |
| Rules                | Expressing permitted inference        |
| Goals                | Requesting establishment or discovery |
| Resolution           | Delegating investigation to methods   |
| Contextual judgments | Interpreting and recording results    |

Some of these are syntax. Some are semantic mechanisms. Some are runtime responsibilities.

They should not all become keywords.

### **L0 - Knowledge ontology**

type

rel

fn

const

decl

claim

fact

Defines the vocabulary and structure of knowledge

### **L1 - Compositional formalism**

**Forms**

Syntax and notation

**Scopes**

Binding and specialization

**Expressions**

Composition and quantification

**Rules**

Inference and consequences

**Goals and investigation**

What knowledge do we want to establish?

Native inference

Proof systems

Execution

Empirical data

AI agents

Human inquiry

Investigation returns new knowledge expressible again at L0.

## **15. Suggested experiments for the next feature branch**

I would not redesign the entire L1 grammar immediately. I would conduct five progressively more ambitious experiments.

| Experiment                 | Objective                                                         |
| -------------------------- | ----------------------------------------------------------------- |
| E1 - Named forms           | Turn existing ontology relations into natural syntax              |
| E2 - Scoped forms          | Introduce shared argument binding and relational specialization   |
| E3 - Composite forms       | Compose several relational expressions through reusable syntax    |
| E4 - Relational goals      | Express desired outcomes without specialized investigation verbs  |
| E5 - Contextual resolution | Resolve goals through external methods and return typed judgments |

A possible branch name:

`feat/relational-formalism`

The experiments should explicitly measure which existing L1 keywords can be replaced by ontology relations and generic forms without losing functionality.

The existing Horn backend can provide a limited reasoning experiment. Lean, Rust or HQL can provide external resolution experiments without requiring universal language bindings.

## **16. The strongest hypothesis to investigate**

I would formulate the next stage of LEN development around this hypothesis:

> **L1 is not a second ontology. It is a compositional formalism over the ontology declared at L0.**

Under this hypothesis:

- `interpret` could become a form of an ontological relation.
- `formal` could become a representation object and its relationship to a claim.
- `context` could become a typed object and a bound argument.
- `method` could become a configured resolution object.
- `prove` could become a particular kind of relational goal.
- `form` could become a universal syntactic extension mechanism.
- `goal` could become the generic operational entry point.

The major unresolved questions are the exact semantics of scoped forms, variable binding, composition, inference policies and goal resolution. The examples above are proposed experiments, not existing supported syntax. The current LEN report confirms that `form` already provides notation support, while general rule/query capabilities and the bridge from typed objects to executable adapters remain incomplete.


see results of [assessment.md](assessment.md)



Of all these ideas, I would prioritize **relational scopes and generic goal resolution**. Together, they could establish a coherent relationship between ontology, syntax and action without accumulating specialized language constructs.