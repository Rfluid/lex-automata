//! DFA minimization via Hopcroft's partition-refinement algorithm.
//!
//! The DFA produced by Aho's construction ([`super::aho::dfa_from_regex`])
//! is deterministic but **not** minimal: it can contain pairs of states
//! that are indistinguishable from any input — meaning, for every suffix
//! string `w`, both states either accept `w` or both reject it. Minimization
//! collapses each such equivalence class into a single state, producing the
//! smallest DFA that recognizes the same language.
//!
//! # Algorithm overview (Hopcroft)
//!
//! Hopcroft's algorithm is **partition refinement**:
//!
//! 1. Start with the coarsest possible partition of states into two blocks:
//!    *accepting* and *non-accepting*. (Two states in different blocks are
//!    already distinguishable on the empty suffix.)
//! 2. Repeatedly refine the partition: pick a block `A` and an input symbol
//!    `c`, and split every other block `B` into the states that transition
//!    *into* `A` on `c` and those that don't. If those two halves of `B`
//!    are both non-empty, `B` is no longer indistinguishable — replace it
//!    with the two halves.
//! 3. Stop when no refinement is possible. Each remaining block becomes a
//!    state in the minimized DFA.
//!
//! Hopcroft's clever bit is choosing *which* block to use as the splitter
//! at each step (the "smaller half" rule), which on a **complete** DFA gets
//! the total runtime down to `O(n log n × |Σ|)`.
//!
//! Our DFAs are *partial*: a missing `(state, symbol)` entry is an implicit
//! move to a non-accepting sink (see [`Dfa::transition`]). On a partial DFA
//! the smaller-half shortcut is **unsound** — splitting a block by `A` is no
//! longer the complement of splitting it by `Q \ A`, because the states that
//! fall through to the sink belong to neither preimage. We therefore run the
//! plain worklist refinement: seed the worklist with *both* initial blocks
//! and, whenever a block splits, push *both* halves. That keeps every block
//! eligible as a splitter, which is what guarantees correctness here. The
//! cost is `O(n² × |Σ|)` in the worst case, which is irrelevant for the
//! handful of states these lexer DFAs carry. (The textbook alternative is to
//! complete the DFA with an explicit sink, run smaller-half Hopcroft, then
//! strip the sink back out; we keep the partial representation instead.)
//!
//! # Cross-validation
//!
//! A simpler Moore-style refinement (split by signature each round until
//! the partition stops changing) lives in tests under a `cfg(test)` flag.
//! Property tests assert that `minimize_moore(dfa) ≡ minimize(dfa)` for
//! generated regexes, and that `minimize(minimize(dfa)) == minimize(dfa)`
//! (idempotency).
//!
//! # Phase 3 deliverable
//!
//! See [`docs/project/roadmap.md`](../../../../../docs/project/roadmap.md)
//! Phase 3. Exit criterion: minimized DFAs for the `statement/main.md`
//! examples have the expected (minimum) state counts.

use std::collections::{BTreeSet, HashMap};

use crate::Dfa;

/// Minimize a DFA via Hopcroft's partition-refinement algorithm.
///
/// Returns a DFA that recognizes the same language as `dfa` but has the
/// minimum possible number of states. The returned DFA's state ids are
/// renumbered `0..k` in BFS order from the (post-minimization) start state,
/// so the output is canonical: two DFAs for the same language minimize to
/// byte-identical [`Dfa`] values.
///
/// # Algorithm
///
/// See the [module-level docs](self) for the high-level description and the
/// note on why we skip the smaller-half optimization on partial DFAs.
///
/// 1. Initialize the partition `P = { F, Q \ F }` (accepting vs.
///    non-accepting) via [`initial_partition`], which drops the empty block.
/// 2. Seed a worklist `W` with *every* block of `P`.
/// 3. Pop `A` from `W`; for each input symbol `c`, compute the splitter
///    `X = preimage(A, c)` — the states that move into `A` on `c`. Walk
///    every block `Y` in `P` and split it into `Y ∩ X` and `Y \ X`; if both
///    halves are non-empty, replace `Y` with the two halves in `P` and push
///    *both* halves onto `W` (removing the now-stale `Y` if it was queued).
/// 4. When `W` is empty, `P` is the coarsest partition that respects
///    acceptance and is stable under `δ` — i.e. the Myhill–Nerode classes.
/// 5. Renumber blocks in BFS order from the block containing the original
///    start state and rebuild the [`Dfa`] (see [`rebuild`]). Blocks that are
///    unreachable from the start are dropped.
///
/// # Example
///
/// ```
/// use lex_automata_core::{Node, RepeatKind, dfa_from_regex, minimize};
///
/// // `a*` is already minimal: one accepting state with a self-loop on 'a'.
/// let star_a = Node::Repeat(RepeatKind::ZeroOrMore, Box::new(Node::Literal('a')));
/// let min = minimize(&dfa_from_regex(&star_a));
/// assert_eq!(min.state_count(), 1);
/// assert!(min.is_accepting(min.start()));
/// assert_eq!(min.transition(min.start(), 'a'), Some(min.start()));
/// ```
pub fn minimize(dfa: &Dfa) -> Dfa {
    rebuild(dfa, refine(dfa))
}

/// Run Hopcroft's worklist partition refinement to its fixed point and
/// return the resulting blocks (the Myhill–Nerode equivalence classes).
///
/// See [`minimize`] for the step-by-step description. The returned blocks
/// partition `0..dfa.state_count()`; ordering is unspecified (callers
/// canonicalize via [`rebuild`]).
fn refine(dfa: &Dfa) -> Vec<BTreeSet<usize>> {
    let alphabet: Vec<char> = dfa.alphabet().into_iter().collect();
    let mut partition = initial_partition(dfa);
    // Seed the worklist with every initial block. We deliberately keep *all*
    // blocks (not just the smaller half) — see the module docs for why the
    // smaller-half shortcut is unsound on partial DFAs.
    let mut worklist = partition.clone();

    while let Some(splitter) = worklist.pop() {
        for &symbol in &alphabet {
            let x = preimage(dfa, &splitter, symbol);
            if x.is_empty() {
                // Nothing moves into `splitter` on `symbol`; no block can be
                // cut by this (splitter, symbol) pair.
                continue;
            }

            let mut refined: Vec<BTreeSet<usize>> = Vec::with_capacity(partition.len() + 1);
            for block in partition.drain(..) {
                let inside: BTreeSet<usize> = block.intersection(&x).copied().collect();
                if inside.is_empty() || inside.len() == block.len() {
                    // `block` lies wholly inside or wholly outside `x`: no split.
                    refined.push(block);
                    continue;
                }
                let outside: BTreeSet<usize> = block.difference(&x).copied().collect();

                // Drop the now-stale `block` from the worklist if present, then
                // queue both halves so each stays eligible as a future splitter.
                if let Some(i) = worklist.iter().position(|w| *w == block) {
                    worklist.swap_remove(i);
                }
                worklist.push(inside.clone());
                worklist.push(outside.clone());
                refined.push(inside);
                refined.push(outside);
            }
            partition = refined;
        }
    }

    partition
}

/// Renumber the blocks of a stable `partition` in BFS order from the block
/// containing the original start state, and rebuild a [`Dfa`] over them.
///
/// `partition` must be **stable** under `δ` (the output of [`refine`]): every
/// state in a block agrees, for each symbol, on whether the transition is
/// defined and — if so — which block it lands in. Rebuilding therefore reads
/// the transitions of any one representative per block.
///
/// Blocks unreachable from the start block are dropped, which doubles as
/// dead/unreachable-state elimination for hand-built inputs (Aho's
/// construction never emits unreachable states). The BFS walks symbols in
/// sorted order, making the renumbering — and hence the whole [`Dfa`] —
/// canonical.
fn rebuild(dfa: &Dfa, partition: Vec<BTreeSet<usize>>) -> Dfa {
    // old state id -> index of its block in `partition`.
    let mut block_of = vec![0usize; dfa.state_count()];
    for (i, block) in partition.iter().enumerate() {
        for &state in block {
            block_of[state] = i;
        }
    }

    let alphabet: Vec<char> = dfa.alphabet().into_iter().collect();
    let rep = |block: usize| *partition[block].iter().next().expect("no empty blocks");

    // BFS over the block graph from the start block, assigning new ids in
    // discovery order. `order[new_id]` is the original block index.
    let mut new_id: HashMap<usize, usize> = HashMap::new();
    let mut order: Vec<usize> = Vec::new();
    let start_block = block_of[dfa.start()];
    new_id.insert(start_block, 0);
    order.push(start_block);
    let mut head = 0;
    while head < order.len() {
        let block = order[head];
        head += 1;
        for &symbol in &alphabet {
            if let Some(dst) = dfa.transition(rep(block), symbol) {
                let target = block_of[dst];
                if let std::collections::hash_map::Entry::Vacant(slot) = new_id.entry(target) {
                    slot.insert(order.len());
                    order.push(target);
                }
            }
        }
    }

    // Materialize transitions and accepting set over the renumbered states.
    let mut transitions: HashMap<(usize, char), usize> = HashMap::new();
    let mut accepting: BTreeSet<usize> = BTreeSet::new();
    for (id, &block) in order.iter().enumerate() {
        if dfa.is_accepting(rep(block)) {
            accepting.insert(id);
        }
        for &symbol in &alphabet {
            if let Some(dst) = dfa.transition(rep(block), symbol) {
                transitions.insert((id, symbol), new_id[&block_of[dst]]);
            }
        }
    }

    Dfa::new(order.len(), 0, accepting, transitions)
}

/// Preimage of `block` under `symbol`: the set of states `q` such that
/// `δ(q, symbol) ∈ block`.
///
/// In English: "which states land in `block` when they read `symbol`?".
/// This is the splitter that drives every refinement step in Hopcroft —
/// given a target block `A` and a symbol `c`, the states *inside* any
/// existing block `Y` that map into `A` on `c` are distinguishable from
/// those that don't, and `Y` must be split accordingly.
///
/// Runs in `O(|Q|)` per call: walks every state, asks the [`Dfa`]'s
/// transition function whether it lands inside `block`. States with no
/// outgoing edge on `symbol` (the implicit-sink convention; see
/// [`Dfa::transition`]) are excluded.
///
/// # Example
///
/// For a DFA with `(0, 'a') → 1` and `(2, 'a') → 1`,
/// `preimage(dfa, &{1}, 'a')` returns `{0, 2}`. Both source states land in
/// block `{1}` on input `'a'`.
fn preimage(dfa: &Dfa, block: &BTreeSet<usize>, symbol: char) -> BTreeSet<usize> {
    (0..dfa.state_count())
        .filter(|&q| {
            dfa.transition(q, symbol)
                .is_some_and(|dst| block.contains(&dst))
        })
        .collect()
}

/// Seed Hopcroft's partition refinement with the coarsest justifiable
/// partition: accepting vs. non-accepting states.
///
/// Returns up to two blocks `[F, Q \ F]`, with the accepting block first
/// (matches the Dragon Book's `{F, Q\F}` convention). Empty blocks must be
/// filtered out — see the "Edge cases" section below.
///
/// # Why this partition?
///
/// Accepting and non-accepting states are obviously distinguishable on the
/// empty suffix `ε`: an accepting state accepts `ε`, a non-accepting one
/// rejects it. So we can never put an accepting state and a non-accepting
/// state in the same equivalence class. That makes `{F, Q\F}` the
/// **coarsest** partition we can already justify — every subsequent
/// refinement only subdivides further.
///
/// # Edge cases
///
/// - **All states accept** (`F = Q`): non-accepting is empty. Return
///   `[Q]`.
/// - **No state accepts** (`F = ∅`): accepting is empty. Return `[Q]`.
/// - **Mixed**: return `[F, Q\F]` (both non-empty by construction).
///
/// Empty blocks are dropped because an empty block in the partition would
/// inflate the worklist with a useless splitter and create a phantom
/// state in the rebuilt DFA.
fn initial_partition(dfa: &Dfa) -> Vec<BTreeSet<usize>> {
    let accepting = dfa.accepting().clone();
    let not_accepting = BTreeSet::from_iter(0..dfa.states())
        .difference(&accepting)
        .cloned()
        .collect::<BTreeSet<_>>();
    vec![accepting, not_accepting]
        .into_iter()
        .filter(|b| !b.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn dfa(states: usize, accepting: &[usize], edges: &[((usize, char), usize)]) -> Dfa {
        Dfa::new(
            states,
            0,
            accepting.iter().copied().collect(),
            edges
                .iter()
                .copied()
                .collect::<HashMap<(usize, char), usize>>(),
        )
    }

    /// Does `dfa` accept `input`? Walks the (partial) transition function
    /// from the start state; a missing edge is the implicit reject-sink.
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

    /// Cross-validation oracle: a textbook Moore minimization.
    ///
    /// Refines the partition by *signature* — `(current class, the class of
    /// `δ(q, c)` for each symbol `c`, with the sink as a distinct sentinel)` —
    /// until the class count stops growing, then rebuilds through the very
    /// same [`rebuild`] used by [`minimize`]. Because both compute the unique
    /// coarsest stable partition and canonicalize identically, a correct
    /// `minimize` must return a [`Dfa`] *equal* to `minimize_moore`.
    fn minimize_moore(dfa: &Dfa) -> Dfa {
        use std::collections::BTreeMap;

        let n = dfa.state_count();
        let alphabet: Vec<char> = dfa.alphabet().into_iter().collect();

        // Seed by acceptance so the first refinement already distinguishes
        // accepting from non-accepting states.
        let mut class: Vec<usize> = (0..n).map(|q| usize::from(dfa.is_accepting(q))).collect();
        let mut class_count = class.iter().collect::<BTreeSet<_>>().len();

        loop {
            // Signature folds the current class with the class each symbol
            // leads to (None = implicit sink, distinct from every real class).
            let mut by_sig: BTreeMap<(usize, Vec<Option<usize>>), usize> = BTreeMap::new();
            let mut next = Vec::with_capacity(n);
            for q in 0..n {
                let sig = (
                    class[q],
                    alphabet
                        .iter()
                        .map(|&c| dfa.transition(q, c).map(|d| class[d]))
                        .collect::<Vec<_>>(),
                );
                let id = by_sig.len();
                next.push(*by_sig.entry(sig).or_insert(id));
            }
            // Refinement only ever splits, so a stable count means a fixed point.
            if by_sig.len() == class_count {
                break;
            }
            class_count = by_sig.len();
            class = next;
        }

        let mut blocks: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for (q, &c) in class.iter().enumerate() {
            blocks.entry(c).or_default().insert(q);
        }
        rebuild(dfa, blocks.into_values().collect())
    }

    // ----------------------------------------------------------------
    // preimage
    // ----------------------------------------------------------------

    #[test]
    fn preimage_single_predecessor() {
        // (0, 'a') -> 1. preimage({1}, 'a') = {0}.
        let dfa = dfa(2, &[1], &[((0, 'a'), 1)]);
        assert_eq!(
            preimage(&dfa, &BTreeSet::from([1]), 'a'),
            BTreeSet::from([0])
        );
    }

    #[test]
    fn preimage_multiple_predecessors() {
        // (0, 'a') -> 2 and (1, 'a') -> 2. preimage({2}, 'a') = {0, 1}.
        let dfa = dfa(3, &[2], &[((0, 'a'), 2), ((1, 'a'), 2)]);
        assert_eq!(
            preimage(&dfa, &BTreeSet::from([2]), 'a'),
            BTreeSet::from([0, 1]),
        );
    }

    #[test]
    fn preimage_block_with_multiple_targets_collects_all_sources() {
        // (0, 'a') -> 1 and (2, 'a') -> 3. preimage({1, 3}, 'a') = {0, 2}.
        let dfa = dfa(4, &[1, 3], &[((0, 'a'), 1), ((2, 'a'), 3)]);
        assert_eq!(
            preimage(&dfa, &BTreeSet::from([1, 3]), 'a'),
            BTreeSet::from([0, 2]),
        );
    }

    #[test]
    fn preimage_for_symbol_with_no_transitions_is_empty() {
        // Only 'a' edges exist; asking about 'b' gives nothing.
        let dfa = dfa(2, &[1], &[((0, 'a'), 1)]);
        assert_eq!(preimage(&dfa, &BTreeSet::from([1]), 'b'), BTreeSet::new());
    }

    #[test]
    fn preimage_of_empty_block_is_empty() {
        // No destination can be in an empty block, so no source qualifies.
        let dfa = dfa(2, &[1], &[((0, 'a'), 1)]);
        assert_eq!(preimage(&dfa, &BTreeSet::new(), 'a'), BTreeSet::new());
    }

    // ----------------------------------------------------------------
    // initial_partition
    // ----------------------------------------------------------------

    #[test]
    fn initial_partition_splits_accepting_and_non_accepting() {
        // F = {1, 3} in a 4-state DFA → two blocks, accepting first.
        let d = dfa(4, &[1, 3], &[]);
        assert_eq!(
            initial_partition(&d),
            vec![BTreeSet::from([1, 3]), BTreeSet::from([0, 2])],
        );
    }

    #[test]
    fn initial_partition_drops_empty_accepting_block_when_no_state_accepts() {
        // F = ∅ → single block containing every state.
        let d = dfa(3, &[], &[]);
        assert_eq!(initial_partition(&d), vec![BTreeSet::from([0, 1, 2])]);
    }

    #[test]
    fn initial_partition_drops_empty_non_accepting_block_when_all_states_accept() {
        // F = Q → single block, no non-accepting half to add.
        let d = dfa(2, &[0, 1], &[]);
        assert_eq!(initial_partition(&d), vec![BTreeSet::from([0, 1])]);
    }

    // ----------------------------------------------------------------
    // minimize
    // ----------------------------------------------------------------

    use crate::{Node, RepeatKind, dfa_from_regex};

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

    #[test]
    fn minimize_collapses_two_equivalent_states() {
        // States 1 and 2 are indistinguishable: both accept and both have no
        // outgoing edges (every suffix beyond ε falls to the reject-sink), so
        // L(1) = L(2) = {ε}. They must collapse into one.
        //   0 -a-> 1 (accept), 0 -b-> 2 (accept)
        let d = dfa(3, &[1, 2], &[((0, 'a'), 1), ((0, 'b'), 2)]);
        let min = minimize(&d);
        assert_eq!(min.state_count(), 2);
        // 'a' and 'b' from the (renumbered) start now land in the same state.
        assert_eq!(
            min.transition(min.start(), 'a'),
            min.transition(min.start(), 'b')
        );
        // Language is preserved across a spread of probe strings.
        for w in ["", "a", "b", "aa", "bb", "ab", "ba", "aaa", "bbb"] {
            assert_eq!(accepts(&d, w), accepts(&min, w), "mismatch on {w:?}");
        }
    }

    #[test]
    fn minimize_is_noop_on_already_minimal_dragon_book_dfa() {
        // (a|b)*abb — Aho already yields the minimum 4 states (Dragon Book
        // §3.9.5), so minimization can only renumber, not shrink.
        let ast = concat(
            star(alt(lit('a'), lit('b'))),
            concat(lit('a'), concat(lit('b'), lit('b'))),
        );
        let aho = dfa_from_regex(&ast);
        let min = minimize(&aho);
        assert_eq!(min.state_count(), 4);
        assert_eq!(min.state_count(), aho.state_count());
    }

    #[test]
    fn minimize_keeps_single_state_for_kleene_star() {
        // a* is one accepting state with a self-loop; nothing to collapse.
        let min = minimize(&dfa_from_regex(&star(lit('a'))));
        assert_eq!(min.state_count(), 1);
        assert!(min.is_accepting(min.start()));
        assert_eq!(min.transition(min.start(), 'a'), Some(min.start()));
    }

    #[test]
    fn minimize_renumbers_in_bfs_order_from_start() {
        // Build ab with the states deliberately mislabeled so the start is
        // state 2; minimize must renumber the start to 0 in BFS order.
        //   2 -a-> 0 -b-> 1 (accept)
        let d = Dfa::new(
            3,
            2,
            BTreeSet::from([1]),
            HashMap::from([((2, 'a'), 0), ((0, 'b'), 1)]),
        );
        let min = minimize(&d);
        assert_eq!(min.start(), 0);
        assert_eq!(min.state_count(), 3);
        assert_eq!(min.transition(0, 'a'), Some(1));
        assert_eq!(min.transition(1, 'b'), Some(2));
        assert!(min.is_accepting(2));
    }

    #[test]
    fn minimize_drops_unreachable_states() {
        // State 2 is unreachable from the start; it must vanish.
        let d = dfa(3, &[1], &[((0, 'a'), 1), ((2, 'a'), 1)]);
        let min = minimize(&d);
        assert_eq!(min.state_count(), 2);
    }

    #[test]
    fn minimize_matches_moore_oracle_on_dragon_book() {
        let ast = concat(
            star(alt(lit('a'), lit('b'))),
            concat(lit('a'), concat(lit('b'), lit('b'))),
        );
        let aho = dfa_from_regex(&ast);
        assert_eq!(minimize(&aho), minimize_moore(&aho));
    }

    #[test]
    fn minimize_is_idempotent_on_dragon_book() {
        let ast = concat(
            star(alt(lit('a'), lit('b'))),
            concat(lit('a'), concat(lit('b'), lit('b'))),
        );
        let once = minimize(&dfa_from_regex(&ast));
        assert_eq!(minimize(&once), once);
    }

    // ----------------------------------------------------------------
    // property tests (proptest)
    // ----------------------------------------------------------------

    use proptest::prelude::*;

    /// Random regexes over a tiny `{a, b, c}` alphabet, depth ≤ 5.
    fn arb_regex() -> impl Strategy<Value = Node> {
        let leaf = prop_oneof![
            Just(Node::Epsilon),
            prop::char::range('a', 'c').prop_map(Node::Literal),
        ];
        leaf.prop_recursive(5, 48, 3, |inner| {
            prop_oneof![
                (inner.clone(), inner.clone())
                    .prop_map(|(a, b)| Node::Concat(Box::new(a), Box::new(b))),
                (inner.clone(), inner.clone())
                    .prop_map(|(a, b)| Node::Alternation(Box::new(a), Box::new(b))),
                inner
                    .clone()
                    .prop_map(|a| Node::Repeat(RepeatKind::ZeroOrMore, Box::new(a))),
                inner
                    .clone()
                    .prop_map(|a| Node::Repeat(RepeatKind::OneOrMore, Box::new(a))),
                inner.prop_map(|a| Node::Repeat(RepeatKind::Optional, Box::new(a))),
            ]
        })
    }

    proptest! {
        /// Hopcroft and the Moore oracle agree byte-for-byte: same coarsest
        /// partition, same canonical renumbering.
        #[test]
        fn prop_minimize_matches_moore(regex in arb_regex()) {
            let dfa = dfa_from_regex(&regex);
            prop_assert_eq!(minimize(&dfa), minimize_moore(&dfa));
        }

        /// Minimization preserves the recognized language.
        #[test]
        fn prop_minimize_preserves_language(regex in arb_regex(), input in "[abc]{0,8}") {
            let dfa = dfa_from_regex(&regex);
            let min = minimize(&dfa);
            prop_assert_eq!(accepts(&dfa, &input), accepts(&min, &input));
        }

        /// Minimizing a minimal DFA is a no-op (canonical fixed point).
        #[test]
        fn prop_minimize_idempotent(regex in arb_regex()) {
            let once = minimize(&dfa_from_regex(&regex));
            prop_assert_eq!(minimize(&once), once);
        }

        /// A minimal DFA never has more states than the DFA it came from.
        #[test]
        fn prop_minimize_never_grows(regex in arb_regex()) {
            let dfa = dfa_from_regex(&regex);
            prop_assert!(minimize(&dfa).state_count() <= dfa.state_count());
        }
    }
}
