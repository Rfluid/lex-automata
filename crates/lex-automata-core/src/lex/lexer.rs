//! The runtime lexer: drives a [`LexTable`] over a source text and produces
//! a list of `⟨lexeme, pattern⟩` tokens (or `⟨lexeme, erro!⟩` on failure).
//!
//! This is the execution half of the framework. The algorithm is the
//! classic **maximal munch** (longest match) with error recovery:
//!
//! 1. Cut the input into candidate slices per the [`Separator`] policy.
//! 2. Inside each slice, repeatedly take the *longest* prefix the DFA
//!    accepts, emit it as a token, and resume right after it.
//! 3. When no prefix is accepted at the current position, consume a run of
//!    characters that cannot begin any match and emit it as a single
//!    `⟨run, erro!⟩` token, then resume.
//!
//! Step 3 is why `123abc!` (with `id`/`num` defined) tokenizes as
//! `⟨123, num⟩ ⟨abc, id⟩ ⟨!, erro!⟩` rather than one whole-slice error:
//! recovery re-synchronizes at the next position a real token can start. See
//! [`docs/reference/output-format.md`].
//!
//! Tokens never have an empty lexeme — even when a definition is nullable
//! (accepts ε), a token must consume at least one character, so the driver
//! ignores zero-length accepts.
//!
//! [`docs/reference/output-format.md`]: ../../../../../docs/reference/output-format.md

use std::collections::HashMap;
use std::fmt;

use crate::lex::table::LexTable;

/// One lexical token: a lexeme tagged with the pattern it matched, or flagged
/// as an error when no pattern matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// The matched substring of the source.
    pub lexeme: String,
    /// The winning pattern name, or `None` for an unrecognised lexeme.
    pub pattern: Option<String>,
}

impl Token {
    /// `true` if this token is an error (`⟨lexeme, erro!⟩`).
    pub fn is_error(&self) -> bool {
        self.pattern.is_none()
    }
}

/// Renders a token in the canonical notation: `<lexeme, pattern>` for a
/// match, `<lexeme, erro!>` for an error.
impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.pattern {
            Some(pattern) => write!(f, "<{}, {}>", self.lexeme, pattern),
            None => write!(f, "<{}, erro!>", self.lexeme),
        }
    }
}

/// How the source text is split into candidate lexeme slices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Separator {
    /// Split on any Unicode whitespace (`char::is_whitespace`). Whitespace is
    /// never emitted. This is the default.
    #[default]
    Any,
    /// Split only on `\n`. Other whitespace stays inside the slice and is
    /// subject to matching / error recovery like any other character.
    Newline,
}

/// What to do when the driver emits its first error token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ErrorMode {
    /// Stop after emitting the first `⟨_, erro!⟩` token.
    Stop,
    /// Keep going and emit every token, errors included. This is the default.
    #[default]
    Continue,
}

/// A compiled lexer: a fast `(state, char) → state` map plus the final-state
/// labels, derived once from a [`LexTable`].
#[derive(Debug, Clone)]
pub struct Lexer {
    start: usize,
    transitions: HashMap<(usize, char), usize>,
    finals: HashMap<usize, String>,
}

impl Lexer {
    /// Compile a [`LexTable`] into a driver. Reconstructs the sparse
    /// transition map and the state → pattern lookup from the dense matrix.
    pub fn from_table(table: &LexTable) -> Self {
        let mut transitions = HashMap::new();
        for (state, row) in table.transitions.iter().enumerate() {
            for (column, &cell) in row.iter().enumerate() {
                if cell >= 0 {
                    transitions.insert((state, table.alphabet[column]), cell as usize);
                }
            }
        }
        let finals = table
            .finals
            .iter()
            .filter_map(|(state, pattern)| Some((state.parse().ok()?, pattern.clone())))
            .collect();
        Self {
            start: table.start,
            transitions,
            finals,
        }
    }

    /// Tokenize `input` and return the token list in source order.
    ///
    /// `separator` chooses how the text is sliced; `error_mode` decides
    /// whether to stop at the first error or emit every token.
    ///
    /// # Example
    ///
    /// ```
    /// use lex_automata_core::{parse_definitions, compile_definitions};
    /// use lex_automata_core::lex::{Lexer, Separator, ErrorMode};
    ///
    /// let defs = parse_definitions("id: [a-z]+\nnum: [0-9]+").unwrap();
    /// let lexer = Lexer::from_table(&compile_definitions(&defs));
    /// let tokens = lexer.tokenize("ab 12 !", Separator::Any, ErrorMode::Continue);
    /// let rendered: Vec<String> = tokens.iter().map(ToString::to_string).collect();
    /// assert_eq!(rendered, ["<ab, id>", "<12, num>", "<!, erro!>"]);
    /// ```
    pub fn tokenize(&self, input: &str, separator: Separator, error_mode: ErrorMode) -> Vec<Token> {
        let mut tokens = Vec::new();
        for slice in self.slices(input, separator) {
            if self.tokenize_slice(slice, error_mode, &mut tokens) {
                break; // ErrorMode::Stop hit an error.
            }
        }
        tokens
    }

    /// Split `input` into candidate slices according to `separator`.
    fn slices<'a>(&self, input: &'a str, separator: Separator) -> Vec<&'a str> {
        match separator {
            Separator::Any => input.split_whitespace().collect(),
            Separator::Newline => input
                .split('\n')
                .map(|line| line.strip_suffix('\r').unwrap_or(line))
                .filter(|line| !line.trim().is_empty())
                .collect(),
        }
    }

    /// Tokenize one slice, appending to `tokens`. Returns `true` if it
    /// emitted an error and `error_mode` is [`ErrorMode::Stop`] (signalling
    /// the caller to halt).
    fn tokenize_slice(&self, slice: &str, error_mode: ErrorMode, tokens: &mut Vec<Token>) -> bool {
        let chars: Vec<char> = slice.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            match self.longest_match(&chars, i) {
                Some((end, pattern)) => {
                    tokens.push(Token {
                        lexeme: chars[i..end].iter().collect(),
                        pattern: Some(pattern),
                    });
                    i = end;
                }
                None => {
                    // Error recovery: swallow a run of characters that cannot
                    // begin any match, re-synchronizing at the next position
                    // where a real token could start.
                    let error_start = i;
                    i += 1;
                    while i < chars.len() && self.longest_match(&chars, i).is_none() {
                        i += 1;
                    }
                    tokens.push(Token {
                        lexeme: chars[error_start..i].iter().collect(),
                        pattern: None,
                    });
                    if error_mode == ErrorMode::Stop {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// The longest accepted prefix of `chars[start..]`, as `(end, pattern)`
    /// where `chars[start..end]` is the lexeme. `None` if no non-empty prefix
    /// is accepted.
    fn longest_match(&self, chars: &[char], start: usize) -> Option<(usize, String)> {
        let mut state = self.start;
        let mut best: Option<(usize, String)> = None;
        let mut j = start;
        while j < chars.len() {
            match self.transitions.get(&(state, chars[j])) {
                Some(&next) => {
                    state = next;
                    j += 1;
                    if let Some(pattern) = self.finals.get(&state) {
                        best = Some((j, pattern.clone()));
                    }
                }
                None => break,
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{compile_definitions, parse_definitions};

    fn lexer(src: &str) -> Lexer {
        Lexer::from_table(&compile_definitions(&parse_definitions(src).unwrap()))
    }

    fn rendered(lexer: &Lexer, input: &str) -> Vec<String> {
        lexer
            .tokenize(input, Separator::Any, ErrorMode::Continue)
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn token_display_uses_canonical_notation() {
        let ok = Token {
            lexeme: "abc".into(),
            pattern: Some("id".into()),
        };
        let err = Token {
            lexeme: "!".into(),
            pattern: None,
        };
        assert_eq!(ok.to_string(), "<abc, id>");
        assert_eq!(err.to_string(), "<!, erro!>");
        assert!(err.is_error());
        assert!(!ok.is_error());
    }

    #[test]
    fn tokenizes_identifiers_and_numbers() {
        let l = lexer("id: [a-zA-Z]([a-zA-Z] | [0-9])*\nnum: [1-9]([0-9])* | 0");
        let input = "a\n0\nteste\n21\nalpha\n3444\na43teste";
        assert_eq!(
            rendered(&l, input),
            [
                "<a, id>",
                "<0, num>",
                "<teste, id>",
                "<21, num>",
                "<alpha, id>",
                "<3444, num>",
                "<a43teste, id>",
            ],
        );
    }

    #[test]
    fn maximal_munch_with_recovery_splits_a_messy_slice() {
        // The canonical negative example: 123abc! → three tokens, the last an
        // error. This is the whole point of re-synchronizing recovery.
        let l = lexer("id: [a-zA-Z]([a-zA-Z]|[0-9])*\nnum: [1-9][0-9]* | 0");
        assert_eq!(
            rendered(&l, "hello\n123abc!"),
            ["<hello, id>", "<123, num>", "<abc, id>", "<!, erro!>"],
        );
    }

    #[test]
    fn consecutive_unmatchable_chars_merge_into_one_error() {
        let l = lexer("id: [a-z]+");
        assert_eq!(rendered(&l, "@#$ ok"), ["<@#$, erro!>", "<ok, id>"]);
    }

    #[test]
    fn longest_match_prefers_the_longer_token() {
        // With both `if` (keyword) and identifiers, `iffy` is one identifier,
        // not the keyword `if` followed by `fy`.
        let l = lexer("kw: if\nid: [a-z]+");
        assert_eq!(rendered(&l, "if iffy"), ["<if, kw>", "<iffy, id>"]);
    }

    #[test]
    fn error_mode_stop_halts_after_first_error() {
        let l = lexer("id: [a-z]+");
        let tokens = l.tokenize("ok ! more", Separator::Any, ErrorMode::Stop);
        let strings: Vec<String> = tokens.iter().map(ToString::to_string).collect();
        assert_eq!(strings, ["<ok, id>", "<!, erro!>"]);
    }

    #[test]
    fn error_mode_continue_emits_everything() {
        let l = lexer("id: [a-z]+");
        let tokens = l.tokenize("ok ! more", Separator::Any, ErrorMode::Continue);
        assert_eq!(tokens.len(), 3);
        assert!(tokens[1].is_error());
        assert_eq!(tokens[2].pattern.as_deref(), Some("id"));
    }

    #[test]
    fn separator_newline_keeps_interior_spaces_in_the_slice() {
        // Under Newline the whole line is one slice; the space between `a` and
        // `b` cannot be matched and surfaces as an error between the two ids.
        let l = lexer("id: [a-z]+");
        let tokens = l.tokenize("a b\nc", Separator::Newline, ErrorMode::Continue);
        let strings: Vec<String> = tokens.iter().map(ToString::to_string).collect();
        assert_eq!(strings, ["<a, id>", "< , erro!>", "<b, id>", "<c, id>"]);
    }

    #[test]
    fn nullable_definition_never_emits_empty_lexeme() {
        // `a*` accepts ε, but a token must consume ≥1 char: "aaa" is one
        // token, and a non-`a` char is an error rather than an empty match.
        let l = lexer("p: a*");
        assert_eq!(rendered(&l, "aaa"), ["<aaa, p>"]);
        assert_eq!(rendered(&l, "b"), ["<b, erro!>"]);
    }

    #[test]
    fn empty_input_yields_no_tokens() {
        let l = lexer("id: [a-z]+");
        assert!(
            l.tokenize("", Separator::Any, ErrorMode::Continue)
                .is_empty()
        );
        assert!(
            l.tokenize("   \n\t ", Separator::Any, ErrorMode::Continue)
                .is_empty()
        );
    }
}
