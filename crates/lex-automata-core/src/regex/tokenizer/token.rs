use strum::{Display, EnumString};

/// Lexical category of a single token produced by the regex tokenizer.
///
/// Every operator variant is annotated with `#[strum(serialize = "…")]`,
/// which is the single source of truth that drives both:
///
/// - [`std::str::FromStr`] — used by the tokenizer to dispatch operators
///   from a single source character.
/// - [`std::fmt::Display`] — used for error messages and snapshot output.
///
/// [`Literal`] is the catch-all for characters that are not operators.
/// Escaped operators such as `\*` collapse to `Literal('*')` at
/// tokenization time, so the parser never has to know about backslashes.
///
/// [`Literal`]: TokenKind::Literal
#[derive(EnumString, Display, Debug, PartialEq, Eq, Clone, Copy)]
pub enum TokenKind {
    /// Any character treated as a literal atom in the AST. Not parseable
    /// from a string via `strum` — the tokenizer constructs it directly.
    #[strum(disabled)]
    Literal(char),
    /// Alternation operator `|`.
    #[strum(serialize = "|")]
    Pipe,
    /// Kleene-star operator `*`.
    #[strum(serialize = "*")]
    Star,
    /// One-or-more operator `+`.
    #[strum(serialize = "+")]
    Plus,
    /// Optional operator `?`.
    #[strum(serialize = "?")]
    Question,
    /// Group open `(`.
    #[strum(serialize = "(")]
    LParen,
    /// Group close `)`.
    #[strum(serialize = ")")]
    RParen,
    /// Character-class open `[`.
    #[strum(serialize = "[")]
    LBracket,
    /// Character-class close `]`.
    #[strum(serialize = "]")]
    RBracket,
    /// Range separator `-`. Only meaningful inside `[…]`; outside, the
    /// parser is free to treat it as a literal.
    #[strum(serialize = "-")]
    Dash,
    /// Epsilon `&` — denotes the empty string in this project's notation.
    #[strum(serialize = "&")]
    Epsilon,
}

impl TokenKind {
    pub fn can_start_atom(&self) -> bool {
        matches!(
            self,
            TokenKind::Literal(_) | TokenKind::Epsilon | TokenKind::LParen | TokenKind::LBracket
        )
    }
}

/// One [`TokenKind`] tagged with the 1-based `(line, column)` of the first
/// character of its lexeme in the source. Used by the parser to format
/// `line:column: message` diagnostics.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub column: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_each_operator() {
        let cases = [
            ("|", TokenKind::Pipe),
            ("*", TokenKind::Star),
            ("+", TokenKind::Plus),
            ("?", TokenKind::Question),
            ("(", TokenKind::LParen),
            (")", TokenKind::RParen),
            ("[", TokenKind::LBracket),
            ("]", TokenKind::RBracket),
            ("-", TokenKind::Dash),
            ("&", TokenKind::Epsilon),
        ];
        for (input, expected) in cases {
            assert_eq!(input.parse::<TokenKind>().unwrap(), expected);
        }
    }

    #[test]
    fn displays_each_operator() {
        let cases = [
            (TokenKind::Pipe, "|"),
            (TokenKind::Star, "*"),
            (TokenKind::Plus, "+"),
            (TokenKind::Question, "?"),
            (TokenKind::LParen, "("),
            (TokenKind::RParen, ")"),
            (TokenKind::LBracket, "["),
            (TokenKind::RBracket, "]"),
            (TokenKind::Dash, "-"),
            (TokenKind::Epsilon, "&"),
        ];
        for (kind, expected) in cases {
            assert_eq!(kind.to_string(), expected);
        }
    }

    #[test]
    fn literal_is_not_parseable_via_strum() {
        assert!("a".parse::<TokenKind>().is_err());
        assert!("1".parse::<TokenKind>().is_err());
    }

    #[test]
    fn rejects_unknown_and_multichar_input() {
        assert!("".parse::<TokenKind>().is_err());
        assert!("**".parse::<TokenKind>().is_err());
        assert!("\\".parse::<TokenKind>().is_err());
    }
}
