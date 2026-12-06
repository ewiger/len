# Universal L1: relations become syntax

Earlier named forms:

```len
rel member(x: Element, s: Set) {
    form english: x belongs_to s
    form symbolic: x ∈ s
    form inverse: s contains x
}
```

All forms elaborate to one atom; argument order can differ. Domain words need not be reserved keywords. Example candidate:

```len
rel interprets(i: Interpretation, c: ClaimRef, ctx: Context) {
    form statement: i interprets c in ctx
    form imperative: interpret c as i in ctx
    form scoped: interpret(ctx) { c as i }
}
```

Reviewed 2026-12-06: all three forms are valid in the current grammar, and `interpret` is an ordinary name. The bundled `std.knowledge.interprets` declares no forms, so the scoped block below needs a module that declares them. A form can stand only on a `rel`: a form on a `fn` is `LEN-SYNTAX-001` today. Scope is relational specialization: R_c(a,b)=R(a,b,c). A header fixes any argument positions and rows supply the rest. This generalizes receiver notation in HQL, where one argument is distinguished, without imposing a natural receiver on every relation.

```len
interpret(Classical) {
    SortExists as I1
    SortCorrect as I2
}
```

Possible scoped examples: contains(Theory) with claim rows; preserves(Transformation) with property rows; supports(Context) with evidence/claim pairs. The scope must not implicitly assert facts. Fact, claim and goal determine the intention of the expression.

## Beyond atomic forms

Composite form candidate: faithfully_interprets(i,c,ctx) expands to interprets(i,c,ctx) and faithful(i). This is a distinct capability, not mere argument rearrangement. Reviewed 2026-12-06: a scope inside a scope is `LEN-FORM-004` today, and a proposition written as an argument is `LEN-ATOM-001`. Binding forms introduce variables and require hygiene; nested scopes require deterministic argument inheritance and conflict rules. Consider a universal round-bracket scope/refinement syntax, but prove its usefulness rather than invent specialized grammar.

Five distinct possible meanings of a context scope: argument binding, semantic interpretation, premises, backend execution selection, notation visibility. Do not conflate them. Module imports control visibility. Contexts select semantic realizations and assumptions, not a redundant namespace.

## Compound expressions

Native typed expression AST can support function applications, connectives and quantifiers. A claim retains identity regardless of body complexity. Historical discussion was undecided whether atomic claims belong at L0 too; current implementation chooses all claims at L1. Earlier idea of defining logical connectives through ontology relations remains an open boundary: ordinary relation forms are not automatically logical binders or connectives. Investigate whether semantic operators can be contextual, rather than claim that all logic is already ontology-defined. Reviewed 2026-12-06: the six words are reserved and are variants of the proposition type in `src/syntax.rs` and `src/core/mod.rs`. The proposal keeps their spelling and grammar and gives each a declaration in a bundled module, so a context can give them a meaning.
