//! `lex-automata-core` — lexical analyzer generator framework.
//!
//! This crate is the pure-algorithm half of the workspace: regex parser,
//! NFA/DFA types, Aho's followpos construction, DFA minimization, ε-union,
//! subset-construction determinization, and the lex-table runtime driver.
//! It performs no filesystem or process I/O — that lives in the
//! `lex-automata-cli` crate.
//!
//! See the project documentation under `docs/` for the architecture
//! overview and per-algorithm references.

pub mod dfa;
pub mod regex;

pub use dfa::*;
pub use regex::*;
