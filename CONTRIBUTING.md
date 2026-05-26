# Contributing

Thanks for your interest in `lex-automata`. This guide covers the local
development loop, branch and commit conventions, and the test gates a change
must pass before merging.

## Prerequisites

- **Rust toolchain** — pinned to `1.94.0` (matches CI). Install via
  [rustup](https://rustup.rs):
    ```bash
    rustup install 1.94.0
    rustup default 1.94.0
    rustup component add rustfmt clippy
    ```
- **Linux or macOS** — both runners are exercised in CI.
- See [docs/getting-started/installation.md](docs/getting-started/installation.md)
  for full host setup, including optional development tools.

### Optional development tools

- [`gitleaks`](https://github.com/gitleaks/gitleaks) — secret scanning. The
  pre-PR scripts skip the gitleaks step if not installed.
- `cargo-audit` — dependency vulnerability scanner. The pre-PR scripts
  auto-install it on first run.

## Local Loop

The full check suite is wrapped by two scripts that mirror what runs in CI:

```bash
just pre-pr        # auto-fixes formatting, then runs every check in waves
just pre-pr-check  # check-only, exact mirror of the CI workflow
```

Both wrap the same scripts under `scripts/`. Install [`just`](https://github.com/casey/just) via `cargo install just` or your package manager. Run `just` with no arguments to list all recipes (`fmt`, `lint`, `test`, `test-tokenizer`, `audit`, `build`, `release`, …).

Run them often — they are fast and they fail loudly with hints.

Standalone commands, equivalent to the CI steps:

```bash
cargo build --workspace
cargo test  --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all -- --check
cargo audit
```

## Branches

- `main` — protected; releases are cut from here.
- `feature/<short-name>` — new features.
- `fix/<short-name>` — bug fixes.
- `docs/<short-name>` — documentation-only changes.
- `chore/<short-name>` — build, CI, release machinery.

Work happens on a topic branch; a PR targets `main`.

## Commits

Use [Conventional Commits](https://www.conventionalcommits.org/):

```
<type>(<scope>): <imperative summary>

<body — wrap at 72 cols>
```

Types in active use: `feat`, `fix`, `docs`, `chore`, `refactor`, `test`,
`perf`, `style`.

Common scopes: `core`, `cli`, `regex`, `nfa`, `dfa`, `build`, `lex`, `viz`,
`docs`, `scripts`, `tests`, `ci`, `deps`, `release`.

## Pull Requests

A PR should:

- Link the issue it closes (`Closes #N`) when applicable.
- Include a "Test plan" section describing what was run.
- Pass all CI jobs triggered on `pull_request` to `main`:
    - `cargo fmt --all --check`
    - `cargo clippy --workspace --all-targets --locked -- -D warnings`
    - `cargo test --workspace --locked`
    - Platform validation on Linux and macOS
    - `cargo audit` (dependency security scan)
    - CodeQL SAST scan
    - Gitleaks secret scan
- Keep `docs/` in sync — if the pipeline, CLI, or input/output formats
  change, update the relevant page under `docs/getting-started/`,
  `docs/architecture/`, or `docs/reference/`.

## Adding A New Algorithm Or Pipeline Stage

When introducing a new construction or rewriting an existing one:

- Live alongside the existing algorithms under `crates/lex-automata-core/src/build/`.
- Document the algorithm under `docs/architecture/algorithms/<name>.md` —
  one page per construction. Keep the existing structure: short prose,
  then the precise procedure, then invariants.
- Cover with unit tests inline, plus property tests asserting language
  equivalence with a reference construction (see
  [docs/operations/testing.md](docs/operations/testing.md)).
- If user-visible (new CLI flag, new output format), update
  [docs/reference/cli.md](docs/reference/cli.md) and the appropriate format
  reference page.

## Reporting Issues And Disclosing Vulnerabilities

- Functional bugs: open a GitHub issue with reproduction steps and the
  output captured with `RUST_LOG=debug`.
- Security-sensitive issues: do not open a public issue. Open a private
  security advisory on GitHub instead.

## Code Of Conduct

Be respectful. Assume good intent. Disagree on technical merit, not on
identity. Maintainers reserve the right to remove comments or close threads
that violate this.
