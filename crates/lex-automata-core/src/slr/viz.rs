//! Visualization for the SLR artefacts (part 2) — assignment requirement
//! that the analysis table "be visualizable".
//!
//! Two artefacts, two formats each:
//!
//! - the **LR(0) automaton** (item sets + GOTO edges), rendered from a
//!   [`Grammar`] — `ascii` lists each state's items and transitions, `dot`
//!   draws the state graph with item-set labels;
//! - the **SLR parse table** (ACTION/GOTO), rendered from an [`SlrTable`] —
//!   `ascii` is the familiar matrix, `dot` draws the shift/goto transition
//!   graph with reduce/accept annotations.
//!
//! All renderers are deterministic (sorted rows/columns) so they snapshot
//! cleanly.

use std::fmt::Write as _;

use crate::grammar::grammar::{Grammar, Symbol};
use crate::slr::items::{Item, Lr0Automaton};
use crate::slr::table::SlrTable;

/// Render an LR(0) item `A → α • β`.
fn render_item(grammar: &Grammar, item: &Item) -> String {
    let production = grammar.production(item.production);
    let mut out = format!("{} ->", production.head);
    for (i, symbol) in production.body.iter().enumerate() {
        if i == item.dot {
            out.push_str(" .");
        }
        let _ = write!(out, " {symbol}");
    }
    if item.dot >= production.body.len() {
        out.push_str(" .");
    }
    out
}

/// GOTO columns: every non-terminal except the augmented start, sorted.
fn goto_columns(grammar: &Grammar) -> Vec<String> {
    grammar
        .nonterminals()
        .iter()
        .filter(|n| *n != grammar.augmented_start())
        .cloned()
        .collect()
}

/// ACTION columns: the terminals, sorted, with `$` last.
fn action_columns(grammar: &Grammar) -> Vec<String> {
    let mut columns: Vec<String> = grammar.terminals().iter().cloned().collect();
    columns.push("$".to_string());
    columns
}

/// The LR(0) automaton as an ASCII listing: each state's items then its
/// outgoing GOTO edges.
pub fn automaton_to_ascii(grammar: &Grammar) -> String {
    let automaton = Lr0Automaton::build(grammar);
    let mut out = String::new();
    for (state, items) in automaton.states.iter().enumerate() {
        let _ = writeln!(out, "I{state}:");
        for item in items {
            let _ = writeln!(out, "  {}", render_item(grammar, item));
        }
        let mut edges: Vec<(&Symbol, usize)> = automaton
            .transitions
            .iter()
            .filter(|((from, _), _)| *from == state)
            .map(|((_, symbol), &to)| (symbol, to))
            .collect();
        edges.sort_by(|a, b| a.0.name().cmp(b.0.name()));
        for (symbol, to) in edges {
            let _ = writeln!(out, "    on {symbol} -> I{to}");
        }
    }
    out
}

/// The LR(0) automaton as Graphviz DOT: states are nodes labelled with their
/// item sets; GOTO edges are labelled with the grammar symbol.
pub fn automaton_to_dot(grammar: &Grammar) -> String {
    let automaton = Lr0Automaton::build(grammar);
    let mut out = String::from("digraph lr0 {\n  rankdir=LR;\n  node [shape=box];\n");
    for (state, items) in automaton.states.iter().enumerate() {
        let label: String = items
            .iter()
            .map(|item| render_item(grammar, item))
            .collect::<Vec<_>>()
            .join("\\n");
        let _ = writeln!(out, "  I{state} [label=\"I{state}\\n{label}\"];");
    }
    let mut edges: Vec<(&(usize, Symbol), &usize)> = automaton.transitions.iter().collect();
    edges.sort_by(|a, b| a.0.0.cmp(&b.0.0).then(a.0.1.name().cmp(b.0.1.name())));
    for ((from, symbol), to) in edges {
        let _ = writeln!(out, "  I{from} -> I{to} [label=\"{symbol}\"];");
    }
    out.push_str("}\n");
    out
}

/// The SLR parse table as an ASCII matrix: one row per state, ACTION columns
/// (terminals then `$`) followed by GOTO columns (non-terminals).
pub fn table_to_ascii(table: &SlrTable) -> String {
    let action_cols = action_columns(&table.grammar);
    let goto_cols = goto_columns(&table.grammar);

    // Build the header and every row as strings, then pad to column widths.
    let mut headers: Vec<String> = vec!["state".to_string()];
    headers.extend(action_cols.iter().cloned());
    headers.extend(goto_cols.iter().cloned());

    let mut rows: Vec<Vec<String>> = Vec::new();
    for state in 0..table.state_count() {
        let mut row = vec![state.to_string()];
        for terminal in &action_cols {
            row.push(
                table
                    .action(state, terminal)
                    .map(|a| a.to_string())
                    .unwrap_or_default(),
            );
        }
        for nonterminal in &goto_cols {
            row.push(
                table
                    .goto(state, nonterminal)
                    .map(|g| g.to_string())
                    .unwrap_or_default(),
            );
        }
        rows.push(row);
    }

    // Column widths.
    let mut widths: Vec<usize> = headers.iter().map(String::len).collect();
    for row in &rows {
        for (i, cell) in row.iter().enumerate() {
            widths[i] = widths[i].max(cell.len());
        }
    }

    let render_row = |cells: &[String]| -> String {
        let mut line = String::new();
        for (i, cell) in cells.iter().enumerate() {
            if i > 0 {
                line.push_str(" | ");
            }
            let _ = write!(line, "{cell:>width$}", width = widths[i]);
        }
        line
    };

    let mut out = String::new();
    let _ = writeln!(out, "{}", render_row(&headers));
    // A separator line marking the ACTION | GOTO split is overkill for ASCII;
    // the header names the columns and the widths keep them aligned.
    for row in &rows {
        let _ = writeln!(out, "{}", render_row(row));
    }
    out
}

/// The SLR parse table as Graphviz DOT: nodes are states (annotated with
/// their reduce/accept actions), edges are shifts (terminal labels) and gotos
/// (non-terminal labels).
pub fn table_to_dot(table: &SlrTable) -> String {
    use crate::slr::table::Action;

    let mut out = String::from("digraph slr {\n  rankdir=LR;\n  node [shape=box];\n");
    for state in 0..table.state_count() {
        let mut notes: Vec<String> = Vec::new();
        if let Some(row) = table.action.get(state) {
            for (terminal, action) in row {
                match action {
                    Action::Reduce(p) => notes.push(format!("{terminal}: r{p}")),
                    Action::Accept => notes.push(format!("{terminal}: acc")),
                    Action::Shift(_) => {}
                }
            }
        }
        let label = if notes.is_empty() {
            format!("{state}")
        } else {
            format!("{state}\\n{}", notes.join("\\n"))
        };
        let _ = writeln!(out, "  S{state} [label=\"{label}\"];");
    }

    for state in 0..table.state_count() {
        if let Some(row) = table.action.get(state) {
            for (terminal, action) in row {
                if let Action::Shift(target) = action {
                    let _ = writeln!(out, "  S{state} -> S{target} [label=\"{terminal}\"];");
                }
            }
        }
        if let Some(row) = table.goto.get(state) {
            for (nonterminal, &target) in row {
                let _ = writeln!(
                    out,
                    "  S{state} -> S{target} [style=dashed,label=\"{nonterminal}\"];"
                );
            }
        }
    }
    out.push_str("}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::parse_grammar;

    fn expr() -> Grammar {
        parse_grammar("E ::= E + T | T\nT ::= T * F | F\nF ::= ( E ) | id").unwrap()
    }

    #[test]
    fn ascii_table_has_a_row_per_state_and_names_columns() {
        let table = SlrTable::build(&expr()).unwrap();
        let ascii = table_to_ascii(&table);
        let lines: Vec<&str> = ascii.lines().collect();
        // Header + 12 state rows.
        assert_eq!(lines.len(), 13);
        assert!(lines[0].contains("state"));
        assert!(lines[0].contains("id"));
        assert!(lines[0].contains('$'));
        assert!(lines[0].contains('E'));
    }

    #[test]
    fn ascii_automaton_lists_items_and_transitions() {
        let g = expr();
        let ascii = automaton_to_ascii(&g);
        assert!(ascii.contains("I0:"));
        assert!(ascii.contains("E' -> . E"));
        assert!(ascii.contains("on E -> I1"));
    }

    #[test]
    fn dot_outputs_are_well_formed_digraphs() {
        let g = expr();
        let table = SlrTable::build(&g).unwrap();
        assert!(automaton_to_dot(&g).starts_with("digraph lr0 {"));
        assert!(automaton_to_dot(&g).trim_end().ends_with('}'));
        assert!(table_to_dot(&table).starts_with("digraph slr {"));
        assert!(table_to_dot(&table).trim_end().ends_with('}'));
    }
}
