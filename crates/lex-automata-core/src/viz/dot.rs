//! Graphviz DOT renderers for the per-definition DFAs and the lex table.
//!
//! Both produce a `digraph` suitable for piping into `dot`:
//!
//! ```bash
//! lex-automata viz dfa defs.regex --name id --format dot | dot -Tpng -o id.png
//! ```
//!
//! Parallel edges between the same pair of states are merged into one edge
//! whose label lists the triggering symbols, with contiguous runs collapsed
//! into ranges (`a-z`) so a 62-symbol identifier DFA stays readable.

use std::collections::{BTreeMap, BTreeSet};

use crate::{Dfa, LexTable};

/// Render a [`Dfa`] as a Graphviz `digraph`.
///
/// Accepting states are drawn as `doublecircle`; an invisible `__start`
/// point marks the start state. Edges are merged per `(source, target)` pair
/// and labelled with the collapsed symbol set.
///
/// # Example
///
/// ```
/// use lex_automata_core::{Node, dfa_from_regex};
/// use lex_automata_core::viz::dfa_to_dot;
///
/// let dot = dfa_to_dot(&dfa_from_regex(&Node::Literal('a')));
/// assert!(dot.starts_with("digraph dfa {"));
/// assert!(dot.contains("[label=\"a\"]"));
/// ```
pub fn dfa_to_dot(dfa: &Dfa) -> String {
    let mut edges: BTreeMap<(usize, usize), BTreeSet<char>> = BTreeMap::new();
    for ((src, ch), dst) in dfa.sorted_transitions() {
        edges.entry((src, dst)).or_default().insert(ch);
    }

    let mut out = String::new();
    out.push_str("digraph dfa {\n");
    out.push_str("    rankdir=LR;\n");
    out.push_str("    node [shape=circle];\n");
    for state in dfa.accepting() {
        out.push_str(&format!("    {state} [shape=doublecircle];\n"));
    }
    out.push_str("    __start [shape=point];\n");
    out.push_str(&format!("    __start -> {};\n", dfa.start()));
    for ((src, dst), symbols) in &edges {
        let label = escape_dot(&compress_symbols(symbols));
        out.push_str(&format!("    {src} -> {dst} [label=\"{label}\"];\n"));
    }
    out.push_str("}\n");
    out
}

/// Render a [`LexTable`] as a Graphviz `digraph`.
///
/// Final-state nodes are drawn as `doublecircle` and labelled
/// `state / pattern`; everything else mirrors [`dfa_to_dot`].
///
/// # Example
///
/// ```
/// use lex_automata_core::{parse_definitions, compile_definitions};
/// use lex_automata_core::viz::table_to_dot;
///
/// let table = compile_definitions(&parse_definitions("num: [0-9]+").unwrap());
/// let dot = table_to_dot(&table);
/// assert!(dot.contains("/ num"));
/// ```
pub fn table_to_dot(table: &LexTable) -> String {
    let mut edges: BTreeMap<(usize, usize), BTreeSet<char>> = BTreeMap::new();
    for (state, row) in table.transitions.iter().enumerate() {
        for (column, &cell) in row.iter().enumerate() {
            if cell >= 0 {
                edges
                    .entry((state, cell as usize))
                    .or_default()
                    .insert(table.alphabet[column]);
            }
        }
    }

    let mut out = String::new();
    out.push_str("digraph lextable {\n");
    out.push_str("    rankdir=LR;\n");
    out.push_str("    node [shape=circle];\n");
    for state in 0..table.state_count() {
        if let Some(pattern) = table.pattern_at(state) {
            out.push_str(&format!(
                "    {state} [shape=doublecircle,label=\"{state} / {}\"];\n",
                escape_dot(pattern),
            ));
        }
    }
    out.push_str("    __start [shape=point];\n");
    out.push_str(&format!("    __start -> {};\n", table.start));
    for ((src, dst), symbols) in &edges {
        let label = escape_dot(&compress_symbols(symbols));
        out.push_str(&format!("    {src} -> {dst} [label=\"{label}\"];\n"));
    }
    out.push_str("}\n");
    out
}

/// Collapse a sorted symbol set into a compact label: contiguous runs of 3+
/// codepoints become `lo-hi`, shorter runs are listed, all joined by `,`.
fn compress_symbols(symbols: &BTreeSet<char>) -> String {
    let chars: Vec<char> = symbols.iter().copied().collect();
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let start = i;
        while i + 1 < chars.len() && chars[i + 1] as u32 == chars[i] as u32 + 1 {
            i += 1;
        }
        if i - start >= 2 {
            parts.push(format!("{}-{}", chars[start], chars[i]));
        } else {
            for c in &chars[start..=i] {
                parts.push(c.to_string());
            }
        }
        i += 1;
    }
    parts.join(",")
}

/// Escape the two characters that are special inside a quoted DOT string.
fn escape_dot(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Node, RepeatKind, compile_definitions, dfa_from_regex, parse_definitions};

    #[test]
    fn single_literal_dfa_renders_minimal_digraph() {
        let dot = dfa_to_dot(&dfa_from_regex(&Node::Literal('a')));
        let expected = "\
digraph dfa {
    rankdir=LR;
    node [shape=circle];
    1 [shape=doublecircle];
    __start [shape=point];
    __start -> 0;
    0 -> 1 [label=\"a\"];
}
";
        assert_eq!(dot, expected);
    }

    #[test]
    fn parallel_edges_merge_and_ranges_collapse() {
        // a* over a single symbol is trivial; use [a-c]* to exercise both
        // edge-merging and range collapse on the self-loop.
        let regex = Node::Repeat(
            RepeatKind::ZeroOrMore,
            Box::new(Node::Alternation(
                Box::new(Node::Literal('a')),
                Box::new(Node::Alternation(
                    Box::new(Node::Literal('b')),
                    Box::new(Node::Literal('c')),
                )),
            )),
        );
        let dot = dfa_to_dot(&dfa_from_regex(&regex));
        // One accepting start state with a self-loop labelled "a-c".
        assert!(dot.contains("0 -> 0 [label=\"a-c\"];"));
    }

    #[test]
    fn short_runs_are_listed_not_ranged() {
        let mut set = BTreeSet::new();
        set.insert('a');
        set.insert('c'); // gap → no range
        assert_eq!(compress_symbols(&set), "a,c");
        set.insert('b'); // now a,b,c contiguous → range
        assert_eq!(compress_symbols(&set), "a-c");
    }

    #[test]
    fn table_dot_labels_final_nodes_with_pattern() {
        let table = compile_definitions(&parse_definitions("num: [0-9]+").unwrap());
        let dot = table_to_dot(&table);
        assert!(dot.starts_with("digraph lextable {"));
        assert!(dot.contains("shape=doublecircle,label=\""));
        assert!(dot.contains("/ num\"];"));
    }

    #[test]
    fn escape_dot_handles_quote_and_backslash() {
        assert_eq!(escape_dot(r#"a"b\c"#), r#"a\"b\\c"#);
    }
}
