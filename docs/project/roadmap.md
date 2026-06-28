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

# Part 2 — SLR parser generator

Part 2 builds the syntactic-analyzer generator on top of the lexer: a
context-free grammar becomes an SLR ACTION/GOTO table, and the table drives
an LR parser over the lexer's token stream. The same two-interface,
two-crate discipline holds — algorithms in `lex-automata-core`, I/O in the
CLI. New core modules live under `grammar/` and `slr/`; the grammar file
format is the contract in
[grammar-format.md](../reference/grammar-format.md).

## Phase 10 — Grammar front-end _(completed)_

- `Symbol`, `Production`, `Grammar` types in
  `crates/lex-automata-core/src/grammar/{mod.rs, grammar.rs}`.
- `parse_grammar(...)` in `grammar/parser.rs` for the `::=` format, with
  `|`-alternatives desugared to separate productions.
- Structural classification: a symbol is a non-terminal iff it appears on a
  LHS; everything else in a body is a terminal. No `%token` section.
- Augmentation `S' → S`; `&` = ε (empty body); `$` reserved as the
  end-of-input marker.
- Reserved-words file loader.
- `GrammarError` in `grammar/error.rs` with `path:line: message` formatting.

**Exit criterion.** Every grammar in `data/` round-trips through
`parse_grammar`, and malformed inputs report `path:line: message`.

## Phase 11 — First & Follow _(completed)_

- `slr/first_follow.rs`: FIRST and FOLLOW computed to a fixed point
  (Aho §4.4.2), with ε handled per the standard rules.

**Exit criterion.** FIRST/FOLLOW for `data/expr.grammar` match the
hand-computed values in
[10-slr-parsing.md](../wiki/10-slr-parsing.md).

## Phase 12 — LR(0) item automaton _(completed)_

- `slr/items.rs`: LR(0) items, `closure`, `GOTO`, and the canonical
  collection of item sets (Aho figs 4.32/4.33).

**Exit criterion.** The canonical collection for `data/expr.grammar` has the
12 states `I0..I11` worked out in
[10-slr-parsing.md](../wiki/10-slr-parsing.md).

## Phase 13 — SLR table construction _(completed)_

- `slr/table.rs`: the SLR ACTION/GOTO table (alg 4.38), serializable like
  the lex table (ADR-013).
- Conflict detection (shift/reduce, reduce/reduce); `ConflictError` in
  `slr/error.rs` reports the offending state and lookahead.

**Exit criterion.** The ACTION/GOTO table for `data/expr.grammar` matches
the wiki table byte-for-byte (snapshot), and a known-ambiguous grammar
reports a conflict with its state and lookahead.

## Phase 14 — Symbol table + token→terminal resolution _(completed)_

- `slr/symbols.rs`: the `SymbolTable`, shared state seeded with the reserved
  words as category `PR`; lookup-or-insert yields `<word, PR>` or `<id, n>`.
- Token→terminal resolution: lexeme-if-declared-terminal, else
  pattern/category name — the rule in
  [grammar-format.md](../reference/grammar-format.md).

**Exit criterion.** `data/stmt.*` produces the expected
`<if, PR>` / `<id, n>` token stream (see `data/stmt.tokens`).

## Phase 15 — LR parsing driver _(completed)_

- `slr/driver.rs`: the table-driven LR parser (alg 4.44) — the
  stack-of-states loop — emitting the reduction sequence (rightmost
  derivation reversed) or a positioned syntax error.

**Exit criterion.** `data/expr.tokens` accepts with the wiki's reduction
trace; `data/expr-bad.tokens` is rejected in state 6 on `*`.

## Phase 16 — CLI _(completed)_

- `clap`-derive `grammar` command group: `grammar build`, `grammar parse`,
  `grammar viz`.
- The integrated `compile` command: lexer → symbol table → parser, driven by
  `--defs <REGEX> --grammar <GRAMMAR> [--reserved <FILE>] <SOURCE>`.
- Exit-code policy and `-` = stdin, consistent with part 1.

**Exit criterion.** `lex-automata --help` matches the subcommand layout in
[cli.md](../reference/cli.md), and every documented `grammar`/`compile`
subcommand has at least one `assert_cmd` black-box test.

## Phase 17 — Visualization _(completed)_

- ASCII and Graphviz DOT renderers for the LR(0) automaton and the
  ACTION/GOTO parse table.
- Snapshot tests on every renderer.

**Exit criterion.** `lex-automata grammar viz` renders every part-2 example
used in the docs and the rendered output is committed under
`tests/snapshots/`.

## Phase 18 — Part-2 polish & integrated demo _(completed)_

- End-to-end `data/stmt.*` (lex → symbol table → parse) works through the
  integrated `compile` command.
- README + part-2 docs reviewed end-to-end.

**Exit criterion.** The integrated `compile` reproduces the accept/reject
demos (`data/stmt.src`, `data/stmt-bad.src`) from a fresh checkout.

## Out of scope (for now)

- Negated character classes (`[^…]`).
- Anchors (`^`, `$`).
- Unicode classes (`\d`, `\w`, etc.).
- Streaming tokenization of inputs that do not fit in memory.
- A graphical UI. The CLI's `viz` subcommand is the only graphical surface
  the framework needs for the assignment.
- LALR(1) and canonical LR(1) table construction — SLR(1) only (ADR-011).
- Operator-precedence / associativity conflict resolution; the fix for a
  conflict is to rewrite the grammar.
- Error productions and panic-mode recovery beyond reporting the first
  syntax error.
- Semantic actions or AST building beyond the emitted reduction list.
