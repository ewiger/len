# Card knowledge reports and epistemic assessment

Status: supplementary design proposal, grounded in the earlier `judgments-evidence-and-knowledge-revision.md` research note (29 November 2026) and the HMD card discussions. The exact previous card schema was not recovered; the schema and LEN syntax below are new candidates.

## Principles

- The HMD card is the fundamental addressable unit of knowledge; claims are units of propositional inquiry, and judgments are units of assessment.
- Keep the card, its claims, formalizations, evidence, judgments and report separately identifiable.
- Representation, formalization and specificity describe the expression of knowledge, not its truth. They can apply to sections as well as whole cards.
- A report is a versioned projection of epistemic state, not an authoritative replacement for the card or its evidence.
- Do not collapse different judgments into a universal truth value, confidence score or maturity scale.

## Assessment dimensions

| Aspect | Judgment | Required warrant or context |
|---|---|---|
| Syntactic | T derives phi | Calculus, premises, checked derivation |
| Semantic | M satisfies phi | Model, interpretation, witness or counterexample |
| Consistent truth | Syntactic and specified semantic judgments have compatible positive warrants and no outstanding refutation | Same premises and interpretation; independence of warrants recorded |
| Predictive | A predicts observations better than B | Timestamped forecasts, outcomes, scoring rule |
| Informational | A has shorter complete description than B | Code, decoder, shared background, model and residual cost |
| Evidential | Records support or oppose a judgment | Provenance, dependencies, admission policy |
| Certainty | Assessor assigns credence c | Method, assumptions, evidence, calibration if available |
| Understanding | An agent can explain or apply knowledge | Agent, background, task, effort budget, demonstration |
| Question validity | Answer suffices for intended purpose | Domain, question, purpose or decision policy, sufficiency witness |
| Specificity | Description restricts possible cases | Background and case sets |
| Generalization | Scope of applicability or out-of-sample performance | Domain or test distribution; distinguish the two meanings |
| Versional | A revision gained/lost warrants, resolved/introduced conflicts | Both snapshots, common questions, reasons for changes |

Consistent truth is a local proposed joint status, not a certificate of global theory consistency. Predictive log loss and ideal code length can share evidence; do not count them twice. Certainty and evidence qualify other judgments. No assumption that these are independent basis vectors.

## Evidence and judgments

For each judgment J in context C at revision v, retain positive and negative evidence sets. Their presence projection is (0,0) open, (1,0) supported only, (0,1) opposed only, (1,1) conflicted. Information order is inclusion of signs. A zero means absence of admitted evidence, not falsity. Continuous support strengths may occupy the unit square; they do not automatically define a probability. Distinguish not applicable, not evaluated, inconclusive, and assessed with no evidence.

Candidate record:

```yaml
id: J1
subject: claim:C1@7
aspect: syntactic
context: Euclidean@2
assertion: derives(T, phi)
method: kernel_check@1
positive: [evidence:P1]
negative: []
result: supported_only
certainty: null
run: R42
input_fingerprint: sha256:...
```

Evidence is an identifiable record, not just a score or a link. Preserve source identity and revision, exact artifact or excerpt, acquisition time and observation time where applicable, producer, method/run, interpretation, admissibility, dependency roots, and the judgment to which it contributes. A proof certificate, execution trace and backend verification report have distinct roles. Five reports derived from one observation do not provide five independent observations.

## Card structure and report

```mermaid
flowchart TD
  C[Card revision] --> P[Claims and questions]
  C --> D[Representation dimensions]
  P --> F[Formalizations and contexts]
  F --> J[Judgments]
  E[Evidence and artifacts] --> J
  J --> R[Knowledge report]
  D --> R
  R --> G[New inquiry obligations]
  G --> S[Persistent epistemic state]
  S --> R
  S --> U[Proposed card revisions]
  U --> C
```

Candidate report sections:

1. Identity, card revision, content fingerprint, report revision, assessment time and policy.
2. Card purpose, questions and domain of applicability.
3. Claim inventory with source anchors, statement, context, explicit assertion versus open inquiry, and formal representations.
4. Per-claim judgment matrix, evidence links and missing assessments.
5. Card-level checks: template conformance, reference integrity, internal and external consistency, evidence coverage, question coverage and freshness.
6. Version differences: gained/lost conclusions and warrants, conflicts introduced/resolved, changed dependencies.
7. Proposed inquiry obligations and revisions.

Card-level logical consistency requires a specified set of accepted assertions and a context. Two opposing open claims are not automatically inconsistent axioms. A solver returning unknown is not proof of consistency. Distinguish local conflict from global satisfiability. Aggregate counts must state denominators and coverage; do not average incompatible metrics.

## Candidate LEN and HQL integration

```len
claim C1 {
    transitive(ancestor)
}

formal C1 in Genealogy {
    forall x, y, z: Person {
        ancestor(x, y) and ancestor(y, z)
        implies ancestor(x, z)
    }
}

prove C1 in Genealogy
validate C1 in IntendedDomain
justify C1 using AvailableEvidence
```

A report request is a candidate composite operation, not yet a reserved keyword decision:

```len
report AncestryReport for AncestryCard {
    assess consistency
    assess evidence_coverage
    assess formal_verification
    assess semantic_validation
    assess freshness
}
```

HQL computes projections of stored assessments; LEN declares and opens the necessary obligations. HMD renders the results. Illustrative HQL:

```hql
import len

len.judgments()
| filter(|j| j.card == "AncestryCard")
```

Keep templates in `knowledge/types`, checks in `knowledge/validation`, and report functions in `knowledge/report` if following the earlier HMD organization. Generated report views can be rendered in a card or sidebar, or materialized as separate cards by policy. Do not silently rewrite authored claims.

## Question algebra and revision

For a finite relevant case domain W, a question Q partitions W by its answers. Q is sufficient for a decision D when equal Q answers imply equal D decisions. A counterexample consists of two in-scope cases with equal answers and different required decisions. Common refinement combines questions. A report can open follow-up questions based on the unresolved answer block. Specificity and question resolution are different: extra details may eliminate cases without eliminating any relevant answer alternatives.

Version comparison should preserve separate gains and losses in accepted conclusions and in warrants. Resolving conflict by withdrawing a premise may improve consistency while reducing accepted coverage. Historical evidence remains accessible; current warrants can be withdrawn.

## Open decisions

- Stable IDs and anchors for claims extracted from prose; whether extraction is reviewed before becoming a registered claim.
- Required judgments by card template and context; native result types and aggregation policies.
- How to define certainty methods, evidence independence, and understanding tests.
- Whether report is native LEN syntax or a standard report function and policy.
- How generated report revisions map to HMD cards and Git snapshots.

All syntax and example assessments are illustrative and unimplemented.
