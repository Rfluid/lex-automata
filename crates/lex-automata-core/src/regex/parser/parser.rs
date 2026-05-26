use crate::regex::{
    Node, ParserError, RepeatKind,
    tokenizer::token::{Token, TokenKind},
};

/// Recursive-descent parser for the regex grammar in
/// [`docs/reference/input-format.md`](../../../../../docs/reference/input-format.md).
///
/// Construct with the tokens emitted by [`crate::regex::Tokenizer`] and
/// call [`Parser::parse`] to consume them and produce a [`Node`] AST.
/// The parser owns the token vector and a 0-based cursor; the cursor
/// advances monotonically as each grammar production consumes input.
pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    /// Create a new parser positioned at the first token.
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0 }
    }

    /// Consume the token stream and return the root AST node.
    ///
    /// # Errors
    ///
    /// Returns a [`ParserError`] for any grammar violation; positions are
    /// 1-based and point at the offending token.
    pub fn parse(&mut self) -> Result<Node, ParserError> {
        self.repetition()
    }

    fn repetition(&mut self) -> Result<Node, ParserError> {
        let node = self.atom()?;

        let Some(next_token) = self.peek() else {
            return Ok(node);
        };

        match next_token.kind {
            TokenKind::Star => {
                self.advance();
                Ok(Node::Repeat(RepeatKind::ZeroOrMore, Box::new(node)))
            }
            TokenKind::Plus => {
                self.advance();
                Ok(Node::Repeat(RepeatKind::OneOrMore, Box::new(node)))
            }
            TokenKind::Question => {
                self.advance();
                Ok(Node::Repeat(RepeatKind::Optional, Box::new(node)))
            }
            _ => Ok(node),
        }
    }

    /// Parse a single grammar atom — the lowest level of the grammar.
    ///
    /// From the EBNF in `docs/reference/input-format.md`:
    ///
    /// ```text
    /// atom = "(" regex ")" | char-class | symbol
    /// symbol = "&" | escape | any-non-meta-char
    /// ```
    ///
    /// Concretely, after dispatch this function returns:
    ///
    /// - [`Node::Literal(c)`] for a `Literal(c)` token (any non-meta char,
    ///   plus escapes that the tokenizer has already collapsed to literals).
    /// - [`Node::Epsilon`] for the `&` token.
    /// - A parsed sub-tree for a parenthesised group `( … )`.
    /// - An [`Node::Alternation`] chain expanded from a character class
    ///   `[ … ]`.
    ///
    /// # Errors
    ///
    /// - [`ParserError::UnexpectedEndOfInput`] if the stream is empty where
    ///   an atom was required (e.g. right after `|` or at the start of an
    ///   empty input).
    /// - [`ParserError::UnexpectedToken`] if the next token is one that
    ///   cannot start an atom — most commonly a postfix operator (`*`,
    ///   `+`, `?`) or a stray `)` / `]`.
    fn atom(&mut self) -> Result<Node, ParserError> {
        let Some(token) = self.peek() else {
            return Err(ParserError::UnexpectedEndOfInput);
        };

        match token.kind {
            TokenKind::Literal(c) => {
                self.advance();
                Ok(Node::Literal(c))
            }
            TokenKind::Epsilon => {
                self.advance();
                Ok(Node::Epsilon)
            }
            _ => Err(ParserError::UnexpectedToken {
                found: token.kind,
                line: token.line,
                column: token.column,
            }),
        }
    }

    /// Consume the token at the cursor and return it.
    ///
    /// Returns `None` when the cursor has run off the end of the input;
    /// in that case `self.pos` is left unchanged, so repeated calls past
    /// the end are idempotent rather than counting `usize` up to infinity.
    ///
    /// When the call returns `Some(token)`, the cursor advances by exactly
    /// one position. Token is [`Copy`], so the returned value is a cheap
    /// by-value copy — the caller does not need to clone.
    fn advance(&mut self) -> Option<Token> {
        let token = self.peek().copied();
        if token.is_some() {
            self.pos += 1;
        }
        token
    }

    /// Borrow the token at the cursor without consuming it.
    ///
    /// Returns `None` when the cursor has run off the end of the input.
    /// Use this whenever the grammar needs to *decide* what to do next
    /// (e.g. "is the next token a `*`?") without committing to consume.
    /// To actually consume the token, follow up with [`Self::advance`].
    ///
    /// Because the returned reference borrows `&self`, it must be released
    /// (typically by copying the relevant fields out of the `Token`)
    /// before any `&mut self` method like [`Self::advance`] runs.
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regex::Tokenizer;

    fn parse(input: &str) -> Result<Node, ParserError> {
        let tokens = Tokenizer::new(input.to_string())
            .tokenize()
            .expect("tokenizer error in parser test fixture");
        Parser::new(tokens).parse()
    }

    #[test]
    fn parses_single_literal() {
        assert_eq!(parse("a"), Ok(Node::Literal('a')));
    }

    #[test]
    fn parses_epsilon() {
        assert_eq!(parse("&"), Ok(Node::Epsilon));
    }

    #[test]
    fn empty_input_is_unexpected_eof() {
        assert_eq!(parse(""), Err(ParserError::UnexpectedEndOfInput));
    }

    #[test]
    fn dangling_operator_is_unexpected_token() {
        assert_eq!(
            parse("*"),
            Err(ParserError::UnexpectedToken {
                found: TokenKind::Star,
                line: 1,
                column: 1,
            }),
        );
    }

    #[test]
    fn escaped_metacharacter_parses_as_literal() {
        assert_eq!(parse("\\*"), Ok(Node::Literal('*')));
    }

    #[test]
    fn parses_zero_or_more() {
        assert_eq!(
            parse("a*"),
            Ok(Node::Repeat(
                RepeatKind::ZeroOrMore,
                Box::new(Node::Literal('a')),
            )),
        );
    }

    #[test]
    fn parses_one_or_more() {
        assert_eq!(
            parse("a+"),
            Ok(Node::Repeat(
                RepeatKind::OneOrMore,
                Box::new(Node::Literal('a')),
            )),
        );
    }

    #[test]
    fn parses_optional() {
        assert_eq!(
            parse("a?"),
            Ok(Node::Repeat(
                RepeatKind::Optional,
                Box::new(Node::Literal('a')),
            )),
        );
    }

    #[test]
    fn epsilon_can_be_repeated() {
        assert_eq!(
            parse("&*"),
            Ok(Node::Repeat(
                RepeatKind::ZeroOrMore,
                Box::new(Node::Epsilon),
            )),
        );
    }
}
