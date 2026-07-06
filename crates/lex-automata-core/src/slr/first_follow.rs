//! FIRST, FOLLOW, and nullability (Aho §4.4.2) — assignment item (a).
//!
//! These three functions are what upgrades the raw LR(0) automaton
//! ([`crate::slr::items`]) to SLR: the table construction
//! ([`crate::slr::table`]) places a `reduce A → α` action only on the
//! terminals in `FOLLOW(A)`, not in every column.
//!
//! - **nullable(X)** — can `X` derive the empty string ε?
//! - **FIRST(α)** — the terminals that can begin a string derived from `α`.
//! - **FOLLOW(A)** — the terminals that can immediately follow the
//!   non-terminal `A` in some sentential form, plus `$` if `A` can be last.
//!
//! All three are least fixpoints over finite, monotone-growing sets, so the
//! worklist loops terminate. The pedagogical treatment is in
//! [`docs/wiki/algorithms/first-follow.md`].

use std::collections::{BTreeMap, BTreeSet};

use crate::grammar::grammar::{END_MARKER, Grammar, Symbol};

/// Precomputed FIRST/FOLLOW/nullable for a grammar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstFollow {
    nullable: BTreeSet<String>,
    first: BTreeMap<String, BTreeSet<String>>,
    follow: BTreeMap<String, BTreeSet<String>>,
}

impl FirstFollow {
    /// Compute FIRST, FOLLOW, and nullability for `grammar`.
    pub fn compute(grammar: &Grammar) -> Self {
        let nullable = compute_nullable(grammar);
        let first = compute_first(grammar, &nullable);
        let follow = compute_follow(grammar, &nullable, &first);
        Self {
            nullable,
            first,
            follow,
        }
    }

    /// `true` if the non-terminal `name` can derive ε. Terminals are never
    /// nullable.
    pub fn is_nullable(&self, name: &str) -> bool {
        self.nullable.contains(name)
    }

    /// FIRST set of a single non-terminal (terminals are their own FIRST —
    /// use [`Self::first_of_sequence`] for mixed sequences).
    pub fn first(&self, nonterminal: &str) -> &BTreeSet<String> {
        self.first.get(nonterminal).unwrap_or_else(|| empty_set())
    }

    /// FOLLOW set of the non-terminal `name`.
    pub fn follow(&self, name: &str) -> &BTreeSet<String> {
        self.follow.get(name).unwrap_or_else(|| empty_set())
    }

    /// FIRST of a sequence of symbols `α = X₁ … Xₖ`. Returns the terminal set
    /// and whether the whole sequence is nullable (`α ⇒* ε`). The empty
    /// sequence is nullable with an empty FIRST set.
    pub fn first_of_sequence(&self, sequence: &[Symbol]) -> (BTreeSet<String>, bool) {
        let mut result = BTreeSet::new();
        for symbol in sequence {
            match symbol {
                Symbol::Terminal(name) => {
                    result.insert(name.clone());
                    return (result, false); // a terminal stops the scan
                }
                Symbol::NonTerminal(name) => {
                    result.extend(self.first(name).iter().cloned());
                    if !self.is_nullable(name) {
                        return (result, false);
                    }
                    // nullable: keep accumulating from the next symbol
                }
            }
        }
        (result, true) // fell off the end ⇒ every symbol was nullable
    }
}

/// A shared empty set so accessors can return a reference for absent keys.
fn empty_set() -> &'static BTreeSet<String> {
    static EMPTY: std::sync::OnceLock<BTreeSet<String>> = std::sync::OnceLock::new();
    EMPTY.get_or_init(BTreeSet::new)
}

/// Nullable set: a non-terminal is nullable if some production for it has an
/// all-nullable body (in particular, an ε-production). Fixpoint.
fn compute_nullable(grammar: &Grammar) -> BTreeSet<String> {
    let mut nullable: BTreeSet<String> = BTreeSet::new();
    let mut changed = true;
    while changed {
        changed = false;
        for production in grammar.productions() {
            if nullable.contains(&production.head) {
                continue;
            }
            let body_nullable = production.body.iter().all(|symbol| match symbol {
                Symbol::Terminal(_) => false,
                Symbol::NonTerminal(name) => nullable.contains(name),
            });
            if body_nullable {
                nullable.insert(production.head.clone());
                changed = true;
            }
        }
    }
    nullable
}

/// FIRST set of every non-terminal. Fixpoint over the productions.
fn compute_first(
    grammar: &Grammar,
    nullable: &BTreeSet<String>,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut first: BTreeMap<String, BTreeSet<String>> = grammar
        .nonterminals()
        .iter()
        .map(|n| (n.clone(), BTreeSet::new()))
        .collect();

    let mut changed = true;
    while changed {
        changed = false;
        for production in grammar.productions() {
            // Accumulate FIRST across the body while symbols stay nullable.
            for symbol in &production.body {
                match symbol {
                    Symbol::Terminal(name) => {
                        changed |= insert(&mut first, &production.head, name);
                        break;
                    }
                    Symbol::NonTerminal(name) => {
                        let to_add: Vec<String> =
                            first.get(name).into_iter().flatten().cloned().collect();
                        for terminal in to_add {
                            changed |= insert(&mut first, &production.head, &terminal);
                        }
                        if !nullable.contains(name) {
                            break;
                        }
                    }
                }
            }
        }
    }
    first
}

/// FOLLOW set of every non-terminal. Fixpoint. `$` seeds FOLLOW(start).
fn compute_follow(
    grammar: &Grammar,
    nullable: &BTreeSet<String>,
    first: &BTreeMap<String, BTreeSet<String>>,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut follow: BTreeMap<String, BTreeSet<String>> = grammar
        .nonterminals()
        .iter()
        .map(|n| (n.clone(), BTreeSet::new()))
        .collect();

    // Rule 1: $ ∈ FOLLOW(start).
    follow
        .entry(grammar.start().to_string())
        .or_default()
        .insert(END_MARKER.to_string());

    let ff = FirstFollow {
        nullable: nullable.clone(),
        first: first.clone(),
        follow: BTreeMap::new(),
    };

    let mut changed = true;
    while changed {
        changed = false;
        for production in grammar.productions() {
            let body = &production.body;
            for (i, symbol) in body.iter().enumerate() {
                let Symbol::NonTerminal(b) = symbol else {
                    continue;
                };
                // β = the suffix after position i.
                let (first_beta, beta_nullable) = ff.first_of_sequence(&body[i + 1..]);
                // Rule 2: add FIRST(β) \ {ε} to FOLLOW(B).
                for terminal in &first_beta {
                    changed |= insert(&mut follow, b, terminal);
                }
                // Rule 3: if β ⇒* ε, add FOLLOW(head) to FOLLOW(B).
                if beta_nullable {
                    let head_follow: Vec<String> = follow
                        .get(&production.head)
                        .into_iter()
                        .flatten()
                        .cloned()
                        .collect();
                    for terminal in head_follow {
                        changed |= insert(&mut follow, b, &terminal);
                    }
                }
            }
        }
    }
    follow
}

/// Insert `terminal` into `map[key]`, returning whether the set grew.
fn insert(map: &mut BTreeMap<String, BTreeSet<String>>, key: &str, terminal: &str) -> bool {
    map.entry(key.to_string())
        .or_default()
        .insert(terminal.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::parse_grammar;

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn expr() -> Grammar {
        parse_grammar("E ::= E + T | T\nT ::= T * F | F\nF ::= ( E ) | id").unwrap()
    }

    #[test]
    fn first_sets_match_dragon_book() {
        let ff = FirstFollow::compute(&expr());
        assert_eq!(*ff.first("E"), set(&["(", "id"]));
        assert_eq!(*ff.first("T"), set(&["(", "id"]));
        assert_eq!(*ff.first("F"), set(&["(", "id"]));
    }

    #[test]
    fn follow_sets_match_dragon_book() {
        let ff = FirstFollow::compute(&expr());
        assert_eq!(*ff.follow("E"), set(&["+", ")", "$"]));
        assert_eq!(*ff.follow("T"), set(&["+", "*", ")", "$"]));
        assert_eq!(*ff.follow("F"), set(&["+", "*", ")", "$"]));
    }

    #[test]
    fn dollar_is_in_follow_of_start() {
        let ff = FirstFollow::compute(&expr());
        assert!(ff.follow("E").contains("$"));
    }

    #[test]
    fn nullable_detects_epsilon_chains() {
        // A → a A | & makes A nullable; B → A b does not make B nullable.
        let g = parse_grammar("S ::= A B\nA ::= a A | &\nB ::= b").unwrap();
        let ff = FirstFollow::compute(&g);
        assert!(ff.is_nullable("A"));
        assert!(!ff.is_nullable("B"));
        assert!(!ff.is_nullable("S"));
        // FIRST(S) includes FIRST(A) and, because A is nullable, FIRST(B).
        assert_eq!(*ff.first("S"), set(&["a", "b"]));
    }

    #[test]
    fn first_of_sequence_accounts_for_nullable_prefix() {
        let g = parse_grammar("S ::= A B\nA ::= a | &\nB ::= b").unwrap();
        let ff = FirstFollow::compute(&g);
        let s_body = &g.production(1).body; // S → A B
        let (first, nullable) = ff.first_of_sequence(s_body);
        assert_eq!(first, set(&["a", "b"]));
        assert!(!nullable); // B is not nullable
    }
}
