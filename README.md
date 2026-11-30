<div align="center">

<img src="doc/public/assets/logo.svg" width="76" height="76" alt="">

# LEN

**A declarative language for reasoning about knowledge**

[![CI](https://github.com/ewiger/len/actions/workflows/ci.yml/badge.svg)](https://github.com/ewiger/len/actions/workflows/ci.yml)
[![Website](https://img.shields.io/badge/site-ewiger.github.io%2Flen-b9ff2c)](https://ewiger.github.io/len/)
[![Version](https://img.shields.io/badge/version-0.1.0-b9ff2c)](Cargo.toml)
[![Status](https://img.shields.io/badge/status-in%20development-ff6a3d)](doc/public/status.hmd)
[![Rust](https://img.shields.io/badge/rust-1.80%2B-orange)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

</div>

**LEN is a declarative language for reasoning about knowledge. You model a
domain as types, relations and facts, state what you claim about it, and say
what each claim means in a logic or in a programming language. LEN works out
what has to be proved, tested or judged, does it, and keeps every result with
what it rested on. When something changes, it shows which conclusions no
longer stand.**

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

type Person
const Alice, Bob, Carol: Person

rel parent(x: Person, y: Person)
rel ancestor(x: Person, y: Person)

fact parent(Alice, Bob)
fact parent(Bob, Carol)

claim AliceAncestorOfCarol {
    ancestor(Alice, Carol)
}

context Family {
    logic: horn
    use Person, parent, ancestor
    facts: parent(*, *)
}

define ancestor in Family {
    ancestor(x, y) :- parent(x, y).
    ancestor(x, z) :- parent(x, y), ancestor(y, z).
}

formal AliceAncestorOfCarol in Family {
    ancestor(Alice, Carol).
}

goal AncestryOfCarol {
    prove AliceAncestorOfCarol in Family
    conclude AliceAncestorOfCarol in Family
}
```

`len plan` lists the work and runs nothing:

```text
Run:
  > run       prove AliceAncestorOfCarol in Family   backend horn

Write:
  + create    len/claims/family/AliceAncestorOfCarol.record.yaml   record claim/family.AliceAncestorOfCarol

Plan: 1 to run, 1 to create.
```

`len apply` runs it and writes the record:

```text
Ran:
  > prove AliceAncestorOfCarol in Family   backend horn   satisfied: proved in 2 clause steps

Wrote:
  created   len/claims/family/AliceAncestorOfCarol.record.yaml   record claim/family.AliceAncestorOfCarol

Apply: 1 run, 1 written, 0 skipped, 0 failed.
```

Plan again and there is nothing to do. Remove `fact parent(Bob, Carol)`, and
the proof is listed to run once more, because it rested on that fact.

The output above is shortened. The full output is on the site's front page,
[doc/public/index.hmd](doc/public/index.hmd).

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

LEN is at 0.1.0 and is being built. This is how far it reaches:

| Part | State |
| --- | --- |
| The ontology level: `type`, `const`, `rel`, `fact`, `claim`, modules | built: checked by `len check` |
| Contexts, `define`, `formal`, `assume`, goals | in part: parsed and name-checked; only Horn bodies are read |
| `len plan` and `len apply` | in part: for `prove` in a Horn context, and `conclude` in a two-valued one |
| Records and stale results | in part: one record for each claim; a changed input lists the run again |
| First-order logic, Lean, evidence and four truth values | design |
| Programs as results: a Rust backend, tests as evidence | design |
| LEN inside HyperMarkDown cards, and HQL reading the records | design |

The full table is [doc/public/status.hmd](doc/public/status.hmd).

## Install

LEN is built from source. It needs Rust 1.80 or newer.

```sh
git clone https://github.com/ewiger/len && cd len
cargo install --path crates/len-cli
len --version
```

There is no release on crates.io yet.

## Two levels

A LEN source has two levels. The **ontology level** says what exists and what
is asserted. The **formal level** says what that means and what work is
wanted. A run with `--ontology-only` accepts the first and reports any
construct of the second as an error, and it runs and writes nothing:

```sh
len --ontology-only check examples/ontology/membership.len
```

## Documentation

| Where | What |
| --- | --- |
| [doc/public/book/](doc/public/book/index.hmd) | The LEN Book, in three chapters: the language, verification by design, advanced reasoning. Mostly outline so far. |
| [examples/](examples/README.md) | The example corpus. The tests run every example. |
| [doc/proposals/](doc/proposals/index.hmd) | The design, one proposal for each decision. |
| [doc/issues/](doc/issues/index.hmd) | The work in flight, as a Kanban board. |
| [doc/status/](doc/status/index.hmd) | Status pages computed from the proposals and the issues. |

The website is built from `doc/public/` with MkDocs:

```sh
uv run mkdocs serve -a 127.0.0.1:8001
```

## History

LEN was first written in Go, with a different design. That implementation and
its documentation are on the `archive/main` branch.

## License

[MIT](LICENSE), the same as HQL.
