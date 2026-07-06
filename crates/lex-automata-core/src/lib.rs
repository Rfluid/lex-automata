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

// The crate deliberately uses the `foo/foo.rs` layout (e.g. `dfa/dfa.rs`
// holds the `Dfa` type, `dfa/mod.rs` wires submodules and re-exports). That
// trips clippy's `module_inception`; the layout is intentional and applied
// uniformly, so we silence the lint crate-wide rather than rename modules.
#![allow(clippy::module_inception)]

pub mod dfa;
pub mod grammar;
pub mod lex;
pub mod nfa;
pub mod regex;
pub mod slr;
pub mod viz;

// Flatten the most-used items to the crate root. We re-export leaf items
// explicitly rather than glob-importing `dfa` and `nfa` wholesale: both
// expose a `construct` submodule, and `pub use dfa::*; pub use nfa::*;`
// would make the bare name `construct` ambiguous at the root.
pub use dfa::construct::{LabeledDfa, determinize, dfa_from_regex, minimize};
pub use dfa::dfa::{Dfa, TransitionArguments};
pub use grammar::{Grammar, GrammarError, Production, Symbol, parse_grammar};
pub use lex::{
    Artifacts, ErrorMode, LexTable, Lexer, Separator, Token, compile_definitions,
    compile_with_artifacts,
};
pub use nfa::construct::epsilon_union;
pub use nfa::nfa::{FinalLabel, Nfa};
pub use regex::*;
pub use slr::{ParseOutcome, SlrTable, SymbolTable, parse as parse_tokens, resolve_terminal};
