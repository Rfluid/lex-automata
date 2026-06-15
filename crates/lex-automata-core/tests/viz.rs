//! Snapshot tests for the visualization renderers.
//!
//! These pin the rendered DOT / ASCII output for the example definitions.
//! Regenerate after an intentional change with
//! `INSTA_UPDATE=always cargo test -p lex-automata-core --test viz`.

use lex_automata_core::viz::{dfa_to_ascii, dfa_to_dot, table_to_ascii, table_to_dot};
use lex_automata_core::{compile_definitions, dfa_from_regex, minimize, parse_definitions};

fn dfa_dot(def_src: &str) -> String {
    let defs = parse_definitions(def_src).expect("parse");
    dfa_to_dot(&minimize(&dfa_from_regex(&defs[0].regex)))
}

fn dfa_ascii(def_src: &str) -> String {
    let defs = parse_definitions(def_src).expect("parse");
    // The per-definition ASCII form is the minimized DFA's `Display`.
    minimize(&dfa_from_regex(&defs[0].regex)).to_string()
}

const ID_NUM: &str = "id: [a-zA-Z]([a-zA-Z] | [0-9])*\nnum: [1-9]([0-9])* | 0";
const AB_ANCHORED: &str = "er1: a(a | b)*\ner2: b(a | b)*";

// ---- per-definition DFA renderers ----

#[test]
fn dfa_dot_for_num() {
    insta::assert_snapshot!(dfa_dot("num: [1-9]([0-9])* | 0"));
}

#[test]
fn dfa_ascii_for_num() {
    insta::assert_snapshot!(dfa_ascii("num: [1-9]([0-9])* | 0"));
}

#[test]
fn dfa_dot_for_er1_anchored() {
    insta::assert_snapshot!(dfa_dot("er1: a(a | b)*"));
}

// The two construction stages, as transition matrices. `aa|ab|ba|bb` is the
// canonical case where Aho over-generates (4 states) and minimization
// collapses the two equivalent states (3 states).

#[test]
fn dfa_matrix_aho_for_pairs() {
    let defs = parse_definitions("pair: aa | ab | ba | bb").unwrap();
    insta::assert_snapshot!(dfa_to_ascii(&dfa_from_regex(&defs[0].regex)));
}

#[test]
fn dfa_matrix_min_for_pairs() {
    let defs = parse_definitions("pair: aa | ab | ba | bb").unwrap();
    insta::assert_snapshot!(dfa_to_ascii(&minimize(&dfa_from_regex(&defs[0].regex))));
}

// ---- final lex-table renderers ----

#[test]
fn table_ascii_for_id_num() {
    let table = compile_definitions(&parse_definitions(ID_NUM).unwrap());
    insta::assert_snapshot!(table_to_ascii(&table));
}

#[test]
fn table_dot_for_id_num() {
    let table = compile_definitions(&parse_definitions(ID_NUM).unwrap());
    insta::assert_snapshot!(table_to_dot(&table));
}

#[test]
fn table_ascii_for_ab_anchored() {
    let table = compile_definitions(&parse_definitions(AB_ANCHORED).unwrap());
    insta::assert_snapshot!(table_to_ascii(&table));
}
