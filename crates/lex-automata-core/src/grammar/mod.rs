//! Context-free grammar front-end (part 2).
//!
//! - [`grammar`] owns the [`Grammar`], [`Production`], and [`Symbol`] types
//!   and the augmentation `S' → S`.
//! - [`parser`] owns [`parse_grammar`], the parser for the `::=` grammar file
//!   format (see [`docs/reference/grammar-format.md`]).
//! - [`error`] owns [`GrammarError`].
//!
//! This is the syntactic-analysis analogue of the [`crate::regex`] front-end:
//! it turns grammar source text into the in-memory value the SLR construction
//! ([`crate::slr`]) consumes.
//!
//! [`docs/reference/grammar-format.md`]: ../../../../docs/reference/grammar-format.md

pub mod error;
#[allow(clippy::module_inception)]
pub mod grammar;
pub mod parser;

pub use error::GrammarError;
pub use grammar::{END_MARKER, Grammar, Production, Symbol};
pub use parser::parse_grammar;
