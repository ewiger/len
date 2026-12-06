# Ontology first

## The central shift

Knowledge itself is a domain. Describe it using the same types, relations, functions and claims used to describe other domains. The compiler supplies primitives; the library supplies epistemological vocabulary. Declaring a relation does not implement its decision procedure.

```len
module std.knowledge
type Theory
type Context
type Interpretation
type Witness
type Evidence
type Transformation
type Judgment
rel contains(t: Theory, c: ClaimRef)
rel consistent(t: Theory, ctx: Context)
rel contradicts(a: ClaimRef, b: ClaimRef, ctx: Context)
rel entails(a: ClaimRef, b: ClaimRef, ctx: Context)
rel equivalent(a: ClaimRef, b: ClaimRef, ctx: Context)
rel interprets(i: Interpretation, c: ClaimRef, ctx: Context)
rel establishes(w: Witness, c: ClaimRef, ctx: Context)
rel supports(e: Evidence, c: ClaimRef)
```

Reviewed 2026-12-06: this listing is the sketch from the discussion. The bundled library differs: `establishes(w, i: Interpretation, ctx)` and `supports(e, c, ctx)` live in `std.knowledge.inquiry`, `Judgment` and `Evidence` are declared there as well, and `interprets`, `entails`, `contradicts`, `equivalent`, `consistent` and `contains` are in [std.knowledge](../../../lib/std/knowledge/mod.len) as written here.

The user particularly endorsed this direction, not another rule engine. Real declaration references matter: an ordinary nominal `type Claim` does not refer to authored claims. The historical branch added ClaimRef, TypeRef, typed function signatures and records; the current source also has RuleRef, GoalRef and RelationRef. Identity is module/name, not a stable UUID across renames. Self-reference as data is not unrestricted semantic reflection.

Knowledge relation families: logic (entails, contradicts, equivalent, independent); model theory (interprets, satisfies, models); epistemology (supports, establishes, refutes, justifies); information (preserves, loses, compresses); abstraction (generalizes, specializes, refines); computation (realizes, decides); verification (conforms); validation (adequate, predicts); reflection (describes, depends_on, revises). These need precise contextual definitions, not just names.

## Rejected theory syntax

A proposed `theory Sorting { ... }` merely duplicated modules. A theory is better an object with claim membership, closure, consistency and extension relations, potentially spanning modules. Nested `formal` blocks and anonymous native bodies lost claim identity or repeated keywords. Named mappings reduced repetition but were still binding configuration rather than a new language capability.

## Config and decl

HQL endpoint inspiration: origin-independent typed values, construction separate from effects, consumer-specific requirements. Context, Evidence, Witness, Method, BindingMap etc. can be supplied from config or inline.

```len
module investigation
type Logic
const FOL: Logic
type Context { logic: Logic description: String }
decl Classical: Context {
    logic: FOL
    description: "classical first-order setting"
}
```

```toml
[objects."investigation.Classical"]
type = "Context"
value = { logic = { "$ref" = "FOL" }, description = "classical first-order setting" }
```

Reviewed 2026-12-06: the example defines its own `Context` type. The bundled `std.knowledge.Context` has one field, `description`; a context's logic is related to it with `uses_logic`.

Same identity, checker and contents; duplicate suppliers error, no implicit overrides. `decl` means inline supply, not runtime construction. `const` gives identity without contents. Config does not assert witness validity or load code automatically. Record fields and relations are currently separate; possible future projection should be explicit or schema-derived, not silently certify semantic facts.

Lists, sets, maps and generics are desirable as ontology/data abstractions, not general-purpose computation grammar. Hash maps are implementations of maps. Distinguish open nominal domains from closed record shapes. L0 assessment reported no general collections, field access, optionality or ordinary literal terms. HMD owns narrative; HQL can query structured knowledge.
