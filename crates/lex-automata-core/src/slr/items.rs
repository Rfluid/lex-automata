//! LR(0) items and the canonical collection (Aho figs 4.32 & 4.33) —
//! assignment items (b) and (c).
//!
//! An [`Item`] is a production with a dot recording how much of the body is
//! already on the stack. Two operations build the automaton:
//!
//! - [`closure`] (fig 4.32): if the dot precedes a non-terminal `B`, add
//!   `B → •γ` for every production of `B`, transitively.
//! - [`goto`] (the transition function): advance the dot past a symbol, then
//!   take the closure.
//!
//! The [`Lr0Automaton::build`] (fig 4.33) discovers every reachable item set
//! by a worklist, exactly like subset construction over NFA states — only
//! here the "states" are sets of items.
//!
//! # State numbering
//!
//! Items are ordered by `(production, dot)`, and [`Lr0Automaton::build`]
//! expands GOTO symbols in **first-appearance order** while scanning a
//! state's items in that order. This makes the numbering match the
//! breadth-first numbering used in the Dragon Book (and in
//! [`docs/wiki/10-slr-parsing.md`]): `I0` is the start state, and states are
//! numbered in the order GOTO discovers them.

use std::collections::{BTreeMap, BTreeSet};

use crate::grammar::grammar::{Grammar, Symbol};

/// An LR(0) item: production `index` with the dot at position `dot`
/// (`0 ..= body.len()`). `dot == body.len()` is a *complete* item — a
/// reduction.
///
/// Ordered by `(production, dot)` so item sets have a canonical, stable
/// iteration order (load-bearing for deterministic state numbering).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Item {
    /// Index into [`Grammar::productions`].
    pub production: usize,
    /// Dot position within the production body.
    pub dot: usize,
}

impl Item {
    /// The symbol immediately after the dot, or `None` if the item is
    /// complete.
    pub fn next_symbol<'a>(&self, grammar: &'a Grammar) -> Option<&'a Symbol> {
        grammar.production(self.production).body.get(self.dot)
    }

    /// `true` if the dot is at the far right (a reduction).
    pub fn is_complete(&self, grammar: &Grammar) -> bool {
        self.dot >= grammar.production(self.production).body.len()
    }

    /// The same item with the dot advanced one position.
    fn advanced(self) -> Item {
        Item {
            production: self.production,
            dot: self.dot + 1,
        }
    }
}

/// CLOSURE(I) — Aho fig 4.32.
///
/// Add `B → •γ` for every item `A → α•Bβ ∈ I` and every production `B → γ`,
/// repeating until no new item appears (a fixpoint).
pub fn closure(grammar: &Grammar, items: &BTreeSet<Item>) -> BTreeSet<Item> {
    let mut result = items.clone();
    let mut worklist: Vec<Item> = result.iter().copied().collect();

    while let Some(item) = worklist.pop() {
        if let Some(Symbol::NonTerminal(b)) = item.next_symbol(grammar) {
            for production in grammar.productions_for(b) {
                let fresh = Item { production, dot: 0 };
                if result.insert(fresh) {
                    worklist.push(fresh);
                }
            }
        }
    }
    result
}

/// GOTO(I, X) — advance the dot past every occurrence of `symbol`, then close.
pub fn goto(grammar: &Grammar, items: &BTreeSet<Item>, symbol: &Symbol) -> BTreeSet<Item> {
    let kernel: BTreeSet<Item> = items
        .iter()
        .filter(|item| item.next_symbol(grammar) == Some(symbol))
        .map(|item| item.advanced())
        .collect();
    closure(grammar, &kernel)
}

/// The canonical collection of LR(0) item sets plus the GOTO function — the
/// states and transitions of the LR(0) automaton.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lr0Automaton {
    /// Item sets, in discovery order. `states[0]` is the start state.
    pub states: Vec<BTreeSet<Item>>,
    /// `transitions[(state, X)] = next state` for grammar symbol `X`.
    pub transitions: BTreeMap<(usize, Symbol), usize>,
}

impl Lr0Automaton {
    /// Build the canonical collection (Aho fig 4.33) for `grammar`.
    ///
    /// Starts from `I0 = CLOSURE({S' → •S})` and expands by GOTO over a
    /// worklist. GOTO symbols are tried in first-appearance order (scanning
    /// each state's items in `(production, dot)` order), which yields the
    /// breadth-first state numbering used throughout the docs.
    pub fn build(grammar: &Grammar) -> Self {
        let start = closure(
            grammar,
            &BTreeSet::from([Item {
                production: 0,
                dot: 0,
            }]),
        );

        let mut states: Vec<BTreeSet<Item>> = vec![start.clone()];
        let mut index: BTreeMap<BTreeSet<Item>, usize> = BTreeMap::from([(start, 0)]);
        let mut transitions: BTreeMap<(usize, Symbol), usize> = BTreeMap::new();

        let mut cursor = 0;
        while cursor < states.len() {
            let state = states[cursor].clone();

            // GOTO symbols in first-appearance order (items already sorted).
            let mut symbols: Vec<Symbol> = Vec::new();
            for item in &state {
                if let Some(symbol) = item.next_symbol(grammar)
                    && !symbols.contains(symbol)
                {
                    symbols.push(symbol.clone());
                }
            }

            for symbol in symbols {
                let target = goto(grammar, &state, &symbol);
                if target.is_empty() {
                    continue;
                }
                let target_index = *index.entry(target.clone()).or_insert_with(|| {
                    states.push(target);
                    states.len() - 1
                });
                transitions.insert((cursor, symbol), target_index);
            }

            cursor += 1;
        }

        Self {
            states,
            transitions,
        }
    }

    /// Number of states in the automaton.
    pub fn state_count(&self) -> usize {
        self.states.len()
    }

    /// `GOTO(state, symbol)`, or `None` if there is no such transition.
    pub fn goto_state(&self, state: usize, symbol: &Symbol) -> Option<usize> {
        self.transitions.get(&(state, symbol.clone())).copied()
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
    fn closure_of_start_has_seven_items() {
        let g = expr();
        let i0 = closure(
            &g,
            &BTreeSet::from([Item {
                production: 0,
                dot: 0,
            }]),
        );
        // E'→•E plus the closures over E, T, F: 7 items total.
        assert_eq!(i0.len(), 7);
        assert!(i0.contains(&Item {
            production: 0,
            dot: 0
        }));
    }

    #[test]
    fn expression_grammar_has_twelve_states() {
        let a = Lr0Automaton::build(&expr());
        assert_eq!(a.state_count(), 12);
    }

    #[test]
    fn state_numbering_matches_dragon_book() {
        // The documented numbering: I0 --E--> I1, --T--> I2, --F--> I3,
        // --(--> I4, --id--> I5; I1 --+--> I6; I2 --*--> I7; I4 --E--> I8;
        // I6 --T--> I9; I7 --F--> I10; I8 --)--> I11.
        let g = expr();
        let a = Lr0Automaton::build(&g);
        let t = |s: &str| Symbol::Terminal(s.to_string());
        let nt = |s: &str| Symbol::NonTerminal(s.to_string());

        assert_eq!(a.goto_state(0, &nt("E")), Some(1));
        assert_eq!(a.goto_state(0, &nt("T")), Some(2));
        assert_eq!(a.goto_state(0, &nt("F")), Some(3));
        assert_eq!(a.goto_state(0, &t("(")), Some(4));
        assert_eq!(a.goto_state(0, &t("id")), Some(5));
        assert_eq!(a.goto_state(1, &t("+")), Some(6));
        assert_eq!(a.goto_state(2, &t("*")), Some(7));
        assert_eq!(a.goto_state(4, &nt("E")), Some(8));
        assert_eq!(a.goto_state(6, &nt("T")), Some(9));
        assert_eq!(a.goto_state(7, &nt("F")), Some(10));
        assert_eq!(a.goto_state(8, &t(")")), Some(11));
    }

    #[test]
    fn state_one_is_the_accept_kernel() {
        // I1 = { E'→E•, E→E•+T }.
        let g = expr();
        let a = Lr0Automaton::build(&g);
        let i1 = &a.states[1];
        assert!(i1.contains(&Item {
            production: 0,
            dot: 1
        }));
        assert_eq!(i1.len(), 2);
    }
}
