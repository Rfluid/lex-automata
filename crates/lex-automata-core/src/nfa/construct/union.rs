//! ε-Union of per-definition DFAs into a single labelled NFA.
//!
//! This is the ε-union stage of the pipeline (see
//! [`docs/architecture/algorithms/union.md`]). Each regular definition has
//! already been compiled to a minimized [`Dfa`] in isolation; this stage
//! welds them together so the next stage (subset construction) can produce a
//! single deterministic lexer table.
//!
//! The construction is the textbook ε-union: introduce one fresh start state
//! `q0` and an ε-edge from `q0` into every input DFA's start state. Because
//! the inputs are deterministic and disjoint after renumbering, the only
//! nondeterminism the result carries is the initial ε-fan-out — exactly what
//! [`crate::dfa::construct::determinize`] resolves.
//!
//! Crucially, every input DFA's accepting states are re-tagged with a
//! [`FinalLabel`] carrying the definition's name **and** its
//! `declaration_index`. That index is what implements "first declaration
//! wins" downstream — this stage deliberately keeps *all* concurrent labels
//! and lets determinization pick the winner, so an intermediate visualizer
//! can still see every match.
//!
//! [`docs/architecture/algorithms/union.md`]: ../../../../../docs/architecture/algorithms/union.md

use std::collections::{BTreeSet, HashMap};

use crate::Dfa;
use crate::nfa::nfa::{FinalLabel, Nfa};

/// Build the ε-union of several named DFAs into a single [`Nfa`].
///
/// `parts` is the list of `(pattern_name, dfa)` pairs **in declaration
/// order**; each pair's index becomes the `declaration_index` of that
/// definition's accepting states. The result has:
///
/// - state `0` as a fresh start with no incoming edges;
/// - an ε-edge from `0` to each input DFA's (renumbered) start state;
/// - every input transition reproduced once under a per-DFA offset;
/// - every input accepting state preserved, tagged with its
///   [`FinalLabel`].
///
/// `L(union) = ⋃ᵢ L(dfaᵢ)` (ignoring labels), and a string reaches a state
/// labelled `(nameᵢ, i)` iff it is accepted by `dfaᵢ`.
///
/// An empty `parts` yields a single-state NFA that accepts nothing.
///
/// # Example
///
/// ```
/// use lex_automata_core::{Node, dfa_from_regex, epsilon_union};
///
/// let a = dfa_from_regex(&Node::Literal('a'));
/// let b = dfa_from_regex(&Node::Literal('b'));
/// let nfa = epsilon_union(vec![("a".into(), a), ("b".into(), b)]);
///
/// // Fresh start fans out to both sub-automata by ε.
/// assert_eq!(nfa.start(), 0);
/// assert_eq!(nfa.epsilon_moves(0).len(), 2);
/// assert_eq!(nfa.alphabet(), [ 'a', 'b' ].into_iter().collect());
/// ```
pub fn epsilon_union(parts: Vec<(String, Dfa)>) -> Nfa {
    // State 0 is the fresh union start. Sub-automaton states are laid out in
    // contiguous blocks starting at id 1.
    let mut next_id = 1usize;
    let mut transitions: HashMap<(usize, char), BTreeSet<usize>> = HashMap::new();
    let mut epsilon: HashMap<usize, BTreeSet<usize>> = HashMap::new();
    let mut finals: HashMap<usize, FinalLabel> = HashMap::new();

    for (index, (name, dfa)) in parts.into_iter().enumerate() {
        let offset = next_id;
        // dfa state `s` becomes nfa state `s + offset`.
        let remap = |s: usize| s + offset;

        for ((src, ch), dst) in dfa.sorted_transitions() {
            transitions
                .entry((remap(src), ch))
                .or_default()
                .insert(remap(dst));
        }

        // ε-edge from the fresh start into this sub-automaton's start.
        epsilon.entry(0).or_default().insert(remap(dfa.start()));

        for &accept in dfa.accepting() {
            finals.insert(
                remap(accept),
                FinalLabel {
                    name: name.clone(),
                    declaration_index: index,
                },
            );
        }

        next_id += dfa.state_count();
    }

    Nfa::new(next_id, 0, transitions, epsilon, finals)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Node, RepeatKind, dfa_from_regex, minimize};

    fn lit(c: char) -> Node {
        Node::Literal(c)
    }
    fn star(n: Node) -> Node {
        Node::Repeat(RepeatKind::ZeroOrMore, Box::new(n))
    }
    fn min_dfa(regex: &Node) -> Dfa {
        minimize(&dfa_from_regex(regex))
    }

    /// Does the NFA accept `input`? A small backtracking walker over
    /// ε-closures — used only to cross-check `epsilon_union` independently of
    /// the determinizer.
    fn accepts(nfa: &Nfa, input: &str) -> bool {
        // ε-closure of a set.
        fn closure(nfa: &Nfa, mut set: BTreeSet<usize>) -> BTreeSet<usize> {
            let mut stack: Vec<usize> = set.iter().copied().collect();
            while let Some(s) = stack.pop() {
                for t in nfa.epsilon_moves(s) {
                    if set.insert(t) {
                        stack.push(t);
                    }
                }
            }
            set
        }

        let mut current = closure(nfa, BTreeSet::from([nfa.start()]));
        for c in input.chars() {
            let mut next = BTreeSet::new();
            for s in &current {
                next.extend(nfa.moves(*s, c));
            }
            current = closure(nfa, next);
            if current.is_empty() {
                return false;
            }
        }
        current.iter().any(|s| nfa.final_label(*s).is_some())
    }

    #[test]
    fn fresh_start_has_one_epsilon_edge_per_part() {
        let nfa = epsilon_union(vec![
            ("a".into(), min_dfa(&lit('a'))),
            ("b".into(), min_dfa(&lit('b'))),
            ("c".into(), min_dfa(&lit('c'))),
        ]);
        assert_eq!(nfa.start(), 0);
        assert_eq!(nfa.epsilon_moves(0).len(), 3);
    }

    #[test]
    fn union_recognizes_union_of_languages() {
        // a*  ∪  b
        let nfa = epsilon_union(vec![
            ("astar".into(), min_dfa(&star(lit('a')))),
            ("b".into(), min_dfa(&lit('b'))),
        ]);
        assert!(accepts(&nfa, "")); // a* accepts ε
        assert!(accepts(&nfa, "aaa"));
        assert!(accepts(&nfa, "b"));
        assert!(!accepts(&nfa, "ab"));
        assert!(!accepts(&nfa, "bb"));
    }

    #[test]
    fn accepting_states_keep_their_pattern_and_index() {
        let nfa = epsilon_union(vec![
            ("id".into(), min_dfa(&lit('x'))),
            ("num".into(), min_dfa(&lit('9'))),
        ]);
        let labels: BTreeSet<(String, usize)> = nfa
            .finals()
            .values()
            .map(|l| (l.name.clone(), l.declaration_index))
            .collect();
        assert_eq!(
            labels,
            BTreeSet::from([("id".into(), 0), ("num".into(), 1)]),
        );
    }

    #[test]
    fn state_blocks_do_not_overlap() {
        // Two 2-state DFAs → union has 1 (start) + 2 + 2 = 5 states, with no
        // id collisions between the blocks.
        let nfa = epsilon_union(vec![
            ("a".into(), min_dfa(&lit('a'))),
            ("b".into(), min_dfa(&lit('b'))),
        ]);
        assert_eq!(nfa.state_count(), 5);
        // The two ε-targets are distinct (different blocks).
        let targets = nfa.epsilon_moves(0);
        assert_eq!(targets.len(), 2);
    }

    #[test]
    fn empty_parts_yields_single_nonaccepting_state() {
        let nfa = epsilon_union(vec![]);
        assert_eq!(nfa.state_count(), 1);
        assert_eq!(nfa.start(), 0);
        assert!(nfa.finals().is_empty());
        assert!(!accepts(&nfa, ""));
    }

    #[test]
    fn both_definitions_nullable_keeps_both_labels_on_epsilon() {
        // a* and b* both accept ε; the union must carry both labels on their
        // respective start states (tie-breaking happens later).
        let nfa = epsilon_union(vec![
            ("first".into(), min_dfa(&star(lit('a')))),
            ("second".into(), min_dfa(&star(lit('b')))),
        ]);
        let names: BTreeSet<&str> = nfa.finals().values().map(|l| l.name.as_str()).collect();
        assert_eq!(names, BTreeSet::from(["first", "second"]));
        assert!(accepts(&nfa, ""));
    }
}
