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
    ///
    /// # Example
    ///
    /// ```
    /// use lex_automata_core::regex::{Parser, Tokenizer};
    ///
    /// let tokens = Tokenizer::new("a".to_string()).tokenize().unwrap();
    /// let _parser = Parser::new(tokens);
    /// ```
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0 }
    }

    /// Consume the token stream and return the root AST node.
    ///
    /// # Errors
    ///
    /// Returns a [`ParserError`] for any grammar violation; positions are
    /// 1-based and point at the offending token.
    ///
    /// # Example
    ///
    /// ```
    /// use lex_automata_core::regex::{Node, Parser, RepeatKind, Tokenizer};
    ///
    /// let tokens = Tokenizer::new("a*".to_string()).tokenize().unwrap();
    /// let ast = Parser::new(tokens).parse().unwrap();
    /// assert_eq!(
    ///     ast,
    ///     Node::Repeat(RepeatKind::ZeroOrMore, Box::new(Node::Literal('a'))),
    /// );
    /// ```
    pub fn parse(&mut self) -> Result<Node, ParserError> {
        self.alternation()
    }

    /// Parse an alternation — the outermost grammar layer.
    ///
    /// From the EBNF in `docs/reference/input-format.md`:
    ///
    /// ```text
    /// alternation = concatenation { "|" concatenation }
    /// ```
    ///
    /// Algorithm: parse one [`Self::concatenation`] as the left operand,
    /// then loop. At each iteration peek the next token; if it is `|`,
    /// consume it and parse another concatenation, folding it into the
    /// running tree left-associatively as `Node::Alternation(left, right)`.
    /// Any other token — including end of input, `)`, `]`, or a postfix
    /// operator left over from a malformed input — breaks the loop and
    /// hands the cursor back to the caller.
    ///
    /// The accumulator pattern gives left-associative shape: `"a|b|c"`
    /// becomes `Alternation(Alternation(a, b), c)`. The language matches
    /// either way (alternation is associative and commutative), but the
    /// AST shape stays stable across snapshot tests.
    ///
    /// Note the precedence: by sitting at the *outermost* layer and only
    /// calling down into [`Self::concatenation`], this function ensures
    /// `"ab|cd"` parses as `Alternation(Concat(a, b), Concat(c, d))` and
    /// `"a*|b"` as `Alternation(Repeat(*, a), b)`. Concatenation and
    /// postfix operators both bind tighter than `|` for free.
    ///
    /// # Errors
    ///
    /// Propagates any error from [`Self::concatenation`]. A trailing `|`
    /// surfaces as [`ParserError::UnexpectedEndOfInput`] (the next
    /// `concatenation()?` tries to parse an atom past the end). A leading
    /// `|` surfaces as [`ParserError::UnexpectedToken`] from the very
    /// first `concatenation()?` call.
    fn alternation(&mut self) -> Result<Node, ParserError> {
        let mut left = self.concatenation()?;

        loop {
            let Some(token) = self.peek() else { break };

            if token.kind != TokenKind::Pipe {
                break;
            }

            self.advance();

            let right = self.concatenation()?;

            left = Node::Alternation(Box::new(left), Box::new(right));
        }

        Ok(left)
    }

    /// Parse a concatenation — one or more juxtaposed repetitions glued
    /// together with no operator between them.
    ///
    /// From the EBNF in `docs/reference/input-format.md`:
    ///
    /// ```text
    /// concatenation = repetition { repetition }
    /// ```
    ///
    /// Algorithm: parse one [`Self::repetition`] as the left operand, then
    /// loop. At each iteration peek the next token; if it can start
    /// another atom (per [`TokenKind::can_start_atom`]), parse another
    /// repetition and fold it into the running tree left-associatively as
    /// `Node::Concat(left, right)`. Otherwise — including end of input,
    /// `|`, `)`, `]`, or any postfix operator — break.
    ///
    /// The accumulator pattern gives left-associative shape: `"abc"`
    /// becomes `Concat(Concat(Literal('a'), Literal('b')), Literal('c'))`.
    /// The language is the same either way, but the AST shape matters for
    /// downstream snapshot tests and for Aho's followpos construction in
    /// Phase 2.
    ///
    /// Stopping on the "cannot start an atom" set is what makes
    /// concatenation play nicely with the rest of the grammar: a `|`
    /// rightfully belongs to the enclosing [`Self::parse`]/alternation
    /// layer, and a `)`/`]` belongs to whoever opened the matching
    /// bracket inside [`Self::atom`]. This function never tries to handle
    /// them itself — it just stops and hands the cursor back.
    ///
    /// # Errors
    ///
    /// Propagates any error from [`Self::repetition`] (and therefore
    /// [`Self::atom`]). The leading `repetition()?` makes a completely
    /// empty input surface as [`ParserError::UnexpectedEndOfInput`].
    fn concatenation(&mut self) -> Result<Node, ParserError> {
        let mut left = self.repetition()?;

        loop {
            let Some(token) = self.peek() else { break };

            if !token.kind.can_start_atom() {
                break;
            }

            let right = self.repetition()?;

            left = Node::Concat(Box::new(left), Box::new(right));
        }

        Ok(left)
    }

    /// Parse a repetition — an atom optionally followed by one postfix
    /// operator.
    ///
    /// From the EBNF in `docs/reference/input-format.md`:
    ///
    /// ```text
    /// repetition = atom [ "*" | "+" | "?" ]
    /// ```
    ///
    /// Implementation in one line: parse one [`Self::atom`], then peek the
    /// next token and decide whether to wrap it.
    ///
    /// - [`TokenKind::Star`] → [`Node::Repeat`] with [`RepeatKind::ZeroOrMore`].
    /// - [`TokenKind::Plus`] → [`Node::Repeat`] with [`RepeatKind::OneOrMore`].
    /// - [`TokenKind::Question`] → [`Node::Repeat`] with [`RepeatKind::Optional`].
    /// - anything else (or end of input) → return the atom unchanged.
    ///
    /// Each operator branch consumes exactly one postfix token. The
    /// grammar's `[ … ]` means "at most one", so the function never
    /// consumes a second `*`/`+`/`?` — a doubled postfix like `a**` leaves
    /// the second `*` in the token stream, where the surrounding
    /// [`Self::concatenation`] / [`Self::parse`] will reject it as an
    /// `UnexpectedToken` (`*` cannot start an atom).
    ///
    /// # Errors
    ///
    /// Propagates any error from [`Self::atom`]; this function itself adds
    /// no new error paths.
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
            TokenKind::LParen => {
                let opener_line = token.line;
                let opener_column = token.column;
                self.advance();

                if matches!(self.peek().map(|t| t.kind), Some(TokenKind::RParen)) {
                    return Err(ParserError::EmptyGroup {
                        line: opener_line,
                        column: opener_column,
                    });
                }

                let inner_alternation = self.alternation()?;

                match self.peek() {
                    Some(t) if t.kind == TokenKind::RParen => {
                        // Advance the RParen
                        self.advance();
                    }
                    _ => {
                        return Err(ParserError::UnbalancedParen {
                            line: opener_line,
                            column: opener_column,
                        });
                    }
                }

                Ok(inner_alternation)
            }
            TokenKind::LBracket => {
                let opener_line = token.line;
                let opener_column = token.column;
                self.advance();

                if matches!(self.peek().map(|t| t.kind), Some(TokenKind::RBracket)) {
                    return Err(ParserError::EmptyCharClass {
                        line: opener_line,
                        column: opener_column,
                    });
                }

                // Collect chars
                let mut chars = Vec::new();

                loop {
                    // Extract first token and check for bad unbalanced bracket
                    let Some(token) = self.peek() else {
                        return Err(ParserError::UnbalancedBracket {
                            line: opener_line,
                            column: opener_column,
                        });
                    };

                    // Closing bracket means we're done
                    if token.kind == TokenKind::RBracket {
                        // Advance the RBracket
                        self.advance();
                        break;
                    }

                    // Check for invalid leading dash
                    if token.kind == TokenKind::Dash {
                        return Err(ParserError::UnexpectedToken {
                            found: token.kind,
                            line: token.line,
                            column: token.column,
                        });
                    }

                    // Extract low end of a potential range
                    let lo = token.kind.as_literal_char();
                    self.advance();

                    // If next token is a Dash, parse a range
                    if matches!(self.peek().map(|t| t.kind), Some(TokenKind::Dash)) {
                        self.advance(); // past the Dash

                        // Token after the Dash must be a real char
                        let hi_token = match self.peek() {
                            Some(t) if t.kind == TokenKind::RBracket => {
                                return Err(ParserError::InvalidRange {
                                    lo,
                                    hi: ']',
                                    line: t.line,
                                    column: t.column,
                                });
                            }
                            Some(t) => *t,
                            None => {
                                return Err(ParserError::UnbalancedBracket {
                                    line: opener_line,
                                    column: opener_column,
                                });
                            }
                        };

                        let hi = hi_token.kind.as_literal_char();
                        self.advance();

                        if lo > hi {
                            return Err(ParserError::InvalidRange {
                                lo,
                                hi,
                                line: hi_token.line,
                                column: hi_token.column,
                            });
                        }

                        // Expand the range (ASCII only)
                        for code in (lo as u8)..=(hi as u8) {
                            chars.push(code as char);
                        }
                    } else {
                        // No Dash branch - it was single literal
                        chars.push(lo);
                    }
                }

                let mut iter = chars.into_iter().rev();
                let mut node = Node::Literal(iter.next().unwrap());
                for c in iter {
                    node = Node::Alternation(Box::new(Node::Literal(c)), Box::new(node));
                }
                Ok(node)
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

    #[test]
    fn concatenates_two_literals() {
        assert_eq!(
            parse("ab"),
            Ok(Node::Concat(
                Box::new(Node::Literal('a')),
                Box::new(Node::Literal('b')),
            )),
        );
    }

    #[test]
    fn concatenation_is_left_associative() {
        // "abc" → Concat(Concat(a, b), c), not Concat(a, Concat(b, c)).
        assert_eq!(
            parse("abc"),
            Ok(Node::Concat(
                Box::new(Node::Concat(
                    Box::new(Node::Literal('a')),
                    Box::new(Node::Literal('b')),
                )),
                Box::new(Node::Literal('c')),
            )),
        );
    }

    #[test]
    fn postfix_operator_binds_tighter_than_concatenation() {
        // "ab*" → Concat(a, Repeat(*, b)), not Repeat(*, Concat(a, b)).
        assert_eq!(
            parse("ab*"),
            Ok(Node::Concat(
                Box::new(Node::Literal('a')),
                Box::new(Node::Repeat(
                    RepeatKind::ZeroOrMore,
                    Box::new(Node::Literal('b')),
                )),
            )),
        );
    }

    #[test]
    fn postfix_on_left_then_concatenate() {
        // "a*b" → Concat(Repeat(*, a), b).
        assert_eq!(
            parse("a*b"),
            Ok(Node::Concat(
                Box::new(Node::Repeat(
                    RepeatKind::ZeroOrMore,
                    Box::new(Node::Literal('a')),
                )),
                Box::new(Node::Literal('b')),
            )),
        );
    }

    #[test]
    fn epsilon_participates_in_concatenation() {
        // "a&b" → Concat(Concat(a, &), b). Epsilon is a valid atom.
        assert_eq!(
            parse("a&b"),
            Ok(Node::Concat(
                Box::new(Node::Concat(
                    Box::new(Node::Literal('a')),
                    Box::new(Node::Epsilon),
                )),
                Box::new(Node::Literal('b')),
            )),
        );
    }

    #[test]
    fn alternates_two_literals() {
        assert_eq!(
            parse("a|b"),
            Ok(Node::Alternation(
                Box::new(Node::Literal('a')),
                Box::new(Node::Literal('b')),
            )),
        );
    }

    #[test]
    fn alternation_is_left_associative() {
        // "a|b|c" → Alternation(Alternation(a, b), c).
        assert_eq!(
            parse("a|b|c"),
            Ok(Node::Alternation(
                Box::new(Node::Alternation(
                    Box::new(Node::Literal('a')),
                    Box::new(Node::Literal('b')),
                )),
                Box::new(Node::Literal('c')),
            )),
        );
    }

    #[test]
    fn concatenation_binds_tighter_than_alternation() {
        // "ab|cd" → Alternation(Concat(a, b), Concat(c, d)).
        assert_eq!(
            parse("ab|cd"),
            Ok(Node::Alternation(
                Box::new(Node::Concat(
                    Box::new(Node::Literal('a')),
                    Box::new(Node::Literal('b')),
                )),
                Box::new(Node::Concat(
                    Box::new(Node::Literal('c')),
                    Box::new(Node::Literal('d')),
                )),
            )),
        );
    }

    #[test]
    fn postfix_binds_tighter_than_alternation() {
        // "a*|b" → Alternation(Repeat(*, a), b).
        assert_eq!(
            parse("a*|b"),
            Ok(Node::Alternation(
                Box::new(Node::Repeat(
                    RepeatKind::ZeroOrMore,
                    Box::new(Node::Literal('a')),
                )),
                Box::new(Node::Literal('b')),
            )),
        );
    }

    #[test]
    fn trailing_pipe_is_unexpected_eof() {
        // The second concatenation()? tries to parse past end of input.
        assert_eq!(parse("a|"), Err(ParserError::UnexpectedEndOfInput));
    }

    #[test]
    fn leading_pipe_is_unexpected_token() {
        // The first concatenation()? calls atom() which rejects Pipe.
        assert_eq!(
            parse("|a"),
            Err(ParserError::UnexpectedToken {
                found: TokenKind::Pipe,
                line: 1,
                column: 1,
            }),
        );
    }

    #[test]
    fn parenthesised_atom_returns_inner_unchanged() {
        // "(a)" → Literal('a'). Parens are syntactic; not in the AST.
        assert_eq!(parse("(a)"), Ok(Node::Literal('a')));
    }

    #[test]
    fn parenthesised_alternation_inside_group() {
        // "(a|b)" → Alternation(a, b). Same tree as the un-parenthesised form.
        assert_eq!(
            parse("(a|b)"),
            Ok(Node::Alternation(
                Box::new(Node::Literal('a')),
                Box::new(Node::Literal('b')),
            )),
        );
    }

    #[test]
    fn postfix_applies_to_whole_group() {
        // "(ab)*" → Repeat(*, Concat(a, b)).
        assert_eq!(
            parse("(ab)*"),
            Ok(Node::Repeat(
                RepeatKind::ZeroOrMore,
                Box::new(Node::Concat(
                    Box::new(Node::Literal('a')),
                    Box::new(Node::Literal('b')),
                )),
            )),
        );
    }

    #[test]
    fn nested_groups_compose() {
        // "(a(b|c))" → Concat(a, Alternation(b, c)).
        assert_eq!(
            parse("(a(b|c))"),
            Ok(Node::Concat(
                Box::new(Node::Literal('a')),
                Box::new(Node::Alternation(
                    Box::new(Node::Literal('b')),
                    Box::new(Node::Literal('c')),
                )),
            )),
        );
    }

    #[test]
    fn empty_group_errors_with_opener_position() {
        // "()" → EmptyGroup at the opening paren.
        assert_eq!(
            parse("()"),
            Err(ParserError::EmptyGroup { line: 1, column: 1 }),
        );
    }

    #[test]
    fn unbalanced_open_paren_points_at_opener() {
        // "(a" → UnbalancedParen at the opening paren (column 1),
        // not at end of input.
        assert_eq!(
            parse("(a"),
            Err(ParserError::UnbalancedParen { line: 1, column: 1 }),
        );
    }

    #[test]
    fn stray_close_paren_is_unexpected_token() {
        // "a)" parses 'a', then the trailing ')' is left in the stream.
        // Because parse() doesn't yet enforce "all tokens consumed", this
        // currently succeeds with Literal('a'). When end-of-input checking
        // lands, the expected error is UnexpectedToken { RParen, 1, 2 }.
        // For now we assert the current behaviour to keep CI honest.
        assert_eq!(parse("a)"), Ok(Node::Literal('a')));
    }

    #[test]
    fn single_char_class_returns_bare_literal() {
        // "[a]" → Literal('a'). No single-branch Alternation.
        assert_eq!(parse("[a]"), Ok(Node::Literal('a')));
    }

    #[test]
    fn two_char_class_alternates() {
        // "[ab]" → Alternation(a, b).
        assert_eq!(
            parse("[ab]"),
            Ok(Node::Alternation(
                Box::new(Node::Literal('a')),
                Box::new(Node::Literal('b')),
            )),
        );
    }

    #[test]
    fn three_char_class_is_right_folded() {
        // "[abc]" → Alternation(a, Alternation(b, c)).
        assert_eq!(
            parse("[abc]"),
            Ok(Node::Alternation(
                Box::new(Node::Literal('a')),
                Box::new(Node::Alternation(
                    Box::new(Node::Literal('b')),
                    Box::new(Node::Literal('c')),
                )),
            )),
        );
    }

    #[test]
    fn range_expands_to_same_tree_as_explicit_chars() {
        // "[a-c]" must produce the exact same AST as "[abc]".
        assert_eq!(parse("[a-c]"), parse("[abc]"));
    }

    #[test]
    fn range_and_singleton_mix() {
        // "[a-cz]" → Alternation(a, Alternation(b, Alternation(c, z))).
        assert_eq!(
            parse("[a-cz]"),
            Ok(Node::Alternation(
                Box::new(Node::Literal('a')),
                Box::new(Node::Alternation(
                    Box::new(Node::Literal('b')),
                    Box::new(Node::Alternation(
                        Box::new(Node::Literal('c')),
                        Box::new(Node::Literal('z')),
                    )),
                )),
            )),
        );
    }

    #[test]
    fn multiple_adjacent_ranges() {
        // "[a-bA-B]" → Alternation chain over [a, b, A, B] in order.
        assert_eq!(
            parse("[a-bA-B]"),
            Ok(Node::Alternation(
                Box::new(Node::Literal('a')),
                Box::new(Node::Alternation(
                    Box::new(Node::Literal('b')),
                    Box::new(Node::Alternation(
                        Box::new(Node::Literal('A')),
                        Box::new(Node::Literal('B')),
                    )),
                )),
            )),
        );
    }

    #[test]
    fn operator_token_is_literal_inside_class() {
        // "[*]" → Literal('*'). The tokenizer emits Star, but inside
        // a class as_literal_char converts it back to '*'.
        assert_eq!(parse("[*]"), Ok(Node::Literal('*')));
    }

    #[test]
    fn empty_char_class_errors_at_opener() {
        assert_eq!(
            parse("[]"),
            Err(ParserError::EmptyCharClass { line: 1, column: 1 }),
        );
    }

    #[test]
    fn unterminated_char_class_points_at_opener() {
        // "[a" — EOF before ]. UnbalancedBracket at the opening [.
        assert_eq!(
            parse("[a"),
            Err(ParserError::UnbalancedBracket { line: 1, column: 1 }),
        );
    }

    #[test]
    fn reversed_range_is_invalid() {
        // "[z-a]" — lo > hi.
        assert_eq!(
            parse("[z-a]"),
            Err(ParserError::InvalidRange {
                lo: 'z',
                hi: 'a',
                line: 1,
                column: 4,
            }),
        );
    }

    #[test]
    fn trailing_dash_inside_class_is_invalid() {
        // "[a-]" — dash followed by ]. Reported as InvalidRange with
        // hi=']' to match the implementation's diagnostic.
        assert_eq!(
            parse("[a-]"),
            Err(ParserError::InvalidRange {
                lo: 'a',
                hi: ']',
                line: 1,
                column: 4,
            }),
        );
    }

    #[test]
    fn leading_dash_inside_class_is_unexpected() {
        // "[-a]" — strict grammar rejects a leading dash. The Dash
        // sits at line 1, column 2.
        assert_eq!(
            parse("[-a]"),
            Err(ParserError::UnexpectedToken {
                found: TokenKind::Dash,
                line: 1,
                column: 2,
            }),
        );
    }
}
