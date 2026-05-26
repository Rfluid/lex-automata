use std::{
    iter::Peekable,
    str::{Chars, FromStr},
};

use crate::regex::{
    token::{Token, TokenKind},
    tokenizer::error::TokenError,
};

/// 1-based source position. `line` increments on `'\n'`; `column` resets to
/// `1` at every line break and otherwise advances by one per consumed char.
struct TokenizerState {
    pub line: usize,
    pub column: usize,
}

/// Lexes a regex source string into a stream of [`Token`]s.
///
/// This is the front half of [Phase 1] of the roadmap; the parser consumes
/// what this produces. Each character is either an operator (dispatched
/// through `strum`'s [`FromStr`] impl on [`TokenKind`]) or a literal, with
/// `\<c>` as the escape hatch for embedding metacharacters as literals.
///
/// # Whitespace
///
/// ASCII whitespace (`' '`, `'\t'`, `'\n'`, `'\r'`) between tokens is
/// silently skipped. Newlines also advance the line counter, so tokens on
/// subsequent lines carry the correct `(line, column)`.
///
/// # Escapes
///
/// `\<c>` produces a `Literal(c)` token. A trailing `\` with no following
/// character returns [`TokenError::TrailingBackslash`], with the position
/// pointing at the offending backslash.
///
/// # Example
///
/// ```
/// use lex_automata_core::regex::{Tokenizer, TokenKind};
///
/// let tokens = Tokenizer::new("a|b".to_string()).tokenize().unwrap();
/// assert_eq!(tokens.len(), 3);
/// assert_eq!(tokens[0].kind, TokenKind::Literal('a'));
/// assert_eq!(tokens[1].kind, TokenKind::Pipe);
/// assert_eq!(tokens[2].kind, TokenKind::Literal('b'));
/// ```
///
/// [Phase 1]: ../../../../../docs/project/roadmap.md#phase-1--regex-parser
pub struct Tokenizer {
    state: TokenizerState,
    input: String,
}

impl Tokenizer {
    /// Create a new tokenizer over `input`. State is initialized to
    /// `(line: 1, column: 1)`.
    pub fn new(input: String) -> Self {
        Self {
            state: TokenizerState { line: 1, column: 1 },
            input,
        }
    }

    /// Consume the input and return all tokens in source order.
    ///
    /// State is reset to `(1, 1)` at the start, so calling `tokenize`
    /// twice on the same `Tokenizer` is well-defined.
    ///
    /// # Errors
    ///
    /// Returns [`TokenError::TrailingBackslash`] if the input ends with a
    /// lone backslash.
    pub fn tokenize(&mut self) -> Result<Vec<Token>, TokenError> {
        self.state = TokenizerState { line: 1, column: 1 };
        // `std::mem::take` moves `self.input` out so `iter` borrows the
        // local; otherwise `iter` and `&mut self` borrow checks collide
        // when we call `next_token`. The original input is restored at
        // the end so callers see no observable mutation.
        let input = std::mem::take(&mut self.input);
        let mut iter = input.chars().peekable();
        let mut tokens = Vec::new();

        while iter.peek().is_some() {
            if iter.peek().is_some_and(|c| c.is_ascii_whitespace()) {
                self.advance(&mut iter);
                continue;
            }
            tokens.push(self.next_token(&mut iter)?);
        }

        self.input = input;
        Ok(tokens)
    }

    fn next_token(&mut self, iter: &mut Peekable<Chars>) -> Result<Token, TokenError> {
        let (line, column) = (self.state.line, self.state.column);

        // Invariant: `tokenize` only calls `next_token` after peeking a
        // character, so the iterator always has at least one left.
        let c = self
            .advance(iter)
            .expect("next_token invoked with no remaining input");

        if c == '\\' {
            let Some(literal) = self.advance(iter) else {
                return Err(TokenError::TrailingBackslash { line, column });
            };
            return Ok(Token {
                kind: TokenKind::Literal(literal),
                line,
                column,
            });
        }

        let kind = TokenKind::from_str(&c.to_string()).unwrap_or(TokenKind::Literal(c));
        Ok(Token { kind, line, column })
    }

    fn advance(&mut self, iter: &mut Peekable<Chars>) -> Option<char> {
        let c = iter.next()?;
        if c == '\n' {
            self.state.line += 1;
            self.state.column = 1;
        } else {
            self.state.column += 1;
        }

        Some(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokenize(input: &str) -> Result<Vec<Token>, TokenError> {
        Tokenizer::new(input.to_string()).tokenize()
    }

    fn kinds(input: &str) -> Vec<TokenKind> {
        tokenize(input)
            .unwrap()
            .into_iter()
            .map(|t| t.kind)
            .collect()
    }

    #[test]
    fn empty_input_yields_no_tokens() {
        assert_eq!(tokenize("").unwrap(), vec![]);
    }

    #[test]
    fn single_literal() {
        let tokens = tokenize("a").unwrap();
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].kind, TokenKind::Literal('a'));
        assert_eq!((tokens[0].line, tokens[0].column), (1, 1));
    }

    #[test]
    fn single_operator() {
        let tokens = tokenize("*").unwrap();
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].kind, TokenKind::Star);
        assert_eq!((tokens[0].line, tokens[0].column), (1, 1));
    }

    #[test]
    fn alternation_three_tokens() {
        assert_eq!(
            kinds("a|b"),
            vec![
                TokenKind::Literal('a'),
                TokenKind::Pipe,
                TokenKind::Literal('b'),
            ],
        );
    }

    #[test]
    fn escaped_operator_collapses_to_literal() {
        assert_eq!(kinds("\\*"), vec![TokenKind::Literal('*')]);
        assert_eq!(kinds("\\|"), vec![TokenKind::Literal('|')]);
        assert_eq!(kinds("\\\\"), vec![TokenKind::Literal('\\')]);
    }

    #[test]
    fn ascii_whitespace_is_skipped() {
        assert_eq!(
            kinds("a b"),
            vec![TokenKind::Literal('a'), TokenKind::Literal('b')],
        );
        assert_eq!(
            kinds("a\tb"),
            vec![TokenKind::Literal('a'), TokenKind::Literal('b')],
        );
    }

    #[test]
    fn parenthesised_group_with_plus() {
        assert_eq!(
            kinds("(ab)+"),
            vec![
                TokenKind::LParen,
                TokenKind::Literal('a'),
                TokenKind::Literal('b'),
                TokenKind::RParen,
                TokenKind::Plus,
            ],
        );
    }

    #[test]
    fn trailing_backslash_errors_with_position() {
        assert_eq!(
            tokenize("\\"),
            Err(TokenError::TrailingBackslash { line: 1, column: 1 }),
        );
    }

    #[test]
    fn trailing_backslash_error_carries_post_newline_position() {
        assert_eq!(
            tokenize("a\n  \\"),
            Err(TokenError::TrailingBackslash { line: 2, column: 3 }),
        );
    }

    #[test]
    fn trailing_backslash_error_displays_line_column_message() {
        let err = tokenize("a\\").unwrap_err();
        assert_eq!(
            err.to_string(),
            "1:2: trailing `\\` with no character to escape",
        );
    }

    #[test]
    fn columns_advance_per_consumed_character() {
        let tokens = tokenize("ab").unwrap();
        assert_eq!((tokens[0].line, tokens[0].column), (1, 1));
        assert_eq!((tokens[1].line, tokens[1].column), (1, 2));
    }

    #[test]
    fn newline_advances_line_counter() {
        let tokens = tokenize("a\nb").unwrap();
        assert_eq!(tokens.len(), 2);
        assert_eq!((tokens[0].line, tokens[0].column), (1, 1));
        assert_eq!((tokens[1].line, tokens[1].column), (2, 1));
    }

    #[test]
    fn escape_position_points_at_the_backslash() {
        // For `\*a`, the literal token's lexeme starts at the backslash
        // (column 1), not the star (column 2).
        let tokens = tokenize("\\*a").unwrap();
        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[0].kind, TokenKind::Literal('*'));
        assert_eq!((tokens[0].line, tokens[0].column), (1, 1));
        assert_eq!(tokens[1].kind, TokenKind::Literal('a'));
        assert_eq!((tokens[1].line, tokens[1].column), (1, 3));
    }

    #[test]
    fn tokenize_is_idempotent_across_calls() {
        let mut t = Tokenizer::new("a|b".to_string());
        let first = t.tokenize().unwrap();
        let second = t.tokenize().unwrap();
        assert_eq!(first, second);
    }
}
