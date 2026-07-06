//! The symbol table and token→terminal resolution (the assignment's part-2
//! change) — feeds the LR driver ([`crate::slr::driver`]).
//!
//! Two responsibilities, both at the lexer↔parser boundary:
//!
//! 1. **Symbol table** ([`SymbolTable`]). Seeded with the language's reserved
//!    words (category `PR`). During scanning, a lexeme already in the table
//!    returns its stored token (`<for, PR>`); a fresh identifier is inserted
//!    and returns `<id, n>` where `n` is its row. See the statement and
//!    ADR-012.
//! 2. **Terminal resolution** ([`resolve_terminal`]). Maps a lexer token
//!    `<lexeme, pattern>` to the grammar terminal it stands for: the lexeme
//!    if that is a declared terminal (operators, reserved words), else the
//!    pattern/category name (the `id`/`num` open classes). See ADR-010.

use std::collections::{BTreeSet, HashMap};
use std::fmt;

use crate::grammar::grammar::Grammar;
use crate::lex::Token;

/// Category assigned to reserved words in the symbol table
/// ("Palavra-Reservada").
pub const RESERVED_CATEGORY: &str = "PR";

/// One row of the symbol table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolEntry {
    /// 0-based row index — the `n` in `<id, n>`.
    pub row: usize,
    /// The lexeme stored at this row.
    pub lexeme: String,
    /// The lexical category (`PR` for reserved words, the pattern name for
    /// identifiers).
    pub category: String,
}

/// A symbol table: an insertion-ordered set of lexemes with a category each,
/// plus a fast lexeme→row index.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SymbolTable {
    entries: Vec<SymbolEntry>,
    index: HashMap<String, usize>,
}

impl SymbolTable {
    /// An empty symbol table.
    pub fn new() -> Self {
        Self::default()
    }

    /// A symbol table pre-loaded with `reserved` words, each tagged
    /// [`RESERVED_CATEGORY`] (`PR`), in iteration order.
    pub fn with_reserved<I, S>(reserved: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut table = Self::new();
        for word in reserved {
            table.intern(&word.into(), RESERVED_CATEGORY);
        }
        table
    }

    /// Look up `lexeme`. Returns its row if present.
    pub fn get(&self, lexeme: &str) -> Option<&SymbolEntry> {
        self.index.get(lexeme).map(|&row| &self.entries[row])
    }

    /// `true` if `lexeme` is already stored.
    pub fn contains(&self, lexeme: &str) -> bool {
        self.index.contains_key(lexeme)
    }

    /// Look-up-or-insert: if `lexeme` is present return its row, otherwise
    /// append a new row with `category` and return it.
    pub fn intern(&mut self, lexeme: &str, category: &str) -> &SymbolEntry {
        let row = *self.index.entry(lexeme.to_string()).or_insert_with(|| {
            let row = self.entries.len();
            self.entries.push(SymbolEntry {
                row,
                lexeme: lexeme.to_string(),
                category: category.to_string(),
            });
            row
        });
        &self.entries[row]
    }

    /// All rows, in insertion order.
    pub fn rows(&self) -> &[SymbolEntry] {
        &self.entries
    }

    /// Number of rows.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// `true` if the table has no rows.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Reclassify a lexer token through the symbol table — the part-2
    /// execution-interface behaviour.
    ///
    /// - A lexeme already in the table (a reserved word, or a previously seen
    ///   identifier) returns its **stored** token, e.g. `<for, PR>`.
    /// - Otherwise, if the token's pattern is one of the `open_classes`
    ///   (typically `{"id"}`), the lexeme is inserted and returned as
    ///   `<lexeme, pattern>` (recorded at a fresh row — the `<id, n>` case).
    /// - Any other token (operators, `num`, …) passes through unchanged.
    pub fn classify(&mut self, token: &Token, open_classes: &BTreeSet<String>) -> Token {
        if let Some(category) = self.get(&token.lexeme).map(|e| e.category.clone()) {
            return Token {
                lexeme: token.lexeme.clone(),
                pattern: Some(category),
            };
        }
        match &token.pattern {
            Some(pattern) if open_classes.contains(pattern) => {
                self.intern(&token.lexeme, pattern);
                Token {
                    lexeme: token.lexeme.clone(),
                    pattern: Some(pattern.clone()),
                }
            }
            _ => token.clone(),
        }
    }
}

/// Renders the symbol table as a stable dump, one row per line:
/// `<row>: <lexeme, category>`.
impl fmt::Display for SymbolTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for entry in &self.entries {
            writeln!(f, "{}: <{}, {}>", entry.row, entry.lexeme, entry.category)?;
        }
        Ok(())
    }
}

/// Resolve a lexer [`Token`] to the grammar terminal it represents (ADR-010).
///
/// The rule: the terminal is the token's **lexeme** if that lexeme is a
/// declared terminal of `grammar` (operators, punctuation, reserved words),
/// otherwise the token's **pattern** name if that is a declared terminal (the
/// `id`/`num` open classes). Returns `None` if neither is a terminal — an
/// unknown token at that position.
///
/// # Example
///
/// ```
/// use lex_automata_core::grammar::parse_grammar;
/// use lex_automata_core::lex::Token;
/// use lex_automata_core::slr::resolve_terminal;
///
/// let g = parse_grammar("E ::= E + T | T\nT ::= id").unwrap();
/// let plus = Token { lexeme: "+".into(), pattern: Some("plus".into()) };
/// let x = Token { lexeme: "x".into(), pattern: Some("id".into()) };
/// assert_eq!(resolve_terminal(&g, &plus).as_deref(), Some("+"));   // via lexeme
/// assert_eq!(resolve_terminal(&g, &x).as_deref(), Some("id"));     // via pattern
/// ```
pub fn resolve_terminal(grammar: &Grammar, token: &Token) -> Option<String> {
    if grammar.is_terminal(&token.lexeme) {
        return Some(token.lexeme.clone());
    }
    match &token.pattern {
        Some(pattern) if grammar.is_terminal(pattern) => Some(pattern.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::parse_grammar;

    fn tok(lexeme: &str, pattern: &str) -> Token {
        Token {
            lexeme: lexeme.into(),
            pattern: Some(pattern.into()),
        }
    }

    fn classes() -> BTreeSet<String> {
        BTreeSet::from(["id".to_string()])
    }

    #[test]
    fn reserved_words_seed_pr_rows() {
        let table = SymbolTable::with_reserved(["if", "then", "else"]);
        assert_eq!(table.len(), 3);
        assert_eq!(table.get("if").unwrap().category, "PR");
        assert_eq!(table.get("then").unwrap().row, 1);
    }

    #[test]
    fn known_lexeme_returns_stored_token() {
        let mut table = SymbolTable::with_reserved(["for"]);
        let out = table.classify(&tok("for", "id"), &classes());
        assert_eq!(out, tok("for", "PR")); // <for, PR>
    }

    #[test]
    fn fresh_identifier_is_inserted_and_tagged_id() {
        let mut table = SymbolTable::with_reserved(["if"]);
        let out = table.classify(&tok("count", "id"), &classes());
        assert_eq!(out, tok("count", "id"));
        // Inserted at the row after the reserved word.
        assert_eq!(table.get("count").unwrap().row, 1);
        // Seeing it again does not insert a second row.
        table.classify(&tok("count", "id"), &classes());
        assert_eq!(table.len(), 2);
    }

    #[test]
    fn non_open_class_tokens_pass_through() {
        let mut table = SymbolTable::new();
        let out = table.classify(&tok("+", "plus"), &classes());
        assert_eq!(out, tok("+", "plus"));
        assert!(table.is_empty()); // operators are not interned
    }

    #[test]
    fn resolve_prefers_lexeme_then_pattern() {
        let g = parse_grammar("S ::= if E then S else S | id = E\nE ::= id | num").unwrap();
        assert_eq!(
            resolve_terminal(&g, &tok("if", "PR")).as_deref(),
            Some("if")
        );
        assert_eq!(
            resolve_terminal(&g, &tok("=", "assign")).as_deref(),
            Some("=")
        );
        assert_eq!(resolve_terminal(&g, &tok("x", "id")).as_deref(), Some("id"));
        assert_eq!(
            resolve_terminal(&g, &tok("9", "num")).as_deref(),
            Some("num")
        );
        // A token that matches no terminal at all.
        assert_eq!(resolve_terminal(&g, &tok("%", "mod")), None);
    }
}
