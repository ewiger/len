# Keyword migration and decisions

Historical target: retain L0 type, rel, fn, const, decl, claim, fact; L1 form and goal; module/import/private. Rule was contested/deferred; the user did not consider it important for extension development. Claim placement was explicitly open in discussion, with preference emerging for L1.

Drop specialized nouns: context, method, evidence, model, policy, card. Replace with typed objects, config or HMD vocabulary. Do not introduce theory, witness, judgment, binding, extension, interface, trait, transformation, report as reserved words.

Drop formal (explicit user decision), define and interpret as dedicated syntax. External definitions live in extensions, native symbol maps in manifests. Interpret remains an ontology relation/form. Implement moves to extensions. Prove/disprove/evaluate/justify/conclude/verify become generic goal outcomes or ontology relations. Needs becomes dependency relation; assume becomes explicit premise selection. Context-specific use duplicates namespace visibility if treated as imports; semantic premise selection remains necessary.

Current accessible implementation differs from historical proposal: L0 type, rel, fn, const, decl, fact, rule, query (?-); L1 form, claim, goal. Module syntax module/import/from/as/except/private, internal reserved. Proposition syntax and/or/not/implies/forall/exists. Rule restored, has RuleRef; query at L0. This is an implemented decision, not evidence that the user had already endorsed every choice. Atomic claims are also L1 now. Forms can be accepted in ontology-only mode despite being classified as L1 mechanisms in the design note.
