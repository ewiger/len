# Where the human controls implementations

The user's question: reading a signature, how do I know it is implemented in Lean? Where do I control the choice? A Spring Boot-style configuration or Terragrunt-like composition could be useful. Five options discussed:

| Option | Mechanism | Trade-off |
|---|---|---|
| Project config | .len/config.toml selects providers | Simple, independent ontology; wiring not visible in module |
| Annotations | @extension or @bind | Visible but couples interface to provider; override ambiguity |
| Documentation | # comments, ## docstrings proposed | Human-readable; not execution control; stale metadata risk |
| Composition file | investigation.toml wires contexts, extensions, goals | Reproducible investigations; new format/layer |
| LEN composition module | typed resolver objects and relations | Reflective and queryable; runtime must distinguish descriptive assertions from authorized loading |

Historical assistant preferred 1+3+4 initially; current implementation chooses 1+5, and `///` documentation as in HQL. Do not misrepresent #/## as a settled decision. Documentation must not silently select execution.

Current composition pattern (from std.resolution):

```len
import std.knowledge as k
import std.resolution as r
decl Lean: r.Backend { name: "lean" }
decl Mathematical: k.Context { description: "Interval semantics" }
decl Intervals: r.Extension { name: "intervals" }
decl Proofs: r.Resolver { backend: Lean context: Mathematical }
fact r.uses(Proofs, Intervals)
// select goal explicitly via resolves_with or default via handles
```

Project config is the authorization/discovery boundary; manifest declares bindings; composition selects provider and context; goal asks what to establish. CLI should explain the effective binding and route. Earlier proposed commands len inspect, len bindings, len extensions list/inspect, LSP hover/go-to-definition are not all implemented. Actual `len extensions` exists. A separate composition format should be justified by real needs, not added by analogy alone.
