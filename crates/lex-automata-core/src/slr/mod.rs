//! SLR(1) parser generator (part 2) — the syntactic-analysis half of the
//! framework.
//!
//! The pipeline mirrors part 1's lexer generator: a **design interface** that
//! compiles a context-free [`Grammar`](crate::grammar::Grammar) into a
//! serializable [`SlrTable`], and an **execution interface** ([`parse`]) that
//! runs the table over a token stream.
//!
//! ```text
//! grammar ─▶ First/Follow ─▶ LR(0) items ─▶ SLR table ─▶ parse-table file
//!   (a)          (a)         (b)+(c)           (e)
//!                                   tokens ──▶ LR driver ──▶ accept / reductions / error
//!                                                 (d)
//! ```
//!
//! - [`first_follow`] — FIRST, FOLLOW, nullability (Aho §4.4.2, item a).
//! - [`items`] — LR(0) items, closure, GOTO, canonical collection
//!   (figs 4.32/4.33, items b+c).
//! - [`table`] — SLR table construction (alg 4.38, item e).
//! - [`driver`] — the LR parsing loop (alg 4.44, item d).
//! - [`symbols`] — the symbol table and token→terminal resolution (the
//!   part-2 assignment change).
//! - [`viz`] — ASCII / Graphviz DOT renderers for the automaton and table.

pub mod driver;
pub mod error;
pub mod first_follow;
pub mod items;
pub mod symbols;
pub mod table;
pub mod viz;

pub use driver::{ParseOutcome, parse};
pub use error::{ConflictError, ConflictKind};
pub use first_follow::FirstFollow;
pub use items::{Item, Lr0Automaton, closure, goto};
pub use symbols::{RESERVED_CATEGORY, SymbolEntry, SymbolTable, resolve_terminal};
pub use table::{Action, PARSE_TABLE_VERSION, SlrTable};
