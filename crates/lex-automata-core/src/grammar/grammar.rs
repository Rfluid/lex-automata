//! In-memory representation of a context-free grammar (part 2).
//!
//! A [`Grammar`] is the artefact produced by
//! [`parse_grammar`](crate::grammar::parse_grammar) and consumed by the SLR
//! construction ([`crate::slr`]). It is deliberately small and serializable:
//! it embeds into the on-disk parse table so the execution interface can
//! render reductions without the original grammar file.
//!
//! # Augmentation
//!
//! Every grammar is *augmented* on construction: a fresh start symbol `S'`
//! and the production `S' → S` are added as **production 0**. Reducing by
//! production 0 with the input exhausted is the parser's *accept* condition
//! (Aho §4.6). The fresh name is the original start with as many trailing
//! `'` as needed to avoid a collision.
//!
//! # Classification
//!
//! A symbol is a [`Symbol::NonTerminal`] iff it appears on some left-hand
//! side; every other symbol in a body is a [`Symbol::Terminal`]. See
//! [`docs/reference/grammar-format.md`] and ADR-009.
//!
//! [`docs/reference/grammar-format.md`]: ../../../../../docs/reference/grammar-format.md

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

/// The synthetic end-of-input marker terminal (`$`). Reserved; a grammar
/// file may not use it as a symbol.
pub const END_MARKER: &str = "$";

/// A grammar symbol: either a terminal (a token category / literal that
/// appears in the input) or a non-terminal (rewritable, appears on a LHS).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Symbol {
    /// A terminal — matched against the input token stream.
    Terminal(String),
    /// A non-terminal — rewritten by its productions.
    NonTerminal(String),
}

impl Symbol {
    /// The symbol's name, without the terminal/non-terminal distinction.
    pub fn name(&self) -> &str {
        match self {
            Symbol::Terminal(s) | Symbol::NonTerminal(s) => s,
        }
    }

    /// `true` for a [`Symbol::Terminal`].
    pub fn is_terminal(&self) -> bool {
        matches!(self, Symbol::Terminal(_))
    }
}

impl fmt::Display for Symbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// One production `head → body`. An empty `body` is an ε-production
/// (`head → ε`, written `head ::= &` in the file format).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Production {
    /// Left-hand side: the non-terminal being defined (its name).
    pub head: String,
    /// Right-hand side: the sequence of symbols. Empty = ε.
    pub body: Vec<Symbol>,
}

impl Production {
    /// `true` if this is an ε-production (`head → ε`).
    pub fn is_epsilon(&self) -> bool {
        self.body.is_empty()
    }
}

impl fmt::Display for Production {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ->", self.head)?;
        if self.body.is_empty() {
            write!(f, " &")
        } else {
            for symbol in &self.body {
                write!(f, " {symbol}")?;
            }
            Ok(())
        }
    }
}

/// A context-free grammar, augmented with a fresh start symbol.
///
/// # Invariants
///
/// - `productions[0]` is the augmentation `augmented_start → start`.
/// - Every name in `nonterminals` appears as some production's `head`.
/// - `start` and `augmented_start` are non-terminals; `augmented_start` is
///   not used by any other production.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grammar {
    /// Original start symbol (first head in the source file).
    start: String,
    /// Fresh augmented start symbol `S'`.
    augmented_start: String,
    /// All productions; index 0 is `augmented_start → start`. The index is a
    /// production's identity throughout the SLR tables.
    productions: Vec<Production>,
    /// Terminal names (everything in a body that is not a head). Does **not**
    /// include the end-marker `$`.
    terminals: BTreeSet<String>,
    /// Non-terminal names, including `augmented_start`.
    nonterminals: BTreeSet<String>,
}

impl Grammar {
    /// Build and augment a grammar from its parsed productions.
    ///
    /// `productions` are in source order (with `|` already expanded). The
    /// start symbol is the head of the first production. The augmentation
    /// `S' → S` is inserted as production 0.
    ///
    /// Crate-internal — external callers obtain a `Grammar` from
    /// [`crate::grammar::parse_grammar`].
    pub(crate) fn new(productions: Vec<Production>) -> Self {
        debug_assert!(!productions.is_empty(), "grammar needs ≥1 production");

        let start = productions[0].head.clone();

        let nonterminal_names: BTreeSet<String> =
            productions.iter().map(|p| p.head.clone()).collect();

        // Fresh augmented start: append `'` until it does not collide.
        let mut augmented_start = format!("{start}'");
        while nonterminal_names.contains(&augmented_start) {
            augmented_start.push('\'');
        }

        let mut all = Vec::with_capacity(productions.len() + 1);
        all.push(Production {
            head: augmented_start.clone(),
            body: vec![Symbol::NonTerminal(start.clone())],
        });
        all.extend(productions);

        let mut nonterminals = nonterminal_names;
        nonterminals.insert(augmented_start.clone());

        let terminals: BTreeSet<String> = all
            .iter()
            .flat_map(|p| &p.body)
            .filter_map(|s| match s {
                Symbol::Terminal(name) => Some(name.clone()),
                Symbol::NonTerminal(_) => None,
            })
            .collect();

        Self {
            start,
            augmented_start,
            productions: all,
            terminals,
            nonterminals,
        }
    }

    /// The original start symbol.
    pub fn start(&self) -> &str {
        &self.start
    }

    /// The fresh augmented start symbol `S'`.
    pub fn augmented_start(&self) -> &str {
        &self.augmented_start
    }

    /// All productions, index 0 being the augmentation `S' → S`.
    pub fn productions(&self) -> &[Production] {
        &self.productions
    }

    /// The production at index `i` (its stable identity in the SLR tables).
    pub fn production(&self, i: usize) -> &Production {
        &self.productions[i]
    }

    /// Indices of every production whose head is `head`.
    pub fn productions_for<'a>(&'a self, head: &'a str) -> impl Iterator<Item = usize> + 'a {
        self.productions
            .iter()
            .enumerate()
            .filter(move |(_, p)| p.head == head)
            .map(|(i, _)| i)
    }

    /// Terminal names (excluding `$`), sorted.
    pub fn terminals(&self) -> &BTreeSet<String> {
        &self.terminals
    }

    /// Non-terminal names (including `S'`), sorted.
    pub fn nonterminals(&self) -> &BTreeSet<String> {
        &self.nonterminals
    }

    /// `true` if `name` is a declared terminal of this grammar.
    pub fn is_terminal(&self, name: &str) -> bool {
        self.terminals.contains(name)
    }

    /// `true` if `name` is a non-terminal of this grammar.
    pub fn is_nonterminal(&self, name: &str) -> bool {
        self.nonterminals.contains(name)
    }
}

impl fmt::Display for Grammar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, production) in self.productions.iter().enumerate() {
            writeln!(f, "{i}: {production}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prod(head: &str, body: &[Symbol]) -> Production {
        Production {
            head: head.to_string(),
            body: body.to_vec(),
        }
    }

    fn t(name: &str) -> Symbol {
        Symbol::Terminal(name.to_string())
    }
    fn nt(name: &str) -> Symbol {
        Symbol::NonTerminal(name.to_string())
    }

    #[test]
    fn augmentation_is_production_zero() {
        // S → a
        let g = Grammar::new(vec![prod("S", &[t("a")])]);
        assert_eq!(g.start(), "S");
        assert_eq!(g.augmented_start(), "S'");
        assert_eq!(g.production(0).head, "S'");
        assert_eq!(g.production(0).body, vec![nt("S")]);
        assert_eq!(g.productions().len(), 2);
    }

    #[test]
    fn classification_splits_terminals_and_nonterminals() {
        // E → E + T | T   (only E, T are heads → non-terminals)
        let g = Grammar::new(vec![
            prod("E", &[nt("E"), t("+"), nt("T")]),
            prod("E", &[nt("T")]),
            prod("T", &[t("id")]),
        ]);
        assert!(g.is_nonterminal("E"));
        assert!(g.is_nonterminal("T"));
        assert!(g.is_nonterminal("E'"));
        assert!(g.is_terminal("+"));
        assert!(g.is_terminal("id"));
        assert!(!g.is_terminal("E"));
        assert_eq!(
            g.terminals().iter().cloned().collect::<Vec<_>>(),
            vec!["+".to_string(), "id".to_string()]
        );
    }

    #[test]
    fn augmented_start_avoids_collision() {
        // A grammar that already uses S' forces a second prime.
        let g = Grammar::new(vec![prod("S", &[nt("S'")]), prod("S'", &[t("a")])]);
        assert_eq!(g.augmented_start(), "S''");
    }

    #[test]
    fn productions_for_finds_all_alternatives() {
        let g = Grammar::new(vec![
            prod("E", &[nt("E"), t("+"), nt("T")]),
            prod("E", &[nt("T")]),
            prod("T", &[t("id")]),
        ]);
        // Productions 1 and 2 are E's (0 is the augmentation E' → E).
        let e: Vec<usize> = g.productions_for("E").collect();
        assert_eq!(e, vec![1, 2]);
    }

    #[test]
    fn epsilon_production_has_empty_body() {
        let g = Grammar::new(vec![prod("A", &[])]);
        assert!(g.production(1).is_epsilon());
        assert_eq!(g.production(1).to_string(), "A -> &");
    }
}
