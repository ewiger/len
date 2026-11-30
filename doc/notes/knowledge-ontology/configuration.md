# Inline and external object supply

`decl` is an inline configuration definition. The object may instead be supplied
by the project's existing `.len/config.toml`. Both sources introduce one named,
typed object with the same validated contents and the same module identity.

## A complete minimal example

```len
module investigation
type Logic
const FOL: Logic
type Context { logic: Logic description: String }

decl Classical: Context {
    logic: FOL
    description: "classical first-order setting"
}

rel reviewable(ctx: Context)
claim ContextReview { reviewable(Classical) }
```

To supply `Classical` externally, remove its `decl` block and put this in
`.len/config.toml` at the project root:

```toml
[objects."investigation.Classical"]
type = "Context"
value = { logic = { "$ref" = "FOL" }, description = "classical first-order setting" }
```

The fully qualified entry identifies its owning module, while the type and
references resolve in that module's normal import scope. `$ref` distinguishes
references from literal strings and cannot collide with a LEN record field
name. An ordinary nested TOML table is a nested typed record.

Do not supply the same name from both sources. A collision is a duplicate
declaration error; there is no implicit override, fallback merging, mutation or
environment-dependent priority. “On the fly” means defining the otherwise
absent configuration object inline, not constructing it during execution.

## Shared semantics

`src/objects.rs` validates configuration structure and translates each entry
into `decl` source. `Loader::configuration` supplies those declarations to the
same parser, resolver and checker used for inline source. `FileLoader` reads the
project's `.len/config.toml`; a library host can implement the same interface
without files. Imported modules also receive their own configured entries.

The resulting `core::Module` keeps:

- A constant identity and nominal type for name resolution.
- A record schema on the type, when one is declared.
- `Object` contents with typed scalar values, nested records and canonical
  reference identities.

Both `len check --envelope json` and the Rust core expose schemas and object
contents. No specialized context/evidence/method field parser is involved.
`std.knowledge` is bundled; config cannot insert declarations into its namespace.

`const X: T` introduces an object whose contents are unspecified. `decl X: T`
requires a schema for `T` and supplies every field exactly once. Each field is
checked for its name, expected type, reference resolution and nested schema.
Unknown, missing or duplicate fields are errors. Public schemas may not mention
private local types. Private object names follow existing constant visibility.

Supported contents are `String`, `Integer` (signed 64-bit), `Boolean`, declared
object references, `ClaimRef`, `TypeRef`, typed relation/function references,
and anonymous nested records. The integer type describes configuration storage,
not mathematical natural numbers. Cyclic *references* are permitted; nested
record syntax is finite. Neither entails cyclic evaluation.

There are no lists, maps, floats, dates, optional/default fields, unions, subtype
coercions, computed initializers or field-access expressions yet. These are
explicit value-model limitations rather than evidence for another family of
specialized keywords. Literal values are currently usable inside objects, not
as ordinary relational atom arguments.

## What supplying data does not establish

The library examples use the same mechanism for contexts, resources,
interpretations, evidence, witnesses, methods and binding maps. See
[inline.len](../../../examples/ontology/knowledge/inline.len),
[configured.len](../../../examples/ontology/knowledge/configured.len), and the
entries in [examples/.len/config.toml](../../../examples/.len/config.toml).

Loading a witness retains its artifact and intended interpretation. It does
not add `establishes`, invoke Lean, validate a URI or certify a proof. Likewise,
a Method's adapter/operation fields do not execute it. An Interpretation's
subject field does not certify its faithfulness. Relational assertions remain
explicit `fact` declarations, and research questions remain `claim`s.

The current standard Context schema is deliberately small. Its descriptive
field does not require a mutually exclusive logic/code choice. Relations can
associate multiple logics, languages, environments and adapters. A project can
declare a more specialized record type for its provisioning needs, but there is
no automatic subtype relation to `std.knowledge.Context`.

## Identity, origin and lifecycle

The object identity is its owning module and name regardless of its supplier.
File paths inside values are retained as authored strings. The checker never
opens them; a future host should resolve them against a documented project or
resource base, not silently against the process working directory. Moving the
same text between inline and TOML therefore changes no resolution in this
branch, because no resource is resolved at all.

Provenance can be represented using ordinary objects/relations. The source
origin of a failed configuration check is identified, but full field-level
TOML source maps are not implemented. Configured diagnostic line numbers refer
to generated `decl` source appended to the module. The ontology and serialized
core preserve data; they are not a revision store or a configuration writer.

Edits are rechecked on the next run. There is no mutation API, automatic revision
history, or assumption that the old and new contents are semantically equivalent.
The existing Horn runner consumes selected facts and explicit formal bodies;
it does not consume record contents or resource bytes. Its existing cache must
not be advertised as tracking configuration-dependent external execution until
that adapter bridge and its input digests are implemented.
