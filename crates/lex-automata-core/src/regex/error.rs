use thiserror::Error;

use crate::regex::{parser::error::ParserError, tokenizer::error::TokenError};

/// Top-level error for the regex front-end (tokenizer + parser).
///
/// Wraps either a [`TokenError`] or a [`ParserError`], tagging it with
/// the source path of the regex-defs file being parsed. The `Display`
/// impl formats as `path:line:column: message`, matching the convention
/// in `docs/reference/input-format.md`.
///
/// The inner errors already render themselves as `line:column: message`
/// (or just `message` when no position is available, e.g.
/// [`ParserError::UnexpectedEndOfInput`]); this outer impl only prepends
/// `path:`.
///
/// # Example
///
/// ```
/// use lex_automata_core::regex::{RegexError, TokenError};
///
/// let err = RegexError::Token {
///     path: "examples/id-num.regex".to_string(),
///     source: TokenError::TrailingBackslash { line: 3, column: 12 },
/// };
/// assert_eq!(
///     err.to_string(),
///     "examples/id-num.regex:3:12: trailing `\\` with no character to escape",
/// );
/// ```
#[derive(Debug, Error, PartialEq, Eq, Clone)]
pub enum RegexError {
    /// A [`TokenError`] tagged with the source path.
    #[error("{path}:{source}")]
    Token {
        path: String,
        #[source]
        source: TokenError,
    },

    /// A [`ParserError`] tagged with the source path.
    #[error("{path}:{source}")]
    Parser {
        path: String,
        #[source]
        source: ParserError,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regex::TokenKind;

    #[test]
    fn token_error_displays_with_path_line_column() {
        let err = RegexError::Token {
            path: "id.regex".to_string(),
            source: TokenError::TrailingBackslash { line: 1, column: 5 },
        };
        assert_eq!(
            err.to_string(),
            "id.regex:1:5: trailing `\\` with no character to escape",
        );
    }

    #[test]
    fn positional_parser_error_displays_with_path_line_column() {
        let err = RegexError::Parser {
            path: "id.regex".to_string(),
            source: ParserError::UnexpectedToken {
                found: TokenKind::Star,
                line: 2,
                column: 7,
            },
        };
        assert_eq!(err.to_string(), "id.regex:2:7: unexpected token Star");
    }

    #[test]
    fn positionless_parser_error_displays_with_just_path() {
        // ParserError::UnexpectedEndOfInput carries no position, so the
        // composite is `path:message` rather than `path:line:column:msg`.
        let err = RegexError::Parser {
            path: "id.regex".to_string(),
            source: ParserError::UnexpectedEndOfInput,
        };
        assert_eq!(
            err.to_string(),
            "id.regex:end of input while parsing regex",
        );
    }

    #[test]
    fn error_chain_preserves_inner_source() {
        use std::error::Error;
        let inner = TokenError::TrailingBackslash { line: 1, column: 1 };
        let err = RegexError::Token {
            path: "x".to_string(),
            source: inner.clone(),
        };
        let downcast = err
            .source()
            .and_then(|s| s.downcast_ref::<TokenError>());
        assert_eq!(downcast, Some(&inner));
    }
}
