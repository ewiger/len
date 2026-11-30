# Examples

Every program here is a test ([LEN-0011](../doc/proposals/LEN-0011/index.hmd)):
each `.len` file and each card with a `len#eval` cell has an expectation file
beside it, and `cargo test --test examples` runs the corpus through the `len`
binary once the harness exists ([issue 0003](../doc/issues/0003-example-corpus-harness.hmd)).

| Folder | Holds | Passes |
| --- | --- | --- |
| `ontology/` | ontology-level programs | `len check` and `len check --ontology-only` |
| `formal/` | formal-level programs | `len check`; `--ontology-only` reports each formal-level construct |
| `reject/` | one broken rule each | neither; the expectation names the diagnostic |
| `hmd/` | a small vault of cards with `len#eval` cells | `len check` on the vault |

The fixtures come from the [design notes](../doc/notes/len-design/07-inquiry-cycles.md).
Names such as Alice, Bob and CERN are fictional. Until the parser exists the
expectations are provisional: `examples/index.toml` marks them so.
