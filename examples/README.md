# Examples

Every program here is a test ([LEN-0011](../doc/proposals/LEN-0011/index.hmd)),
run through the `len` binary by `cargo test --test examples`.

| Folder | Holds | Tested by |
| --- | --- | --- |
| `ontology/` | ontology-level programs: vocabulary, facts, rules and queries | a snapshot of `len check`, with and without `--ontology-only`; both carry the answers to the queries |
| `formal/` | formal-level programs: claims, goals and resolvers | a snapshot of `len check` |
| `hmd/` | a small vault of cards with `len#eval` cells | a snapshot of `len check` on the vault |
| `reject/` | one broken rule each | the hand-written `.expect.yaml` beside it, naming the diagnostic |

The ontology and formal examples use the relational grammar:

| File | Shows |
| --- | --- |
| `ontology/membership.len` | The ontology-level baseline: a relation with two forms, a fact and two queries asked of it |
| `ontology/ancestry-queries.len` | Two rules and four queries, `?-` and named, answered by `len check` with no resolver and no goal |
| `ontology/set-notation.len` | One relation in four notations, symbolic, English and scoped; the same query in each gets the same answer |
| `ontology/state-machine.len` | A transition notation and a table notation declared as forms; reachability rules and queries written in them |
| `ontology/graph-patterns.len` | A typed graph in the manner of Ladybug's Cypher dialect: the schema as types and relations, `(a)-[:LABEL]->(b)` and path patterns as forms, four graph queries answered; `reject/graph-edge-wrong-type.len` is the edge the schema refuses (`LEN-TYPE-001`) |
| `ontology/timetable.len` | A scope within a scope: one form declares a line, its departures and their stops; a fact asserts one atom per innermost row |
| `ontology/kinship.len` | Composite forms: notation a module declares for a proposition over its own parameters, expanded where it is used; a fact asserts each atom of the expansion, and a rule and a query are written with it |
| `formal/descendants.len` | Goals with parameters: `goal Descendants(who: Person) { .. }` asks which, `horn` supplies the answers from the premises its resolver selects, and the record keeps them under `answers`; beside a goal that asks whether, two with no answer, and one routed to `lean`, which finds no values |
| `formal/modality.len` | `possibly` and `necessarily` declared by a module as relations over propositions, bound in the `modal` extension and proved by `lean` |
| `formal/interval-algebra.len` | Forms on functions: `a ∩ b` and `a ⊔ b` as terms, nested in parentheses, one proposition however it is spelled |
| `formal/satisfaction.len` | Model theory that runs: two small structures of set theory, sentences as named objects, Tarski's satisfaction as five rules, and `horn` computing which structures are models of a sentence and which sentences a structure satisfies |
| `formal/typing-judgment.len` | A type system as an ontology: the typing judgment as a form, the application rule as a `rule`, and `horn` as the type checker |
| `formal/contexts.len` | Ancestry rules a resolver selects, scoped forms and three configured resolvers: satisfied, unsatisfied and unavailable |
| `formal/knowledge-transfer.len` | A transfer policy as a rule; explicit checking and faithfulness premises required for contextual transfer |
| `formal/ancestry.len` | Two selected rules and a universal claim beyond ground Horn execution, for a `lean` resolver with an extension |
| `formal/crate-layering.len` | Reachability derived by `horn` through two selected rules; independence and acyclicity are negations it cannot settle |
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
by rules, queries, compound claims, scoped forms and goals. `rule` is a
keyword of the ontology level again, so `reject/legacy-rule.len` is gone, and
four cases cover the new declarations: `rule-not-implication.len`
(`LEN-RULE-001`), `rule-wrong-type.len` (`LEN-TYPE-001`),
`query-not-atoms.len` (`LEN-QUERY-001`) and `rule-in-goal.len`
(`LEN-GOAL-013`). See
[LEN-0017](../doc/proposals/LEN-0017/index.hmd),
[LEN-0018](../doc/proposals/LEN-0018/index.hmd) and the
[experiment report](../doc/notes/knowledge-ontology/relational-l1.md).

The fixtures come from the [design notes](../doc/notes/len-design/07-inquiry-cycles.md).
Names such as Alice, Bob and CERN are fictional.
## Knowledge ontology experiment

`formal/knowledge/` contains checked sorting, numerical representation,
scientific-model, program-correctness, conflicting-knowledge and reflection
studies. `inline.len` and `configured.len` compare `decl` with objects supplied
by this project's `.len/config.toml`.

They import the bundled `std.knowledge` library. These files declare claims,
and a claim is formal reasoning, so the corpus tests check them at the formal
level only: an ontology-only run reports each claim as `LEN-L0-001`. Their
claims remain open; no goal requests them, and checking does not prove them. The finite policy in
`formal/knowledge-transfer.len` also has a backend test that removes each
required premise and checks that transfer is no longer derived.

See [the expressiveness assessment](../doc/notes/knowledge-ontology/assessment.md)
for capabilities, limits and commands.
