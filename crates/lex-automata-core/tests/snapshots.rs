//! ASCII-dump snapshot tests for the Aho-constructed DFAs of every
//! definition in `statement/main.md` (Examples 1 and 2).
//!
//! These snapshots are the Phase 2 exit criterion: any change to the
//! regex front-end, position-numbering, or subset construction that
//! perturbs the output here is caught by `cargo test`. To regenerate after
//! an intentional change, run `cargo insta accept` (or
//! `INSTA_UPDATE=always cargo test`).

use lex_automata_core::{dfa_from_regex, parse_definitions};

fn dfa_dump(src: &str) -> String {
    let defs = parse_definitions(src).expect("parse_definitions failed");
    assert_eq!(defs.len(), 1, "expected exactly one definition in `{src}`");
    dfa_from_regex(&defs[0].regex).to_string()
}

// ----------------------------------------------------------------
// Example 1 — identifiers and numbers.
// ----------------------------------------------------------------

#[test]
fn dfa_dump_for_identifier_pattern() {
    insta::assert_snapshot!(dfa_dump("id: [a-zA-Z]([a-zA-Z] | [0-9])*"));
}

#[test]
fn dfa_dump_for_number_pattern() {
    insta::assert_snapshot!(dfa_dump("num: [1-9]([0-9])* | 0"));
}

// ----------------------------------------------------------------
// Example 2 — words starting with `a` or `b`.
// ----------------------------------------------------------------

#[test]
fn dfa_dump_for_er1_pattern() {
    insta::assert_snapshot!(dfa_dump("er1: a?(a | b)+"));
}

#[test]
fn dfa_dump_for_er2_pattern() {
    insta::assert_snapshot!(dfa_dump("er2: b?(a | b)+"));
}
