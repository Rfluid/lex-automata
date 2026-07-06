use thiserror::Error;

use crate::regex::{parser::error::ParserError, tokenizer::error::TokenError};

/// Top-level error for the regex front-end.
///
/// Aggregates errors from three layers: [`TokenError`] from the tokenizer,
/// [`ParserError`] from the recursive-descent parser, and the file-level
/// variants raised by [`crate::regex::parse_definitions`]
/// (`MissingColon`, `DuplicateName`, `InvalidName`).
///
/// `Display` formats positional errors as `line:column: message`, matching
/// the convention in `docs/reference/input-format.md`. Errors without a
/// position (e.g. [`ParserError::UnexpectedEndOfInput`]) render as a bare
/// message. The CLI is responsible for prepending the source path when
/// rendering — this crate performs no I/O and does not know the path.
///
/// # Example
///
/// ```
/// use lex_automata_core::regex::{RegexError, TokenError};
///
/// let err = RegexError::Token {
///     source: TokenError::TrailingBackslash { line: 3, column: 12 },
/// };
/// assert_eq!(
///     err.to_string(),
///     "3:12: trailing `\\` with no character to escape",
/// );
/// ```
#[derive(Debug, Error, PartialEq, Eq, Clone)]
pub enum RegexError {
    /// A [`TokenError`] from the regex tokenizer.
    #[error("{source}")]
    Token {
        #[source]
        source: TokenError,
    },

    /// A [`ParserError`] from the recursive-descent regex parser.
    #[error("{source}")]
    Parser {
        #[source]
        source: ParserError,
    },

    /// A definition line had no `:` separating the name from the regex.
    /// `(line, column)` points at where the `:` was expected — typically
    /// the first non-whitespace character after the name, or end of line
    /// if the name ran to the line break.
    #[error("{line}:{column}: expected `:` after definition name")]
    MissingColon { line: usize, column: usize },

    /// Two definitions share the same name. `(line, column)` points at
    /// the duplicate; `first_line` records where the original declaration
    /// appeared so the user can diff the two.
    #[error(
        "{line}:{column}: duplicate definition name `{name}` (first declared at line {first_line})"
    )]
    DuplicateName {
        name: String,
        line: usize,
        column: usize,
        first_line: usize,
    },

    /// A definition name did not match the grammar
    /// `letter { letter | digit | "_" | "-" }`. `(line, column)` points
    /// at the start of the offending name.
    #[error(
        "{line}:{column}: invalid name `{name}`: must start with a letter and contain only letters, digits, `_`, or `-`"
    )]
    InvalidName {
        name: String,
        line: usize,
        column: usize,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regex::TokenKind;

    #[test]
    fn token_error_displays_with_line_column() {
        let err = RegexError::Token {
            source: TokenError::TrailingBackslash { line: 1, column: 5 },
        };
        assert_eq!(
            err.to_string(),
            "1:5: trailing `\\` with no character to escape",
        );
    }

    #[test]
    fn positional_parser_error_displays_with_line_column() {
        let err = RegexError::Parser {
            source: ParserError::UnexpectedToken {
                found: TokenKind::Star,
                line: 2,
                column: 7,
            },
        };
        assert_eq!(err.to_string(), "2:7: unexpected token Star");
    }

    #[test]
    fn positionless_parser_error_displays() {
        // UnexpectedEndOfInput carries no position, so the rendered form
        // is a bare message with no `line:column:` prefix.
        let err = RegexError::Parser {
            source: ParserError::UnexpectedEndOfInput,
        };
        assert_eq!(err.to_string(), "end of input while parsing regex");
    }

    #[test]
    fn missing_colon_displays() {
        let err = RegexError::MissingColon {
            line: 4,
            column: 10,
        };
        assert_eq!(err.to_string(), "4:10: expected `:` after definition name");
    }

    #[test]
    fn duplicate_name_displays() {
        let err = RegexError::DuplicateName {
            name: "id".to_string(),
            line: 7,
            column: 1,
            first_line: 3,
        };
        assert_eq!(
            err.to_string(),
            "7:1: duplicate definition name `id` (first declared at line 3)",
        );
    }

    #[test]
    fn invalid_name_displays() {
        let err = RegexError::InvalidName {
            name: "1foo".to_string(),
            line: 2,
            column: 1,
        };
        assert_eq!(
            err.to_string(),
            "2:1: invalid name `1foo`: must start with a letter and contain only letters, digits, `_`, or `-`",
        );
    }

    #[test]
    fn error_chain_preserves_inner_token_error() {
        use std::error::Error;
        let inner = TokenError::TrailingBackslash { line: 1, column: 1 };
        let err = RegexError::Token {
            source: inner.clone(),
        };
        let downcast = err.source().and_then(|s| s.downcast_ref::<TokenError>());
        assert_eq!(downcast, Some(&inner));
    }

    #[test]
    fn error_chain_preserves_inner_parser_error() {
        use std::error::Error;
        let inner = ParserError::UnexpectedEndOfInput;
        let err = RegexError::Parser {
            source: inner.clone(),
        };
        let downcast = err.source().and_then(|s| s.downcast_ref::<ParserError>());
        assert_eq!(downcast, Some(&inner));
    }
}
