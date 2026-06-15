//! The lex table — the persistent, serializable representation of the final
//! determinized lexer DFA.
//!
//! This is the implicit representation of the lexer DFA: a 2D transition
//! matrix plus a final-state → pattern map. It is the hand-off
//! artefact between the two CLI halves — `build` writes it, `run` and
//! `viz table` read it — and its on-disk schema is specified in
//! [`docs/reference/output-format.md`].
//!
//! # Shape
//!
//! - [`alphabet`](LexTable::alphabet): the sorted, deduplicated input
//!   symbols. Its indices are the **columns** of the matrix.
//! - [`transitions`](LexTable::transitions): `transitions[s][c]` is the next
//!   state when reading `alphabet[c]` from state `s`, or `-1` for "no
//!   transition" (the implicit reject-sink; see [`crate::Dfa::transition`]).
//! - [`finals`](LexTable::finals): maps the **string** form of each accepting
//!   state id to its winning pattern name.
//!
//! The `-1` sentinel (rather than `null`) keeps the table representable in
//! both JSON and TOML — TOML has no null.
//!
//! [`docs/reference/output-format.md`]: ../../../../../docs/reference/output-format.md

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::LabeledDfa;

/// Current on-disk schema version. Bumped on incompatible changes.
pub const TABLE_VERSION: u32 = 1;

/// The sentinel stored in [`LexTable::transitions`] for a missing transition
/// (the implicit reject-sink).
pub const SINK: i64 = -1;

/// A serializable lexical-analysis table: the implicit representation of the
/// final lexer DFA.
///
/// Build one from the determinized DFA with [`LexTable::from_labeled_dfa`]
/// (or end-to-end from definitions with
/// [`crate::lex::compile_definitions`]). Serialize it to JSON (default) or
/// TOML for the `build` → `run` hand-off.
///
/// # Example
///
/// ```
/// use lex_automata_core::{parse_definitions, compile_definitions};
///
/// let defs = parse_definitions("num: [1-9][0-9]*").unwrap();
/// let table = compile_definitions(&defs);
/// // Two builds of the same input are byte-identical (sorted alphabet,
/// // canonical state numbering).
/// let json = serde_json::to_string(&table).unwrap();
/// assert_eq!(json, serde_json::to_string(&compile_definitions(&defs)).unwrap());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LexTable {
    /// Schema version (see [`TABLE_VERSION`]).
    pub version: u32,
    /// Sorted, deduplicated input alphabet. Indexes the columns of
    /// [`transitions`](Self::transitions).
    pub alphabet: Vec<char>,
    /// Start-state id.
    pub start: usize,
    /// Row-major transition matrix. `transitions[s][c]` is the next state on
    /// `alphabet[c]` from state `s`, or [`SINK`] (`-1`) for no transition.
    pub transitions: Vec<Vec<i64>>,
    /// Accepting state id (as a string) → winning pattern name.
    pub finals: BTreeMap<String, String>,
}

impl LexTable {
    /// Build a [`LexTable`] from a determinized, labelled DFA.
    ///
    /// The alphabet is the DFA's transition alphabet (sorted); the matrix is
    /// dense over `state_count × alphabet.len()` with [`SINK`] in every cell
    /// the DFA leaves undefined; `finals` is the label map with state ids
    /// rendered as strings.
    pub fn from_labeled_dfa(labeled: &LabeledDfa) -> Self {
        let dfa = &labeled.dfa;
        let alphabet: Vec<char> = dfa.alphabet().into_iter().collect();

        let transitions: Vec<Vec<i64>> = (0..dfa.state_count())
            .map(|state| {
                alphabet
                    .iter()
                    .map(|&symbol| dfa.transition(state, symbol).map_or(SINK, |s| s as i64))
                    .collect()
            })
            .collect();

        let finals: BTreeMap<String, String> = labeled
            .labels
            .iter()
            .map(|(&state, name)| (state.to_string(), name.clone()))
            .collect();

        Self {
            version: TABLE_VERSION,
            alphabet,
            start: dfa.start(),
            transitions,
            finals,
        }
    }

    /// Number of states in the table.
    pub fn state_count(&self) -> usize {
        self.transitions.len()
    }

    /// Column index of `symbol` in [`alphabet`](Self::alphabet), or `None` if
    /// the symbol is outside the table's alphabet.
    pub fn column_of(&self, symbol: char) -> Option<usize> {
        self.alphabet.binary_search(&symbol).ok()
    }

    /// Look up `δ(state, symbol)`. Returns `None` for the implicit sink (an
    /// out-of-alphabet symbol, an out-of-range state, or a `-1` cell).
    pub fn next_state(&self, state: usize, symbol: char) -> Option<usize> {
        let column = self.column_of(symbol)?;
        let cell = *self.transitions.get(state)?.get(column)?;
        if cell < 0 { None } else { Some(cell as usize) }
    }

    /// The winning pattern name for `state`, or `None` if `state` is not
    /// accepting.
    pub fn pattern_at(&self, state: usize) -> Option<&str> {
        self.finals.get(&state.to_string()).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{compile_definitions, parse_definitions};

    fn table(src: &str) -> LexTable {
        compile_definitions(&parse_definitions(src).unwrap())
    }

    #[test]
    fn alphabet_is_sorted_and_deduplicated() {
        let t = table("x: b|a|a|c");
        assert_eq!(t.alphabet, vec!['a', 'b', 'c']);
    }

    #[test]
    fn matrix_is_dense_with_sink_sentinels() {
        // `ab`: start -a-> 1 -b-> 2(accept). Every cell is either a real
        // state or the sink sentinel.
        let t = table("p: ab");
        assert_eq!(t.alphabet, vec!['a', 'b']);
        for row in &t.transitions {
            assert_eq!(row.len(), t.alphabet.len());
            assert!(row.iter().all(|&c| c == SINK || c >= 0));
        }
        // 'a' from the start advances; 'b' from the start sinks.
        let a = t.column_of('a').unwrap();
        let b = t.column_of('b').unwrap();
        assert!(t.transitions[t.start][a] >= 0);
        assert_eq!(t.transitions[t.start][b], SINK);
    }

    #[test]
    fn next_state_and_pattern_lookups() {
        let t = table("num: [1-9][0-9]*");
        let s1 = t
            .next_state(t.start, '7')
            .expect("digit advances from start");
        assert_eq!(t.pattern_at(s1), Some("num"));
        // Out-of-alphabet and sink both read as None.
        assert_eq!(t.next_state(t.start, 'z'), None);
        assert_eq!(t.pattern_at(t.start), None); // start of num is not accepting
    }

    #[test]
    fn roundtrips_through_json() {
        let t = table("id: [a-z]+");
        let json = serde_json::to_string_pretty(&t).unwrap();
        let back: LexTable = serde_json::from_str(&json).unwrap();
        assert_eq!(t, back);
        assert_eq!(back.version, TABLE_VERSION);
    }

    #[test]
    fn roundtrips_through_toml() {
        // The -1 sentinel (not null) is what makes TOML serialization work.
        let t = table("num: [1-9][0-9]* | 0");
        let toml_text = toml::to_string(&t).unwrap();
        let back: LexTable = toml::from_str(&toml_text).unwrap();
        assert_eq!(t, back);
    }

    #[test]
    fn finals_keys_are_string_state_ids() {
        let t = table("p: a");
        // Exactly one accepting state, keyed by its id as a string.
        assert!(t.finals.values().all(|v| v == "p"));
        assert!(t.finals.keys().all(|k| k.parse::<usize>().is_ok()));
    }

    #[test]
    fn build_is_deterministic() {
        let src = "id: [a-zA-Z]([a-zA-Z]|[0-9])*\nnum: [1-9][0-9]* | 0";
        assert_eq!(table(src), table(src));
    }
}
