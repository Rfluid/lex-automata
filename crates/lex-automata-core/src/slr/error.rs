//! Errors raised while constructing the SLR parse table (part 2).
//!
//! A grammar that is not SLR(1) produces a *conflict*: a table cell that
//! would receive two different actions. The cell is identified by its state
//! and the lookahead terminal; the two competing actions are reported so the
//! user can see which productions collide. See
//! [`docs/wiki/10-slr-parsing.md`] and ADR-011.
//!
//! [`docs/wiki/10-slr-parsing.md`]: ../../../../../docs/wiki/10-slr-parsing.md

use thiserror::Error;

/// The kind of conflict found at a table cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConflictKind {
    /// A state both shifts and reduces on the same terminal.
    ShiftReduce {
        /// The production index the reduce action would use.
        reduce_production: usize,
    },
    /// A state can reduce by two different productions on the same terminal.
    ReduceReduce {
        /// The production index already recorded for this cell.
        existing_production: usize,
        /// The production index that collided with it.
        incoming_production: usize,
    },
}

/// The grammar is not SLR(1): table construction hit a conflict.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{kind} in state {state} on lookahead `{lookahead}` — grammar is not SLR(1)")]
pub struct ConflictError {
    /// The LR(0) state whose cell received conflicting actions.
    pub state: usize,
    /// The lookahead terminal whose column conflicted.
    pub lookahead: String,
    /// What kind of conflict it is.
    pub kind: ConflictKind,
}

impl std::fmt::Display for ConflictKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConflictKind::ShiftReduce { reduce_production } => {
                write!(
                    f,
                    "shift/reduce conflict (reduce by production {reduce_production})"
                )
            }
            ConflictKind::ReduceReduce {
                existing_production,
                incoming_production,
            } => write!(
                f,
                "reduce/reduce conflict (productions {existing_production} and {incoming_production})"
            ),
        }
    }
}
