# lex-automata

Lexical analyzer generator framework written in Rust. Coursework for **Linguagens Formais e Compiladores** (UFSC INE, Profa. Jerusa Marchi). The framework consumes a file of regular definitions, builds the corresponding minimized deterministic finite automaton, and exposes a runtime that tokenizes a source text against the generated lexical-analysis table.

The pipeline implements the four algorithms required by the assignment: regular expression to DFA (Aho's followpos construction), DFA minimization, ε-union of automata, and NFA determinization (subset construction).

Part 2 adds an **SLR(1) syntactic-analyzer generator** on the same foundation: a context-free grammar becomes an SLR parse table (First/Follow, the LR(0) item automaton, and the SLR table construction of Aho §4.6), and a table-driven LR parser runs over the lexer's token stream — including the symbol-table change (`<for, PR>` / `<id, n>`). See the `grammar` and `compile` commands below.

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

$BIN build data/id-num.regex                                 # lex table → stdout (JSON)
$BIN run  <($BIN build data/id-num.regex) data/id-num.txt    # tokenize a source text
$BIN viz  table <($BIN build data/pairs.regex)               # inspect the table (ASCII)
$BIN viz  dfa data/id-num.regex --name num --format dot | xdot -   # per-definition DFA, live window
```

> Nothing is written to disk: `build` prints the table to stdout, and the
> commands that need a table on disk read one through bash **process
> substitution** `<(...)`. Add `--out file.json` to any `build` to write a
> file instead. For Graphviz output (`--format dot`), pipe to `xdot -` for a
> live window or to `dot -Tsvg -o graph.svg` to write an image.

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

## Execution examples

Every CLI functionality, with the command, the real output, the exit code,
and a step-by-step of what happens. All inputs are bundled under `data/`.
Build once and set `BIN`:

```bash
cargo build --release
BIN=target/release/lex-automata
```

#### Optional dependencies — Graphviz renderers

The `--format dot` examples below pipe to a Graphviz renderer. These are
optional and only needed for the `viz` / `grammar viz` commands:

- **`dot`** (from the `graphviz` package) — renders DOT to an image file
  (`-Tsvg`, `-Tpng`, …).
- **`xdot`** — interactive viewer that opens a live window.

```bash
sudo apt install graphviz xdot     # Debian/Ubuntu
sudo dnf install graphviz xdot     # Fedora
brew install graphviz; pip install xdot   # macOS
```

### Part 1 — lexical analyzer generator

#### `build` — compile regular definitions into a lex table

```bash
$BIN build data/id-num.regex
```

Prints the serialized lexical-analysis table to stdout and exits `0` (add
`--out table.json` to write a file instead):

```json
{
  "version": 1,
  "alphabet": ["0", "1", "2", "...", "y", "z"],
  "start": 0,
  "transitions": [[1, 2, 2, "..."], "..."],
  "finals": { "1": "num", "2": "num", "3": "id" }
}
```

Step by step (the four required algorithms, run in order):

1. **Parse** `data/id-num.regex` into one AST per definition (`id`, `num`).
2. **Aho's followpos construction** turns each AST directly into a DFA.
3. **Minimize** each DFA (partition refinement).
4. **ε-union** welds the per-definition DFAs under one fresh start state.
5. **Subset construction** determinizes the union; on overlaps the
   earliest-declared pattern wins.
6. **Tabulate** the result into the dense `(state × symbol)` matrix and
   serialize it to JSON (use `--format toml` for TOML).

#### `run` — tokenize a source text against a built table

```bash
$BIN run <($BIN build data/id-num.regex) data/id-num.txt
```

```text
<a, id>
<0, num>
<teste, id>
<21, num>
<alpha, id>
<3444, num>
<a43teste, id>
```

Exit `0` (every lexeme recognized). Step by step: load the table, split the
input on whitespace, and at each position walk the DFA taking the **longest**
prefix that reaches a final state, emitting `<lexeme, pattern>`.

When a lexeme cannot be matched, the driver recovers and emits
`<lexeme, erro!>`, and the process exits `1`:

```bash
$BIN run <($BIN build data/id-num.regex) data/id-num-bad.txt
```

```text
<hello, id>
<123, num>
<abc, id>
<!, erro!>          # exit code 1
```

`123abc!` splits into `<123, num>`, `<abc, id>`, then the unmatched `!` —
the driver re-synchronizes at each position a real token can start.

#### `viz table` — inspect the generated lex table

```bash
$BIN viz table <($BIN build data/pairs.regex)
```

```text
state | a b | pattern
---------------------
  ->0 | 1 1 |
    1 | 2 2 |
   *2 | - - | pair
```

Rows are states (`->` start, `*` accepting), columns are alphabet symbols,
`-` is the implicit reject-sink, and the last column names the pattern each
accepting state recognizes. For a Graphviz graph, add `--format dot` and pipe
it to a renderer:

```bash
$BIN viz table <($BIN build data/pairs.regex) --format dot | xdot -            # live window
$BIN viz table <($BIN build data/pairs.regex) --format dot | dot -Tsvg -o pairs-table.svg   # → SVG file
```

#### `viz dfa` — see a per-definition DFA, before and after minimization

```bash
$BIN viz dfa data/pairs.regex --stage aho     # raw Aho followpos DFA
```

```text
# pair
state | a b | final
-------------------
  ->0 | 1 2 |
    1 | 3 3 |
    2 | 3 3 |
    3 | - - | *
```

```bash
$BIN viz dfa data/pairs.regex --stage min     # after minimization
```

```text
# pair
state | a b | final
-------------------
  ->0 | 1 1 |
    1 | 2 2 |
    2 | - - | *
```

`aa|ab|ba|bb` is the canonical case where Aho over-generates (4 states, two
equivalent) and minimization collapses them (3 states). Use `--name <ID>` to
pick one definition and `--format dot` for Graphviz:

```bash
$BIN viz dfa data/id-num.regex --name num --format dot
```

```dot
digraph dfa {
    rankdir=LR;
    node [shape=circle];
    1 [shape=doublecircle];
    2 [shape=doublecircle];
    __start [shape=point];
    __start -> 0;
    0 -> 1 [label="0"];
    ...
}
```

Pipe that DOT to Graphviz to actually see the automaton — `xdot -` for a live
window, or `dot` to write an image:

```bash
$BIN viz dfa data/id-num.regex --name num --format dot | xdot -
$BIN viz dfa data/id-num.regex --name num --format dot | dot -Tpng -o num-dfa.png
```

#### `build --keep-intermediate` — dump every pipeline artefact

```bash
$BIN build data/id-num.regex --out table.json --keep-intermediate interm/
ls interm/
```

```text
dfa-id.txt   dfa-num.txt   union-nfa.txt
```

Writes the minimized per-definition DFAs and the pre-determinization union
NFA as text, alongside the normal table — useful for grading and debugging.

#### `generate-completions` — shell completion script

```bash
$BIN generate-completions bash > /etc/bash_completion.d/lex-automata
```

Emits a completion script on stdout (`bash`, `zsh`, `fish`, …):

```bash
_lex-automata() {
    local i cur prev opts cmd
    ...
}
```

### Part 2 — SLR parser generator

#### `grammar build` — compile a CFG into an SLR parse table

```bash
$BIN grammar build data/expr.grammar
```

Prints the serialized ACTION/GOTO table to stdout and exits `0` (add
`--out expr.json` to write a file instead). Step by
step (the five required algorithms): parse the `::=` grammar and augment it
with `S' → S`; compute **First/Follow**; build the **LR(0) item automaton**
(closure + GOTO + canonical collection); fill the **SLR table** (alg 4.38),
placing a reduce only on the lookaheads in `FOLLOW`. A grammar that is not
SLR(1) fails here with exit `5`, naming the conflicted state and lookahead.

#### `grammar viz table` — the ACTION/GOTO matrix

```bash
$BIN grammar viz table <($BIN grammar build data/expr.grammar)
```

```text
state |  ( |   ) |  * |  + | id |   $ | E |  F | T
    0 | s4 |     |    |    | s5 |     | 1 |  3 | 2
    1 |    |     |    | s6 |    | acc |   |    |
    2 |    |  r2 | s7 | r2 |    |  r2 |   |    |
    3 |    |  r4 | r4 | r4 |    |  r4 |   |    |
    4 | s4 |     |    |    | s5 |     | 8 |  3 | 2
    5 |    |  r6 | r6 | r6 |    |  r6 |   |    |
    6 | s4 |     |    |    | s5 |     |   |  3 | 9
    7 | s4 |     |    |    | s5 |     |   | 10 |
    8 |    | s11 |    | s6 |    |     |   |    |
    9 |    |  r1 | s7 | r1 |    |  r1 |   |    |
   10 |    |  r3 | r3 | r3 |    |  r3 |   |    |
   11 |    |  r5 | r5 | r5 |    |  r5 |   |    |
```

`s4` = shift and go to state 4, `r2` = reduce by production 2, `acc` =
accept; the right columns are GOTO on non-terminals. This reproduces Aho
§4.6's table cell-for-cell. For the transition graph, add `--format dot` and
pipe it to a renderer:

```bash
$BIN grammar viz table <($BIN grammar build data/expr.grammar) --format dot | xdot -
$BIN grammar viz table <($BIN grammar build data/expr.grammar) --format dot | dot -Tsvg -o expr-table.svg
```

#### `grammar viz automaton` — the LR(0) item sets

```bash
$BIN grammar viz automaton data/expr.grammar
```

```text
I0:
  E' -> . E
  E -> . E + T
  E -> . T
  T -> . T * F
  T -> . F
  F -> . ( E )
  F -> . id
    on ( -> I4
    on E -> I1
    on F -> I3
    on T -> I2
    on id -> I5
I1:
  E' -> E .
  E -> E . + T
  ...                # states I2..I11 follow
```

Each state lists its items (`.` is the dot) and its outgoing GOTO edges.
`--format dot` draws the automaton as a state graph — pipe it to Graphviz:

```bash
$BIN grammar viz automaton data/expr.grammar --format dot | xdot -
$BIN grammar viz automaton data/expr.grammar --format dot | dot -Tsvg -o expr-automaton.svg
```

#### `grammar parse` — parse a lexer token list (execution interface)

```bash
$BIN grammar parse <($BIN grammar build data/expr.grammar) data/expr.tokens   # tokens for `x + y * z`
```

```text
accept
reductions (rightmost derivation, reversed):
  F -> id
  T -> F
  E -> T
  F -> id
  T -> F
  F -> id
  T -> T * F
  E -> E + T
```

Exit `0`. The driver runs algorithm 4.44: it shifts/reduces over a stack of
states, resolving each `<lexeme, pattern>` token to a grammar terminal
(lexeme if it is a terminal, else the pattern). The emitted reductions,
**reversed**, are a rightmost derivation of the input.

An ill-formed token list is rejected with a positioned error and exit `1`:

```bash
$BIN grammar parse <($BIN grammar build data/expr.grammar) data/expr-bad.tokens   # tokens for `x + * z`
```

```text
syntax error at token 2: unexpected `*` in state 6     # exit code 1
expected one of: (, id
```

After `+` the parser is in state 6 and expects an operand (`id` or `(`); the
`*` has no action, so it stops and reports what was legal.

#### `compile` — integrated lexer → symbol table → parser

```bash
$BIN compile --defs data/stmt.regex --grammar data/stmt.grammar \
             --reserved data/stmt.reserved data/stmt.src
```

```text
tokens:
<if, PR>
<x, id>
<then, PR>
<y, id>
<=, assign>
<1, num>
<else, PR>
<z, id>
<=, assign>
<2, num>

symbol table:
0: <if, PR>
1: <then, PR>
2: <else, PR>
3: <x, id>
4: <y, id>
5: <z, id>

parse:
accept
reductions (rightmost derivation, reversed):
  T -> id
  E -> T
  T -> num
  E -> T
  S -> id = E
  T -> num
  E -> T
  S -> id = E
  S -> if E then S else S
```

Exit `0`. This is the whole framework in one command. Step by step:

1. **Build the lexer** from `stmt.regex` and **the parser** from
   `stmt.grammar`.
2. **Seed the symbol table** with the reserved words (`if then else`) as
   category `PR`.
3. **Tokenize** `stmt.src`. Each lexeme is run through the symbol table: a
   reserved word returns its stored token (`<if, PR>`); a fresh identifier is
   inserted and returned as `<x, id>` at a new row — the assignment's
   `<id, n>` behavior.
4. **Parse** the classified token stream and report the rightmost
   derivation.

A source with a syntax error reports the location and exits `1`
(`data/stmt-bad.src` is `if x then = 1 …` — a `=` where a statement is
expected):

```text
parse:
syntax error at token 3: unexpected `=` in state 10     # exit code 1
expected one of: id, if
```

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
