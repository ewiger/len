<div align="center">

<img src="doc/public/assets/logo.svg" width="76" height="76" alt="">

# LEN

**A declarative language for reasoning about knowledge**

[![CI](https://github.com/ewiger/len/actions/workflows/ci.yml/badge.svg)](https://github.com/ewiger/len/actions/workflows/ci.yml)
[![Website](https://img.shields.io/badge/site-len--lang.org-b9ff2c)](https://len-lang.org/)
[![Version](https://img.shields.io/badge/version-0.2.0-b9ff2c)](Cargo.toml)
[![Status](https://img.shields.io/badge/status-in%20development-ff6a3d)](https://len-lang.org/status/)
[![Rust](https://img.shields.io/badge/rust-1.98.1%2B-orange)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

</div>

**L0 defines the vocabulary of knowledge, with its facts, rules and queries.
L1 supplies universal mechanisms for stating, judging and obtaining knowledge
using that vocabulary.**

LEN declares typed objects, relations and functions, states facts and rules
about them, composes them into claims, and requests outcomes with goals. A configured resolver attempts each
goal with a backend, reading the premises and the extensions the ontology
selects for it, and keeps the result with its inputs and artifacts. Two
backends run today: `horn` derives ground atoms, and `lean` checks a proof of
a claim translated into Lean through an extension's bindings.

LEN brings together three practices that are usually kept apart:

- **Relational modelling of a domain.** What exists is written as types,
  constants and relations, and what is known as facts about them.
- **Formal verification.** A claim is given a precise meaning in a logic, and
  a proof of it is checked by a machine.
- **Verification by design.** A requirement on software is written down
  first. The design answers it with a proof of the rule it follows, and the
  program answers it with tests that count as evidence.

One language states all three, and one record format keeps their results. A
proof, a passing test and a person's judgment are different things, and LEN
records each as what it is.

## An example

One claim, from its statement to a recorded proof:

```len
module family
import std.knowledge as k
import std.resolution as r

type Person
const Alice, Bob, Carol: Person
rel parent(x: Person, y: Person)
rel ancestor(x: Person, y: Person)
fact parent(Alice, Bob)
fact parent(Bob, Carol)
claim AliceAncestorOfCarol { ancestor(Alice, Carol) }

rule Direct {
    forall x, y: Person { parent(x, y) implies ancestor(x, y) }
}
rule Transitive {
    forall x, y, z: Person {
        parent(x, y) and ancestor(y, z) implies ancestor(x, z)
    }
}

decl Horn: r.Backend { name: "horn" }
decl World: k.Context { description: "Family relationships" }
decl Family: r.Resolver { backend: Horn context: World }
fact r.premises(Family, parent)
fact r.uses_rule(Family, Direct)
fact r.uses_rule(Family, Transitive)
fact r.handles(Family, ancestor)

goal AncestryOfCarol { AliceAncestorOfCarol }
```

`len plan` lists the work and runs nothing:

```text
Run:
  > run       resolve AncestryOfCarol in Family   backend horn

Write:
  + create    len/goals/family/AncestryOfCarol.record.yaml   record goal/family.AncestryOfCarol

Plan: 1 to run, 1 to create.
```

`len apply` runs it and writes the record:

```text
Ran:
  > resolve AncestryOfCarol in Family   backend horn   satisfied: proved in 2 clause steps

Wrote:
  created   len/goals/family/AncestryOfCarol.record.yaml   record goal/family.AncestryOfCarol

Apply: 1 run, 1 written, 0 skipped, 0 failed.
```

Plan again and there is nothing to do. Remove `fact parent(Bob, Carol)`, and
the proof is listed to run once more, because it rested on that fact.

The output above is shortened. A satisfied goal records derivability under
its selected inputs; it does not automatically assert the claim as a fact.
`Direct` and `Transitive` are rules: declared inference principles, each
with its own identity. Declaring them applies them nowhere. This resolver
applies them because it selects them with `r.uses_rule`, and another
resolver over the same file may select others. `AliceAncestorOfCarol` is a
claim: a proposition put up for judgment, which the goal requests.

## Extensions

A module declares vocabulary and says nothing about how it is implemented.
An extension implements it: a directory with an `extension.toml` that binds
each declaration to a native symbol. The claims are not implemented: they
are composed from the vocabulary and translated through the bindings.

```len
module mathematics.interval

type Number
type Interval
rel contains(i: Interval, x: Number)
rel subset(a: Interval, b: Interval)

claim SubsetPreservesMembership {
    forall a, b: Interval, x: Number {
        subset(a, b) and contains(a, x) implies contains(b, x)
    }
}
```

```toml
# extensions/intervals/extension.toml
[extension]
name = "intervals"
version = "0.1.0"
backend = "lean"
sources = ["Intervals.lean"]

[modules."mathematics.interval".types]
Number = "Intervals.Number"
Interval = "Intervals.Interval"
[modules."mathematics.interval".relations]
contains = "Intervals.contains"
subset = "Intervals.subset"

[proofs]
"mathematics.interval.SubsetPreservesMembership" = { file = "proofs/Subset.lean" }
```

The project allows the extension under `[extensions]` in `.len/config.toml`,
and a separate module selects it for a resolver with `r.uses`. `len apply`
then generates the Lean theorem, has Lean check the extension's proof, and
records the result together with the axioms the proof uses. `len extensions`
shows what each extension binds. The complete example is in
[examples/mathematics](examples/mathematics) and
[examples/extensions/intervals](examples/extensions/intervals).

## Where the ideas come from

| From | LEN takes |
| --- | --- |
| Prolog and Datalog | A domain is relations and facts. A definition in Horn clauses is already a program, and running it to a fixed point is a proof. |
| Terraform | You declare what is wanted. `plan` shows what would be done, `apply` does it, and what was recorded tells the next plan what has changed. |
| Lean | A claim can be stated as a type, and a term the checker accepts is its proof. |
| Rust | A strict checker that reports precisely, before anything runs. LEN is also written in Rust. |

LEN is developed together with two sibling projects.
[HyperMarkDown](https://hypermarkdown.org/) is the format of the knowledge
base: a vault of linked cards, with LEN's records beside the cards they are
about. [HQL](https://hql-lang.org/) is the query language that reads that
vault. HQL reads the knowledge base; LEN produces and maintains what HQL
reads.

## What works today

LEN is at 0.2.0 and is being built. This is how far it reaches:

| Part | State |
| --- | --- |
| The ontology level: `type`, `const`, `rel`, `fact`, `rule`, `query` and `?-`, modules | built: checked by `len check`, which also answers the queries |
| Knowledge ontology experiment: `fn`, declaration references, typed `decl` and TOML objects | built on this branch: checked data and signatures; no automatic inference |
| Standard library: `std.knowledge`, `.inquiry`, `.truth`, `std.resolution` | bundled LEN source, compiled by the normal checker on import |
| L1: scoped forms, `claim` with a compound proposition (`forall`, `exists`, `and`, `or`, `not`, `implies`, function application), `goal`, resolvers that select rules with `r.uses_rule` | built on this branch: domain words are ordinary vocabulary |
| `len plan` and `len apply` | configured `std.resolution` objects; `horn` and `lean` execute; missing backends and bindings are reported |
| Extensions: manifests, project allow-list, `len extensions` | built on this branch: Lean and Horn sources; Rust is design |
| Records and stale results | one record per resolved goal, with artifacts; changed inputs list the run again |
| First-order logic beyond Lean, evidence and four truth values | design |
| Programs as results: a Rust backend, tests as evidence | design |
| LEN inside HyperMarkDown cards, and HQL reading the records | design |

This branch replaces the earlier L1 grammar. See the
[relational L1 assessment](doc/notes/knowledge-ontology/relational-l1.md) for
implemented semantics, migration and open experiments. Published releases and
the website may describe the earlier grammar.

## Install

LEN is on crates.io as `len-lang`. It needs Rust 1.98.1 or newer.

```sh
cargo install len-lang
len --version
```

To build the latest source instead, clone the repository and run
`cargo install --path .`.

## Two levels

A LEN source has two levels. The **ontology level** says what exists, what
is asserted and how more is derived, and it asks queries. The **formal
level** puts propositions up for judgment as claims and requests outcomes
with goals. A run with `--ontology-only` accepts the first and reports any
construct of the second as an error, and it runs and writes nothing. It
still answers the queries:

```sh
len --ontology-only check examples/ontology/membership.len
```

```text
examples/ontology/membership.len:20: member(Alice, CERN): yes
examples/ontology/membership.len:21: member(who, CERN): who = Alice
```

A rule and a query need nothing from the formal level. A query is a
conjunction of atoms, `?-` is its anonymous spelling, and a variable is
written with its type where it first occurs:

```len
module family

type Person
const Alice, Bob, Carol: Person
rel parent(x: Person, y: Person)
rel ancestor(x: Person, y: Person)
fact parent(Alice, Bob)
fact parent(Bob, Carol)

rule Direct {
    forall x, y: Person { parent(x, y) implies ancestor(x, y) }
}
rule Transitive {
    forall x, y, z: Person {
        parent(x, y) and ancestor(y, z) implies ancestor(x, z)
    }
}

?- ancestor(Alice, Carol)
?- ancestor(Carol, Alice)
?- ancestor(who: Person, Carol)
```

`len --ontology-only check family.len` answers each from the facts and the
rules in scope, with no resolver and no record:

```text
family.len:19: ancestor(Alice, Carol): yes
family.len:20: ancestor(Carol, Alice): not derived
family.len:21: ancestor(who, Carol): who = Alice
family.len:21: ancestor(who, Carol): who = Bob
```

Not derived is never a refutation. A claim or a goal in such a run is
`LEN-L0-001`.

## Documentation

The knowledge ontology experiment and its measured limits are documented in
[the L0 expressiveness assessment](doc/notes/knowledge-ontology/assessment.md).
The [standard library](lib/README.md) ships with LEN; importing it needs no
project module path. For example:

```len
module investigation
import std.knowledge as k

decl Review: k.Context { description: "review of candidate evidence" }
```

`decl` supplies an object inline. The same typed contents can come from
`.len/config.toml`; neither form establishes a claim or executes an adapter.
The runtime consumes selected resolver objects only when planning or applying
a goal. See [configuration objects](doc/notes/knowledge-ontology/configuration.md).

| Where | What |
| --- | --- |
| [len-lang.org](https://len-lang.org/) | The website: install, the Book and the state of the language. |
| [The LEN Book](https://len-lang.org/book/) | The LEN Book, in four chapters: the language, verification by design, advanced reasoning, and notation declared by the ontology. |
| [examples/](examples/README.md) | The example corpus. The tests run every example. |
| [doc/proposals/](doc/proposals/index.hmd) | The design, one proposal for each decision. |
| [doc/issues/](doc/issues/index.hmd) | The work in flight, as a Kanban board. |
| [doc/status/](doc/status/index.hmd) | Status pages computed from the proposals and the issues. |

The website is built from `doc/public/` with MkDocs and published to
[len-lang.org](https://len-lang.org/) on every push to `main`. To preview it
locally:

```sh
uv run mkdocs serve -a 127.0.0.1:8001
```

## History

LEN was first written in Go, with a different design. That implementation and
its documentation are on the `archive/main` branch.

## License

[MIT](LICENSE)
