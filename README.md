# lex-automata

Lexical analyzer generator framework written in Rust. Coursework for **Linguagens Formais e Compiladores** (UFSC INE, Profa. Jerusa Marchi). The framework consumes a file of regular definitions, builds the corresponding minimized deterministic finite automaton, and exposes a runtime that tokenizes a source text against the generated lexical-analysis table.

The pipeline implements the four algorithms required by the assignment: regular expression to DFA (Aho's followpos construction), DFA minimization, ε-union of automata, and NFA determinization (subset construction).

## Status

Active coursework. See [docs/project/roadmap.md](docs/project/roadmap.md) for the phased delivery view and [docs/project/decisions.md](docs/project/decisions.md) for architectural decisions.

## Repository Layout

```text
.
├── crates/
│   ├── lex-automata-core/   # Library — regex parser, NFA/DFA, build algorithms, lex driver
│   └── lex-automata-cli/    # Binary `lex-automata` — Clap-based CLI front
├── data/                    # Ready-to-run example definitions and source texts
├── docs/                    # Project documentation
├── scripts/                 # Dev + packaging helpers (pre-PR, install, release)
├── statement/               # Original assignment statement (kept verbatim)
├── Cargo.toml               # Workspace manifest
├── justfile                 # Common dev commands
└── .github/                 # CI, release, security workflows
```

## Quick Start

```bash
cargo build --workspace --release
BIN=target/release/lex-automata

$BIN build data/id-num.regex --out table.json     # compile definitions → lex table
$BIN run   table.json data/id-num.txt             # tokenize a source text
$BIN viz   table table.json                        # inspect the table (ASCII)
$BIN viz   dfa data/id-num.regex --name num --format dot   # per-definition DFA (Graphviz)
```

To install the `lex-automata` binary onto your `PATH` (`~/.local/bin`):

```bash
just install        # or: ./install.sh   (Windows: just install-windows)
just update         # rebuild from source and reinstall — handy while iterating
```

See [data/README.md](data/README.md) for every bundled example (including the
Example 2 caveat). Full installation, configuration, and CLI walkthrough:

- [docs/getting-started/installation.md](docs/getting-started/installation.md) — toolchain, build, install, optional dev tools.
- [docs/getting-started/usage.md](docs/getting-started/usage.md) — end-to-end CLI walkthrough.
- [docs/getting-started/examples.md](docs/getting-started/examples.md) — the two worked examples from the assignment.

## Documentation

Start with [docs/README.md](docs/README.md). Documentation is grouped by purpose:

- **Getting started** — install, run, worked examples.
- **Architecture** — crate layout, pipeline, and one page per algorithm.
- **Reference** — CLI, input/output formats, notation conventions.
- **Operations** — testing strategy and how to run the suite.
- **Project internals** — roadmap and design decisions.

## Development

Local CI mirror:

```bash
just pre-pr        # auto-fix + run every check (rustfmt, clippy, tests, gitleaks, audit, release build)
just pre-pr-check  # check-only — exact mirror of the GitHub Actions workflow
```

Common standalone commands: `just fmt | just lint | just test | just test-tokenizer | just audit | just build`. Run `just` with no arguments to list every recipe.

See [CONTRIBUTING.md](CONTRIBUTING.md) for branch, commit, and PR conventions.

## License

MIT — see [LICENSE](LICENSE).
