use thiserror::Error;

use crate::regex::tokenizer::token::TokenKind;

/// Errors produced by the recursive-descent regex parser.
///
/// Every positional variant carries the 1-based `(line, column)` of the
/// offending token. The `Display` impl formats diagnostics as
/// `line:column: message`, matching the convention established by
/// [`crate::regex::tokenizer::error::TokenError`].
///
/// `TokenKind` payloads are rendered with `Debug` so [`TokenKind::Literal`]
/// — which has no `Display` representation under `strum(disabled)` — can
/// still appear in error messages without panicking.
#[derive(Debug, Error, PartialEq, Eq, Clone)]
pub enum ParserError {
    /// Opening `(` with no matching `)`. Position points at the unmatched
    /// opener.
    #[error("{line}:{column}: unbalanced `(`")]
    UnbalancedParen { line: usize, column: usize },

    /// Opening `[` with no matching `]`. Position points at the unmatched
    /// opener.
    #[error("{line}:{column}: unbalanced `[`")]
    UnbalancedBracket { line: usize, column: usize },

    /// A postfix operator (`*`, `+`, `?`) appeared with no operand to its
    /// left.
    #[error("{line}:{column}: dangling operator {op:?}")]
    DanglingOperator {
        op: TokenKind,
        line: usize,
        column: usize,
    },

    /// `()` — a parenthesised group with nothing inside.
    #[error("{line}:{column}: empty group `()`")]
    EmptyGroup { line: usize, column: usize },

    /// `[]` — a character class with nothing inside.
    #[error("{line}:{column}: empty character class `[]`")]
    EmptyCharClass { line: usize, column: usize },

    /// A character range whose lower bound exceeds the upper bound, e.g.
    /// `[z-a]`.
    #[error("{line}:{column}: invalid character range `{lo}-{hi}`")]
    InvalidRange {
        lo: char,
        hi: char,
        line: usize,
        column: usize,
    },

    /// A token appeared where the grammar did not allow it.
    #[error("{line}:{column}: unexpected token {found:?}")]
    UnexpectedToken {
        found: TokenKind,
        line: usize,
        column: usize,
    },

    /// The token stream ended while the parser still expected more input
    /// (mid-expression, mid-group, mid-class).
    #[error("end of input while parsing regex")]
    UnexpectedEndOfInput,
}
