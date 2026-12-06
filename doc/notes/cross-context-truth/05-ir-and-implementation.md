# IR and implementation

## Representation layers

CST preserves source, comments and form notation. AST represents parsed syntax. Typed IR resolves symbols, signatures, lexical bindings and canonical applications. Do not hardcode `And`, `Or`, `Forall` variants in the core IR.

```rust
pub enum Expr {
    Const(SymbolId),
    BoundVar(BinderId),
    DeclRef(SymbolId),
    Apply { callee: SymbolId, args: Vec<ExprId> },
    Binder { parameters: Vec<Parameter>, body: ExprId },
    Reified { expression: ExprId },
    Literal(Literal),
}
pub enum SymbolKind { Type, Relation, Function, Constant, Declaration, Claim }
pub struct Form {
    pub id: FormId,
    pub owner: SymbolId,
    pub pattern: Vec<PatternElement>,
    pub precedence: Option<u16>,
    pub associativity: Associativity,
    pub lowering: Lowering,
}
pub enum PatternElement {
    Token(String),
    Capture { parameter: ParameterId, category: SyntaxCategory },
    Group { elements: Vec<PatternElement> },
}
pub enum SyntaxCategory { Expression, Identifier, TypeReference, Binder, Block }
pub struct Lowering { pub target: SymbolId, pub arguments: Vec<ArgumentMapping> }
```

These sketches require actual typing rules, source spans and binder hygiene. Canonical expressions should not change merely because a notation changes. For `forall x: Person { human(x) implies mortal(x) }`, emit Apply(universal, Binder(x:Person, Apply(implication, reified human(x), reified mortal(x)))).

```rust
pub struct Claim { pub id: ClaimId, pub module: ModuleId, pub expression: ExprId }
pub struct Fact { pub id: FactId, pub expression: ExprId, pub provenance: Provenance }
pub struct Goal { pub id: GoalId, pub target: GoalTarget, pub context: Option<ContextId> }
pub enum GoalTarget { Claim(ClaimId), Expression(ExprId) }
pub struct SemanticContext {
    pub id: ContextId, pub logic: LogicId,
    pub interpretations: Vec<InterpretationBinding>,
    pub implementations: Vec<ImplementationBinding>,
    pub premises: Vec<Premise>, pub resolvers: Vec<ResolverId>,
}
```

## Backend protocol sketch

```rust
pub trait SemanticBackend {
    fn capabilities(&self) -> Capabilities;
    fn validate(&self, binding: &Binding, signature: &Signature)
        -> Result<BindingReport, BackendError>;
    fn resolve(&self, request: ResolutionRequest)
        -> Result<ResolutionResult, BackendError>;
}
pub struct ResolutionRequest {
    pub goal: GoalId, pub expression: ExprId, pub context: ContextId,
    pub premises: Vec<Premise>, pub mode: ResolutionMode,
}
pub enum ResolutionResult {
    Proved { witness: WitnessRef },
    Refuted { witness: WitnessRef },
    Evaluated { value: SemanticValue },
    Executed { output: SemanticValue },
    Unknown { reason: String },
}
```

The result enum is a per-operation sketch, not a complete knowledge state: contradictory evidence requires collecting multiple witnesses rather than overwriting one outcome. Distinguish refutation proof, countermodel to entailment, unknown, timeout and backend error. Cross-process requests need portable IR or a shared symbol snapshot, not local IDs alone.

## Pipeline

1. Bootstrap parse fixed grammar and capture expression token sequences.
2. Resolve imports, visibility and dependencies.
3. Register ontology signatures.
4. Compile available forms, precedence, captures and binding rules.
5. Parse L1 expressions using the compiled grammar.
6. Type check, resolve symbols, normalize binders and lower to IR.
7. Elaborate contexts, assumptions and bindings.
8. Dispatch resolution to backend; validate translation and results.
9. Record context-specific evidence/witnesses without overwriting original claim.

Core primitives: identifiers, modules, typed signatures, applications, scopes, binders, form patterns, reification, structured declarations, claim/goal identity. Mathematical equality is not compiler symbol identity.

## Component boundaries

`len-lexer`, `len-parser`, `len-ast`, `len-forms`, `len-ir`, `len-types`, `len-modules`, `len-context`, `len-resolver`, `len-extension`, `len-evidence`, `len-backend-lean`, `len-backend-rust`, `len-cli`. Combine crates initially to minimize overhead. Standard library: `std.syntax`, `std.logic.{fol,quantification,bilattice,evidence,temporal,modal}`, `std.formalization`, `std.resolution`, `std.knowledge`.

## Milestones

| # | Deliverable | Acceptance |
|---|---|---|
| 1 | L0 compiler | Validate ontology without backend |
| 2 | Forms | Alternate notation lowers identically |
| 3 | Typed IR | Resolve symbols and bindings |
| 4 | Reification/binders | Ontology-defined quantifiers, hygienic scope |
| 5 | L1 composition | Compound claims and goals |
| 6 | Contexts | Same IR, different semantics |
| 7 | Extensions | Validate native bindings |
| 8 | Rust | Typed execution |
| 9 | Lean | Checkable proof witness |
| 10 | Evidence | Continuous square alongside classical FOL |
| 11 | Multi-backend | Dependent proof/computation requests |
| 12 | Knowledge integration | Stable identities, evidence and revisions |
