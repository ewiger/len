# Examples

Every program here is a test ([LEN-0011](../doc/proposals/LEN-0011/index.hmd)),
run through the `len` binary by `cargo test --test examples`.

| Folder | Holds | Tested by |
| --- | --- | --- |
| `ontology/` | ontology-level programs | a snapshot of `len check`, with and without `--ontology-only` |
| `formal/` | formal-level programs | a snapshot of `len check` |
| `hmd/` | a small vault of cards with `len#eval` cells | a snapshot of `len check` on the vault |
| `reject/` | one broken rule each | the hand-written `.expect.yaml` beside it, naming the diagnostic |

The formal examples use the new relational L1 grammar:

| File | Shows |
| --- | --- |
| `formal/contexts.len` | Ancestry claims a resolver assumes, scoped forms and three configured resolvers: satisfied, unsatisfied and unavailable |
| `formal/knowledge-transfer.len` | Explicit checking and faithfulness premises required for contextual transfer |
| `formal/ancestry.len` | A universal claim beyond ground Horn execution, for a `lean` resolver with an extension |
| `formal/crate-layering.len` | Reachability derived by `horn`; independence and acyclicity are negations it cannot settle |
| `formal/sorting-program.len` | The specification of sorting as claims over a relation and a function |
| `formal/relation-as-function.len` | Division as a relation and as a function, composed in claims |
| `formal/order-states.len` | A typestate claim for a `rust` backend this build does not have |
| `mathematics/interval.len` | Interval vocabulary and compound claims, independent of any implementation |
| `mathematics/investigation.len` | The composition: a `lean` resolver using the `intervals` extension, and three goals including a refutation |
| `formal/membership-inquiry.len` | Conflicting observations and a requested assessment; no weighing adapter |
| `formal/model-comparison.len` | Typed scientific models and a requested comparison; no statistical adapter |

A snapshot is the JSON document `len check --envelope json` prints, without its
message text. `LEN_BLESS=1 cargo test --test examples` rewrites snapshots only
for positive examples that check successfully. Rejection expectations are
maintained separately. `check` verifies declarations and expressions without
running a backend. Bindings and proofs are read from extensions when
planning; `extensions/intervals/` is the extension the project's
`.len/config.toml` allows. Cards under `hmd/` are not read yet.

The old specialized L1 grammar and its obsolete rejection cases were replaced
by compound claims, scoped forms and goals. See
[LEN-0017](../doc/proposals/LEN-0017/index.hmd),
[LEN-0018](../doc/proposals/LEN-0018/index.hmd) and the
[experiment report](../doc/notes/knowledge-ontology/relational-l1.md).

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
