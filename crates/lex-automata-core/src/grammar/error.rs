//! Errors raised while parsing a context-free grammar file (part 2).
//!
//! `Display` formats positional errors as `line: message`, matching the
//! `path:line: message` convention documented in
//! [`docs/reference/grammar-format.md`]. The grammar file is line-oriented
//! (one production per line), so a line number is enough — there is no column
//! tracking as in the regex front-end. The CLI prepends the source path.
//!
//! [`docs/reference/grammar-format.md`]: ../../../../../docs/reference/grammar-format.md

use thiserror::Error;

/// An error in a grammar definitions file.
#[derive(Debug, Error, PartialEq, Eq, Clone)]
pub enum GrammarError {
    /// A non-blank, non-comment line had no `::=` separating the head from
    /// the body.
    #[error("{line}: missing `::=` in production")]
    MissingSeparator { line: usize },

    /// The left-hand side of a production was empty (e.g. `::= a b`).
    #[error("{line}: empty left-hand side; expected a non-terminal before `::=`")]
    EmptyHead { line: usize },

    /// An alternative had no symbols and was not the ε-marker `&`.
    #[error("{line}: empty production body (use `&` for the empty string ε)")]
    EmptyBody { line: usize },

    /// `$` appeared as a grammar symbol; it is reserved for the synthetic
    /// end-of-input marker.
    #[error("{line}: `$` is reserved as the end-of-input marker")]
    ReservedEndMarker { line: usize },

    /// The file contained no productions at all.
    #[error("grammar has no productions")]
    NoProductions,
}
