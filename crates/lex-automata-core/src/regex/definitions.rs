use std::{slice::Iter, str::Chars, vec::IntoIter};

use crate::regex::{RegexAst, RegexError};

pub struct Definition {
    pub name: String,
    pub regex: RegexAst,
}

struct LineWithColumnCount<'a> {
    chars: Chars<'a>,
    column: usize,
}

impl<'a> LineWithColumnCount<'a> {
    pub fn new(chars: Chars<'a>) -> Self {
        Self { chars, column: 0 }
    }

    pub fn from_line(line: &'a str) -> Self {
        Self::new(line.chars())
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
    pub fn new(lines: IntoIter<LineWithColumnCount<'a>>) -> Self {
        Self { lines, line: 0 }
    }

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

    while let Some(mut line) = state.next() {
        // Consume whitespaces
        let char = line.find(|c| !c.is_ascii_whitespace());

        // Continue if real char not found or comment line
        let Some(real_char) = char.filter(|c| *c != '#') else {
            continue;
        };

        if !real_char.is_alphabetic() {
            return Err(RegexError::InvalidName {
                name: real_char.to_string(),
                line: state.line,
                column: line.column,
            });
        }

        let begin_name_line = state.line;
        let begin_name_column = line.column;

        let mut name = vec![real_char];

        loop {
            let Some(char) = line.next() else {
                break;
            };

            // Extract letters, - and _ to name
            if char.is_alphabetic() || matches!(char, '-') || matches!(char, '_') {
                name.push(char);
            } else if char.is_ascii_whitespace() {
                // Expect whitespace
                break;
            } else {
                name.push(char);
                return Err(RegexError::InvalidName {
                    name: name.iter().collect(),
                    line: begin_name_line,
                    column: begin_name_column,
                });
            }
        }

        // Expect colon
        if !matches!(line.next(), Some(':')) {
            return Err(RegexError::MissingColon {
                line: state.line,
                column: line.column,
            });
        }

        // Consume next

        todo!();
    }

    todo!();
}
