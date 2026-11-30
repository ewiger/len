In the recent quaternion Logic discussion, we developed a **scale of intelligence based on increasingly expressive intellectual capabilities**, beginning with verification, validation and understanding, and progressing towards recursive intelligence, strange loops and collective intelligence.

The first three orders are particularly relevant to HyperMarkDown because they describe fundamentally different ways of engaging with knowledge.

## **1. The three fundamental dimensions**

| Order | Capability        | Fundamental question                 |
| ----- | ----------------- | ------------------------------------ |
| I     | **Verification**  | Is the answer correct?               |
| II    | **Validation**    | Are we answering the right question? |
| III   | **Comprehension** | Do we understand the phenomenon?     |

### **I. Verification**

The ability to establish whether a statement follows from given premises, rules or evidence.

Verification operates within an established framework. It does not necessarily question the framework itself.

Examples include checking a mathematical proof, verifying a computation, or establishing whether a statement follows from a specification.

### **II. Validation**

The ability to establish whether the framework, model or question adequately represents the intended subject or purpose.

Validation goes beyond operating within a model. It investigates the relationship between the model and what it represents.

A mathematically correct answer to the wrong question may be perfectly verified but invalid for its intended purpose.

### **III. Comprehension (Understanding)**

The ability to construct, interpret, generalize and apply knowledge beyond the immediate question.

Comprehension manifests itself through:

- Explanation - why something happens.
- Prediction - what will happen under different conditions.
- Generalization - where else the knowledge applies.
- Compression - expressing essential knowledge with less information.
- Transfer - applying knowledge to previously unseen problems.
- Question formulation - identifying what is worth investigating.

Comprehension is not merely possessing a correct answer. It is possessing a useful understanding of the underlying structure.

## **2. Ordering by inclusion**

In the intelligence hierarchy, these capabilities are ordered by increasing scope.

Increasing scope of intellectual capabilities, rather than implication between individual judgments.

\\[ \text{Verification} \subseteq \text{Validation} \subseteq \text{Comprehension} \\]

The inclusion is intended as a hierarchy of capabilities: a higher-order intelligence should be capable of performing the intellectual operations associated with lower orders, while introducing additional capabilities.

It does **not** mean that an individual validated claim has necessarily been verified, or that understanding a phenomenon guarantees a correct proof.

This distinction allows us to preserve both the intelligence hierarchy and the independence of the three assessment dimensions.

## **3. Application to HyperMarkDown**

I would introduce these as the three principal dimensions of epistemic assessment for a knowledge card.

Conceptual epistemic space of a knowledge card. The axes need not share the same measurement methodology.

Every card can be investigated along three axes:

| Dimension     | Assessment of a card                                                        |
| ------------- | --------------------------------------------------------------------------- |
| Verification  | Are its claims established and supported?                                   |
| Validation    | Are its claims, definitions and models appropriate to the intended subject? |
| Comprehension | Does the card provide sufficient understanding of the subject?              |

These dimensions can evolve independently.

## **4. Example of a knowledge report**

Consider a card describing Newtonian mechanics.

## **Newtonian mechanics**

Illustrative epistemic assessment

Verification

Established

Mathematical derivations have been checked against the stated axioms and assumptions.

Validation

Domain-limited

The model adequately describes classical mechanical phenomena within its applicability domain.

Comprehension

Partial

The card explains the equations but does not explain their relationship to relativistic mechanics or their limits of applicability.

A knowledge maintenance agent could subsequently generate three different LEN obligations:

```
verify NewtonianMechanics

validate NewtonianMechanics in PhysicalDomain

explain NewtonianMechanics {
    include assumptions
    include applicability
    include limitations
    include generalizations
}
```

The resulting evaluations become part of the card's epistemic state.

## **5. Representation versus knowledge**

We therefore have two complementary groups of dimensions for HyperMarkDown.

| Representation dimensions | Epistemic dimensions |
| ------------------------- | -------------------- |
| Representation format     | Verification         |
| Formalization             | Validation           |
| Specificity               | Comprehension        |

The first group describes **how knowledge is represented**.

The second describes **how well knowledge is established, grounded and understood**.

Evidence, certainty, consistency and freshness provide additional assessments across these dimensions rather than necessarily becoming equivalent axes themselves.

## **6. Connection to the intelligence scale**

The first three orders of the earlier intelligence hierarchy can now be applied directly to knowledge maintenance.

\#chatgpt-mermaid-\_r_37g\_{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;fill:rgb(237, 237, 237);}@keyframes edge-animation-frame{from{stroke-dashoffset:0;}}@keyframes dash{to{stroke-dashoffset:0;}}#chatgpt-mermaid-\_r_37g\_ .edge-animation-slow{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 50s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\_r_37g\_ .edge-animation-fast{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 20s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\_r_37g\_ .error-icon{fill:rgb(48, 48, 48);}#chatgpt-mermaid-\_r_37g\_ .error-text{fill:rgb(237, 237, 237);stroke:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_37g\_ .edge-thickness-normal{stroke-width:1px;}#chatgpt-mermaid-\_r_37g\_ .edge-thickness-thick{stroke-width:3.5px;}#chatgpt-mermaid-\_r_37g\_ .edge-pattern-solid{stroke-dasharray:0;}#chatgpt-mermaid-\_r_37g\_ .edge-thickness-invisible{stroke-width:0;fill:none;}#chatgpt-mermaid-\_r_37g\_ .edge-pattern-dashed{stroke-dasharray:3;}#chatgpt-mermaid-\_r_37g\_ .edge-pattern-dotted{stroke-dasharray:2;}#chatgpt-mermaid-\_r_37g\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_37g\_ .marker.cross{stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_37g\_ svg{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;}#chatgpt-mermaid-\_r_37g\_ p{margin:0;}#chatgpt-mermaid-\_r_37g\_ .label{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_37g\_ .cluster-label text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_37g\_ .cluster-label span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_37g\_ .cluster-label span p{background-color:transparent;}#chatgpt-mermaid-\_r_37g\_ .label text,#chatgpt-mermaid-\_r_37g\_ span{fill:rgb(237, 237, 237);color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_37g\_ .node rect,#chatgpt-mermaid-\_r_37g\_ .node circle,#chatgpt-mermaid-\_r_37g\_ .node ellipse,#chatgpt-mermaid-\_r_37g\_ .node polygon,#chatgpt-mermaid-\_r_37g\_ .node path{fill:rgb(19, 33, 54);stroke:rgb(31, 78, 148);stroke-width:1px;}#chatgpt-mermaid-\_r_37g\_ .rough-node .label text,#chatgpt-mermaid-\_r_37g\_ .node .label text,#chatgpt-mermaid-\_r_37g\_ .image-shape .label,#chatgpt-mermaid-\_r_37g\_ .icon-shape .label{text-anchor:middle;}#chatgpt-mermaid-\_r_37g\_ .node .katex path{fill:#000;stroke:#000;stroke-width:1px;}#chatgpt-mermaid-\_r_37g\_ .rough-node .label,#chatgpt-mermaid-\_r_37g\_ .node .label,#chatgpt-mermaid-\_r_37g\_ .image-shape .label,#chatgpt-mermaid-\_r_37g\_ .icon-shape .label{text-align:center;}#chatgpt-mermaid-\_r_37g\_ .node.clickable{cursor:pointer;}#chatgpt-mermaid-\_r_37g\_ .root .anchor path{fill:rgb(175, 175, 175)!important;stroke-width:0;stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_37g\_ .arrowheadPath{fill:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_37g\_ .edgePath .path{stroke:rgb(175, 175, 175);stroke-width:1px;}#chatgpt-mermaid-\_r_37g\_ .flowchart-link{stroke:rgb(175, 175, 175);fill:none;}#chatgpt-mermaid-\_r_37g\_ .edgeLabel{background-color:rgb(14, 14, 14);text-align:center;}#chatgpt-mermaid-\_r_37g\_ .edgeLabel p{background-color:rgb(14, 14, 14);}#chatgpt-mermaid-\_r_37g\_ .edgeLabel rect{opacity:0.5;background-color:rgb(14, 14, 14);fill:rgb(14, 14, 14);}#chatgpt-mermaid-\_r_37g\_ .labelBkg{background-color:rgba(14, 14, 14, 0.5);}#chatgpt-mermaid-\_r_37g\_ .cluster rect{fill:rgb(48, 48, 48);stroke:rgba(255, 255, 255, 0.15);stroke-width:1px;}#chatgpt-mermaid-\_r_37g\_ .cluster text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_37g\_ .cluster span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_37g\_ div.mermaidTooltip{position:absolute;text-align:center;max-width:200px;padding:2px;font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:12px;background:rgb(48, 48, 48);border:1px solid rgba(255, 255, 255, 0.15);border-radius:2px;pointer-events:none;z-index:100;}#chatgpt-mermaid-\_r_37g\_ .flowchartTitleText{text-anchor:middle;font-size:18px;fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_37g\_ rect.text{fill:none;stroke-width:0;}#chatgpt-mermaid-\_r_37g\_ .icon-shape,#chatgpt-mermaid-\_r_37g\_ .image-shape{background-color:rgb(14, 14, 14);text-align:center;}#chatgpt-mermaid-\_r_37g\_ .icon-shape p,#chatgpt-mermaid-\_r_37g\_ .image-shape p{background-color:rgb(14, 14, 14);padding:2px;}#chatgpt-mermaid-\_r_37g\_ .icon-shape .label rect,#chatgpt-mermaid-\_r_37g\_ .image-shape .label rect{opacity:0.5;background-color:rgb(14, 14, 14);fill:rgb(14, 14, 14);}#chatgpt-mermaid-\_r_37g\_ .label-icon{display:inline-block;height:1em;overflow:visible;vertical-align:-0.125em;}#chatgpt-mermaid-\_r_37g\_ .node .label-icon path{fill:currentColor;stroke:revert;stroke-width:revert;}#chatgpt-mermaid-\_r_37g\_ .node .neo-node{stroke:rgb(31, 78, 148);}#chatgpt-mermaid-\_r_37g\_ [data-look="neo"].node rect,#chatgpt-mermaid-\_r_37g\_ [data-look="neo"].cluster rect,#chatgpt-mermaid-\_r_37g\_ [data-look="neo"].node polygon{stroke:url(#chatgpt-mermaid-\_r_37g\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_37g\_ [data-look="neo"].swimlane.cluster rect{filter:none;}#chatgpt-mermaid-\_r_37g\_ [data-look="neo"].node path{stroke:url(#chatgpt-mermaid-\_r_37g\_-gradient);stroke-width:1px;}#chatgpt-mermaid-\_r_37g\_ [data-look="neo"].node .outer-path{filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_37g\_ [data-look="neo"].node .neo-line path{stroke:rgb(31, 78, 148);filter:none;}#chatgpt-mermaid-\_r_37g\_ [data-look="neo"].node circle{stroke:url(#chatgpt-mermaid-\_r_37g\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_37g\_ [data-look="neo"].node circle .state-start{fill:#000000;}#chatgpt-mermaid-\_r_37g\_ [data-look="neo"].icon-shape .icon{fill:url(#chatgpt-mermaid-\_r_37g\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_37g\_ [data-look="neo"].icon-shape .icon-neo path{stroke:url(#chatgpt-mermaid-\_r_37g\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_37g\_ .node text{font-size:14px;font-weight:600;letter-spacing:normal;fill:rgb(153, 206, 255);}#chatgpt-mermaid-\_r_37g\_ .edgeLabels text{font-size:13px;font-weight:600;letter-spacing:-0.08px;fill:rgb(153, 206, 255);}#chatgpt-mermaid-\_r_37g\_ .node tspan[font-weight="normal"],#chatgpt-mermaid-\_r_37g\_ .edgeLabels tspan[font-weight="normal"]{font-weight:600;}#chatgpt-mermaid-\_r_37g\_ .edgeLabel .label rect{opacity:1;rx:13px;ry:13px;fill:rgb(0, 14, 26);stroke:rgb(26, 62, 95);stroke-width:1px;}#chatgpt-mermaid-\_r_37g\_ .node rect,#chatgpt-mermaid-\_r_37g\_ .node circle,#chatgpt-mermaid-\_r_37g\_ .node ellipse,#chatgpt-mermaid-\_r_37g\_ .node polygon,#chatgpt-mermaid-\_r_37g\_ .node path{fill:rgb(0, 40, 77);stroke:rgba(255, 255, 255, 0.1);stroke-width:1px;}#chatgpt-mermaid-\_r_37g\_ .node rect{rx:16px;ry:16px;}#chatgpt-mermaid-\_r_37g\_ .mermaid-decision .label-container{fill:rgb(0, 14, 26);stroke:rgb(26, 62, 95);stroke-dasharray:2,2;}#chatgpt-mermaid-\_r_37g\_ .edgePaths .flowchart-link{stroke:rgb(175, 175, 175);stroke-width:1px;stroke-linecap:round;stroke-linejoin:round;}#chatgpt-mermaid-\_r_37g\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_37g\_ :root{--mermaid-font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";}Knowledge cardVerificationValidationComprehensionNew questions andhypothesesKnowledge revision

The higher orders of intelligence begin when a system can recursively apply these capabilities to its own knowledge, models and methodologies.

That is where the Epistemic Strange Loop of LEN connects with the intelligence hierarchy of Conternian Logic.

The exact numerical measurement of these dimensions remains open. I would establish their conceptual meaning and ordering before introducing any universal scoring function.

**Verification establishes knowledge. Validation grounds knowledge. Comprehension makes knowledge generative.**