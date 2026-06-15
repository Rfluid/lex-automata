# Roadmap

A phased delivery view of the framework. Each phase is a self-contained
landing point: at the end of every phase, `cargo test --workspace` is green
and the documentation reflects what has been built. Phases are designed so
that the next can begin without backtracking.

The bullet under each phase tagged **Exit criterion** is what flips the
phase from "in progress" to "done".

## Phase 0 — Project scaffolding _(completed)_

- Workspace `Cargo.toml` with two empty members: `lex-automata-core`,
  `lex-automata-cli`.
- Documentation backbone under `docs/`.
- CI workflows, pre-PR scripts, justfile.
- README, CONTRIBUTING, LICENSE.

**Exit criterion.** `cargo build --workspace` succeeds on an empty workspace
and CI is green on a no-op PR.

## Phase 1 — Regex parser _(completed)_

- AST types in `crates/lex-automata-core/src/regex/ast.rs`.
- Tokenizer + recursive-descent parser.
- Character-class expansion at parse time.
- Errors with `path:line:column: message` formatting.
- Inline unit tests; doctests on every public function.

**Exit criterion.** `parse_definitions(...)` round-trips every example in
[input-format.md](../reference/input-format.md), including the negative
cases.

## Phase 2 — Aho's construction (ER → DFA) _(completed)_

- `Dfa` type in `dfa/`.
- `build::aho::dfa_from_regex`.
- Supporting utilities: `nullable`, `firstpos`, `lastpos`, `followpos`.
- Dragon Book §3.9.5 fixture.
- Property test `prop_aho_matches_reference` (Aho vs. a hand-written
  Thompson + subset reference, kept under `tests/reference.rs`).

**Exit criterion.** Both [`statement/main.md`](../../statement/main.md)
examples produce DFAs whose ASCII dumps match committed snapshots.

## Phase 3 — DFA minimization _(completed)_

- `build::minimize::minimize` (Hopcroft).
- Optional Moore-style refinement under a `cfg(test)` flag, used as the
  cross-validation oracle.
- Property tests for language preservation and idempotency.

**Exit criterion.** Minimized DFAs for the assignment examples have the
expected (minimum) state counts.

## Phase 4 — ε-Union of DFAs _(completed)_

- `Nfa` type with separated ε-edge adjacency.
- `build::union::epsilon_union`.
- Pattern labels survive into final states.

**Exit criterion.** Union of the two `er1`/`er2` DFAs produces an NFA whose
accepting paths preserve `(name, declaration_index)` for every accepting
prefix.

## Phase 5 — Subset construction _(completed)_

- `build::subset::determinize` with memoised ε-closure.
- Tie-breaking: smallest `declaration_index` wins.
- Total-DFA invariant enforced by an explicit sink.

**Exit criterion.** Determinized DFA for the `er1`/`er2` example matches
the assignment's expected token output (see
[examples.md](../getting-started/examples.md)).

## Phase 6 — Lex table + tokenizer _(completed)_

- `LexTable` with a 2D transition matrix.
- JSON / TOML serialization.
- `Lexer::tokenize` (longest-match driver).
- Error reporting with `<lexema, erro!>`.

**Exit criterion.** End-to-end pipeline produces the expected token lists
for both assignment examples, byte-for-byte.

## Phase 7 — Visualization _(completed)_

- ASCII renderers for per-definition DFAs and the lex table.
- Graphviz DOT renderers.
- Snapshot tests on every renderer.

**Exit criterion.** `lex-automata viz` renders every example used in the
docs and the rendered output is committed under `tests/snapshots/`.

## Phase 8 — CLI _(completed)_

- `clap`-derive subcommands `build`, `run`, `viz`.
- Exit-code policy from [cli.md](../reference/cli.md).
- Shell completions (`generate-completions`).
- Black-box CLI tests with `assert_cmd`.

**Exit criterion.** `lex-automata --help` matches the subcommand layout in
[cli.md](../reference/cli.md), and every documented subcommand has at least
one CLI test.

## Phase 9 — Polish and release

- README + docs reviewed end-to-end.
- Tagged release `v0.1.0` with prebuilt archives produced by
  [`release.yml`](../../.github/workflows/release.yml).
- Crates published to crates.io.

**Exit criterion.** `lex-automata-core` and `lex-automata-cli` resolve from
crates.io, and the assignment can be reproduced from a fresh checkout in
under five minutes.

## Out of scope (for now)

- Negated character classes (`[^…]`).
- Anchors (`^`, `$`).
- Unicode classes (`\d`, `\w`, etc.).
- Streaming tokenization of inputs that do not fit in memory.
- A graphical UI. The CLI's `viz` subcommand is the only graphical surface
  the framework needs for the assignment.
