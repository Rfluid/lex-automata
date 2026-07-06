//! In-memory representation of a nondeterministic finite automaton.
//!
//! The [`Nfa`] type is the artefact produced by the ε-union stage
//! ([`crate::nfa::construct::epsilon_union`]) and consumed by subset
//! construction ([`crate::dfa::construct::determinize`]). It exists
//! for exactly one job: glue several per-definition DFAs together under a
//! single fresh start state via ε-edges, **without losing which definition
//! each accepting state came from**.
//!
//! Two design choices are load-bearing for the rest of the pipeline:
//!
//! 1. **ε-edges live in their own adjacency map**, separate from the
//!    symbol-driven transitions. ε-closure (the hot loop of determinization)
//!    is then a pure pointer walk that never has to filter a combined table.
//! 2. **Accepting states carry a [`FinalLabel`]** — the pattern name plus its
//!    `declaration_index`. The index is what subset construction uses to break
//!    ties when a determinized state is accepting for more than one definition
//!    ("first declaration wins"; see [`docs/project/decisions.md`] ADR-003).
//!
//! [`docs/project/decisions.md`]: ../../../../../docs/project/decisions.md

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

/// Provenance tag attached to every accepting state of the unioned NFA.
///
/// `name` is the regular-definition name the accepting state belongs to;
/// `declaration_index` is that definition's position in the source file
/// (0-based, in declaration order). The index is the tie-breaker for
/// overlapping languages: when subset construction lands in a state that is
/// final for several definitions, the smallest `declaration_index` wins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinalLabel {
    /// Pattern name, e.g. `"id"` or `"num"`.
    pub name: String,
    /// 0-based position of the owning definition in the source file.
    pub declaration_index: usize,
}

/// A nondeterministic finite automaton over `char`, with ε-transitions.
///
/// States are integers in `0..states`. Unlike [`crate::Dfa`], a
/// `(state, symbol)` pair may map to **several** target states, and states
/// may additionally be linked by ε-edges that consume no input.
///
/// # Invariants
///
/// - `start < states`.
/// - Every state id mentioned in `transitions`, `epsilon`, or `finals`
///   (as a key or in a value set) is `< states`.
/// - The fresh union start state has no incoming edges (guaranteed by
///   [`crate::nfa::construct::epsilon_union`], not enforced here).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nfa {
    /// Total number of states. Valid state ids are `0..states`.
    states: usize,
    /// Initial state. Always satisfies `start < states`.
    start: usize,
    /// Symbol-driven transition relation `δ ⊆ (Q × Σ) × Q`, stored as a
    /// multimap. Absent keys denote "no move on that symbol".
    transitions: HashMap<(usize, char), BTreeSet<usize>>,
    /// ε-adjacency, kept separate from `transitions` so ε-closure is a
    /// dedicated pointer walk. Absent keys denote "no ε-edge out".
    epsilon: HashMap<usize, BTreeSet<usize>>,
    /// Accepting states and their provenance. States without an entry are
    /// non-accepting.
    finals: HashMap<usize, FinalLabel>,
}

impl Nfa {
    /// Construct an [`Nfa`] from its parts. Crate-internal — external callers
    /// obtain an `Nfa` from [`crate::nfa::construct::epsilon_union`].
    ///
    /// # Panics
    ///
    /// Debug-asserts the type-level invariants. Release builds trust the
    /// caller.
    pub(crate) fn new(
        states: usize,
        start: usize,
        transitions: HashMap<(usize, char), BTreeSet<usize>>,
        epsilon: HashMap<usize, BTreeSet<usize>>,
        finals: HashMap<usize, FinalLabel>,
    ) -> Self {
        debug_assert!(
            start < states,
            "start state {start} out of range 0..{states}"
        );
        debug_assert!(
            transitions
                .iter()
                .all(|(&(src, _), dsts)| src < states && dsts.iter().all(|&d| d < states)),
            "transitions reference an out-of-range state",
        );
        debug_assert!(
            epsilon
                .iter()
                .all(|(&src, dsts)| src < states && dsts.iter().all(|&d| d < states)),
            "epsilon edges reference an out-of-range state",
        );
        debug_assert!(
            finals.keys().all(|&s| s < states),
            "finals reference an out-of-range state",
        );
        Self {
            states,
            start,
            transitions,
            epsilon,
            finals,
        }
    }

    /// Number of states. Valid state ids are `0..self.state_count()`.
    pub fn state_count(&self) -> usize {
        self.states
    }

    /// Initial state id.
    pub fn start(&self) -> usize {
        self.start
    }

    /// Target states reachable from `state` on `symbol` (a single
    /// `a`-transition, no ε). Empty if there is no such move.
    ///
    /// # Example
    ///
    /// ```
    /// use lex_automata_core::{Node, dfa_from_regex, epsilon_union};
    ///
    /// let nfa = epsilon_union(vec![("a".into(), dfa_from_regex(&Node::Literal('a')))]);
    /// // The fresh start has only an ε-edge, no symbol move.
    /// assert!(nfa.moves(nfa.start(), 'a').is_empty());
    /// ```
    pub fn moves(&self, state: usize, symbol: char) -> BTreeSet<usize> {
        self.transitions
            .get(&(state, symbol))
            .cloned()
            .unwrap_or_default()
    }

    /// States reachable from `state` by a single ε-edge (not the closure).
    /// Empty if `state` has no ε-edge out.
    pub fn epsilon_moves(&self, state: usize) -> BTreeSet<usize> {
        self.epsilon.get(&state).cloned().unwrap_or_default()
    }

    /// The provenance label of `state`, or `None` if `state` is not
    /// accepting.
    pub fn final_label(&self, state: usize) -> Option<&FinalLabel> {
        self.finals.get(&state)
    }

    /// Borrow the full accepting-state map.
    pub fn finals(&self) -> &HashMap<usize, FinalLabel> {
        &self.finals
    }

    /// The input alphabet: every `char` that drives at least one transition,
    /// sorted and deduplicated.
    pub fn alphabet(&self) -> BTreeSet<char> {
        self.transitions.keys().map(|&(_, c)| c).collect()
    }
}

/// Renders the NFA as a deterministic ASCII dump. Used by the CLI's
/// `build --keep-intermediate` to write the pre-determinization NFA for
/// inspection and debugging.
///
/// Layout (states in numeric order; ε-edges and symbol edges each in sorted
/// order):
///
/// ```text
/// states: <N>
/// start: <S>
/// finals:
///   <state> -> <pattern> (#<declaration_index>)
/// transitions:
///   <state> [(start)]:
///     & -> {a, b, ...}        (ε-edges, only when present)
///     '<c>' -> {x, y, ...}
/// ```
impl fmt::Display for Nfa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "states: {}", self.states)?;
        writeln!(f, "start: {}", self.start)?;

        writeln!(f, "finals:")?;
        let mut final_states: Vec<(&usize, &FinalLabel)> = self.finals.iter().collect();
        final_states.sort_by_key(|(s, _)| **s);
        for (state, label) in final_states {
            writeln!(
                f,
                "  {state} -> {} (#{})",
                label.name, label.declaration_index
            )?;
        }

        writeln!(f, "transitions:")?;
        // Group symbol-driven edges by source state for stable output.
        let mut grouped: BTreeMap<usize, BTreeMap<char, BTreeSet<usize>>> = BTreeMap::new();
        for (&(src, ch), dsts) in &self.transitions {
            grouped.entry(src).or_default().insert(ch, dsts.clone());
        }

        for state in 0..self.states {
            let tag = if state == self.start { " (start)" } else { "" };
            writeln!(f, "  {state}{tag}:")?;
            if let Some(eps) = self.epsilon.get(&state)
                && !eps.is_empty()
            {
                writeln!(f, "    & -> {}", render_set(eps))?;
            }
            if let Some(edges) = grouped.get(&state) {
                for (ch, dsts) in edges {
                    writeln!(f, "    {ch:?} -> {}", render_set(dsts))?;
                }
            }
        }

        Ok(())
    }
}

fn render_set(set: &BTreeSet<usize>) -> String {
    let items: Vec<String> = set.iter().map(usize::to_string).collect();
    format!("{{{}}}", items.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nfa() -> Nfa {
        // q0 -ε-> 1; 1 -'a'-> 2; 2 final (pattern "p", idx 0).
        let transitions = HashMap::from([((1, 'a'), BTreeSet::from([2]))]);
        let epsilon = HashMap::from([(0, BTreeSet::from([1]))]);
        let finals = HashMap::from([(
            2,
            FinalLabel {
                name: "p".into(),
                declaration_index: 0,
            },
        )]);
        Nfa::new(3, 0, transitions, epsilon, finals)
    }

    #[test]
    fn accessors_round_trip() {
        let n = nfa();
        assert_eq!(n.state_count(), 3);
        assert_eq!(n.start(), 0);
        assert_eq!(n.epsilon_moves(0), BTreeSet::from([1]));
        assert!(n.epsilon_moves(1).is_empty());
        assert_eq!(n.moves(1, 'a'), BTreeSet::from([2]));
        assert!(n.moves(1, 'b').is_empty());
        assert_eq!(n.final_label(2).unwrap().name, "p");
        assert!(n.final_label(1).is_none());
        assert_eq!(n.alphabet(), BTreeSet::from(['a']));
    }

    #[test]
    fn display_dumps_epsilon_and_symbol_edges() {
        let dump = nfa().to_string();
        let expected = "\
states: 3
start: 0
finals:
  2 -> p (#0)
transitions:
  0 (start):
    & -> {1}
  1:
    'a' -> {2}
  2:
";
        assert_eq!(dump, expected);
    }

    #[test]
    #[should_panic(expected = "start state")]
    fn new_panics_on_start_out_of_range() {
        Nfa::new(2, 5, HashMap::new(), HashMap::new(), HashMap::new());
    }

    #[test]
    #[should_panic(expected = "transitions")]
    fn new_panics_on_transition_out_of_range() {
        let transitions = HashMap::from([((0, 'a'), BTreeSet::from([9]))]);
        Nfa::new(2, 0, transitions, HashMap::new(), HashMap::new());
    }

    #[test]
    #[should_panic(expected = "epsilon")]
    fn new_panics_on_epsilon_out_of_range() {
        let epsilon = HashMap::from([(0, BTreeSet::from([9]))]);
        Nfa::new(2, 0, HashMap::new(), epsilon, HashMap::new());
    }
}
