//! The lex table and the runtime tokenizer, plus the end-to-end compilation
//! orchestrator that ties the build stages together.
//!
//! - [`table`] owns [`LexTable`], the serializable implicit representation of
//!   the final lexer DFA.
//! - [`lexer`] owns the maximal-munch [`Lexer`] that drives a table over a
//!   source text.
//! - [`compile_definitions`] / [`compile_with_artifacts`] run the full
//!   pipeline: each definition → Aho DFA → minimize → ε-union → determinize →
//!   table.

pub mod lexer;
pub mod table;

pub use lexer::{ErrorMode, Lexer, Separator, Token};
pub use table::{LexTable, SINK, TABLE_VERSION};

use crate::nfa::nfa::Nfa;
use crate::{Definition, Dfa, determinize, dfa_from_regex, epsilon_union, minimize};

/// Every intermediate artefact of a compilation, kept for visualization and
/// `build --keep-intermediate`.
#[derive(Debug, Clone)]
pub struct Artifacts {
    /// One minimized DFA per definition, in declaration order (name, DFA).
    pub per_definition: Vec<(String, Dfa)>,
    /// The ε-union of all per-definition DFAs (pre-determinization).
    pub union: Nfa,
    /// The final lexical-analysis table.
    pub table: LexTable,
}

/// Compile regular definitions into a [`LexTable`], keeping every
/// intermediate artefact.
///
/// Pipeline, per definition then merged:
///
/// 1. [`dfa_from_regex`] — Aho's followpos construction.
/// 2. [`minimize`] — Hopcroft minimization.
/// 3. [`epsilon_union`] — weld the per-definition DFAs under one ε-start.
/// 4. [`determinize`] — subset construction with first-declaration tie-break.
/// 5. [`LexTable::from_labeled_dfa`] — flatten into the implicit table.
///
/// # Example
///
/// ```
/// use lex_automata_core::{parse_definitions, compile_with_artifacts};
///
/// let defs = parse_definitions("id: [a-z]+\nnum: [0-9]+").unwrap();
/// let art = compile_with_artifacts(&defs);
/// assert_eq!(art.per_definition.len(), 2);
/// assert_eq!(art.per_definition[0].0, "id");
/// assert!(art.table.alphabet.contains(&'a'));
/// ```
pub fn compile_with_artifacts(definitions: &[Definition]) -> Artifacts {
    let per_definition: Vec<(String, Dfa)> = definitions
        .iter()
        .map(|definition| {
            (
                definition.name.clone(),
                minimize(&dfa_from_regex(&definition.regex)),
            )
        })
        .collect();

    let union = epsilon_union(per_definition.clone());
    let labeled = determinize(&union);
    let table = LexTable::from_labeled_dfa(&labeled);

    Artifacts {
        per_definition,
        union,
        table,
    }
}

/// Compile regular definitions straight to a [`LexTable`].
///
/// Convenience wrapper over [`compile_with_artifacts`] for callers that only
/// need the final table.
///
/// # Example
///
/// ```
/// use lex_automata_core::{parse_definitions, compile_definitions};
///
/// let defs = parse_definitions("num: [1-9][0-9]* | 0").unwrap();
/// let table = compile_definitions(&defs);
/// assert_eq!(table.version, 1);
/// ```
pub fn compile_definitions(definitions: &[Definition]) -> LexTable {
    compile_with_artifacts(definitions).table
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_definitions;

    #[test]
    fn pipeline_produces_table_and_intermediates() {
        let defs = parse_definitions("id: [a-zA-Z]+\nnum: [0-9]+").unwrap();
        let art = compile_with_artifacts(&defs);
        assert_eq!(art.per_definition.len(), 2);
        assert_eq!(art.per_definition[0].0, "id");
        assert_eq!(art.per_definition[1].0, "num");
        // The union has a fresh start plus both sub-automata.
        assert!(art.union.state_count() > art.per_definition.len());
        // The table recognizes something from each definition.
        let lexer = Lexer::from_table(&art.table);
        let toks = lexer.tokenize("abc 123", Separator::Any, ErrorMode::Continue);
        assert_eq!(toks[0].pattern.as_deref(), Some("id"));
        assert_eq!(toks[1].pattern.as_deref(), Some("num"));
    }

    #[test]
    fn empty_definitions_compile_to_an_empty_table() {
        let table = compile_definitions(&[]);
        assert!(table.finals.is_empty());
        assert!(table.alphabet.is_empty());
        let lexer = Lexer::from_table(&table);
        // Nothing is recognized; every slice is an error.
        let toks = lexer.tokenize("a b", Separator::Any, ErrorMode::Continue);
        assert!(toks.iter().all(Token::is_error));
    }
}
