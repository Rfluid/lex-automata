# Testing

The test suite is layered to match the pipeline. Each layer covers a
specific surface; failures pinpoint the responsible stage.

| Layer            | Lives in                                      | What it covers                                              |
| ---------------- | --------------------------------------------- | ----------------------------------------------------------- |
| Unit tests       | `#[cfg(test)] mod tests` next to each module  | Algorithm-level correctness on small handmade inputs.       |
| Integration      | `crates/<crate>/tests/`                       | Whole-pipeline behaviour against fixtures.                  |
| Snapshot         | `tests/snapshots/` (managed by `insta`)       | Stable rendering of DFAs, lex tables, token lists.          |
| Property         | `crates/lex-automata-core/tests/property.rs`  | Algorithm invariants on randomised inputs.                  |
| CLI              | `crates/lex-automata-cli/tests/`              | Black-box behaviour of every subcommand.                    |

## Running the suite

```bash
make test                # everything, mirrors CI
cargo test --workspace --locked     # equivalent
cargo test -p lex-automata-core     # just the library
cargo test -p lex-automata-cli      # just the CLI
cargo test --test property          # just the property suite
```

Use `cargo test -- --nocapture` to keep `println!` / `tracing` output for
debugging.

## Unit tests

Each algorithm module has an inline `mod tests` block with hand-picked
inputs whose expected output was derived on paper. These run on every
`cargo test` and are the first place a regression shows up.

Conventions:

- Test names describe the scenario, not the function: `aho_dragon_book_3_9_5`,
  `minimize_collapses_two_equivalent_states`.
- Inputs and expected outputs are inline literals; avoid loading fixtures
  here so failures are self-contained.
- Use `assert_eq!`, not `assert!(a == b)` — the diff is more readable.

## Integration tests

`crates/lex-automata-core/tests/pipeline.rs` runs the whole pipeline end to
end on each `tests/fixtures/<name>/` directory:

```
fixtures/
├── id-num/
│   ├── input.regex
│   ├── input.txt
│   ├── expected.tokens
│   └── expected.table.json
└── ab/
    └── ...
```

The driver:

1. Reads `input.regex` and runs `compile`.
2. Compares the resulting `LexTable` against `expected.table.json`.
3. Reads `input.txt` and runs `tokenize`.
4. Compares the resulting token list against `expected.tokens`.

A new fixture is added by dropping a directory under `fixtures/`; the
driver picks it up automatically.

## Snapshot tests

We use [`insta`](https://insta.rs) for rendered output (DFA dumps, table
dumps, token lists). Snapshots live alongside their tests as
`*.snap` files. To accept a deliberate change:

```bash
cargo install cargo-insta --locked
cargo insta review
```

Snapshots are committed; `cargo insta review` is the only sanctioned way to
update them.

## Property tests

[`proptest`](https://proptest-rs.github.io/proptest/) drives randomised
checks of the cross-stage invariants in
[architecture/pipeline.md](../architecture/pipeline.md):

- `prop_minimize_preserves_language` — `L(minimize(D)) = L(D)`.
- `prop_subset_preserves_language` — `L(determinize(N)) = L(N)`.
- `prop_aho_matches_reference` — Aho-built DFAs match a Thompson + subset
  reference path on random regex / string pairs.
- `prop_minimize_idempotent` — `minimize(minimize(D))` has the same state
  count as `minimize(D)`.

Inputs are bounded — random regular expressions of depth ≤ 6 and random
strings of length ≤ 32 — to keep CI runtime under a minute.

When a property test fails, `proptest` shrinks the input and writes the
minimal failing case to `proptest-regressions/`. Commit the regression file:
it is replayed on every subsequent run, so the bug stays fixed.

## CLI tests

`crates/lex-automata-cli/tests/cli.rs` uses
[`assert_cmd`](https://docs.rs/assert_cmd) and
[`predicates`](https://docs.rs/predicates) to drive the binary in a
temporary directory. Each test:

1. Writes the input fixtures into a `tempfile::TempDir`.
2. Runs `lex-automata <subcommand> ...` against them.
3. Asserts the exit code, stdout, and any output files match.

Conventions:

- Subcommand exit codes are checked explicitly (see [cli.md](../reference/cli.md)).
- File comparison uses snapshot tests (`insta::assert_snapshot!`) so diffs
  on golden output are reviewable.

## Doctests

Every public algorithm function in `lex-automata-core` carries a doctest
whose expected output appears in the docs (see e.g. the worked example for
`build::aho::dfa_from_regex`). They double as algorithm documentation; CI
runs them via `cargo test --workspace --doc`.

## What CI gates on

The `pull_request` workflow ([`.github/workflows/quality-and-security.yml`](../../.github/workflows/quality-and-security.yml))
gates merges on:

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --locked` (unit + integration + snapshot + property + CLI + doctests)
- Platform validation on Linux and macOS (full test + release build).
- `cargo audit`.
- CodeQL SAST.
- Gitleaks secret scan.

Run all of them locally with:

```bash
make pre-pr-check
```
