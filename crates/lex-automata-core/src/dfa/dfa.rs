//! In-memory representation of a deterministic finite automaton.
//!
//! The [`Dfa`] type is the canonical output of the regex front-end and the
//! input to every subsequent stage of the pipeline (minimization, ε-union,
//! subset-construction determinization, and the lex-table runtime driver).
//! Construction lives in [`crate::dfa::construct`]; this module only owns the
//! data shape.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

/// Key of the transition table: `(source state, input symbol)`.
///
/// The transition function `δ: Q × Σ → Q` is stored as a `HashMap` keyed by
/// this tuple. Missing entries denote transitions to an implicit sink state
/// — see [`Dfa::transitions`] for the totality convention.
pub type TransitionArguments = (usize, char);

/// A deterministic finite automaton over `char`.
///
/// States are integers in `0..states`; the indexing is dense by construction
/// so callers can use a state id directly as a `Vec` index. The DFA is the
/// output of Aho's followpos construction (see
/// [`docs/architecture/algorithms/regex-to-dfa.md`](../../../../../docs/architecture/algorithms/regex-to-dfa.md))
/// and is the unit of work for downstream passes like minimization and
/// ε-union.
///
/// # Invariants
///
/// - `start < states`.
/// - Every state id mentioned in `accepting` and in `transitions` (either as
///   a source or a destination) is `< states`.
/// - The DFA is total over its alphabet by convention: any
///   `(state, symbol)` pair absent from `transitions` is interpreted as a
///   move to an implicit sink state, not as undefined behaviour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dfa {
    /// Total number of states. Valid state ids are `0..states`.
    states: usize,
    /// Initial state. Always satisfies `start < states`.
    start: usize,

    /// Set of accepting (final) states. `BTreeSet` so iteration order is
    /// deterministic, which keeps downstream output (and snapshot tests)
    /// stable across runs.
    accepting: BTreeSet<usize>,
    /// Partial transition function `δ(state, symbol) = next_state`.
    /// Absent keys denote moves to an implicit sink (see type-level docs).
    transitions: HashMap<TransitionArguments, usize>,
}

impl Dfa {
    /// Construct a [`Dfa`] from its parts. Crate-internal — external
    /// callers obtain a `Dfa` from one of the construction entry points in
    /// [`crate::dfa::construct`], not by building one by hand.
    ///
    /// # Panics
    ///
    /// Debug-asserts the type-level invariants (`start < states`, every
    /// state id in `accepting` and `transitions` is `< states`). Release
    /// builds trust the caller.
    pub(crate) fn new(
        states: usize,
        start: usize,
        accepting: BTreeSet<usize>,
        transitions: HashMap<TransitionArguments, usize>,
    ) -> Self {
        debug_assert!(
            start < states,
            "start state {start} out of range 0..{states}"
        );
        debug_assert!(
            accepting.iter().all(|&s| s < states),
            "accepting set contains an out-of-range state",
        );
        debug_assert!(
            transitions
                .iter()
                .all(|(&(src, _), &dst)| src < states && dst < states),
            "transitions reference an out-of-range state",
        );
        Self {
            states,
            start,
            accepting,
            transitions,
        }
    }

    /// Number of states. Valid state ids are `0..self.state_count()`.
    ///
    /// # Example
    ///
    /// ```
    /// use lex_automata_core::{Node, dfa_from_regex};
    ///
    /// let dfa = dfa_from_regex(&Node::Literal('a'));
    /// assert!(dfa.state_count() >= 2);
    /// ```
    pub fn state_count(&self) -> usize {
        self.states
    }

    /// Initial state id.
    pub fn start(&self) -> usize {
        self.start
    }

    /// Borrow the set of accepting states.
    pub fn accepting(&self) -> &BTreeSet<usize> {
        &self.accepting
    }

    /// `true` if `state` is an accepting state.
    ///
    /// # Example
    ///
    /// ```
    /// use lex_automata_core::{Node, dfa_from_regex};
    ///
    /// let dfa = dfa_from_regex(&Node::Literal('a'));
    /// // After consuming 'a' from the start state, we should be in an
    /// // accepting state.
    /// let next = dfa.transition(dfa.start(), 'a').unwrap();
    /// assert!(dfa.is_accepting(next));
    /// ```
    pub fn is_accepting(&self, state: usize) -> bool {
        self.accepting.contains(&state)
    }

    /// Look up the transition `δ(state, symbol)`. Returns `None` for any
    /// `(state, symbol)` not present in the table — by convention this
    /// means "move to the implicit sink and reject".
    pub fn transition(&self, state: usize, symbol: char) -> Option<usize> {
        self.transitions.get(&(state, symbol)).copied()
    }

    /// Borrow the raw transition table. Iteration order is **not**
    /// deterministic; use [`Dfa::sorted_transitions`] for a stable view
    /// (e.g. for snapshot tests).
    pub fn transitions(&self) -> &HashMap<TransitionArguments, usize> {
        &self.transitions
    }

    /// Transitions sorted by `(source state, symbol)`. Useful for
    /// deterministic display and snapshot testing.
    pub fn sorted_transitions(&self) -> Vec<((usize, char), usize)> {
        let mut out: Vec<((usize, char), usize)> =
            self.transitions.iter().map(|(&k, &v)| (k, v)).collect();
        out.sort_by_key(|&((s, c), _)| (s, c));
        out
    }

    pub fn alphabet(&self) -> BTreeSet<char> {
        self.transitions.keys().map(|(_, c)| *c).collect()
    }

    pub fn states(&self) -> usize {
        self.states
    }
}

/// Renders the DFA as a deterministic ASCII table, grouped by source state.
/// Used by snapshot tests and the eventual `viz` subcommand.
///
/// Layout:
///
/// ```text
/// states: <N>
/// start: <S>
/// accepting: {a, b, ...}
/// transitions:
///   <state> [(start)|(accept)]:
///     '<c>' -> <next>
///     ...
/// ```
///
/// States are listed in numeric order; transitions for each state are
/// listed in `char` order. Missing `(state, char)` entries are omitted —
/// they denote moves to the implicit sink.
impl fmt::Display for Dfa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "states: {}", self.states)?;
        writeln!(f, "start: {}", self.start)?;
        let accepts: Vec<String> = self.accepting.iter().map(|s| s.to_string()).collect();
        writeln!(f, "accepting: {{{}}}", accepts.join(", "))?;
        writeln!(f, "transitions:")?;

        // Group transitions by source state with deterministic ordering.
        let mut grouped: BTreeMap<usize, BTreeMap<char, usize>> = BTreeMap::new();
        for (&(src, ch), &dst) in &self.transitions {
            grouped.entry(src).or_default().insert(ch, dst);
        }

        for state in 0..self.states {
            let tag = match (state == self.start, self.is_accepting(state)) {
                (true, true) => " (start, accept)",
                (true, false) => " (start)",
                (false, true) => " (accept)",
                (false, false) => "",
            };
            writeln!(f, "  {state}{tag}:")?;
            if let Some(edges) = grouped.get(&state) {
                for (ch, dst) in edges {
                    writeln!(f, "    {ch:?} -> {dst}")?;
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_dfa() -> Dfa {
        // 2-state DFA: 0 -'a'-> 1, 1 -'a'-> 1. Start = 0, accept = {1}.
        let transitions: HashMap<TransitionArguments, usize> =
            HashMap::from([((0, 'a'), 1), ((1, 'a'), 1)]);
        Dfa::new(2, 0, BTreeSet::from([1]), transitions)
    }

    #[test]
    fn accessors_round_trip_constructor_args() {
        let dfa = sample_dfa();
        assert_eq!(dfa.state_count(), 2);
        assert_eq!(dfa.start(), 0);
        assert_eq!(dfa.accepting(), &BTreeSet::from([1]));
        assert!(!dfa.is_accepting(0));
        assert!(dfa.is_accepting(1));
        assert_eq!(dfa.transition(0, 'a'), Some(1));
        assert_eq!(dfa.transition(0, 'b'), None);
    }

    #[test]
    fn sorted_transitions_returns_stable_order() {
        let transitions: HashMap<TransitionArguments, usize> =
            HashMap::from([((1, 'b'), 0), ((0, 'a'), 1), ((1, 'a'), 1), ((0, 'b'), 0)]);
        let dfa = Dfa::new(2, 0, BTreeSet::from([1]), transitions);
        assert_eq!(
            dfa.sorted_transitions(),
            vec![((0, 'a'), 1), ((0, 'b'), 0), ((1, 'a'), 1), ((1, 'b'), 0),],
        );
    }

    #[test]
    fn display_emits_deterministic_grouped_dump() {
        let dfa = sample_dfa();
        let dump = dfa.to_string();
        let expected = "\
states: 2
start: 0
accepting: {1}
transitions:
  0 (start):
    'a' -> 1
  1 (accept):
    'a' -> 1
";
        assert_eq!(dump, expected);
    }

    #[test]
    fn display_marks_combined_start_and_accept_state() {
        // Degenerate DFA: a single state that is both start and accepting,
        // with a self-loop on 'a'. Models the regex `a*`.
        let transitions: HashMap<TransitionArguments, usize> = HashMap::from([((0, 'a'), 0)]);
        let dfa = Dfa::new(1, 0, BTreeSet::from([0]), transitions);
        let dump = dfa.to_string();
        assert!(dump.contains("0 (start, accept):"));
    }

    #[test]
    #[should_panic(expected = "start state")]
    fn new_panics_on_start_out_of_range() {
        Dfa::new(2, 5, BTreeSet::new(), HashMap::new());
    }

    #[test]
    #[should_panic(expected = "accepting set")]
    fn new_panics_on_accepting_out_of_range() {
        Dfa::new(2, 0, BTreeSet::from([7]), HashMap::new());
    }

    #[test]
    #[should_panic(expected = "transitions")]
    fn new_panics_on_transition_out_of_range() {
        let transitions: HashMap<TransitionArguments, usize> = HashMap::from([((0, 'a'), 9)]);
        Dfa::new(2, 0, BTreeSet::new(), transitions);
    }
}
