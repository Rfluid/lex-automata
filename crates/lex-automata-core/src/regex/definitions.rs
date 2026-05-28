use std::{collections::HashMap, str::Chars, vec::IntoIter};

use crate::regex::{Parser, ParserError, RegexAst, RegexError, TokenError, Tokenizer};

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
