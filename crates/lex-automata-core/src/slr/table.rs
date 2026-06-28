//! The SLR parse table (Aho algorithm 4.38) — assignment item (e).
//!
//! [`SlrTable`] is the persistent, serializable hand-off artefact between the
//! two CLI halves — `grammar build` writes it, `grammar parse` and
//! `grammar viz table` read it — the syntactic-analysis analogue of the lex
//! table ([`crate::lex::LexTable`]). It embeds the augmented [`Grammar`] so
//! the parser can render reductions without the original file.
//!
//! # Construction
//!
//! For each LR(0) state `Iᵢ` (from [`crate::slr::items`]):
//!
//! 1. **shift** — `A → α•aβ ∈ Iᵢ`, `a` terminal, `GOTO(Iᵢ,a)=Iⱼ` ⇒
//!    `ACTION[i,a] = sj`.
//! 2. **reduce** — `A → α• ∈ Iᵢ`, `A ≠ S'` ⇒ `ACTION[i,a] = r(A→α)` for every
//!    `a ∈ FOLLOW(A)` (the SLR refinement: only on FOLLOW, not every column).
//! 3. **accept** — `S' → S• ∈ Iᵢ` ⇒ `ACTION[i,$] = acc`.
//! 4. **goto** — `GOTO(Iᵢ,A)=Iⱼ`, `A` non-terminal ⇒ `GOTO[i,A] = j`.
//!
//! A cell that would receive two different actions is a [`ConflictError`] —
//! the grammar is not SLR(1). See [`docs/wiki/10-slr-parsing.md`].

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::grammar::grammar::{END_MARKER, Grammar, Symbol};
use crate::slr::error::{ConflictError, ConflictKind};
use crate::slr::first_follow::FirstFollow;
use crate::slr::items::Lr0Automaton;

/// Current on-disk schema version for [`SlrTable`].
pub const PARSE_TABLE_VERSION: u32 = 1;

/// A parser action in a single ACTION-table cell.
///
/// Serializes to a compact string — `s4` (shift, go to state 4), `r2` (reduce
/// by production 2), `acc` (accept) — so the table is representable in both
/// JSON and TOML (TOML has no tagged unions), and reads cleanly in a `viz`
/// dump.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Shift the lookahead and move to the given state.
    Shift(usize),
    /// Reduce by the production at the given index.
    Reduce(usize),
    /// Accept: the input is a sentence of the grammar.
    Accept,
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Action::Shift(s) => write!(f, "s{s}"),
            Action::Reduce(p) => write!(f, "r{p}"),
            Action::Accept => write!(f, "acc"),
        }
    }
}

impl FromStr for Action {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s == "acc" {
            return Ok(Action::Accept);
        }
        let (tag, rest) = s.split_at(1);
        let n: usize = rest.parse().map_err(|_| format!("invalid action `{s}`"))?;
        match tag {
            "s" => Ok(Action::Shift(n)),
            "r" => Ok(Action::Reduce(n)),
            _ => Err(format!("invalid action `{s}`")),
        }
    }
}

impl Serialize for Action {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Action {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Action::from_str(&s).map_err(D::Error::custom)
    }
}

/// A serializable SLR(1) parse table: ACTION + GOTO plus the augmented
/// grammar it was built from.
///
/// # Example
///
/// ```
/// use lex_automata_core::grammar::parse_grammar;
/// use lex_automata_core::slr::SlrTable;
///
/// let g = parse_grammar("E ::= E + T | T\nT ::= T * F | F\nF ::= ( E ) | id").unwrap();
/// let table = SlrTable::build(&g).unwrap();
/// // The canonical expression grammar yields 12 states.
/// assert_eq!(table.state_count(), 12);
/// // Round-trips through JSON.
/// let json = serde_json::to_string(&table).unwrap();
/// assert_eq!(table, serde_json::from_str(&json).unwrap());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlrTable {
    /// Schema version (see [`PARSE_TABLE_VERSION`]).
    pub version: u32,
    /// The augmented grammar this table parses.
    pub grammar: Grammar,
    /// `action[state][terminal]` — the ACTION table. Absent key = error.
    pub action: Vec<BTreeMap<String, Action>>,
    /// `goto[state][nonterminal]` — the GOTO table. Absent key = error.
    pub goto: Vec<BTreeMap<String, usize>>,
}

impl SlrTable {
    /// Build the SLR(1) table for `grammar` (algorithm 4.38).
    ///
    /// # Errors
    ///
    /// Returns the first [`ConflictError`] if the grammar is not SLR(1).
    pub fn build(grammar: &Grammar) -> Result<Self, ConflictError> {
        let automaton = Lr0Automaton::build(grammar);
        let ff = FirstFollow::compute(grammar);
        let state_count = automaton.state_count();

        let mut action: Vec<BTreeMap<String, Action>> = vec![BTreeMap::new(); state_count];
        let mut goto: Vec<BTreeMap<String, usize>> = vec![BTreeMap::new(); state_count];

        for (state, items) in automaton.states.iter().enumerate() {
            for item in items {
                match item.next_symbol(grammar) {
                    // Shift / GOTO on the symbol after the dot.
                    Some(symbol) => {
                        let target = automaton
                            .goto_state(state, symbol)
                            .expect("GOTO must exist for a symbol after a dot");
                        match symbol {
                            Symbol::Terminal(a) => {
                                set_action(&mut action[state], a, Action::Shift(target), state)?;
                            }
                            Symbol::NonTerminal(nt) => {
                                goto[state].insert(nt.clone(), target);
                            }
                        }
                    }
                    // Complete item: accept (augmented) or reduce on FOLLOW.
                    None => {
                        let head = &grammar.production(item.production).head;
                        if item.production == 0 {
                            // S' → S• : accept on $.
                            set_action(&mut action[state], END_MARKER, Action::Accept, state)?;
                        } else {
                            for terminal in ff.follow(head) {
                                set_action(
                                    &mut action[state],
                                    terminal,
                                    Action::Reduce(item.production),
                                    state,
                                )?;
                            }
                        }
                    }
                }
            }
        }

        Ok(Self {
            version: PARSE_TABLE_VERSION,
            grammar: grammar.clone(),
            action,
            goto,
        })
    }

    /// Number of states in the table.
    pub fn state_count(&self) -> usize {
        self.action.len()
    }

    /// The start state (always state 0 — `CLOSURE({S' → •S})`).
    pub fn start_state(&self) -> usize {
        0
    }

    /// `ACTION[state, terminal]`, or `None` for an error cell.
    pub fn action(&self, state: usize, terminal: &str) -> Option<Action> {
        self.action.get(state)?.get(terminal).copied()
    }

    /// `GOTO[state, nonterminal]`, or `None` for an error cell.
    pub fn goto(&self, state: usize, nonterminal: &str) -> Option<usize> {
        self.goto.get(state)?.get(nonterminal).copied()
    }

    /// The terminals that are legal (non-error) in `state` — the expected set
    /// for error messages, sorted.
    pub fn expected_terminals(&self, state: usize) -> Vec<String> {
        self.action
            .get(state)
            .map(|row| row.keys().cloned().collect())
            .unwrap_or_default()
    }
}

/// Insert `incoming` at `row[terminal]`, detecting conflicts.
fn set_action(
    row: &mut BTreeMap<String, Action>,
    terminal: &str,
    incoming: Action,
    state: usize,
) -> Result<(), ConflictError> {
    match row.get(terminal) {
        None => {
            row.insert(terminal.to_string(), incoming);
            Ok(())
        }
        Some(&existing) if existing == incoming => Ok(()),
        Some(&existing) => Err(conflict(state, terminal, existing, incoming)),
    }
}

/// Classify a collision between two distinct actions in one cell.
fn conflict(state: usize, terminal: &str, existing: Action, incoming: Action) -> ConflictError {
    let kind = match (existing, incoming) {
        (Action::Reduce(p1), Action::Reduce(p2)) => ConflictKind::ReduceReduce {
            existing_production: p1,
            incoming_production: p2,
        },
        (Action::Reduce(p), _) | (_, Action::Reduce(p)) => ConflictKind::ShiftReduce {
            reduce_production: p,
        },
        // Two shifts to the same state never reach here (equal actions return
        // early); any other pair degenerates to a shift/reduce report.
        _ => ConflictKind::ShiftReduce {
            reduce_production: 0,
        },
    };
    ConflictError {
        state,
        lookahead: terminal.to_string(),
        kind,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::parse_grammar;

    fn expr() -> Grammar {
        parse_grammar("E ::= E + T | T\nT ::= T * F | F\nF ::= ( E ) | id").unwrap()
    }

    #[test]
    fn action_serialization_round_trips() {
        for action in [Action::Shift(4), Action::Reduce(2), Action::Accept] {
            let s = action.to_string();
            assert_eq!(Action::from_str(&s).unwrap(), action);
        }
        assert_eq!(Action::Shift(11).to_string(), "s11");
        assert_eq!(Action::Reduce(0).to_string(), "r0");
        assert_eq!(Action::Accept.to_string(), "acc");
    }

    #[test]
    fn expression_table_matches_dragon_book_cells() {
        let table = SlrTable::build(&expr()).unwrap();
        assert_eq!(table.state_count(), 12);

        // State 0: shift id → s5, ( → s4; GOTO E→1, T→2, F→3.
        assert_eq!(table.action(0, "id"), Some(Action::Shift(5)));
        assert_eq!(table.action(0, "("), Some(Action::Shift(4)));
        assert_eq!(table.goto(0, "E"), Some(1));
        assert_eq!(table.goto(0, "T"), Some(2));
        assert_eq!(table.goto(0, "F"), Some(3));

        // State 1: + → s6, $ → accept.
        assert_eq!(table.action(1, "+"), Some(Action::Shift(6)));
        assert_eq!(table.action(1, "$"), Some(Action::Accept));

        // State 2: * → s7, and reduce E→T (prod 2) on FOLLOW(E)={+,),$}.
        assert_eq!(table.action(2, "*"), Some(Action::Shift(7)));
        assert_eq!(table.action(2, "+"), Some(Action::Reduce(2)));
        assert_eq!(table.action(2, ")"), Some(Action::Reduce(2)));
        assert_eq!(table.action(2, "$"), Some(Action::Reduce(2)));

        // State 9: + → r1 (E→E+T), * → s7.
        assert_eq!(table.action(9, "+"), Some(Action::Reduce(1)));
        assert_eq!(table.action(9, "*"), Some(Action::Shift(7)));

        // Error cell.
        assert_eq!(table.action(0, "+"), None);
    }

    #[test]
    fn detects_shift_reduce_conflict() {
        // Classic dangling-else with optional else is ambiguous and yields a
        // shift/reduce conflict on `else`.
        let g = parse_grammar("S ::= i S e S | i S | a").unwrap();
        let err = SlrTable::build(&g).unwrap_err();
        assert!(matches!(err.kind, ConflictKind::ShiftReduce { .. }));
    }

    #[test]
    fn table_round_trips_through_toml() {
        // The compact string Action encoding is what makes TOML work.
        let table = SlrTable::build(&expr()).unwrap();
        let toml_text = toml::to_string(&table).unwrap();
        let back: SlrTable = toml::from_str(&toml_text).unwrap();
        assert_eq!(table, back);
    }
}
