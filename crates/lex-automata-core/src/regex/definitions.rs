use std::{collections::HashMap, str::Chars, vec::IntoIter};

use crate::regex::{Parser, ParserError, RegexAst, RegexError, TokenError, Tokenizer};

/// One named regex pulled out of a definitions file.
///
/// The `name` matches the grammar `letter { letter | digit | "_" | "-" }`
/// from [`docs/reference/input-format.md`](../../../../../docs/reference/input-format.md);
/// `regex` is the AST produced by [`crate::regex::Parser`] for the
/// right-hand side. The position of the definition in the returned
/// `Vec<Definition>` is its `declaration_index` — Phase 4's ε-union uses
/// it for tie-breaking in Phase 5's subset construction.
///
/// # Example
///
/// ```
/// use lex_automata_core::regex::{Node, parse_definitions};
///
/// let defs = parse_definitions("id: a").unwrap();
/// assert_eq!(defs[0].name, "id");
/// assert_eq!(defs[0].regex, Node::Literal('a'));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Definition {
    pub name: String,
    pub regex: RegexAst,
}

struct LineWithColumnCount<'a> {
    chars: Chars<'a>,
    column: usize,
}

impl<'a> LineWithColumnCount<'a> {
    pub fn from_line(line: &'a str) -> Self {
        Self {
            chars: line.chars(),
            column: 0,
        }
    }

    /// Look at the next character without consuming it. `column` is left
    /// unchanged — it only advances on a successful [`Self::next`].
    pub fn peek(&self) -> Option<char> {
        self.chars.clone().next()
    }
}

impl<'a> Iterator for LineWithColumnCount<'a> {
    type Item = char;

    fn next(&mut self) -> Option<Self::Item> {
        let next = self.chars.next();
        if next.is_some() {
            self.column += 1;
        }
        next
    }
}

struct ParseDefinitionsState<'a> {
    lines: IntoIter<LineWithColumnCount<'a>>,
    pub line: usize,
}

impl<'a> ParseDefinitionsState<'a> {
    pub fn from_lines(src: &'a str) -> Self {
        let lines: Vec<LineWithColumnCount<'a>> =
            src.lines().map(LineWithColumnCount::from_line).collect();

        Self {
            lines: lines.into_iter(),
            line: 0,
        }
    }
}

impl<'a> Iterator for ParseDefinitionsState<'a> {
    type Item = LineWithColumnCount<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let next = self.lines.next();

        if next.is_some() {
            self.line += 1;
        }

        next
    }
}

/// Parse a regex-definitions file into a list of named patterns.
///
/// This is the file-level driver of the regex front-end. Per
/// [`docs/reference/input-format.md`](../../../../../docs/reference/input-format.md),
/// the input is a UTF-8 text file where every non-blank, non-comment line
/// has the form `<name>: <regular expression>`:
///
/// ```text
/// file       = { line } ;
/// line       = blank | comment | definition ;
/// blank      = { space } NEWLINE ;
/// comment    = { space } "#" { not-newline } NEWLINE ;
/// definition = { space } name { space } ":" { space } regex { space } NEWLINE ;
/// name       = letter { letter | digit | "_" | "-" } ;
/// ```
///
/// The tokenizer and the recursive-descent [`crate::regex::Parser`] handle
/// the right-hand side. This function only orchestrates: it splits the
/// input into lines, classifies each one (blank / comment / definition),
/// peels off the name and the `:`, hands the rest to the regex parser, and
/// stitches the results into a `Vec<Definition>` in source order.
///
/// # Algorithm
///
/// 1. Walk `src` line by line with a 1-based line counter. `\r\n` is
///    normalised to `\n` so positions stay correct on Windows files.
/// 2. Skip leading whitespace on each line. If the line is empty or starts
///    with `#`, classify it as blank/comment and continue.
/// 3. Read the name: one `letter` followed by `letter | digit | "_" | "-"`.
///    Anything else at the start of a definition raises
///    [`RegexError::InvalidName`].
/// 4. Skip whitespace, expect `:`, otherwise raise
///    [`RegexError::MissingColon`] at the column where the colon was
///    required.
/// 5. Look the name up in a `HashMap<String, usize>` of (name → first
///    declaration line). On collision raise [`RegexError::DuplicateName`]
///    with the original line so the caller can diff the two.
/// 6. Slice out the right-hand side, hand it to
///    [`crate::regex::Tokenizer::tokenize`] and then
///    [`crate::regex::Parser::parse`]. Errors from those layers are wrapped
///    in [`RegexError::Token`] / [`RegexError::Parser`] with the `line` and
///    `column` fields shifted from the per-RHS coordinates to file-level
///    coordinates.
/// 7. Push `Definition { name, regex }` and continue.
///
/// Definitions are returned in source order; the index in the returned
/// `Vec` is the `declaration_index` referenced in later phases
/// (Phase 4's ε-union uses it for tie-breaking in Phase 5's subset
/// construction).
///
/// # Errors
///
/// Returns the first [`RegexError`] encountered; parsing is non-recoverable
/// once an error is raised. Positions are 1-based and refer to the
/// original `src`, not the sliced right-hand side. The CLI is responsible
/// for prepending the source path when rendering — this crate performs no
/// I/O and does not know the path.
///
/// # Example
///
/// ```
/// use lex_automata_core::regex::parse_definitions;
///
/// let defs = parse_definitions("id: a\nnum: 0").unwrap();
/// assert_eq!(defs.len(), 2);
/// assert_eq!(defs[0].name, "id");
/// assert_eq!(defs[1].name, "num");
/// ```
pub fn parse_definitions(src: &str) -> Result<Vec<Definition>, RegexError> {
    let mut state = ParseDefinitionsState::from_lines(src);
    let mut first_declarations: HashMap<String, usize> = HashMap::new();
    let mut definitions: Vec<Definition> = Vec::new();

    while let Some(mut line) = state.next() {
        // Consume leading whitespace; first_char is the first non-ws char.
        let Some(first_char) = line.find(|c| !c.is_ascii_whitespace()) else {
            // Blank line.
            continue;
        };
        if first_char == '#' {
            // Comment line.
            continue;
        }

        // Names must start with an ASCII letter (`a..z | A..Z`).
        if !first_char.is_ascii_alphabetic() {
            return Err(RegexError::InvalidName {
                name: first_char.to_string(),
                line: state.line,
                column: line.column,
            });
        }

        let begin_name_line = state.line;
        let begin_name_column = line.column;

        let mut name = String::from(first_char);

        // Read remaining name characters. We peek so that the separator
        // (whitespace, `:`, or an invalid char) stays in the stream for the
        // colon-expecting step below.
        loop {
            let Some(c) = line.peek() else { break };

            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                name.push(c);
                line.next();
            } else if c.is_ascii_whitespace() || c == ':' {
                // End of name. Leave the separator in the stream.
                break;
            } else {
                // Anything else is an illegal name character. Consume it
                // so the name in the error message includes the offender.
                name.push(c);
                line.next();
                return Err(RegexError::InvalidName {
                    name,
                    line: begin_name_line,
                    column: begin_name_column,
                });
            }
        }

        // Skip whitespace between name and colon, then require `:`.
        // Capture the "after the last name char" column up front so we can
        // point at it if the line ends with no colon at all.
        let after_name_column = line.column + 1;
        match line.find(|c| !c.is_ascii_whitespace()) {
            Some(':') => {}
            Some(_) => {
                return Err(RegexError::MissingColon {
                    line: state.line,
                    column: line.column,
                });
            }
            None => {
                return Err(RegexError::MissingColon {
                    line: state.line,
                    column: after_name_column,
                });
            }
        }

        // Duplicate check before we burn cycles tokenizing the RHS.
        if let Some(&first_line) = first_declarations.get(&name) {
            return Err(RegexError::DuplicateName {
                name,
                line: begin_name_line,
                column: begin_name_column,
                first_line,
            });
        }

        // The RHS is whatever remains on this line. `line.column` now
        // points at the colon, so the first RHS char sits at column + 1
        // (this may be one past EOL, which is fine — `rhs` is just empty).
        let rhs_base_column = line.column + 1;
        let rhs: String = line.collect();

        let tokens = Tokenizer::new(rhs)
            .tokenize()
            .map_err(|source| RegexError::Token {
                source: shift_token_error(source, state.line, rhs_base_column),
            })?;
        let regex = Parser::new(tokens)
            .parse()
            .map_err(|source| RegexError::Parser {
                source: shift_parser_error(source, state.line, rhs_base_column),
            })?;

        first_declarations.insert(name.clone(), begin_name_line);
        definitions.push(Definition { name, regex });
    }

    Ok(definitions)
}

/// Re-base a `(line, column)` pair from the tokenizer's local coordinates
/// (the RHS is fed in as a fresh string at `(1, 1)`) onto file-level
/// coordinates. A definition's RHS is single-line in practice, so any
/// `line > 1` from the inner parser would mean the RHS spilled across a
/// newline (it cannot today); we still re-base it defensively.
fn shift_position(
    line: usize,
    column: usize,
    base_line: usize,
    base_column: usize,
) -> (usize, usize) {
    let file_line = base_line + line.saturating_sub(1);
    let file_column = if line == 1 {
        base_column + column.saturating_sub(1)
    } else {
        column
    };
    (file_line, file_column)
}

fn shift_token_error(err: TokenError, base_line: usize, base_column: usize) -> TokenError {
    match err {
        TokenError::TrailingBackslash { line, column } => {
            let (l, c) = shift_position(line, column, base_line, base_column);
            TokenError::TrailingBackslash { line: l, column: c }
        }
    }
}

fn shift_parser_error(err: ParserError, base_line: usize, base_column: usize) -> ParserError {
    match err {
        ParserError::UnbalancedParen { line, column } => {
            let (l, c) = shift_position(line, column, base_line, base_column);
            ParserError::UnbalancedParen { line: l, column: c }
        }
        ParserError::UnbalancedBracket { line, column } => {
            let (l, c) = shift_position(line, column, base_line, base_column);
            ParserError::UnbalancedBracket { line: l, column: c }
        }
        ParserError::DanglingOperator { op, line, column } => {
            let (l, c) = shift_position(line, column, base_line, base_column);
            ParserError::DanglingOperator {
                op,
                line: l,
                column: c,
            }
        }
        ParserError::EmptyGroup { line, column } => {
            let (l, c) = shift_position(line, column, base_line, base_column);
            ParserError::EmptyGroup { line: l, column: c }
        }
        ParserError::EmptyCharClass { line, column } => {
            let (l, c) = shift_position(line, column, base_line, base_column);
            ParserError::EmptyCharClass { line: l, column: c }
        }
        ParserError::InvalidRange {
            lo,
            hi,
            line,
            column,
        } => {
            let (l, c) = shift_position(line, column, base_line, base_column);
            ParserError::InvalidRange {
                lo,
                hi,
                line: l,
                column: c,
            }
        }
        ParserError::UnexpectedToken {
            found,
            line,
            column,
        } => {
            let (l, c) = shift_position(line, column, base_line, base_column);
            ParserError::UnexpectedToken {
                found,
                line: l,
                column: c,
            }
        }
        ParserError::UnexpectedEndOfInput => ParserError::UnexpectedEndOfInput,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regex::{Node, RepeatKind, TokenKind};

    /// Build the expected AST for a regex RHS by running the same
    /// tokenizer + parser the implementation uses. This anchors every
    /// happy-path test to the source-of-truth grammar rather than to a
    /// hand-written `Node` tree that would have to be hand-rebuilt every
    /// time the parser's associativity changes.
    fn ast(rhs: &str) -> RegexAst {
        let tokens = Tokenizer::new(rhs.to_string())
            .tokenize()
            .expect("tokenizer error in test fixture");
        Parser::new(tokens)
            .parse()
            .expect("parser error in test fixture")
    }

    // -------- happy paths --------

    #[test]
    fn parses_single_definition() {
        let defs = parse_definitions("id: a").unwrap();
        assert_eq!(
            defs,
            vec![Definition {
                name: "id".to_string(),
                regex: Node::Literal('a'),
            }],
        );
    }

    #[test]
    fn parses_example1_id_and_num() {
        // Exemplo 1 from `docs/reference/input-format.md`.
        let src = "\
# Identifiers and numbers (Exemplo 1 from the assignment).
id:  [a-zA-Z]([a-zA-Z] | [0-9])*
num: [1-9]([0-9])* | 0
";
        let defs = parse_definitions(src).unwrap();
        assert_eq!(defs.len(), 2);
        assert_eq!(defs[0].name, "id");
        assert_eq!(defs[0].regex, ast("[a-zA-Z]([a-zA-Z] | [0-9])*"));
        assert_eq!(defs[1].name, "num");
        assert_eq!(defs[1].regex, ast("[1-9]([0-9])* | 0"));
    }

    #[test]
    fn parses_example2_er1_and_er2() {
        // Exemplo 2 from `docs/reference/input-format.md`.
        let src = "\
er1: a?(a | b)+
er2: b?(a | b)+
";
        let defs = parse_definitions(src).unwrap();
        assert_eq!(defs.len(), 2);
        assert_eq!(defs[0].name, "er1");
        assert_eq!(defs[0].regex, ast("a?(a | b)+"));
        assert_eq!(defs[1].name, "er2");
        assert_eq!(defs[1].regex, ast("b?(a | b)+"));
    }

    #[test]
    fn empty_input_yields_no_definitions() {
        assert_eq!(parse_definitions("").unwrap(), vec![]);
    }

    #[test]
    fn blank_lines_are_ignored() {
        let defs = parse_definitions("\n\nid: a\n\n\nnum: 0\n").unwrap();
        assert_eq!(defs.len(), 2);
        assert_eq!(defs[0].name, "id");
        assert_eq!(defs[1].name, "num");
    }

    #[test]
    fn comment_lines_are_ignored() {
        let defs = parse_definitions("# leading comment\nid: a\n# trailing comment\n").unwrap();
        assert_eq!(defs.len(), 1);
        assert_eq!(defs[0].name, "id");
    }

    #[test]
    fn leading_whitespace_before_name_is_allowed() {
        let defs = parse_definitions("   id: a").unwrap();
        assert_eq!(defs[0].name, "id");
    }

    #[test]
    fn whitespace_around_colon_is_allowed() {
        let defs = parse_definitions("id  :   a").unwrap();
        assert_eq!(defs[0].name, "id");
        assert_eq!(defs[0].regex, Node::Literal('a'));
    }

    #[test]
    fn whitespace_inside_rhs_is_ignored() {
        // The tokenizer strips ASCII whitespace; "a | b" and "a|b" must
        // produce identical ASTs.
        let with_spaces = parse_definitions("x: a | b").unwrap();
        let without = parse_definitions("x: a|b").unwrap();
        assert_eq!(with_spaces, without);
    }

    #[test]
    fn definitions_are_returned_in_source_order() {
        let defs = parse_definitions("c: 1\na: 2\nb: 3").unwrap();
        let names: Vec<_> = defs.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, vec!["c", "a", "b"]);
    }

    #[test]
    fn name_with_underscore_and_dash_is_accepted() {
        let defs = parse_definitions("my_name-2: a").unwrap();
        assert_eq!(defs[0].name, "my_name-2");
    }

    // -------- file-level errors --------

    #[test]
    fn missing_colon_when_separator_is_a_non_colon_char() {
        // `id +` — there's no `:`, the `+` is what we hit instead.
        assert_eq!(
            parse_definitions("id +"),
            Err(RegexError::MissingColon { line: 1, column: 4 }),
        );
    }

    #[test]
    fn missing_colon_when_line_ends_after_the_name() {
        // `id` — no `:` at all. Column points at the position right after
        // the last name character (where the colon was expected).
        assert_eq!(
            parse_definitions("id"),
            Err(RegexError::MissingColon { line: 1, column: 3 }),
        );
    }

    #[test]
    fn missing_colon_reports_line_after_blank_and_comment_skips() {
        // Verify the line counter doesn't desync when blanks/comments
        // precede the error.
        assert_eq!(
            parse_definitions("\n# c\nid"),
            Err(RegexError::MissingColon { line: 3, column: 3 }),
        );
    }

    #[test]
    fn duplicate_name_reports_first_declaration_line() {
        assert_eq!(
            parse_definitions("id: a\nid: b"),
            Err(RegexError::DuplicateName {
                name: "id".to_string(),
                line: 2,
                column: 1,
                first_line: 1,
            }),
        );
    }

    #[test]
    fn invalid_name_starts_with_digit() {
        assert_eq!(
            parse_definitions("1foo: a"),
            Err(RegexError::InvalidName {
                name: "1".to_string(),
                line: 1,
                column: 1,
            }),
        );
    }

    #[test]
    fn invalid_name_contains_illegal_char() {
        // `!` is not in the name char class. The reported name includes
        // the offender so the user can see what tripped the check.
        assert_eq!(
            parse_definitions("fo!o: a"),
            Err(RegexError::InvalidName {
                name: "fo!".to_string(),
                line: 1,
                column: 1,
            }),
        );
    }

    #[test]
    fn reserved_name_erro_bang_is_rejected() {
        // `erro!` is reserved for the error-token sentinel in the output
        // format (see `docs/reference/input-format.md`). It is rejected
        // naturally because `!` is not a name character.
        assert_eq!(
            parse_definitions("erro!: a"),
            Err(RegexError::InvalidName {
                name: "erro!".to_string(),
                line: 1,
                column: 1,
            }),
        );
    }

    // -------- token / parser errors are wrapped with file-level positions --------

    #[test]
    fn wraps_token_error_with_file_line_and_column() {
        // Trailing `\` on the third non-skipped line. The tokenizer would
        // report (1, 3) inside the RHS; the wrapper must shift to the
        // file-level (3, 5).
        //
        // Line 3 is `c: z\` — `c`=1, `:`=2, ` `=3, `z`=4, `\`=5.
        let src = "a: x\nb: y\nc: z\\";
        assert_eq!(
            parse_definitions(src),
            Err(RegexError::Token {
                source: TokenError::TrailingBackslash { line: 3, column: 5 },
            }),
        );
    }

    #[test]
    fn wraps_parser_error_with_file_line_and_column() {
        // `d: (a` on line 4. The unmatched `(` is at file column 4.
        let src = "a: x\nb: y\nc: z\nd: (a";
        assert_eq!(
            parse_definitions(src),
            Err(RegexError::Parser {
                source: ParserError::UnbalancedParen { line: 4, column: 4 },
            }),
        );
    }

    #[test]
    fn wraps_parser_error_for_dangling_postfix_in_rhs() {
        // `id: *` — the `*` cannot start an atom; surfaces as
        // UnexpectedToken at the column of the `*`.
        assert_eq!(
            parse_definitions("id: *"),
            Err(RegexError::Parser {
                source: ParserError::UnexpectedToken {
                    found: TokenKind::Star,
                    line: 1,
                    column: 5,
                },
            }),
        );
    }

    #[test]
    fn empty_rhs_surfaces_unexpected_end_of_input() {
        // `id:` with nothing after the colon — the parser sees an empty
        // token stream and returns UnexpectedEndOfInput (no position).
        assert_eq!(
            parse_definitions("id:"),
            Err(RegexError::Parser {
                source: ParserError::UnexpectedEndOfInput,
            }),
        );
    }

    #[test]
    fn parser_error_on_second_line_uses_second_line_number() {
        // A clean first line followed by a malformed second line. Verifies
        // the line counter advances correctly across successful lines.
        //
        // Line 2 is `bad: [z-a]` — the invalid range `z-a` has `lo > hi`.
        // The parser reports the position of `hi`, which is the `a` at
        // RHS column 9 → file column 11.
        let src = "good: a\nbad: [z-a]";
        assert_eq!(
            parse_definitions(src),
            Err(RegexError::Parser {
                source: ParserError::InvalidRange {
                    lo: 'z',
                    hi: 'a',
                    line: 2,
                    column: 9,
                },
            }),
        );
    }

    #[test]
    fn repeat_kind_round_trips_through_definitions() {
        // Sanity: a postfix operator survives the file-level pass intact.
        let defs = parse_definitions("p: a*").unwrap();
        assert_eq!(
            defs[0].regex,
            Node::Repeat(RepeatKind::ZeroOrMore, Box::new(Node::Literal('a'))),
        );
    }
}
