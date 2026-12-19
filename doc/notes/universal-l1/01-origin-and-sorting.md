# Origins: one claim, several representations

The discussion began with the sorting program example. Its intent was to distinguish existence, construction, compilation, concrete testing, empirical support and mathematical proof. The original syntax was verbose because it introduced context, define, formal, method, evidence and multiple goal verbs simultaneously.

```len
module formal.sorting_program
type Seq
const Shuffled, Ordered: Seq
rel sorted(s: Seq)
rel permutation(a: Seq, b: Seq)
rel sorts(input: Seq, output: Seq)
rel total(r: Rel(Seq, Seq))
claim SortExists { total(sorts) }
claim OneCaseSorts { sorts(Shuffled, Ordered) }
```

Three representations were proposed: classical existence `∀ i, ∃ o, sorts(i,o)`; constructive dependent type `Π i, Σ o, sorts(i,o)`; Rust signature `fn sort(input: &[i32]) -> Vec<i32>`. The latter is not equivalent to existence or correctness. A function returning an empty vector type-checks. A proof of existence does not verify an independently implemented Rust algorithm. A failing implementation does not refute existence.

Restore the distinction between relations and functions:

```len
fn sort(input: Seq) -> Seq
fn is_sorted(s: Seq) -> Boolean
claim Correctness { realizes(sort, sorts) }
claim Decidability { decides(is_sorted, sorted) }
```

Reviewed 2026-12-06: `realizes` and `decides` are not declared anywhere; they stand for relations a library would declare. The scalar type is `Boolean`. The sorting example in the current grammar is [examples/formal/sorting-program.len](../../../examples/formal/sorting-program.len).

A unary relation is already a complete predicate declaration, not a missing result type. A relation does not designate inputs and outputs. A function specifies a mapping; it need not be executable at L0. Functions can be characterized through graphs and totality/uniqueness, but explicit signatures are practical.

## Questionnaire

| Question | Answer or investigation |
|---|---|
| What is sorting? | Domain vocabulary |
| What does correctness mean? | Specification |
| Does an output exist? | Existence proof |
| Can we construct a program? | Implementation |
| Is it well-typed? | Compilation |
| Does a particular case work? | Execution and check |
| Does it generally appear to work? | Empirical evidence |
| Is it correct for all inputs? | Mathematical proof |
| Does the proof apply to this implementation? | Preservation/correspondence |
| Does the specification capture the intended problem? | Validation |

This is a reusable investigation questionnaire, not a prescribed workflow. HyperMarkDown can supply explanatory prose, human-facing mathematical formulas and motivation. LEN fragments need not reproduce the whole narrative. Do not simplify by deleting explanations or essential distinctions. Avoid toy ancestry/transitivity examples that demonstrate no new capacity beyond Prolog.
