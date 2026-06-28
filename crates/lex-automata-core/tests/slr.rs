//! Snapshot tests for the part-2 SLR artefacts.
//!
//! These pin the rendered ACTION/GOTO table and the LR(0) automaton for the
//! canonical expression grammar (Aho §4.6). Regenerate after an intentional
//! change with
//! `INSTA_UPDATE=always cargo test -p lex-automata-core --test slr`.

use lex_automata_core::grammar::parse_grammar;
use lex_automata_core::slr::SlrTable;
use lex_automata_core::slr::viz::{
    automaton_to_ascii, automaton_to_dot, table_to_ascii, table_to_dot,
};

const EXPR: &str = "E ::= E + T | T\nT ::= T * F | F\nF ::= ( E ) | id";

#[test]
fn slr_table_ascii_for_expr() {
    let grammar = parse_grammar(EXPR).unwrap();
    let table = SlrTable::build(&grammar).unwrap();
    insta::assert_snapshot!(table_to_ascii(&table));
}

#[test]
fn slr_table_dot_for_expr() {
    let grammar = parse_grammar(EXPR).unwrap();
    let table = SlrTable::build(&grammar).unwrap();
    insta::assert_snapshot!(table_to_dot(&table));
}

#[test]
fn lr0_automaton_ascii_for_expr() {
    let grammar = parse_grammar(EXPR).unwrap();
    insta::assert_snapshot!(automaton_to_ascii(&grammar));
}

#[test]
fn lr0_automaton_dot_for_expr() {
    let grammar = parse_grammar(EXPR).unwrap();
    insta::assert_snapshot!(automaton_to_dot(&grammar));
}
