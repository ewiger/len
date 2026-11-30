The knowledge ontology branch allows us to reconsider almost the entire L1 vocabulary.

I would distinguish between **ontological keywords**, **syntactical mechanisms**, and **operational primitives**. Many existing L1 keywords are actually ontological concepts disguised as language constructs.

The objective should be to replace specialized grammar with a universal vocabulary declared in L0, while retaining the mechanisms required to compose expressions, reason and resolve goals.

## **1. Keywords that can become L0 types**

These are the easiest candidates for removal because they primarily introduce structured objects.

| Existing keyword | L0 replacement | Recommendation                 |
| ---------------- | -------------- | ------------------------------ |
| `context`        | `Context`      | Remove after runtime migration |
| `method`         | `Method`       | Remove                         |
| `evidence`       | `Evidence`     | Remove                         |
| `model`          | `Model`        | Remove                         |
| `policy`         | `Policy`       | Remove dedicated declaration   |
| `card`           | `Card`         | Move to HMD ontology           |
| `theory`         | `Theory`       | Do not introduce               |
| `witness`        | `Witness`      | Do not introduce               |
| `judgment`       | `Judgment`     | Do not introduce               |

Instead of:

```
context Classical {
    logic: fol
    truth: boolean
}

method CheckProof {
    input: Proof
    output: Judgment
    implementation: lean::check
}

evidence Observations {
    source: "measurements.csv"
}
```

We use the universal declaration mechanism:

```
decl Classical: Context {
    logic: FOL
    truth: BooleanTruth
}

decl CheckProof: Method {
    adapter: Lean
    operation: "check"
}

decl Observations: Evidence {
    source: Measurements
}
```

Or supply exactly the same objects from configuration.

The knowledge ontology branch already implements the underlying object-supply mechanism. What remains missing is connecting these typed objects to the existing L1 execution machinery.

## **2. Keywords that can become L0 relations**

This is the more interesting category.

| Existing keyword | Candidate L0 relation         |
| ---------------- | ----------------------------- |
| `interpret`      | `interprets(i, c, ctx)`       |
| `formal`         | `formalizes(f, c, ctx)`       |
| `define`         | `defines(d, s, ctx)`          |
| `implement`      | `implements(p, f, ctx)`       |
| `prove`          | `proves(w, c, ctx)`           |
| `disprove`       | `refutes(w, c, ctx)`          |
| `verify`         | `verifies(v, a, s)`           |
| `justify`        | `justifies(j, c)`             |
| `conclude`       | `concludes(j, c)`             |
| `evaluate`       | `evaluates(e, x, ctx)`        |
| `assume`         | `premise(c, ctx)`             |
| `needs`          | `depends_on(g, prerequisite)` |

These are candidate relations, not necessarily the final standard library vocabulary.

The important change is that these words no longer need to have meanings hardcoded into the compiler.

For example:

```
module std.knowledge.interpretation

rel interprets(
    i: Interpretation,
    c: ClaimRef,
    ctx: Context
)

rel faithful(i: Interpretation)

rel complete(i: Interpretation)

rel equivalent(
    a: Interpretation,
    b: Interpretation
)
```

LEN itself becomes capable of describing the relationships that were previously hidden inside specialized grammar.

## **3. Keywords become vocabulary through&#x20;**`form`

This is where the L0 ontology and L1 syntax extension meet.

```
rel interprets(i: Interpretation, c: ClaimRef, ctx: Context) {
    form statement:
        i interprets c in ctx

    form imperative:
        interpret c as i in ctx

    form scoped:
        interpret(ctx) {
            c as i
        }
}
```

These could all refer to the same underlying relation.

```
interprets(I1, SortExists, Classical)
```

```
I1 interprets SortExists in Classical
```

```
interpret SortExists as I1 in Classical
```

```
interpret(Classical) {
    SortExists as I1
}
```

The last three are syntactic representations, not independent semantic operations.

This is the universal mechanism I would investigate.

**A word can behave like a keyword syntactically without being a keyword in the language grammar.**

The compiler would understand forms, argument positions, scopes and type signatures. It would not need intrinsic knowledge of what interpretation means.

## **4. Separate vocabulary from assertion and intention**

There is a particularly important distinction between these three expressions:

```
fact Proof establishes Correctness in Lean
```

```
claim ProofValidity {
    Proof establishes Correctness in Lean
}
```

```
goal VerifyProof {
    Proof establishes Correctness in Lean
}
```

All three contain the same relational expression.

But they serve different purposes.

Common L0 vocabulary

**establishes(Witness, ClaimRef, Context)**

**fact**

Assert it

**claim**

State it for investigation

**goal**

Attempt to establish it

This is why I would retain `fact`, `claim` and `goal`.

They do not describe particular domains of knowledge. They determine what we are doing with a relational expression.

By contrast, `prove`, `verify`, `interpret` and `justify` describe particular kinds of relationships or activities. Their vocabulary can be open-ended.

## **5. Replacing the entire goal vocabulary**

Consider the original approach:

```
goal SortProved {
    prove SortExists in Types {
        backend lean
        source: "../fixtures/Sort.lean"
    }
}
```

With the knowledge ontology, we could express the relevant objects independently:

```
decl SortProof: Witness {
    // Artifact and interpretation references
}

decl LeanChecker: Method {
    // Adapter configuration
}
```

Then the goal becomes:

```
goal SortProved {
    establishes(SortProof, SortExists, Types)
}
```

Or using a declared form:

```
goal SortProved {
    SortProof establishes SortExists in Types
}
```

Or even:

```
goal SortProved {
    prove SortExists with SortProof in Types
}
```

Here, `prove` is supplied by the ontology's syntactical vocabulary.

The relation specifies the desired outcome. The resolver determines how to attempt to obtain it.

### **What about other operations?**

```
goal BuildProgram {
    Binary built_from Program
}

goal VerifyImplementation {
    Program conforms Specification
}

goal ValidateModel {
    Model represents Phenomenon adequately
}

goal CheckTranslation {
    Translation preserves Truth
}

goal ReviewEvidence {
    Observations support Hypothesis
}

goal CompareInterpretations {
    ClassicalInterpretation equivalent
        ConstructiveInterpretation
}
```

The compiler does not need separate implementations of six different grammatical verbs.

It needs a generic goal mechanism and a way to associate relational signatures with suitable resolution methods.

This is not currently implemented. It is the proposed operational architecture for L1.

## **6.&#x20;**`define`**&#x20;and&#x20;**`formal`**&#x20;deserve special attention**

These are not quite as straightforward to remove.

Currently, they associate native formal expressions with LEN declarations.

```
define sorts in Spec {
    ...
}

formal SortExists in Spec {
    ...
}
```

We can certainly describe these associations through L0:

```
type Representation
type Interpretation

rel represents(r: Representation, c: ClaimRef)

rel interprets(i: Interpretation, c: ClaimRef, ctx: Context)
```

But we still need some mechanism to supply the actual formal expression.

This might simply be a structured object:

```
decl ExistenceInterpretation: Interpretation {
    subject: SortExists
    context: Classical
    representation: ExistenceFormula
}
```

The representation could be supplied through configuration, an external resource, a raw string or an HMD code cell.

Then we could formulate:

```
goal FaithfulInterpretation {
    faithful(ExistenceInterpretation)
}
```

This is architecturally more interesting because the interpretation itself becomes an object of investigation.

However, removing `define` and `formal` before implementing the corresponding backend consumption mechanism would break existing functionality. The branch report explicitly identifies this limitation.&#x20;

Pasted text(2).txt



## **7. What cannot simply become L0 vocabulary?**

There are mechanisms that genuinely need language-level or runtime semantics.

| Mechanism             | Why it is necessary                 |
| --------------------- | ----------------------------------- |
| Type declarations     | Introduce domains of objects        |
| Relation declarations | Introduce typed predicates          |
| Function declarations | Introduce typed mappings            |
| Object declarations   | Introduce named values              |
| Claim declarations    | Introduce identifiable propositions |
| Fact assertions       | Supply relational assertions        |
| Forms                 | Define syntactic representations    |
| Variable binding      | Introduce and scope unknown values  |
| Composition           | Construct compound expressions      |
| Rules                 | Specify inference relationships     |
| Goals                 | Request investigation or resolution |

Consider `rule`.

We can certainly describe rules ontologically:

```
type Rule

rel sound(r: Rule, ctx: Context)
rel applicable(r: Rule, ctx: Context)
rel preserves_truth(r: Rule)
```

But these declarations do not make a rule executable.

Likewise, we can describe a goal ontologically without actually attempting to resolve it.

This is the boundary between **representing an operation** and **performing an operation**.

I would retain generic language mechanisms for the latter.

## **8. Candidate minimal vocabulary**

I would investigate the following architecture.

### **L0 - Ontological primitives**

```
module
import
private

type
rel
fn
const
decl

claim
fact
```

### **L1 - Universal formal mechanisms**

```
form
rule
goal
```

Alongside expression-level constructs for logical composition, variable binding, quantification and scoping.

### **Standard library - Open-ended vocabulary**

```
context
theory
interpretation
formalization
evidence
witness
method
judgment
transformation

interpret
implement
prove
disprove
verify
validate
justify
conclude
evaluate
assume
establish
support
refute
preserve
entail
```

The third group would not be reserved keywords. It would consist of types, relations, functions and their declared forms.

**L0 - Ontology**

type

rel

fn

const

decl

claim

fact

**L1 - Universal mechanisms**

**form**

Expression

**rule**

Inference

**goal**

Investigation

**Extensible knowledge vocabulary**

interpret

prove

verify

validate

justify

evaluate

conclude

preserve

entail

refute

support

implement

Declared through LEN itself, not hardcoded into its grammar

## **9. Migration assessment**

| Keyword     | Can be replaced ontologically? | Remaining implementation requirement    |
| ----------- | ------------------------------ | --------------------------------------- |
| `evidence`  | Yes                            | Object loading already exists           |
| `model`     | Yes                            | Object loading already exists           |
| `card`      | Yes                            | HMD integration where needed            |
| `method`    | Yes                            | Generic method execution                |
| `context`   | Yes                            | Context-to-backend bridge               |
| `policy`    | Partially                      | Executable inference semantics          |
| `define`    | Partially                      | Native representation elaboration       |
| `formal`    | Partially                      | Backend proposition submission          |
| `interpret` | Yes, as vocabulary             | Interpretation semantics where required |
| `implement` | Yes, as vocabulary             | Artifact production                     |
| `prove`     | Yes, as vocabulary             | Proof resolution                        |
| `disprove`  | Yes, as vocabulary             | Refutation resolution                   |
| `evaluate`  | Yes, as vocabulary             | Generic execution                       |
| `justify`   | Yes, as vocabulary             | Evidence assessment                     |
| `conclude`  | Yes, as vocabulary             | Judgment construction                   |
| `assume`    | Partially                      | Premise binding and scope semantics     |
| `needs`     | Yes, as a relation             | Dependency scheduling                   |
| `form`      | No                             | Universal syntactic mechanism           |
| `rule`      | Not entirely                   | Universal inference mechanism           |
| `goal`      | Not entirely                   | Universal resolution mechanism          |

## **10. What I would prioritize for L1**

Rather than extending the ontology further or redesigning all the old keywords individually, I would concentrate on three experiments:

`form`**&#x20;- Can we turn arbitrary typed relations into reusable syntactic expressions, including scoped forms?**

`rule`**&#x20;- Can we express meaningful inference policies over the knowledge ontology, including contextual transfer of judgments?**

`goal`**&#x20;- Can we request the establishment of arbitrary relational expressions and delegate their resolution to configured methods?**

These three mechanisms correspond to three fundamentally different capabilities.

| Mechanism | Central question             |
| --------- | ---------------------------- |
| `form`    | How do we express knowledge? |
| `rule`    | How do we derive knowledge?  |
| `goal`    | How do we obtain knowledge?  |

The proposed reduction is not yet a proven complete grammar. In particular, replacing an operational keyword with a relation preserves its descriptive meaning but does not automatically preserve its execution behavior. That is the main implementation challenge for the next branch.

Nevertheless, I think this gives us a strong architectural hypothesis:

> **L0 defines the vocabulary of knowledge. L1 defines the universal mechanisms for expressing, deriving and obtaining knowledge.**

Everything domain-specific should, wherever possible, be expressed using the language itself.