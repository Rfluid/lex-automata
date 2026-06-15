//! Visualization renderers for the intermediate and final automata.
//!
//! The per-definition
//! DFAs already render to ASCII via [`Dfa`](crate::Dfa)'s `Display`; this
//! module adds the Graphviz DOT renderers ([`dfa_to_dot`], [`table_to_dot`])
//! and the lex-table ASCII transition matrix ([`table_to_ascii`]).

pub mod ascii;
pub mod dot;

pub use ascii::{dfa_to_ascii, table_to_ascii};
pub use dot::{dfa_to_dot, table_to_dot};
