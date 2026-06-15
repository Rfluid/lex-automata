//! ASCII transition-table renderers for a single DFA and for the lex table.
//!
//! Both render a matrix whose rows are state ids and whose columns are input
//! symbols; cells hold the next state id, or `-` for the implicit sink. The
//! start state is marked `->` and accepting states `*` in the leading column.
//! [`dfa_to_ascii`] adds a trailing `final` column; [`table_to_ascii`] adds a
//! trailing `pattern` column naming the winning pattern of each final state.

use crate::{Dfa, LexTable};

/// Render a [`Dfa`] as an aligned ASCII transition matrix.
///
/// Rows are states, columns are the DFA's alphabet, and the trailing `final`
/// column marks accepting states with `*`. This is the "na forma de tabela"
/// view of a per-definition automaton.
///
/// # Example
///
/// ```
/// use lex_automata_core::{Node, dfa_from_regex};
/// use lex_automata_core::viz::dfa_to_ascii;
///
/// let text = dfa_to_ascii(&dfa_from_regex(&Node::Literal('a')));
/// assert!(text.starts_with("state"));
/// assert!(text.contains("final"));
/// ```
pub fn dfa_to_ascii(dfa: &Dfa) -> String {
    let alphabet: Vec<char> = dfa.alphabet().into_iter().collect();

    let mut grid: Vec<Vec<String>> = Vec::with_capacity(dfa.state_count() + 1);

    let mut header = Vec::with_capacity(alphabet.len() + 2);
    header.push("state".to_string());
    header.extend(alphabet.iter().map(char::to_string));
    header.push("final".to_string());
    grid.push(header);

    for state in 0..dfa.state_count() {
        let mut row = Vec::with_capacity(alphabet.len() + 2);
        let marker = if state == dfa.start() { "->" } else { "" };
        row.push(format!("{marker}{state}"));
        for &symbol in &alphabet {
            match dfa.transition(state, symbol) {
                Some(target) => row.push(target.to_string()),
                None => row.push("-".to_string()),
            }
        }
        row.push(if dfa.is_accepting(state) {
            "*".to_string()
        } else {
            String::new()
        });
        grid.push(row);
    }

    render_grid(&grid, alphabet.len())
}

/// Render a [`LexTable`] as an aligned ASCII transition matrix.
///
/// # Example
///
/// ```
/// use lex_automata_core::{parse_definitions, compile_definitions};
/// use lex_automata_core::viz::table_to_ascii;
///
/// let table = compile_definitions(&parse_definitions("p: ab").unwrap());
/// let text = table_to_ascii(&table);
/// assert!(text.contains("state"));
/// assert!(text.contains("pattern"));
/// ```
pub fn table_to_ascii(table: &LexTable) -> String {
    let symbol_count = table.alphabet.len();

    let mut grid: Vec<Vec<String>> = Vec::with_capacity(table.state_count() + 1);

    let mut header = Vec::with_capacity(symbol_count + 2);
    header.push("state".to_string());
    header.extend(table.alphabet.iter().map(char::to_string));
    header.push("pattern".to_string());
    grid.push(header);

    for state in 0..table.state_count() {
        let mut row = Vec::with_capacity(symbol_count + 2);
        let marker = match (state == table.start, table.pattern_at(state).is_some()) {
            (true, true) => "->*",
            (true, false) => "->",
            (false, true) => "*",
            (false, false) => "",
        };
        row.push(format!("{marker}{state}"));
        for &symbol in &table.alphabet {
            match table.next_state(state, symbol) {
                Some(target) => row.push(target.to_string()),
                None => row.push("-".to_string()),
            }
        }
        row.push(table.pattern_at(state).unwrap_or("").to_string());
        grid.push(row);
    }

    render_grid(&grid, symbol_count)
}

/// Render a grid (header row + body rows) as an aligned table: the state
/// column is right-aligned and walled off with `|`, then `symbol_count`
/// right-aligned symbol columns, then a `|` and the left-aligned trailing
/// column. Trailing pad is trimmed so there is no dangling whitespace.
fn render_grid(grid: &[Vec<String>], symbol_count: usize) -> String {
    let columns = grid[0].len();

    let mut widths = vec![0usize; columns];
    for row in grid {
        for (i, cell) in row.iter().enumerate() {
            widths[i] = widths[i].max(cell.chars().count());
        }
    }

    let render_row = |row: &[String]| -> String {
        let mut parts: Vec<String> = Vec::with_capacity(columns + 2);
        parts.push(format!("{:>width$}", row[0], width = widths[0]));
        parts.push("|".to_string());
        for i in 1..=symbol_count {
            parts.push(format!("{:>width$}", row[i], width = widths[i]));
        }
        parts.push("|".to_string());
        parts.push(format!(
            "{:<width$}",
            row[columns - 1],
            width = widths[columns - 1]
        ));
        parts.join(" ")
    };

    let header_line = render_row(&grid[0]).trim_end().to_string();
    let rule = "-".repeat(header_line.chars().count());

    let mut out = String::new();
    out.push_str(&header_line);
    out.push('\n');
    out.push_str(&rule);
    out.push('\n');
    for row in &grid[1..] {
        out.push_str(render_row(row).trim_end());
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Node, RepeatKind, compile_definitions, dfa_from_regex, parse_definitions};

    fn table(src: &str) -> LexTable {
        compile_definitions(&parse_definitions(src).unwrap())
    }

    #[test]
    fn renders_aligned_matrix_for_a_two_symbol_table() {
        // `ab`: 0 -a-> 1 -b-> 2(accept "p"). Three states, alphabet {a, b}.
        let text = table_to_ascii(&table("p: ab"));
        let expected = "\
state | a b | pattern
---------------------
  ->0 | 1 - |
    1 | - 2 |
   *2 | - - | p
";
        assert_eq!(text, expected);
    }

    #[test]
    fn start_and_accept_on_one_state_uses_combined_marker() {
        // `a*` is a single state that is both start and accepting.
        let text = table_to_ascii(&table("p: a*"));
        assert!(text.contains("->*0"));
        assert!(text.trim_end().ends_with("| p"));
    }

    #[test]
    fn header_then_dashed_rule_then_one_row_per_state() {
        let t = table("num: [0-9]+");
        let text = table_to_ascii(&t);
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].starts_with("state"));
        assert!(lines[1].chars().all(|c| c == '-'));
        assert_eq!(lines.len(), 2 + t.state_count());
    }

    #[test]
    fn dfa_matrix_marks_start_and_final_columns() {
        // `ab`: 0 -a-> 1 -b-> 2(accept). DFA has no pattern column, a `final`
        // column instead.
        let dfa = dfa_from_regex(&Node::Concat(
            Box::new(Node::Literal('a')),
            Box::new(Node::Literal('b')),
        ));
        let text = dfa_to_ascii(&dfa);
        let expected = "\
state | a b | final
-------------------
  ->0 | 1 - |
    1 | - 2 |
    2 | - - | *
";
        assert_eq!(text, expected);
    }

    #[test]
    fn dfa_matrix_handles_self_loop_on_kleene_star() {
        // `a*`: one state, both start and accepting, self-loop on 'a'.
        let dfa = dfa_from_regex(&Node::Repeat(
            RepeatKind::ZeroOrMore,
            Box::new(Node::Literal('a')),
        ));
        let text = dfa_to_ascii(&dfa);
        assert!(text.contains("->0"));
        assert!(text.trim_end().ends_with("| *"));
    }
}
