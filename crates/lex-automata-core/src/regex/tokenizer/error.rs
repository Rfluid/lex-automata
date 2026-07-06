use thiserror::Error;

/// Errors produced by the regex tokenizer.
///
/// Every variant carries the 1-based `(line, column)` of the offending
/// source position. The `Display` impl formats diagnostics as
/// `line:column: message`, matching the convention documented on
/// [`crate::regex::token::Token`].
#[derive(Debug, Error, PartialEq, Eq, Clone)]
pub enum TokenError {
    /// A backslash appeared at the end of input with no character to
    /// escape. `line`/`column` point at the dangling backslash.
    #[error("{line}:{column}: trailing `\\` with no character to escape")]
    TrailingBackslash { line: usize, column: usize },
}
