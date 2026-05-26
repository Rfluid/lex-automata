/// Errors produced by the regex tokenizer.
#[derive(Debug, PartialEq, Eq)]
pub enum TokenError {
    /// The input could not be matched against any `TokenKind` operator.
    /// Carries the offending lexeme.
    InvalidToken(String),
    /// Source ended where the tokenizer expected more input — most often a
    /// trailing `\` with nothing to escape.
    UnexpectedEndOfInput,
    /// A character was encountered that has no tokenization rule.
    UnexpectedCharacter(char),
}
