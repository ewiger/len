# Universal L1 — design discussion notes

Compiled 2026-12-06 for LEN. This archive reconstructs the design progression from the supplied conversation, not a verbatim transcript. It preserves abandoned alternatives as well as decisions; examples are historical sketches unless explicitly identified as current. The repository assessment is separate from the discussion so later implementation decisions do not overwrite the original intent.

## Reading order

1. 01-origin-and-sorting.md — motivating example and its semantic problems
2. 02-ontology-first.md — L0 knowledge ontology, typed objects, reflection
3. 03-universal-forms.md — syntax derived from relations, specialization and scopes
4. 04-goals-and-truth.md — goals, resolution, witnesses and interoperability
5. 05-semantic-extensions.md — HQL-inspired extension architecture and Lean example
6. 06-composition-and-discoverability.md — five control-plane alternatives
7. 07-keyword-decisions.md — historical and target vocabulary
8. 08-repository-assessment.md — accessible main source versus design
9. 09-next-experiments.md — remaining research and implementation work
10. source-l0-assessment.txt — supplied historical implementation report

## Review against the source

Reviewed on 2026-12-06 against the checkout at commit `44f9ec2` (LEN 0.2.0), where `cargo test` passes 118 tests with Lean 4.36.0. Every statement these notes make about the current language was compared with the source, the bundled library and the proposals in force. Statements that were out of date are corrected in place and marked "Reviewed 2026-12-06". The historical sketches are left as they were discussed: they record the discussion, and they are not current syntax unless a note says so.

The decision taken from these notes is the proposal [Universal L1: the ontology defines the syntax](../../proposals/LEN-0019/index.hmd). Its companion card [the decisions in force](../../proposals/LEN-0019/parts/decisions-in-force.hmd) lists what the code has already decided and which sketches here would undo it. The truth notion is decided separately in [Cross-context truth: the evidence square](../../proposals/LEN-0020/index.hmd). Where a note and a proposal disagree, the proposal wins.

The guiding idea: L0 defines knowledge vocabulary; L1 provides universal mechanisms for expressing, investigating and obtaining knowledge over that vocabulary. Extensions realize the vocabulary, not arbitrary embedded foreign-language blocks.
