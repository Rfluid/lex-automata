//! The LR parsing driver (Aho algorithm 4.44 / fig 4.36) — assignment item
//! (d), the execution interface.
//!
//! A small, grammar-independent loop over a **stack of states** and the input
//! token stream (terminated by the synthetic `$`). All the grammar knowledge
//! lives in the [`SlrTable`]; the driver just looks up `ACTION[s, a]` and
//! either shifts, reduces (popping `|β|` states and pushing `GOTO[s, head]`),
//! accepts, or reports a syntax error.
//!
//! The sequence of reductions emitted on accept is a **rightmost derivation
//! in reverse** (see [`docs/wiki/algorithms/lr-parsing.md`]).

use std::fmt;

use crate::grammar::grammar::END_MARKER;
use crate::lex::Token;
use crate::slr::symbols::resolve_terminal;
use crate::slr::table::{Action, SlrTable};

/// The result of running the LR driver over a token stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseOutcome {
    /// The input is a sentence of the grammar. `reductions` lists the
    /// production indices applied, in order (reverse of a rightmost
    /// derivation).
    Accept {
        /// Production indices reduced, in application order.
        reductions: Vec<usize>,
    },
    /// A syntax error. The parser was in `state`, the offending token was the
    /// `position`-th (0-based; `position == tokens.len()` means at `$`), and
    /// `expected` lists the terminals that would have been legal.
    Reject {
        /// 0-based index of the offending token (or `tokens.len()` for `$`).
        position: usize,
        /// The terminal (or raw lexeme) that could not be consumed.
        found: String,
        /// The LR state at the point of failure.
        state: usize,
        /// The legal lookahead terminals in `state`, sorted.
        expected: Vec<String>,
    },
}

impl ParseOutcome {
    /// `true` for [`ParseOutcome::Accept`].
    pub fn is_accept(&self) -> bool {
        matches!(self, ParseOutcome::Accept { .. })
    }

    /// Render a human-readable report against `table` — either the rightmost
    /// derivation (the reductions, with each production spelled out) or the
    /// syntax-error location.
    pub fn report(&self, table: &SlrTable) -> String {
        match self {
            ParseOutcome::Accept { reductions } => {
                let mut out = String::from("accept\n");
                out.push_str("reductions (rightmost derivation, reversed):\n");
                for &production in reductions {
                    out.push_str(&format!("  {}\n", table.grammar.production(production)));
                }
                out
            }
            ParseOutcome::Reject {
                position,
                found,
                state,
                expected,
            } => {
                format!(
                    "syntax error at token {position}: unexpected `{found}` in state {state}\n\
                     expected one of: {}\n",
                    if expected.is_empty() {
                        "(nothing — parser is stuck)".to_string()
                    } else {
                        expected.join(", ")
                    }
                )
            }
        }
    }
}

/// Run the LR parser (algorithm 4.44) over `tokens`, resolving each token to
/// a grammar terminal on the fly (ADR-010).
///
/// # Example
///
/// ```
/// use lex_automata_core::grammar::parse_grammar;
/// use lex_automata_core::lex::Token;
/// use lex_automata_core::slr::{SlrTable, parse};
///
/// let g = parse_grammar("E ::= E + T | T\nT ::= T * F | F\nF ::= ( E ) | id").unwrap();
/// let table = SlrTable::build(&g).unwrap();
/// let tok = |l: &str, p: &str| Token { lexeme: l.into(), pattern: Some(p.into()) };
/// // x + y * z  →  accepted.
/// let tokens = [
///     tok("x", "id"), tok("+", "plus"), tok("y", "id"),
///     tok("*", "times"), tok("z", "id"),
/// ];
/// assert!(parse(&table, &tokens).is_accept());
/// ```
pub fn parse(table: &SlrTable, tokens: &[Token]) -> ParseOutcome {
    let grammar = &table.grammar;
    let mut stack: Vec<usize> = vec![table.start_state()];
    let mut reductions: Vec<usize> = Vec::new();
    let mut position = 0;

    loop {
        let state = *stack.last().expect("state stack is never empty");

        // The current lookahead terminal: a resolved token, or `$` at the end.
        let lookahead = if position < tokens.len() {
            match resolve_terminal(grammar, &tokens[position]) {
                Some(terminal) => terminal,
                None => {
                    return ParseOutcome::Reject {
                        position,
                        found: tokens[position].lexeme.clone(),
                        state,
                        expected: table.expected_terminals(state),
                    };
                }
            }
        } else {
            END_MARKER.to_string()
        };

        match table.action(state, &lookahead) {
            Some(Action::Shift(next)) => {
                stack.push(next);
                position += 1;
            }
            Some(Action::Reduce(production)) => {
                let rule = grammar.production(production);
                for _ in 0..rule.body.len() {
                    stack.pop();
                }
                let exposed = *stack.last().expect("reduce underflowed the stack");
                match table.goto(exposed, &rule.head) {
                    Some(target) => stack.push(target),
                    None => {
                        // No GOTO for the reduced head — only reachable on a
                        // malformed table; treat as a syntax error.
                        return ParseOutcome::Reject {
                            position,
                            found: lookahead,
                            state: exposed,
                            expected: table.expected_terminals(exposed),
                        };
                    }
                }
                reductions.push(production);
            }
            Some(Action::Accept) => return ParseOutcome::Accept { reductions },
            None => {
                return ParseOutcome::Reject {
                    position,
                    found: lookahead,
                    state,
                    expected: table.expected_terminals(state),
                };
            }
        }
    }
}

impl fmt::Display for ParseOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseOutcome::Accept { reductions } => {
                write!(f, "accept ({} reductions)", reductions.len())
            }
            ParseOutcome::Reject {
                position, found, ..
            } => write!(f, "reject at token {position}: unexpected `{found}`"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::parse_grammar;
    use crate::slr::table::SlrTable;

    fn expr_table() -> SlrTable {
        let g = parse_grammar("E ::= E + T | T\nT ::= T * F | F\nF ::= ( E ) | id").unwrap();
        SlrTable::build(&g).unwrap()
    }

    fn tok(lexeme: &str, pattern: &str) -> Token {
        Token {
            lexeme: lexeme.into(),
            pattern: Some(pattern.into()),
        }
    }

    #[test]
    fn accepts_id_times_id_with_the_documented_reductions() {
        let table = expr_table();
        // id * id → reductions r6, r4, r6, r3, r2 (F→id, T→F, F→id, T→T*F, E→T).
        let tokens = [tok("x", "id"), tok("*", "times"), tok("y", "id")];
        let outcome = parse(&table, &tokens);
        assert_eq!(
            outcome,
            ParseOutcome::Accept {
                reductions: vec![6, 4, 6, 3, 2],
            },
        );
    }

    #[test]
    fn accepts_full_expression() {
        let table = expr_table();
        // x + y * z
        let tokens = [
            tok("x", "id"),
            tok("+", "plus"),
            tok("y", "id"),
            tok("*", "times"),
            tok("z", "id"),
        ];
        assert!(parse(&table, &tokens).is_accept());
    }

    #[test]
    fn rejects_id_plus_times_id_in_state_six() {
        let table = expr_table();
        // x + * z : after `+` (state 6) a `*` has no action.
        let tokens = [
            tok("x", "id"),
            tok("+", "plus"),
            tok("*", "times"),
            tok("z", "id"),
        ];
        match parse(&table, &tokens) {
            ParseOutcome::Reject {
                position,
                found,
                state,
                ..
            } => {
                assert_eq!(position, 2); // the `*`
                assert_eq!(found, "*");
                assert_eq!(state, 6);
            }
            other => panic!("expected reject, got {other:?}"),
        }
    }

    #[test]
    fn rejects_unbalanced_parentheses() {
        let table = expr_table();
        // ( x  — missing close paren, error at $.
        let tokens = [tok("(", "lparen"), tok("x", "id")];
        let outcome = parse(&table, &tokens);
        assert!(!outcome.is_accept());
        if let ParseOutcome::Reject { found, .. } = outcome {
            assert_eq!(found, "$");
        }
    }

    #[test]
    fn unknown_token_is_a_syntax_error() {
        let table = expr_table();
        let tokens = [tok("x", "id"), tok("%", "mod")];
        match parse(&table, &tokens) {
            ParseOutcome::Reject {
                position, found, ..
            } => {
                assert_eq!(position, 1);
                assert_eq!(found, "%"); // the raw lexeme, since it resolves to no terminal
            }
            other => panic!("expected reject, got {other:?}"),
        }
    }
}
