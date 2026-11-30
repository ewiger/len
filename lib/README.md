# LEN standard library

These modules are LEN source bundled with the crate and CLI. They are checked
with the same parser, resolver and type checker as project code. Imports need
neither a checkout of this directory nor `--modules`/`LEN_PATH` configuration.

| Import | Source | Responsibility |
| --- | --- | --- |
| `std.knowledge` | [knowledge/mod.len](std/knowledge/mod.len) | Knowledge objects, contexts, representations and transformations |
| `std.knowledge.inquiry` | [knowledge/inquiry.len](std/knowledge/inquiry.len) | Evidence, witnesses, judgments and revision |
| `std.knowledge.truth` | [knowledge/truth.len](std/knowledge/truth.len) | Contextual truth domains and mappings |

```len
module inquiry
import std.knowledge as k
import std.knowledge.inquiry as q

decl Review: k.Context { description: "proof artifact review" }
const Candidate: q.Witness
const Meaning: k.Interpretation
claim Accepted { q.establishes(Candidate, Meaning, Review) }
```

This checks a declaration of an open claim. It does not verify `Candidate`.
Knowledge concepts and predicates are library definitions, not compiler
keywords. `ClaimRef`, `TypeRef`, `Rel(...)`, `Fn(...) -> ...` and configuration
scalar types are compiler primitives.

`src/library.rs` lists the bundled sources. Add a module there when extending
the library. The `every_bundled_module_compiles_as_ontology_only` test checks all
entries, including their imports. The crate's package includes `lib/` so that
`include_str!` also works when building an installed release.

`std` is a reserved library namespace: importing it uses the bundle rather than
project or host replacements. Project configuration cannot add objects to it.
The vocabulary is experimental on this branch; its semantics and limitations
are documented in the [assessment](../doc/notes/knowledge-ontology/assessment.md).
