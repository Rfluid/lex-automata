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
    /// Return `true` if this token can appear at the start of an `atom`
    /// production. Used by the parser's `concatenation` to decide whether
    /// to fold another repetition into the running tree or break the loop.
    ///
    /// The atom starters are: any `Literal`, `Epsilon`, `LParen`, and
    /// `LBracket`. Postfix operators (`*`, `+`, `?`), `Pipe`, closers
    /// (`RParen`, `RBracket`), and `Dash` all return `false`.
    ///
    /// # Example
    ///
    /// ```
    /// use lex_automata_core::regex::TokenKind;
    ///
    /// assert!(TokenKind::Literal('a').can_start_atom());
    /// assert!(TokenKind::LParen.can_start_atom());
    /// assert!(!TokenKind::Star.can_start_atom());
    /// assert!(!TokenKind::Pipe.can_start_atom());
    /// ```
    pub fn can_start_atom(&self) -> bool {
        matches!(
            self,
            TokenKind::Literal(_) | TokenKind::Epsilon | TokenKind::LParen | TokenKind::LBracket
        )
    }

    /// Project this token back to the single source character it was lexed
    /// from. Used inside `[...]` where every token — operator-shaped or
    /// not — is treated as a literal member of the character class.
    ///
    /// # Example
    ///
    /// ```
    /// use lex_automata_core::regex::TokenKind;
    ///
    /// assert_eq!(TokenKind::Literal('x').as_literal_char(), 'x');
    /// assert_eq!(TokenKind::Star.as_literal_char(), '*');
    /// assert_eq!(TokenKind::Epsilon.as_literal_char(), '&');
    /// ```
    pub fn as_literal_char(&self) -> char {
        match self {
            TokenKind::Literal(c) => *c,
            TokenKind::Pipe => '|',
            TokenKind::Star => '*',
            TokenKind::Plus => '+',
            TokenKind::Question => '?',
            TokenKind::LParen => '(',
            TokenKind::RParen => ')',
            TokenKind::LBracket => '[',
            TokenKind::RBracket => ']',
            TokenKind::Dash => '-',
            TokenKind::Epsilon => '&',
        }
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

    #[test]
    fn can_start_atom_accepts_only_atom_starters() {
        assert!(TokenKind::Literal('a').can_start_atom());
        assert!(TokenKind::Epsilon.can_start_atom());
        assert!(TokenKind::LParen.can_start_atom());
        assert!(TokenKind::LBracket.can_start_atom());

        assert!(!TokenKind::Pipe.can_start_atom());
        assert!(!TokenKind::Star.can_start_atom());
        assert!(!TokenKind::Plus.can_start_atom());
        assert!(!TokenKind::Question.can_start_atom());
        assert!(!TokenKind::RParen.can_start_atom());
        assert!(!TokenKind::RBracket.can_start_atom());
        assert!(!TokenKind::Dash.can_start_atom());
    }

    #[test]
    fn as_literal_char_returns_source_character_for_each_variant() {
        // Locks the operator-as-literal mapping used inside character
        // classes. Every variant has exactly one source character; a typo
        // (e.g. RBracket → ')') would surface here immediately.
        assert_eq!(TokenKind::Literal('x').as_literal_char(), 'x');
        assert_eq!(TokenKind::Pipe.as_literal_char(), '|');
        assert_eq!(TokenKind::Star.as_literal_char(), '*');
        assert_eq!(TokenKind::Plus.as_literal_char(), '+');
        assert_eq!(TokenKind::Question.as_literal_char(), '?');
        assert_eq!(TokenKind::LParen.as_literal_char(), '(');
        assert_eq!(TokenKind::RParen.as_literal_char(), ')');
        assert_eq!(TokenKind::LBracket.as_literal_char(), '[');
        assert_eq!(TokenKind::RBracket.as_literal_char(), ']');
        assert_eq!(TokenKind::Dash.as_literal_char(), '-');
        assert_eq!(TokenKind::Epsilon.as_literal_char(), '&');
    }

    #[test]
    fn as_literal_char_preserves_arbitrary_literal_chars() {
        // Literal carries data — verify a few non-ASCII / metacharacter
        // values that the tokenizer may have produced via escape
        // collapsing or as a plain literal.
        assert_eq!(TokenKind::Literal(' ').as_literal_char(), ' ');
        assert_eq!(TokenKind::Literal('\n').as_literal_char(), '\n');
        assert_eq!(TokenKind::Literal('\\').as_literal_char(), '\\');
        assert_eq!(TokenKind::Literal('é').as_literal_char(), 'é');
    }
}
