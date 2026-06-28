//! Black-box CLI tests. Each documented subcommand has at least one test;
//! the example pipelines are exercised end-to-end through the actual binary,
//! including exit codes.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::tempdir;

/// Absolute path to a `data/` fixture (the fixtures live at the workspace
/// root, two levels up from this crate).
fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data")
        .join(name)
}

fn bin() -> Command {
    Command::cargo_bin("lex-automata").unwrap()
}

/// Run a command and return its stdout as a `String`.
fn stdout_of(cmd: &mut Command) -> String {
    String::from_utf8(cmd.output().unwrap().stdout).unwrap()
}

/// Count the state rows in a `viz dfa`/`viz table` matrix: every line with a
/// `|` column separator except the header.
fn state_rows(matrix: &str) -> usize {
    matrix
        .lines()
        .filter(|line| line.contains('|'))
        .count()
        .saturating_sub(1)
}

/// Build `defs` into `out` (JSON) and assert success.
fn build(defs: &str, out: &Path) {
    bin()
        .arg("build")
        .arg(data(defs))
        .arg("--out")
        .arg(out)
        .assert()
        .success();
}

// ---------------------------------------------------------------- build/run

#[test]
fn example1_round_trips_byte_for_byte() {
    let dir = tempdir().unwrap();
    let table = dir.path().join("id-num.json");
    build("id-num.regex", &table);

    bin()
        .arg("run")
        .arg(&table)
        .arg(data("id-num.txt"))
        .assert()
        .success()
        .stdout(
            "<a, id>\n<0, num>\n<teste, id>\n<21, num>\n<alpha, id>\n<3444, num>\n<a43teste, id>\n",
        );
}

#[test]
fn error_recovery_splits_messy_slice_and_exits_one() {
    let dir = tempdir().unwrap();
    let table = dir.path().join("id-num.json");
    build("id-num.regex", &table);

    bin()
        .arg("run")
        .arg(&table)
        .arg(data("id-num-bad.txt"))
        .assert()
        .code(1)
        .stdout("<hello, id>\n<123, num>\n<abc, id>\n<!, erro!>\n");
}

#[test]
fn example2_literal_tags_everything_er1() {
    let dir = tempdir().unwrap();
    let table = dir.path().join("ab.json");
    build("ab.regex", &table);

    bin()
        .arg("run")
        .arg(&table)
        .arg(data("ab.txt"))
        .assert()
        .success()
        .stdout("<aa, er1>\n<bbbba, er1>\n<ababab, er1>\n<bbbbb, er1>\n");
}

#[test]
fn example2_anchored_distinguishes_patterns() {
    let dir = tempdir().unwrap();
    let table = dir.path().join("ab-anchored.json");
    build("ab-anchored.regex", &table);

    bin()
        .arg("run")
        .arg(&table)
        .arg(data("ab.txt"))
        .assert()
        .success()
        .stdout("<aa, er1>\n<bbbba, er2>\n<ababab, er1>\n<bbbbb, er2>\n");
}

#[test]
fn keywords_resolve_by_longest_match_and_declaration_order() {
    let dir = tempdir().unwrap();
    let table = dir.path().join("mini.json");
    build("mini.regex", &table);

    // `if` is the keyword, but `iffy` is one identifier (longest match wins).
    bin()
        .arg("run")
        .arg(&table)
        .arg("-")
        .write_stdin("if iffy")
        .assert()
        .success()
        .stdout("<if, kw_if>\n<iffy, id>\n");
}

#[test]
fn toml_table_round_trips_through_build_and_run() {
    let dir = tempdir().unwrap();
    let table = dir.path().join("id-num.toml");
    bin()
        .arg("build")
        .arg(data("id-num.regex"))
        .arg("--out")
        .arg(&table)
        .args(["--format", "toml"])
        .assert()
        .success();

    bin()
        .arg("run")
        .arg(&table)
        .arg(data("id-num.txt"))
        .assert()
        .success()
        .stdout(predicate::str::starts_with("<a, id>\n<0, num>\n"));
}

#[test]
fn build_keep_intermediate_writes_dfas_and_union_nfa() {
    let dir = tempdir().unwrap();
    let table = dir.path().join("id-num.json");
    let interm = dir.path().join("interm");
    bin()
        .arg("build")
        .arg(data("id-num.regex"))
        .arg("--out")
        .arg(&table)
        .arg("--keep-intermediate")
        .arg(&interm)
        .assert()
        .success();

    assert!(interm.join("dfa-id.txt").exists());
    assert!(interm.join("dfa-num.txt").exists());
    assert!(interm.join("union-nfa.txt").exists());
}

// ---------------------------------------------------------------- run options

#[test]
fn error_mode_stop_halts_after_first_error() {
    let dir = tempdir().unwrap();
    let table = dir.path().join("id-num.json");
    build("id-num.regex", &table);

    bin()
        .arg("run")
        .arg(&table)
        .arg("-")
        .args(["--error-mode", "stop"])
        .write_stdin("teste ! more")
        .assert()
        .code(1)
        .stdout("<teste, id>\n<!, erro!>\n");
}

#[test]
fn separator_newline_splits_only_on_newlines() {
    let dir = tempdir().unwrap();
    let table = dir.path().join("id-num.json");
    build("id-num.regex", &table);

    bin()
        .arg("run")
        .arg(&table)
        .arg("-")
        .args(["--separator", "newline"])
        .write_stdin("teste\n21\n")
        .assert()
        .success()
        .stdout("<teste, id>\n<21, num>\n");
}

// ---------------------------------------------------------------- exit codes

#[test]
fn build_reports_parse_error_with_exit_two() {
    let dir = tempdir().unwrap();
    let bad = dir.path().join("bad.regex");
    std::fs::write(&bad, "id: (a\n").unwrap();

    bin()
        .arg("build")
        .arg(&bad)
        .arg("--out")
        .arg(dir.path().join("out.json"))
        .assert()
        .code(2)
        .stderr(predicate::str::contains("unbalanced"));
}

#[test]
fn build_reports_missing_input_with_exit_four() {
    let dir = tempdir().unwrap();
    bin()
        .arg("build")
        .arg(data("does-not-exist.regex"))
        .arg("--out")
        .arg(dir.path().join("out.json"))
        .assert()
        .code(4);
}

// ---------------------------------------------------------------- viz

#[test]
fn viz_dfa_renders_named_definition_as_dot() {
    bin()
        .arg("viz")
        .arg("dfa")
        .arg(data("id-num.regex"))
        .args(["--name", "num", "--format", "dot"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("digraph dfa {").and(predicate::str::contains("doublecircle")),
        );
}

#[test]
fn viz_dfa_ascii_renders_a_transition_matrix() {
    bin()
        .arg("viz")
        .arg("dfa")
        .arg(data("id-num.regex"))
        .args(["--name", "num"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("state |")
                .and(predicate::str::contains("| final"))
                .and(predicate::str::contains("->0")),
        );
}

#[test]
fn viz_dfa_stage_shows_minimization_reducing_states() {
    // `aa|ab|ba|bb`: Aho yields 4 states (two equivalent); minimization → 3.
    let aho = stdout_of(
        bin()
            .arg("viz")
            .arg("dfa")
            .arg(data("pairs.regex"))
            .args(["--stage", "aho"]),
    );
    let min = stdout_of(
        bin()
            .arg("viz")
            .arg("dfa")
            .arg(data("pairs.regex"))
            .args(["--stage", "min"]),
    );
    assert_eq!(state_rows(&aho), 4, "raw Aho DFA should have 4 states");
    assert_eq!(state_rows(&min), 3, "minimized DFA should have 3 states");
}

#[test]
fn viz_dfa_unknown_name_exits_two() {
    bin()
        .arg("viz")
        .arg("dfa")
        .arg(data("id-num.regex"))
        .args(["--name", "nope"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("no definition named"));
}

#[test]
fn viz_table_renders_ascii_matrix() {
    let dir = tempdir().unwrap();
    let table = dir.path().join("id-num.json");
    build("id-num.regex", &table);

    bin()
        .arg("viz")
        .arg("table")
        .arg(&table)
        .assert()
        .success()
        .stdout(
            predicate::str::contains("state")
                .and(predicate::str::contains("pattern"))
                .and(predicate::str::contains("num")),
        );
}

// ---------------------------------------------------------------- misc

#[test]
fn help_lists_every_subcommand() {
    bin().arg("--help").assert().success().stdout(
        predicate::str::contains("build")
            .and(predicate::str::contains("run"))
            .and(predicate::str::contains("viz")),
    );
}

#[test]
fn generate_completions_emits_a_bash_script() {
    bin()
        .args(["generate-completions", "bash"])
        .assert()
        .success()
        .stdout(predicate::str::contains("lex-automata"));
}

// ============================================================ part 2 — grammar

/// Build `grammar` into `out` (JSON) and assert success.
fn grammar_build(grammar: &str, out: &Path) {
    bin()
        .arg("grammar")
        .arg("build")
        .arg(data(grammar))
        .arg("--out")
        .arg(out)
        .assert()
        .success();
}

#[test]
fn grammar_parse_accepts_valid_token_list() {
    let dir = tempdir().unwrap();
    let table = dir.path().join("expr.json");
    grammar_build("expr.grammar", &table);

    bin()
        .arg("grammar")
        .arg("parse")
        .arg(&table)
        .arg(data("expr.tokens"))
        .assert()
        .success()
        .stdout(predicate::str::contains("accept").and(predicate::str::contains("E -> E + T")));
}

#[test]
fn grammar_parse_rejects_syntax_error_with_exit_one() {
    let dir = tempdir().unwrap();
    let table = dir.path().join("expr.json");
    grammar_build("expr.grammar", &table);

    bin()
        .arg("grammar")
        .arg("parse")
        .arg(&table)
        .arg(data("expr-bad.tokens"))
        .assert()
        .code(1)
        .stdout(predicate::str::contains("syntax error").and(predicate::str::contains("state 6")));
}

#[test]
fn grammar_build_reports_conflict_with_exit_five() {
    let dir = tempdir().unwrap();
    let ambiguous = dir.path().join("amb.grammar");
    // Dangling-else with an optional else is ambiguous → shift/reduce.
    std::fs::write(&ambiguous, "S ::= i S e S | i S | a\n").unwrap();

    bin()
        .arg("grammar")
        .arg("build")
        .arg(&ambiguous)
        .arg("--out")
        .arg(dir.path().join("amb.json"))
        .assert()
        .code(5)
        .stderr(predicate::str::contains("not SLR(1)"));
}

#[test]
fn grammar_build_reports_grammar_error_with_exit_two() {
    let dir = tempdir().unwrap();
    let bad = dir.path().join("bad.grammar");
    std::fs::write(&bad, "E is missing the separator\n").unwrap();

    bin()
        .arg("grammar")
        .arg("build")
        .arg(&bad)
        .arg("--out")
        .arg(dir.path().join("out.json"))
        .assert()
        .code(2)
        .stderr(predicate::str::contains("missing `::=`"));
}

#[test]
fn grammar_viz_table_renders_action_goto_matrix() {
    let dir = tempdir().unwrap();
    let table = dir.path().join("expr.json");
    grammar_build("expr.grammar", &table);

    bin()
        .arg("grammar")
        .arg("viz")
        .arg("table")
        .arg(&table)
        .assert()
        .success()
        .stdout(
            predicate::str::contains("state")
                .and(predicate::str::contains("acc"))
                .and(predicate::str::contains("s4")),
        );
}

#[test]
fn grammar_viz_automaton_lists_item_sets() {
    bin()
        .arg("grammar")
        .arg("viz")
        .arg("automaton")
        .arg(data("expr.grammar"))
        .assert()
        .success()
        .stdout(
            predicate::str::contains("I0:")
                .and(predicate::str::contains("E' -> . E"))
                .and(predicate::str::contains("on E -> I1")),
        );
}

#[test]
fn grammar_table_round_trips_through_toml() {
    let dir = tempdir().unwrap();
    let table = dir.path().join("expr.toml");
    bin()
        .arg("grammar")
        .arg("build")
        .arg(data("expr.grammar"))
        .arg("--out")
        .arg(&table)
        .args(["--format", "toml"])
        .assert()
        .success();

    bin()
        .arg("grammar")
        .arg("parse")
        .arg(&table)
        .arg(data("expr.tokens"))
        .assert()
        .success()
        .stdout(predicate::str::contains("accept"));
}

// ============================================================ part 2 — compile

#[test]
fn compile_integrates_lexer_symbol_table_and_parser() {
    bin()
        .arg("compile")
        .args(["--defs", data("stmt.regex").to_str().unwrap()])
        .args(["--grammar", data("stmt.grammar").to_str().unwrap()])
        .args(["--reserved", data("stmt.reserved").to_str().unwrap()])
        .arg(data("stmt.src"))
        .assert()
        .success()
        .stdout(
            // Reserved word tagged PR, identifier interned, parse accepts.
            predicate::str::contains("<if, PR>")
                .and(predicate::str::contains("<x, id>"))
                .and(predicate::str::contains("accept")),
        );
}

#[test]
fn compile_reports_syntax_error_with_exit_one() {
    bin()
        .arg("compile")
        .args(["--defs", data("stmt.regex").to_str().unwrap()])
        .args(["--grammar", data("stmt.grammar").to_str().unwrap()])
        .args(["--reserved", data("stmt.reserved").to_str().unwrap()])
        .arg(data("stmt-bad.src"))
        .assert()
        .code(1)
        .stdout(predicate::str::contains("syntax error"));
}

#[test]
fn help_lists_part_two_subcommands() {
    bin()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("grammar").and(predicate::str::contains("compile")));
}
