# Examples

Every program here is a test ([LEN-0011](../doc/proposals/LEN-0011/index.hmd)),
run through the `len` binary by `cargo test --test examples`.

| Folder | Holds | Tested by |
| --- | --- | --- |
| `ontology/` | ontology-level programs | a snapshot of `len check`, with and without `--ontology-only` |
| `formal/` | formal-level programs | a snapshot of `len check` |
| `hmd/` | a small vault of cards with `len#eval` cells | a snapshot of `len check` on the vault |
| `reject/` | one broken rule each | the hand-written `.expect.yaml` beside it, naming the diagnostic |

The formal examples, in reading order:

| File | Shows |
| --- | --- |
| `formal/contexts.len` | what `context`, `logic`, `use`, `facts`, `assume`, `define`, `formal` and `goal` each do: one claim in three contexts |
| `formal/ancestry.len` | a claim about a relation, unprovable in one context and provable in another |
| `formal/crate-layering.len` | a software use: architecture rules over this workspace's crate dependencies, provable when the manifests are read as complete |
| `formal/sorting-program.len` | a program as the answer to a claim: one claim as a sentence, a type and a Rust signature, with a build and a run as methods; `code`, `witnessed` and `implement` are not specified yet |
| `formal/relation-as-function.len` | a relation realised by a function: how `fn`, `implements`, `requires`, `ensures` and `quasi` of the archived LEN are written today, and what does not carry over |
| `formal/order-states.len` | a claim the types of a program carry in full, so the build alone establishes it |
| `formal/membership-inquiry.len` | conflicting evidence, two justifications and a conclusion wanted |
| `formal/model-comparison.len` | models, a method and evaluations; documentation only |

A snapshot is the JSON document `len check --envelope json` prints, without its
message text. The harness keeps them under `snapshots/`, and a change to one is
reviewed as a diff; `LEN_BLESS=1 cargo test --test examples` rewrites them.
`len check` reads the ontology level in full. Of the formal level it reads and
checks contexts, `define`, `formal`, `assume` and goal blocks; a body written
in a context's logic is kept as source text, because no frontend exists yet.
The other formal nouns (`evidence`, `method`, `model`, `policy`, `card`) are
delimited and not read, and an obligation whose verb is not reserved, such as
`implement`, is kept and not checked: a snapshot lists both as `unchecked`.
The cards under `hmd/` are not read at all. Nothing here runs a backend.

The fixtures come from the [design notes](../doc/notes/len-design/07-inquiry-cycles.md).
Names such as Alice, Bob and CERN are fictional.
## Knowledge ontology experiment

`ontology/knowledge/` contains checked sorting, numerical representation,
scientific-model, program-correctness, conflicting-knowledge and reflection
studies. `inline.len` and `configured.len` compare `decl` with objects supplied
by this project's `.len/config.toml`.

They import the bundled `std.knowledge` library. All of these files are checked
in both normal and ontology-only modes by the corpus tests. Their claims remain
open; checking the ontology does not prove them. The finite policy in
`formal/knowledge-transfer.len` also has a backend test that removes each
required premise and checks that transfer is no longer derived.

See [the expressiveness assessment](../doc/notes/knowledge-ontology/assessment.md)
for capabilities, limits and commands.
