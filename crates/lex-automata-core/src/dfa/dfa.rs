//! In-memory representation of a deterministic finite automaton.
//!
//! The [`Dfa`] type is the canonical output of the regex front-end and the
//! input to every subsequent stage of the pipeline (minimization, ε-union,
//! subset-construction determinization, and the lex-table runtime driver).
//! Construction lives in [`crate::dfa::construct`]; this module only owns the
//! data shape.

use std::collections::{BTreeSet, HashMap};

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
