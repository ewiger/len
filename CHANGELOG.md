# Changelog

Notable changes to LEN, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the versions follow
[SemVer 2](https://semver.org/spec/v2.0.0.html).

The language is in active development.
[What works today](doc/public/status.hmd) says how far each part reaches.

## [Unreleased]

## [0.3.0] — 2026-12-19

Notation becomes vocabulary: a module declares its operators and its forms,
a form has an identity, and an import names the forms it takes. A source
that used a form it reached through `import m` or `from m import r` needs
the form added to its import.

### Changed

- **An import names the forms it takes** (LEN-0022). `import m` binds the
  module's name and brings no notation, and `from m import r` binds the
  relation and none of its forms. A form is taken by its identity:
  `from m import r.f` takes one form and `r.*` every public form of `r`.
  `from m import *` still takes every public form, and `except` leaves out
  `r.f` or `r.*` as it leaves out a name. A source that used a form it
  reached through `import m` or `from m import r` now lists the form.
- Two different imported forms with one pattern are an error at the import
  that brings the second (`LEN-IMPORT-011`), and no longer at the atom that
  matches both.
- `LEN-ATOM-001` and `LEN-FORM-004` name the form that would have matched,
  and the statement that takes it, when an import reaches the form's
  declaration.

### Added

- `std.knowledge` declares `narrows(narrow, wide)`: one context assumes
  everything another does and possibly more. It describes and carries no
  value across (LEN-0020).
- **Universal L1** (LEN-0019). Every word of a proposition that carries
  meaning is declared in a module.
  - The six connectives denote relations of the bundled module `std.logic`.
    Their spelling, precedence and printed text are unchanged, and so is
    the digest of every recorded run.
  - **`Prop` parameters.** A parameter of the primitive type `Prop` takes a
    proposition as written, so a library declares an operator such as
    `possibly` or `until` as a relation with a form. A claim's name at such
    a parameter stands for its proposition.
  - **Forms on functions.** `fn intersection(a: S, b: S) -> S { form
    symbolic: a ∩ b }` gives a term notation. A formed term nested in
    another form stands in parentheses.
  - **Scopes within scopes.** One form declares every level:
    `line(service) { leaving(departure) { stop at arrival } }`.
  - **Composite forms.** `form Name(params): pattern { proposition }` at
    module level is notation for a proposition over the form's own
    parameters, expanded where it is used. `len check --envelope json`
    lists them under `forms`.
  - **Goals with parameters.** `goal Find(w: T) { p(w) }` asks which names
    satisfy the proposition. `horn` supplies them from the premises its
    resolver selects, and the record of a satisfied run holds them under
    `answers`. `lean` finds no values, so such a goal routed to it is not
    runnable.
- **A form has an identity.** A form of a relation or of a function is
  `relation.form`, and a composite form is its name. The primitive type
  `FormRef` is a place that holds one: `rel preferred(notation: FormRef)`
  accepts `preferred(member.english)`. `FormRef` is a reserved word.
- Diagnostics `LEN-FORM-005`, `LEN-FORM-006`, `LEN-FORM-007`,
  `LEN-ATOM-004` and `LEN-CLAIM-002`.

### Changed

- An expression may begin with a parenthesis that its form spells, such as
  `(a)-[:FOLLOWS]->(b)`.
- A fact that is not a conjunction of atoms over names says what it states
  (`LEN-SPEC-001`).
- `goal G(x: T) { .. }` checks; it was `LEN-SYNTAX-001`.

## [0.2.0] — 2026-11-30

A breaking release: the relational grammar replaces the specialized L1
grammar of 0.1. The ontology level declares facts and rules and answers
queries; the formal level states claims and requests goals; native code
lives in extensions. Programs written for 0.1 need rewriting.

### Added

- **Extensions** (LEN-0018). An `extension.toml` binds the declarations of
  LEN modules to native symbols and carries native sources and proofs. A
  project allows an extension under `[extensions]` in `.len/config.toml`;
  the ontology selects it for a resolver with `std.resolution.uses`.
- **The `lean` backend.** A goal's proposition is translated into a Lean
  theorem through the bindings. Lean checks the extension's proof, and the
  axioms it uses are recorded. A rejected proof is unsatisfied, and `sorry`
  is inconclusive.
- **Compound claims at L1:** `not`, `and`, `or`, `implies`, `forall`,
  `exists`, and function application in arguments. A goal can request a
  claim's negation.
- **Queries at the ontology level.** `query Name { ... }` and its anonymous
  spelling `?-` ask a conjunction of atoms of the facts and rules in scope,
  with no resolver and no goal. `len check` answers them, also in an
  ontology-only run, and the envelope carries `queries`.
- **`len extensions`** lists each allowed extension and what it binds,
  module by module, with coverage and documentation.
- **Doc comments:** `///` above a declaration documents it, as in HQL.

### Changed

- **`rule` is an ontology-level declaration with its own identity.** Its
  body is one compound proposition, an implication under its parameters and
  leading `forall`s (`LEN-RULE-001` otherwise). Declaring a rule applies it
  nowhere: a resolver selects it with `r.uses_rule`, which takes a
  `RuleRef`. `r.assumes` takes a claim as a premise, as a `ClaimRef`, and
  neither reference is accepted for the other.
- **`claim` is a formal-level keyword.** In an ontology-only run a `claim`
  is `LEN-L0-001`, as a `goal` is.
- **The run digest header is `len-run 4`,** so results recorded earlier are
  listed to run again.
- **`examples/ontology/knowledge` moved to `examples/formal/knowledge`,**
  because those modules declare claims. They are `formal.knowledge.*`.
- **Resolvers name a backend:** `r.Resolver { backend: r.Backend context }`
  replaces the `method` field. `r.program` and `r.query` are removed; native
  code lives in extensions.
- Records state the requested `proposition`. Historical records with `atom`
  still read.
- **The LEN Book is rewritten for the relational grammar.** It teaches L0 and
  L1 beside Prolog and Datalog, proves and refutes interval claims in Lean,
  and presents the knowledge vocabulary. Every program in it was run.

## [0.1.1] — 2026-11-30

A patch release: LEN is one crate, the stated Rust version is one LEN builds
on, and releases carry binaries.

### Changed

- **LEN is one crate, `len-lang`,** laid out as HQL is: the library `len` and
  the binary `len` in one package, the language as modules of the library
  (`len::syntax`, `len::core`, `len::elaborator`, `len::horn`, `len::state`,
  `len::sync`). The six library crates published with 0.1.0 (`len-syntax`,
  `len-core`, `len-elaborator`, `len-horn`, `len-state`, `len-sync`) are not
  updated any more; depend on `len-lang` instead.

### Fixed

- **The minimum Rust version is 1.98.1.** 0.1.0 stated 1.80, on which it
  does not build: its dependencies need edition 2024. LEN now states the one
  compiler it is built and tested with, pinned in `rust-toolchain.toml`.

### Added

- **Release binaries.** A tag `vX.Y.Z` publishes `len` for Linux (x86_64,
  arm64), macOS (Apple silicon, Intel) and Windows on the GitHub release.

## [0.1.0] — 2026-11-30

The first release. One claim goes from its statement to a recorded proof with
nothing done by hand.

### Added

- **`len check`** reads the ontology level in full: `type`, `const`, `rel`,
  `form`, `fact` and `claim`, with modules, imports and visibility.
- **The formal level is parsed and name-checked:** `context`, `define`,
  `formal`, `assume` and `goal` blocks.
- **`len plan` and `len apply`** plan and run `prove` in a Horn context, and
  `conclude` in a two-valued context.
- **The built-in `horn` backend** proves by least fixed point and keeps its
  derivation as an artifact.
- **Records, stamps and a manifest** keep each result with what it rested on.
  A changed input lists its run again.
- **`len init`** creates a project.
- **On crates.io:** `cargo install len-lang` installs the `len` command. The
  libraries are published as `len-syntax`, `len-core`, `len-elaborator`,
  `len-horn`, `len-state` and `len-sync`.

[Unreleased]: https://github.com/ewiger/len/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/ewiger/len/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/ewiger/len/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/ewiger/len/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/ewiger/len/releases/tag/v0.1.0
