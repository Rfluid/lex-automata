# Architecture overview

`lex-automata` is a two-crate Cargo workspace:

| Crate                | Role                                                              |
| -------------------- | ----------------------------------------------------------------- |
| `lex-automata-core`  | Pure library. Types, algorithms, no filesystem or process I/O.    |
| `lex-automata-cli`   | `clap`-based binary `lex-automata`. All filesystem and stdio I/O. |

The split keeps the algorithms unit-testable on `&str` / iterators / readers,
with the CLI as a thin shell that translates files into in-memory values and
back. This is the single most important architectural decision in the project
— see [decisions.md](../project/decisions.md) for the rationale.

## Module map (`lex-automata-core`)

```text
src/
├── lib.rs                 # public re-exports
├── regex/                 # regex parser + AST
│   ├── ast.rs             #   - AST node definitions
│   ├── lexer.rs           #   - tokenizer over the regex source
│   └── parser.rs          #   - recursive-descent parser
├── nfa/                   # NFA representation + ε-closure
├── dfa/                   # DFA representation
├── build/                 # pipeline algorithms
│   ├── aho.rs             #   - ER → DFA via Aho's followpos
│   ├── subset.rs          #   - NFA → DFA (subset construction)
│   ├── minimize.rs        #   - DFA minimization (partition refinement)
│   └── union.rs           #   - ε-union of DFAs into a single NFA
├── lex/
│   ├── table.rs           #   - LexTable — implicit table representation
│   ├── token.rs           #   - Token = (lexeme, pattern) pair
│   └── lexer.rs           #   - longest-match driver over LexTable
└── viz/
    ├── ascii.rs           #   - ASCII table renderer
    └── dot.rs             #   - Graphviz DOT renderer
```

## Module map (`lex-automata-cli`)

```text
src/
├── main.rs                # entrypoint, argument dispatch
└── commands/
    ├── build.rs           # `lex-automata build`
    ├── run.rs             # `lex-automata run`
    └── viz.rs             # `lex-automata viz {dfa,table}`
```

Each command file does three things and only three things: read inputs, call
into `lex_automata_core`, write outputs.

## Public surface

The CLI never reaches into `lex-automata-core` internals. It calls a small
public surface:

```rust
pub fn parse_definitions(src: &str) -> Result<Vec<(String, RegexAst)>, RegexError>;
pub fn compile(defs: Vec<(String, RegexAst)>) -> LexTable;
pub fn tokenize(table: &LexTable, input: &str) -> Vec<Token>;
pub fn render_table(table: &LexTable, format: VizFormat) -> String;
pub fn render_dfa(ast: &RegexAst, format: VizFormat) -> String;
```

Anything beyond those is implementation detail and may change without notice.

## Data flow

```text
regex-defs.txt
     │
     │  parse_definitions
     ▼
Vec<(name, RegexAst)>
     │
     │  for each AST: aho::dfa_from_regex
     ▼
Vec<(name, Dfa)>
     │
     │  for each: minimize::minimize
     ▼
Vec<(name, MinDfa)>
     │
     │  union::epsilon_union
     ▼
Nfa  (single start state with ε-edges to each MinDfa's start)
     │
     │  subset::determinize         ← carries pattern names through ε-closure
     ▼
Dfa  (with per-final-state pattern label)
     │
     │  LexTable::from_dfa
     ▼
LexTable                              ←── design output (serialized to disk)
     │
     │  Lexer::tokenize(input)
     ▼
Vec<Token>                            ←── execution output
```

See [pipeline.md](pipeline.md) for the precise invariants between stages.

## Dependency boundaries

`lex-automata-core`:

- standard library;
- `serde` + `serde_json` for `LexTable` (de)serialization;
- `thiserror` for typed errors;
- `tracing` for structured logging.

`lex-automata-cli`:

- `lex-automata-core`;
- `clap` (derive) for argument parsing;
- `clap_complete` for shell completions;
- `anyhow` for top-level error reporting;
- `tracing-subscriber` for log filter setup.

No async runtime. No platform-specific dependencies. The whole pipeline is
synchronous and CPU-bound.
