//! Parser for the context-free grammar file format (part 2).
//!
//! The format is line-oriented (see
//! [`docs/reference/grammar-format.md`]): every non-blank, non-comment line
//! is a production `head ::= body { "|" body }`. Symbols inside a body are
//! whitespace-separated; `&` is ε; `|` separates alternatives that share the
//! head. Classification is structural — a symbol is a non-terminal iff it is
//! some production's head — so the parser runs in two passes: collect the
//! heads, then build typed [`Symbol`]s.
//!
//! [`docs/reference/grammar-format.md`]: ../../../../../docs/reference/grammar-format.md

use std::collections::BTreeSet;

use crate::grammar::error::GrammarError;
use crate::grammar::grammar::{END_MARKER, Grammar, Production, Symbol};

/// The `::=` token that separates a production's head from its body.
const SEPARATOR: &str = "::=";
/// The ε-marker used for an empty body.
const EPSILON: &str = "&";
/// The alternative separator inside a body.
const ALTERNATIVE: char = '|';

/// One alternative before symbols are typed — the head plus the raw symbol
/// names, in source order.
struct RawProduction {
    head: String,
    body: Vec<String>,
    line: usize,
}

/// Parse a grammar definitions file into an augmented [`Grammar`].
///
/// Per [`docs/reference/grammar-format.md`], the input is a UTF-8 text file
/// where every non-blank, non-comment line has the form
/// `head ::= alt { "|" alt }`. The start symbol is the head of the first
/// production; the grammar is augmented with `S' → S` (production 0).
///
/// # Algorithm
///
/// 1. **Pass 1** — walk the lines (1-based), skipping blanks and `#`
///    comments. Split each line on the first `::=`; the head is the trimmed
///    left part, the right part splits on `|` into alternatives. Each
///    alternative's symbols are its whitespace-separated tokens; a lone `&`
///    means ε (empty body). Collect every head into the non-terminal set.
/// 2. **Pass 2** — re-type each raw symbol: a name that is some head is a
///    [`Symbol::NonTerminal`], otherwise a [`Symbol::Terminal`].
/// 3. Hand the typed productions to [`Grammar::new`], which augments and
///    computes the terminal/non-terminal sets.
///
/// # Errors
///
/// Returns the first [`GrammarError`]: a line missing `::=`, an empty head,
/// an empty body that is not `&`, a use of the reserved `$`, or a file with
/// no productions. Line numbers are 1-based and refer to the source file.
///
/// # Example
///
/// ```
/// use lex_automata_core::grammar::parse_grammar;
///
/// let g = parse_grammar("E ::= E + T | T\nT ::= id").unwrap();
/// assert_eq!(g.start(), "E");
/// assert!(g.is_terminal("+"));
/// assert!(g.is_terminal("id"));
/// assert!(g.is_nonterminal("T"));
/// // Three source productions (E→E+T, E→T, T→id) plus the augmentation.
/// assert_eq!(g.productions().len(), 4);
/// ```
pub fn parse_grammar(src: &str) -> Result<Grammar, GrammarError> {
    let mut raws: Vec<RawProduction> = Vec::new();

    for (index, raw_line) in src.lines().enumerate() {
        let line = index + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let Some(separator_at) = trimmed.find(SEPARATOR) else {
            return Err(GrammarError::MissingSeparator { line });
        };

        let head = trimmed[..separator_at].trim().to_string();
        if head.is_empty() {
            return Err(GrammarError::EmptyHead { line });
        }

        let body_text = &trimmed[separator_at + SEPARATOR.len()..];
        for alternative in body_text.split(ALTERNATIVE) {
            let symbols: Vec<String> = alternative.split_whitespace().map(str::to_string).collect();

            // A lone `&` (or, defensively, several) is the ε-body.
            let is_epsilon = !symbols.is_empty() && symbols.iter().all(|s| s == EPSILON);
            if symbols.is_empty() {
                return Err(GrammarError::EmptyBody { line });
            }
            if symbols.iter().any(|s| s == END_MARKER) {
                return Err(GrammarError::ReservedEndMarker { line });
            }

            raws.push(RawProduction {
                head: head.clone(),
                body: if is_epsilon { Vec::new() } else { symbols },
                line,
            });
        }
    }

    if raws.is_empty() {
        return Err(GrammarError::NoProductions);
    }

    // Pass 1 result: the set of heads is the non-terminal universe.
    let heads: BTreeSet<&str> = raws.iter().map(|r| r.head.as_str()).collect();

    // Pass 2: re-type symbols now that we know every head.
    let productions: Vec<Production> = raws
        .iter()
        .map(|raw| Production {
            head: raw.head.clone(),
            body: raw
                .body
                .iter()
                .map(|name| {
                    if heads.contains(name.as_str()) {
                        Symbol::NonTerminal(name.clone())
                    } else {
                        Symbol::Terminal(name.clone())
                    }
                })
                .collect(),
        })
        .collect();

    let _ = raws.first().map(|r| r.line); // line kept for future diagnostics
    Ok(Grammar::new(productions))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(name: &str) -> Symbol {
        Symbol::Terminal(name.to_string())
    }
    fn nt(name: &str) -> Symbol {
        Symbol::NonTerminal(name.to_string())
    }

    #[test]
    fn parses_expression_grammar() {
        let g = parse_grammar("E ::= E + T | T\nT ::= T * F | F\nF ::= ( E ) | id").unwrap();
        assert_eq!(g.start(), "E");
        // 6 source productions + augmentation.
        assert_eq!(g.productions().len(), 7);
        assert_eq!(g.production(0).head, "E'");
        // Production 1 is E → E + T.
        assert_eq!(g.production(1).head, "E");
        assert_eq!(g.production(1).body, vec![nt("E"), t("+"), nt("T")]);
        assert_eq!(
            g.terminals().iter().cloned().collect::<Vec<_>>(),
            vec![
                "(".to_string(),
                ")".to_string(),
                "*".to_string(),
                "+".to_string(),
                "id".to_string()
            ]
        );
    }

    #[test]
    fn alternatives_expand_to_separate_productions() {
        let g = parse_grammar("A ::= a | b | c").unwrap();
        // 3 alternatives + augmentation.
        assert_eq!(g.productions().len(), 4);
        let bodies: Vec<_> = g
            .productions_for("A")
            .map(|i| g.production(i).clone())
            .collect();
        assert_eq!(bodies.len(), 3);
        assert_eq!(bodies[0].body, vec![t("a")]);
        assert_eq!(bodies[2].body, vec![t("c")]);
    }

    #[test]
    fn ampersand_is_epsilon() {
        let g = parse_grammar("A ::= a A | &").unwrap();
        let bodies: Vec<_> = g
            .productions_for("A")
            .map(|i| g.production(i).clone())
            .collect();
        assert!(bodies.iter().any(|p| p.is_epsilon()));
        assert!(bodies.iter().any(|p| p.body == vec![t("a"), nt("A")]));
    }

    #[test]
    fn blank_and_comment_lines_are_ignored() {
        let g = parse_grammar("\n# a comment\nS ::= a\n\n# trailing\n").unwrap();
        assert_eq!(g.start(), "S");
        assert_eq!(g.productions().len(), 2);
    }

    #[test]
    fn first_head_is_the_start_symbol() {
        let g = parse_grammar("First ::= Second\nSecond ::= x").unwrap();
        assert_eq!(g.start(), "First");
    }

    #[test]
    fn missing_separator_errors_with_line() {
        assert_eq!(
            parse_grammar("E ::= a\nT is wrong"),
            Err(GrammarError::MissingSeparator { line: 2 }),
        );
    }

    #[test]
    fn empty_head_errors() {
        assert_eq!(
            parse_grammar("::= a"),
            Err(GrammarError::EmptyHead { line: 1 }),
        );
    }

    #[test]
    fn empty_body_errors() {
        // `A ::= a |` — the second alternative is empty (and not `&`).
        assert_eq!(
            parse_grammar("A ::= a |"),
            Err(GrammarError::EmptyBody { line: 1 }),
        );
    }

    #[test]
    fn dollar_is_reserved() {
        assert_eq!(
            parse_grammar("S ::= a $ b"),
            Err(GrammarError::ReservedEndMarker { line: 1 }),
        );
    }

    #[test]
    fn no_productions_errors() {
        assert_eq!(
            parse_grammar("# only comments\n\n"),
            Err(GrammarError::NoProductions)
        );
    }
}
