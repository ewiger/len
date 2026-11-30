//! Bottom-up evaluation to the least fixed point, and proof trees.

use std::collections::BTreeMap;

use crate::horn::{Atom, Clause, Program, Term};

/// The least model of a [`Program`]: every ground atom that follows from the
/// given facts by the clauses, and nothing else.
///
/// The facts are stored sorted (by relation name, then by arguments), each
/// with the reason it is in the model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub(crate) clauses: Vec<Clause>,
    pub(crate) facts: Vec<ModelFact>,
}

/// One ground atom of a [`Model`] and why it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelFact {
    pub atom: Atom,
    pub origin: Origin,
}

/// Why an atom is in a [`Model`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// It is one of [`Program::facts`].
    Given,
    /// It was derived; this is the first clause instance that produced it.
    Derived {
        /// Index of the clause in [`Program::clauses`].
        clause: usize,
        /// The instantiated body, in the order of the clause body, as indices
        /// into [`Model::facts`].
        premises: Vec<usize>,
    },
}

/// A proof tree: `atom` holds because of `by`, given the `premises`.
///
/// The leaves are given facts and instances of clauses with an empty body.
/// A premise used several times is repeated in the tree; [`Model`] keeps the
/// shared form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Derivation {
    /// The derived ground atom.
    pub atom: Atom,
    pub by: Justification,
    /// One derivation for each atom of the clause body, in body order; empty
    /// for a given fact.
    pub premises: Vec<Derivation>,
}

/// The rule that concludes one step of a [`Derivation`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Justification {
    /// The atom is one of [`Program::facts`].
    Fact,
    /// The atom is the head of an instance of this clause.
    Clause {
        /// Index of the clause in [`Program::clauses`].
        index: usize,
        clause: Clause,
    },
}

/// The answer of [`prove`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The atom is in the least model; here is why.
    Proved(Derivation),
    /// The atom is not in the least model, which is returned.
    ///
    /// This is never a refutation. It says that the atom does not follow
    /// from these facts and these clauses; it does not say that the atom is
    /// false. Reading it as false is the closed-world assumption, and making
    /// that assumption is a decision of the caller, not of the evaluator.
    NotDerived { model: Model },
}

impl Model {
    /// The facts of the model, sorted.
    pub fn facts(&self) -> &[ModelFact] {
        &self.facts
    }

    pub fn len(&self) -> usize {
        self.facts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.facts.is_empty()
    }

    pub fn contains(&self, atom: &Atom) -> bool {
        self.index_of(atom).is_some()
    }

    pub fn get(&self, atom: &Atom) -> Option<&ModelFact> {
        self.index_of(atom).map(|index| &self.facts[index])
    }

    /// The proof tree of `atom`, or `None` when it is not in the model.
    pub fn derivation(&self, atom: &Atom) -> Option<Derivation> {
        self.index_of(atom).map(|index| self.derivation_at(index))
    }

    fn index_of(&self, atom: &Atom) -> Option<usize> {
        self.facts.binary_search_by(|fact| fact.atom.cmp(atom)).ok()
    }

    // Terminates: the premises of a fact entered the model in an earlier
    // round than the fact itself.
    fn derivation_at(&self, index: usize) -> Derivation {
        let fact = &self.facts[index];
        let (by, premises) = match &fact.origin {
            Origin::Given => (Justification::Fact, Vec::new()),
            Origin::Derived { clause, premises } => (
                Justification::Clause {
                    index: *clause,
                    clause: self.clauses[*clause].clone(),
                },
                premises.iter().map(|&p| self.derivation_at(p)).collect(),
            ),
        };
        Derivation {
            atom: fact.atom.clone(),
            by,
            premises,
        }
    }
}

/// Computes the least model of `program`, bottom-up and semi-naively.
///
/// Evaluation proceeds in rounds. A round applies every clause, in index
/// order, to the facts known when the round started, and only to instances
/// that use at least one fact new in the previous round. It ends when a round
/// adds nothing, which always happens: without function symbols there are
/// finitely many ground atoms.
///
/// The recorded [`Origin`] of a derived fact is the first instance found:
/// the earliest round, then the lowest clause index, then the order in which
/// the body is matched, left to right, against facts in the order they
/// entered the model. The result depends only on the program, never on
/// hashing or on addresses. A fact that is both given and derivable is
/// [`Origin::Given`].
///
/// The model contains ground atoms only: a given fact with a variable, and a
/// clause that is not range-restricted, are ignored. Relations are told apart
/// by name and number of arguments.
pub fn evaluate(program: &Program) -> Model {
    let mut symbols = Interner::default();
    let mut relations = Interner::default();
    let rules: Vec<Rule> = program
        .clauses
        .iter()
        .enumerate()
        .filter(|(_, clause)| clause.is_range_restricted())
        .map(|(index, clause)| Rule::compile(index, clause, &mut relations, &mut symbols))
        .collect();
    let given: Vec<Fact> = program
        .facts
        .iter()
        .filter(|atom| atom.is_ground())
        .map(|atom| Fact {
            rel: relations.intern(relation_key(atom)),
            args: atom
                .args
                .iter()
                .map(|arg| symbols.intern(arg.name().to_string()))
                .collect(),
        })
        .collect();

    let mut store = Store::new(relations.len());
    for fact in given {
        store.insert(fact, Why::Given);
    }

    let mut delta_start = 0;
    let mut first_round = true;
    loop {
        let delta_end = store.facts.len();
        if !first_round && delta_start == delta_end {
            break;
        }
        for rule in &rules {
            let mut found = Vec::new();
            if rule.body.is_empty() {
                if first_round {
                    if let Some(head) = rule.head.instantiate(&[]) {
                        found.push((head, Vec::new()));
                    }
                }
            } else {
                let mut binding = vec![None; rule.vars];
                let mut premises = Vec::new();
                for delta in 0..rule.body.len() {
                    let join = Join {
                        store: &store,
                        rule,
                        delta,
                        delta_start,
                        delta_end,
                    };
                    join.step(0, &mut binding, &mut premises, &mut found);
                }
            }
            for (head, premises) in found {
                let why = Why::Clause {
                    index: rule.index,
                    premises,
                };
                store.insert(head, why);
            }
        }
        delta_start = delta_end;
        first_round = false;
    }

    store.into_model(program.clauses.clone(), &relations, &symbols)
}

/// Asks whether the ground atom `goal` is in the least model of `program`.
///
/// [`Outcome::Proved`] carries a proof tree down to the given facts.
/// [`Outcome::NotDerived`] carries the model; it is never a refutation: the
/// atom does not follow from these premises, and may still be true. A goal
/// with a variable is never derived; [`parse_query`](crate::horn::parse_query)
/// rejects such a goal before it gets here.
pub fn prove(program: &Program, goal: &Atom) -> Outcome {
    let model = evaluate(program);
    match model.derivation(goal) {
        Some(derivation) => Outcome::Proved(derivation),
        None => Outcome::NotDerived { model },
    }
}

fn relation_key(atom: &Atom) -> (String, usize) {
    (atom.relation.clone(), atom.args.len())
}

/// Numbers values in the order they are first seen.
struct Interner<K> {
    keys: Vec<K>,
    ids: BTreeMap<K, usize>,
}

impl<K> Default for Interner<K> {
    fn default() -> Self {
        Interner {
            keys: Vec::new(),
            ids: BTreeMap::new(),
        }
    }
}

impl<K: Ord + Clone> Interner<K> {
    fn intern(&mut self, key: K) -> usize {
        if let Some(&id) = self.ids.get(&key) {
            return id;
        }
        let id = self.keys.len();
        self.keys.push(key.clone());
        self.ids.insert(key, id);
        id
    }

    fn len(&self) -> usize {
        self.keys.len()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Fact {
    rel: usize,
    args: Vec<usize>,
}

enum Why {
    Given,
    Clause { index: usize, premises: Vec<usize> },
}

enum Slot {
    Const(usize),
    Var(usize),
}

struct Pattern {
    rel: usize,
    slots: Vec<Slot>,
}

impl Pattern {
    fn compile(
        atom: &Atom,
        vars: &mut Interner<String>,
        relations: &mut Interner<(String, usize)>,
        symbols: &mut Interner<String>,
    ) -> Self {
        Pattern {
            rel: relations.intern(relation_key(atom)),
            slots: atom
                .args
                .iter()
                .map(|arg| match arg {
                    Term::Const(name) => Slot::Const(symbols.intern(name.clone())),
                    Term::Var(name) => Slot::Var(vars.intern(name.clone())),
                })
                .collect(),
        }
    }

    /// The ground fact this pattern denotes under `binding`, if every
    /// variable of the pattern is bound.
    fn instantiate(&self, binding: &[Option<usize>]) -> Option<Fact> {
        let args = self
            .slots
            .iter()
            .map(|slot| match slot {
                Slot::Const(symbol) => Some(*symbol),
                Slot::Var(var) => binding.get(*var).copied().flatten(),
            })
            .collect::<Option<Vec<usize>>>()?;
        Some(Fact {
            rel: self.rel,
            args,
        })
    }
}

struct Rule {
    /// Index of the clause in the program.
    index: usize,
    head: Pattern,
    body: Vec<Pattern>,
    /// Number of distinct variables.
    vars: usize,
}

impl Rule {
    fn compile(
        index: usize,
        clause: &Clause,
        relations: &mut Interner<(String, usize)>,
        symbols: &mut Interner<String>,
    ) -> Self {
        let mut vars = Interner::default();
        let body = clause
            .body
            .iter()
            .map(|atom| Pattern::compile(atom, &mut vars, relations, symbols))
            .collect();
        let head = Pattern::compile(&clause.head, &mut vars, relations, symbols);
        Rule {
            index,
            head,
            body,
            vars: vars.len(),
        }
    }
}

/// The facts found so far, in the order they were found.
struct Store {
    facts: Vec<Fact>,
    why: Vec<Why>,
    ids: BTreeMap<Fact, usize>,
    /// For each relation, the ids of its facts, ascending.
    by_relation: Vec<Vec<usize>>,
}

impl Store {
    fn new(relations: usize) -> Self {
        Store {
            facts: Vec::new(),
            why: Vec::new(),
            ids: BTreeMap::new(),
            by_relation: vec![Vec::new(); relations],
        }
    }

    /// Adds a fact unless it is already known; the first reason is kept.
    fn insert(&mut self, fact: Fact, why: Why) {
        if self.ids.contains_key(&fact) {
            return;
        }
        let id = self.facts.len();
        self.by_relation[fact.rel].push(id);
        self.ids.insert(fact.clone(), id);
        self.facts.push(fact);
        self.why.push(why);
    }

    fn into_model(
        self,
        clauses: Vec<Clause>,
        relations: &Interner<(String, usize)>,
        symbols: &Interner<String>,
    ) -> Model {
        let atoms: Vec<Atom> = self
            .facts
            .iter()
            .map(|fact| Atom {
                relation: relations.keys[fact.rel].0.clone(),
                args: fact
                    .args
                    .iter()
                    .map(|&symbol| Term::Const(symbols.keys[symbol].clone()))
                    .collect(),
            })
            .collect();
        let mut order: Vec<usize> = (0..atoms.len()).collect();
        order.sort_by(|&a, &b| atoms[a].cmp(&atoms[b]));
        let mut sorted_index = vec![0; atoms.len()];
        for (new, &old) in order.iter().enumerate() {
            sorted_index[old] = new;
        }
        let mut slots: Vec<Option<ModelFact>> = atoms
            .into_iter()
            .zip(self.why)
            .map(|(atom, why)| {
                let origin = match why {
                    Why::Given => Origin::Given,
                    Why::Clause { index, premises } => Origin::Derived {
                        clause: index,
                        premises: premises.into_iter().map(|p| sorted_index[p]).collect(),
                    },
                };
                Some(ModelFact { atom, origin })
            })
            .collect();
        let facts = order
            .into_iter()
            .filter_map(|old| slots[old].take())
            .collect();
        Model { clauses, facts }
    }
}

/// One semi-naive pass over a rule body: the atom at `delta` is matched
/// against the facts new in the previous round, the atoms before it against
/// older facts, the atoms after it against both. Each instance that uses a
/// new fact is thus found exactly once over the passes `delta = 0, 1, ...`.
struct Join<'a> {
    store: &'a Store,
    rule: &'a Rule,
    delta: usize,
    /// Facts with an id below this are older than the previous round.
    delta_start: usize,
    /// Facts with an id from this on are found in the current round and are
    /// not visible to it.
    delta_end: usize,
}

impl Join<'_> {
    fn step(
        &self,
        position: usize,
        binding: &mut Vec<Option<usize>>,
        premises: &mut Vec<usize>,
        found: &mut Vec<(Fact, Vec<usize>)>,
    ) {
        let Some(pattern) = self.rule.body.get(position) else {
            if let Some(head) = self.rule.head.instantiate(binding) {
                if !self.store.ids.contains_key(&head) {
                    found.push((head, premises.clone()));
                }
            }
            return;
        };
        let (from, to) = match position.cmp(&self.delta) {
            std::cmp::Ordering::Less => (0, self.delta_start),
            std::cmp::Ordering::Equal => (self.delta_start, self.delta_end),
            std::cmp::Ordering::Greater => (0, self.delta_end),
        };
        let ids = &self.store.by_relation[pattern.rel];
        let ids = &ids[ids.partition_point(|&id| id < from)..ids.partition_point(|&id| id < to)];
        for &id in ids {
            let fact = &self.store.facts[id];
            let mut bound_here = Vec::new();
            let matches = pattern
                .slots
                .iter()
                .zip(&fact.args)
                .all(|(slot, &arg)| match slot {
                    Slot::Const(symbol) => *symbol == arg,
                    Slot::Var(var) => match binding[*var] {
                        Some(value) => value == arg,
                        None => {
                            binding[*var] = Some(arg);
                            bound_here.push(*var);
                            true
                        }
                    },
                });
            if matches {
                premises.push(id);
                self.step(position + 1, binding, premises, found);
                premises.pop();
            }
            for var in bound_here {
                binding[var] = None;
            }
        }
    }
}
