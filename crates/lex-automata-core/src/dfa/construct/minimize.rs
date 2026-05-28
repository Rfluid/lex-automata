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
pub fn minimize(_dfa: &Dfa) -> Dfa {
    todo!("Phase 3: Hopcroft partition refinement")
}
