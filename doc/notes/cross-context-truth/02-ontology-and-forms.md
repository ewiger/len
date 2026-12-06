# Ontology-driven syntax

All snippets are illustrative design syntax unless explicitly identified as previously discussed.

## L0 example

```len
module geometry.intervals

type Number
type Interval
const zero: Number
const one: Number
const unit: Interval
fn lower(i: Interval) -> Number
fn upper(i: Interval) -> Number
fn intersection(a: Interval, b: Interval) -> Interval
rel contains(i: Interval, x: Number)
rel subset(a: Interval, b: Interval)
private rel internal_check(i: Interval)
fact contains(unit, zero)
claim UnitContainsZero { contains(unit, zero) }
```

An L0 compiler should load and structurally validate this without a theorem prover. Types do not specify memory layout; functions do not imply native implementations; facts do not automatically enter every context as axioms.

## Previously discussed form pattern (as reported in dialogue)

```len
rel interprets(i: Interpretation, c: ClaimRef, ctx: Context) {
    form statement: i interprets c in ctx
    form imperative: interpret c as i in ctx
    form scoped: interpret(ctx) { c as i }
}
```

All forms lower to `interprets(i,c,ctx)`. Scoped forms inherit captures. Another reported example was `interpret(Classical) { I1 for SortExists }`; the exact historical quantifier declaration was not recovered.

## Proposed form machinery

```len
rel subset(a: Interval, b: Interval) {
    form textual: a subset_of b
    form symbolic: a ⊆ b
}
rel contains(i: Interval, x: Number) {
    form textual: x belongs_to i
    form symbolic: x ∈ i
}
fn intersection(a: Interval, b: Interval) -> Interval {
    form symbolic: a ∩ b
}
```

`x belongs_to (a ∩ b)` lowers to `contains(intersection(a,b),x)`. Form patterns capture, reorder and group arguments. Support prefix, infix, postfix, statement, scoped, symbolic and binder patterns. Use declarative lowering rather than arbitrary procedural macros initially.

```len
rel conjunction(a: Formula, b: Formula) {
    form infix: a and b {
        precedence: 60
        associativity: left
    }
}
rel implication(a: Formula, b: Formula) {
    form infix: a implies b {
        precedence: 30
        associativity: right
    }
}
rel negation(a: Formula) {
    form prefix: not a { precedence: 80 }
}
rel disjunction(a: Formula, b: Formula) {
    form infix: a or b
}
```

`not A and B implies C` parses as `((not A) and B) implies C` under these proposed precedences. Form names and metadata syntax are not finalized. Importing a form should not introduce logical premises. Separate form visibility from symbol visibility; reject ambiguous grammar rather than relying on import order.

## Object/meta boundary and binders

Proposed `std.syntax` types: `SymbolRef`, `TypeRef`, `RelationRef`, `FunctionRef`, `ClaimRef`, `Expr`, `Formula`, `Variable`, `Binder`. Reification makes an object-level relation application available as a formula value, without asserting it. Compound applications can themselves be reified. The precise typing and coercion rules need specification.

```len
rel universal(b: Binder) { form quantified: forall b }
rel existential(b: Binder) { form quantified: exists b }

claim SubsetMembership {
    forall a, b: Interval, x: Number {
        subset(a,b) and contains(a,x) implies contains(b,x)
    }
}
```

The binder capture contains typed parameter declarations and a scoped body. Lowering assigns unique binder IDs, resolves bound references and preserves hygiene. The compiler understands binding, not universal quantification. Quantifier semantics (including multiple variables) belong to a context.

## Beyond FOL

```len
rel globally(p: Formula) { form prefix: always p }
rel eventually(p: Formula) { form prefix: eventually p }
rel until(a: Formula,b: Formula) { form infix: a until b }
rel possibility(p: Formula) { form prefix: possibly p }
claim Recovery { always (recovering(database) implies eventually available(database)) }
```

```len
type Vertex
rel edge(a: Vertex,b: Vertex) { form symbolic: a |-> b }
const A: Vertex
const B: Vertex
fact A |-> B
```

Temporal, modal and graph notation should lower to the same generic IR. Logical syntax does not imply a particular truth algebra or backend.
