//! Determinization of the unioned NFA via subset construction.
//!
//! This is the determinization stage of the pipeline (Dragon Book §3.7.1; see
//! [`docs/architecture/algorithms/determinization.md`]). It takes the
//! ε-union [`Nfa`] and produces a single [`Dfa`] together with a
//! map from each accepting DFA state to the **one** pattern name that wins
//! there.
//!
//! # Subset construction
//!
//! Each DFA state is a *set* of NFA states (an "ε-closed subset"). Starting
//! from `ε-closure({q0})`, we repeatedly compute, for each input symbol `a`,
//! the set `ε-closure(move(T, a))`; every fresh subset becomes a new DFA
//! state. The classic three helpers:
//!
//! - `ε-closure(s)` — all NFA states reachable from `s` by ε-edges, `s`
//!   included. Memoised per NFA state in [`EpsilonClosures`] (it never
//!   changes, so it is computed once and reused).
//! - `ε-closure(T)` — the union of `ε-closure(s)` over `s ∈ T`.
//! - `move(T, a)` — NFA states reachable from any `s ∈ T` by a single
//!   `a`-edge.
//!
//! New states are numbered in **BFS order** from the start subset over the
//! sorted alphabet, which makes the output canonical: state `0` is always the
//! start.
//!
//! # Final states and tie-breaking
//!
//! A DFA state is accepting iff its subset contains at least one accepting
//! NFA state. When it contains accepting states from several definitions, the
//! winner is the one with the **smallest `declaration_index`** ("first
//! declaration wins"; [`docs/project/decisions.md`] ADR-003). The choice is
//! made here, once, so the runtime lexer never reasons about precedence.
//!
//! [`docs/architecture/algorithms/determinization.md`]: ../../../../../docs/architecture/algorithms/determinization.md
//! [`docs/project/decisions.md`]: ../../../../../docs/project/decisions.md

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::Dfa;
use crate::nfa::nfa::Nfa;

/// A determinized DFA paired with its final-state pattern labels.
///
/// `dfa` is the deterministic automaton; `labels` maps each accepting state
/// id to the winning pattern name (the one with the smallest declaration
/// index). The key set of `labels` is exactly `dfa.accepting()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabeledDfa {
    /// The determinized automaton.
    pub dfa: Dfa,
    /// Accepting-state id → winning pattern name.
    pub labels: BTreeMap<usize, String>,
}

/// Determinize an ε-NFA into a [`LabeledDfa`] via subset construction.
///
/// The returned DFA recognizes the same language as `nfa`; each accepting
/// state is labelled with the pattern name that wins there (smallest
/// declaration index). State `0` is the start; remaining states are numbered
/// in BFS order, so the output is canonical.
///
/// Like every DFA in this crate the result is **partial**: a missing
/// `(state, symbol)` entry denotes the implicit reject-sink (see
/// [`Dfa::transition`]).
///
/// # Example
///
/// ```
/// use lex_automata_core::{Node, dfa_from_regex, epsilon_union, determinize};
///
/// // Union of two single-char DFAs, then determinize.
/// let a = dfa_from_regex(&Node::Literal('a'));
/// let b = dfa_from_regex(&Node::Literal('b'));
/// let nfa = epsilon_union(vec![("a".into(), a), ("b".into(), b)]);
/// let out = determinize(&nfa);
///
/// assert_eq!(out.dfa.start(), 0);
/// // 'a' lands in a state labelled "a", 'b' in one labelled "b".
/// let sa = out.dfa.transition(out.dfa.start(), 'a').unwrap();
/// let sb = out.dfa.transition(out.dfa.start(), 'b').unwrap();
/// assert_eq!(out.labels[&sa], "a");
/// assert_eq!(out.labels[&sb], "b");
/// ```
pub fn determinize(nfa: &Nfa) -> LabeledDfa {
    let alphabet: Vec<char> = nfa.alphabet().into_iter().collect();
    let mut closures = EpsilonClosures::new();

    // DFA state 0 = ε-closure({start}).
    let start_subset = closures.of_set(nfa, &BTreeSet::from([nfa.start()]));
    let mut index: BTreeMap<BTreeSet<usize>, usize> = BTreeMap::new();
    index.insert(start_subset.clone(), 0);
    let mut subsets: Vec<BTreeSet<usize>> = vec![start_subset];
    let mut transitions: HashMap<(usize, char), usize> = HashMap::new();

    // BFS over subsets via a head pointer; new subsets are pushed and visited
    // in discovery order, which canonicalizes the state numbering.
    let mut head = 0;
    while head < subsets.len() {
        let source_id = head;
        let source = subsets[head].clone();
        head += 1;

        for &symbol in &alphabet {
            let mut moved = BTreeSet::new();
            for &state in &source {
                moved.extend(nfa.moves(state, symbol));
            }
            if moved.is_empty() {
                continue;
            }
            let target = closures.of_set(nfa, &moved);
            let target_id = match index.get(&target) {
                Some(&id) => id,
                None => {
                    let id = subsets.len();
                    index.insert(target.clone(), id);
                    subsets.push(target);
                    id
                }
            };
            transitions.insert((source_id, symbol), target_id);
        }
    }

    // Acceptance + tie-broken labels: a subset is accepting iff it contains
    // any final NFA state; the winner is the smallest declaration index.
    let mut accepting: BTreeSet<usize> = BTreeSet::new();
    let mut labels: BTreeMap<usize, String> = BTreeMap::new();
    for (id, subset) in subsets.iter().enumerate() {
        if let Some(winner) = subset
            .iter()
            .filter_map(|&s| nfa.final_label(s))
            .min_by_key(|label| label.declaration_index)
        {
            accepting.insert(id);
            labels.insert(id, winner.name.clone());
        }
    }

    let dfa = Dfa::new(subsets.len(), 0, accepting, transitions);
    LabeledDfa { dfa, labels }
}

/// Per-NFA-state ε-closure cache.
///
/// `ε-closure(s)` never changes for a fixed NFA, so we compute each one at
/// most once (via a cycle-safe worklist) and reuse it. `of_set` folds the
/// per-state closures into the closure of a whole subset.
struct EpsilonClosures {
    cache: HashMap<usize, BTreeSet<usize>>,
}

impl EpsilonClosures {
    fn new() -> Self {
        Self {
            cache: HashMap::new(),
        }
    }

    /// ε-closure of a single state, memoised. Cycle-safe: the visited-set
    /// guard means ε-cycles terminate.
    fn of_state(&mut self, nfa: &Nfa, state: usize) -> &BTreeSet<usize> {
        self.cache.entry(state).or_insert_with(|| {
            let mut set = BTreeSet::from([state]);
            let mut stack = vec![state];
            while let Some(current) = stack.pop() {
                for next in nfa.epsilon_moves(current) {
                    if set.insert(next) {
                        stack.push(next);
                    }
                }
            }
            set
        })
    }

    /// ε-closure of a set: the union of the per-state closures.
    fn of_set(&mut self, nfa: &Nfa, set: &BTreeSet<usize>) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        for &state in set {
            out.extend(self.of_state(nfa, state).iter().copied());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Node, RepeatKind, dfa_from_regex, epsilon_union, minimize};

    fn lit(c: char) -> Node {
        Node::Literal(c)
    }
    fn concat(a: Node, b: Node) -> Node {
        Node::Concat(Box::new(a), Box::new(b))
    }
    fn alt(a: Node, b: Node) -> Node {
        Node::Alternation(Box::new(a), Box::new(b))
    }
    fn star(n: Node) -> Node {
        Node::Repeat(RepeatKind::ZeroOrMore, Box::new(n))
    }
    fn plus(n: Node) -> Node {
        Node::Repeat(RepeatKind::OneOrMore, Box::new(n))
    }
    fn min_dfa(regex: &Node) -> Dfa {
        minimize(&dfa_from_regex(regex))
    }

    /// Walk the determinized DFA from the start; missing edge = reject-sink.
    fn accepts(dfa: &Dfa, input: &str) -> bool {
        let mut state = dfa.start();
        for c in input.chars() {
            match dfa.transition(state, c) {
                Some(next) => state = next,
                None => return false,
            }
        }
        dfa.is_accepting(state)
    }

    /// The pattern that `input` tokenizes to (the label of the state reached),
    /// or `None` if `input` is not accepted.
    fn pattern_of(out: &LabeledDfa, input: &str) -> Option<String> {
        let mut state = out.dfa.start();
        for c in input.chars() {
            state = out.dfa.transition(state, c)?;
        }
        out.labels.get(&state).cloned()
    }

    #[test]
    fn start_state_is_zero_and_labels_match_accepting() {
        let nfa = epsilon_union(vec![("a".into(), min_dfa(&lit('a')))]);
        let out = determinize(&nfa);
        assert_eq!(out.dfa.start(), 0);
        // labels' key set == accepting set.
        let label_states: BTreeSet<usize> = out.labels.keys().copied().collect();
        assert_eq!(&label_states, out.dfa.accepting());
    }

    #[test]
    fn determinizes_union_to_disjoint_labels() {
        // id = letters, num = digits → disjoint first chars, two labels.
        let id = min_dfa(&concat(
            lit('x'),
            star(alt(lit('x'), lit('y'))), // tiny stand-in alphabet
        ));
        let num = min_dfa(&concat(lit('1'), star(lit('0'))));
        let nfa = epsilon_union(vec![("id".into(), id), ("num".into(), num)]);
        let out = determinize(&nfa);

        assert_eq!(pattern_of(&out, "x").as_deref(), Some("id"));
        assert_eq!(pattern_of(&out, "xy").as_deref(), Some("id"));
        assert_eq!(pattern_of(&out, "1").as_deref(), Some("num"));
        assert_eq!(pattern_of(&out, "100").as_deref(), Some("num"));
        assert_eq!(pattern_of(&out, "z"), None);
    }

    #[test]
    fn language_is_preserved_under_determinization() {
        // Union of a* and b; check membership on a spread of probe strings.
        let nfa = epsilon_union(vec![
            ("astar".into(), min_dfa(&star(lit('a')))),
            ("b".into(), min_dfa(&lit('b'))),
        ]);
        let out = determinize(&nfa);
        for (w, want) in [
            ("", true),
            ("a", true),
            ("aaa", true),
            ("b", true),
            ("ab", false),
            ("ba", false),
            ("bb", false),
        ] {
            assert_eq!(accepts(&out.dfa, w), want, "mismatch on {w:?}");
        }
    }

    #[test]
    fn overlapping_definitions_resolve_to_first_declared() {
        // Two definitions whose languages coincide: a?(a|b)+ and b?(a|b)+ both
        // accept {a,b}+. With first-wins, every accepted string is labelled
        // "er1".
        let er1 = min_dfa(&concat(
            Node::Repeat(RepeatKind::Optional, Box::new(lit('a'))),
            plus(alt(lit('a'), lit('b'))),
        ));
        let er2 = min_dfa(&concat(
            Node::Repeat(RepeatKind::Optional, Box::new(lit('b'))),
            plus(alt(lit('a'), lit('b'))),
        ));
        let nfa = epsilon_union(vec![("er1".into(), er1), ("er2".into(), er2)]);
        let out = determinize(&nfa);

        for w in ["aa", "bbbba", "ababab", "bbbbb", "ab", "ba"] {
            assert_eq!(
                pattern_of(&out, w).as_deref(),
                Some("er1"),
                "every accepted string should be er1, got mismatch on {w:?}",
            );
        }
    }

    #[test]
    fn declaration_order_decides_the_winner() {
        // Swap the declaration order of two identical-language definitions:
        // now the *other* one wins.
        let mk = || min_dfa(&plus(alt(lit('a'), lit('b'))));
        let out_first = determinize(&epsilon_union(vec![
            ("first".into(), mk()),
            ("second".into(), mk()),
        ]));
        let out_second = determinize(&epsilon_union(vec![
            ("second".into(), mk()),
            ("first".into(), mk()),
        ]));
        assert_eq!(pattern_of(&out_first, "ab").as_deref(), Some("first"));
        assert_eq!(pattern_of(&out_second, "ab").as_deref(), Some("second"));
    }

    #[test]
    fn determinize_then_walk_matches_dragon_book_language() {
        // A single definition (a|b)*abb routed through union+determinize must
        // still accept exactly L((a|b)*abb).
        let ast = concat(
            star(alt(lit('a'), lit('b'))),
            concat(lit('a'), concat(lit('b'), lit('b'))),
        );
        let nfa = epsilon_union(vec![("w".into(), min_dfa(&ast))]);
        let out = determinize(&nfa);
        assert!(accepts(&out.dfa, "abb"));
        assert!(accepts(&out.dfa, "aabb"));
        assert!(accepts(&out.dfa, "babb"));
        assert!(accepts(&out.dfa, "ababb"));
        assert!(!accepts(&out.dfa, "ab"));
        assert!(!accepts(&out.dfa, "abba"));
    }

    // ---- property tests: determinization preserves the language ----

    use proptest::prelude::*;

    fn arb_regex() -> impl Strategy<Value = Node> {
        let leaf = prop_oneof![
            Just(Node::Epsilon),
            prop::char::range('a', 'c').prop_map(Node::Literal),
        ];
        leaf.prop_recursive(4, 32, 3, |inner| {
            prop_oneof![
                (inner.clone(), inner.clone())
                    .prop_map(|(a, b)| Node::Concat(Box::new(a), Box::new(b))),
                (inner.clone(), inner.clone())
                    .prop_map(|(a, b)| Node::Alternation(Box::new(a), Box::new(b))),
                inner
                    .clone()
                    .prop_map(|a| Node::Repeat(RepeatKind::ZeroOrMore, Box::new(a))),
                inner.prop_map(|a| Node::Repeat(RepeatKind::OneOrMore, Box::new(a))),
            ]
        })
    }

    proptest! {
        /// `L(determinize(union([r]))) == L(minimize(dfa_from_regex(r)))` for a
        /// single definition: routing one regex through the union+subset path
        /// must not change its language.
        #[test]
        fn prop_single_definition_language_preserved(regex in arb_regex(), input in "[abc]{0,8}") {
            let reference = min_dfa(&regex);
            let nfa = epsilon_union(vec![("p".into(), reference.clone())]);
            let out = determinize(&nfa);
            prop_assert_eq!(accepts(&reference, &input), accepts(&out.dfa, &input));
        }

        /// The determinized union accepts a string iff at least one part does.
        #[test]
        fn prop_union_membership(r1 in arb_regex(), r2 in arb_regex(), input in "[abc]{0,8}") {
            let d1 = min_dfa(&r1);
            let d2 = min_dfa(&r2);
            let nfa = epsilon_union(vec![("a".into(), d1.clone()), ("b".into(), d2.clone())]);
            let out = determinize(&nfa);
            let want = accepts(&d1, &input) || accepts(&d2, &input);
            prop_assert_eq!(want, accepts(&out.dfa, &input));
        }
    }
}
