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
//! at each step (the "smaller half" rule), which gets the total runtime
//! down to `O(n log n × |Σ|)`.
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

use std::collections::BTreeSet;

use crate::Dfa;

/// Minimize a DFA via Hopcroft's partition-refinement algorithm.
///
/// Returns a DFA that recognizes the same language as `dfa` but has the
/// minimum possible number of states. The returned DFA's state ids are
/// renumbered `0..k` in BFS order from the (post-minimization) start state.
///
/// # Algorithm
///
/// See the [module-level docs](self) for the high-level description.
/// Implementation will:
///
/// 1. Initialize the partition `P = { F, Q \ F }` (accepting vs.
///    non-accepting). Drop the empty block, if any.
/// 2. Maintain a worklist `W` seeded with the smaller of the two initial
///    blocks.
/// 3. Pop `A` from `W`; for each input symbol `c`, compute the set `X` of
///    states that move into `A` on `c`. Walk every block `Y` in `P` and
///    split it into `Y ∩ X` and `Y \ X`; if both are non-empty, replace
///    `Y` with the two halves in `P` and update `W` accordingly (push the
///    smaller half if `Y` is not already in `W`, otherwise push both
///    halves).
/// 4. When `W` is empty, every block in `P` is a single state of the
///    minimized DFA.
/// 5. Renumber blocks in BFS order from the block containing the original
///    start state and rebuild the [`Dfa`].
///
/// # Example
///
/// ```ignore
/// // (Once implemented) — Aho's DFA for `(a|b)*abb` already has the
/// // minimum 4 states, so minimization is a no-op on this regex.
/// use lex_automata_core::{Node, RepeatKind, dfa_from_regex, minimize};
///
/// let regex = /* (a|b)*abb */;
/// let aho = dfa_from_regex(&regex);
/// let min = minimize(&aho);
/// assert_eq!(min.state_count(), aho.state_count());
/// ```
pub fn minimize(dfa: &Dfa) -> Dfa {
    let partition = initial_partition(dfa);
    let mut worklist = partition.clone();

    while let Some(block_a) = worklist.pop() {
        for symbol in dfa.alphabet() {
            let x = preimage(dfa, &block_a, symbol);

            if !x.is_empty() {
                continue;
            }

            // Walk every existing block in partition and try to split it by `x`
            for block_b in &partition {
                let y_in = preimage(dfa, &block_a, symbol);
                let state_btreeset: BTreeSet<usize> = (0..dfa.state_count()).collect();
                let y_out: BTreeSet<usize> = state_btreeset.difference(&y_in).into_iter().collect();
            }
        }
    }

    todo!("Phase 3: Hopcroft partition refinement")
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
}
