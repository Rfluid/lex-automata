# Parser architecture (part 2 — SLR)

The part-2 SLR parser generator lives in `lex-automata-core` alongside the
lexer generator and reuses the same conventions: a pure library (no I/O), the
`foo/foo.rs` module layout, `thiserror` errors that render `line: message`,
and `serde` for the on-disk hand-off artefact. The CLI is the thin I/O shell.

This page is the _how this codebase implements it_ companion to the wiki's
_what and why_ ([wiki/10-slr-parsing.md](../wiki/10-slr-parsing.md) and the
[algorithm pages](../wiki/algorithms/)).

## Module map

```text
crates/lex-automata-core/src/
├── grammar/                  # CFG front-end (the parser's input language)
│   ├── grammar.rs            #   - Symbol, Production, Grammar; augmentation S' → S
│   ├── parser.rs             #   - parse_grammar(src) -> Grammar  (the `::=` format)
│   └── error.rs              #   - GrammarError
└── slr/                      # SLR construction + execution
    ├── first_follow.rs       #   - FirstFollow: nullable, FIRST, FOLLOW  (item a)
    ├── items.rs              #   - Item, closure, goto, Lr0Automaton     (items b, c)
    ├── table.rs              #   - Action, SlrTable::build               (item e)
    ├── driver.rs             #   - ParseOutcome, parse()                 (item d)
    ├── symbols.rs            #   - SymbolTable, resolve_terminal
    ├── viz.rs                #   - ASCII / DOT renderers (automaton + table)
    └── error.rs              #   - ConflictError, ConflictKind
```

The CLI side adds the `grammar` subcommand group and the integrated `compile`
command in `crates/lex-automata-cli/src/{cli,commands,main}.rs`.

## Public surface

Re-exported at the crate root (everything else is an implementation detail):

```rust
// grammar front-end
pub fn parse_grammar(src: &str) -> Result<Grammar, GrammarError>;
pub struct Grammar; pub struct Production; pub enum Symbol { Terminal(String), NonTerminal(String) }

// SLR construction
impl SlrTable { pub fn build(g: &Grammar) -> Result<SlrTable, ConflictError>; }

// execution
pub fn parse_tokens(table: &SlrTable, tokens: &[Token]) -> ParseOutcome; // = slr::parse
pub fn resolve_terminal(g: &Grammar, t: &Token) -> Option<String>;
pub struct SymbolTable; pub enum ParseOutcome { Accept { .. }, Reject { .. } }
```

`Token` is the same `⟨lexeme, pattern⟩` type the lexer emits
([`crate::lex::Token`]) — the parser consumes the lexer's output verbatim.

## Data flow

```text
grammar.txt
     │  parse_grammar              (grammar/parser.rs)
     ▼
Grammar  (augmented S' → S, terminals/non-terminals classified)
     │
     │  SlrTable::build            (slr/table.rs)
     │    ├─ FirstFollow::compute  (slr/first_follow.rs)   ← item (a)
     │    └─ Lr0Automaton::build   (slr/items.rs)          ← items (b)+(c)
     ▼
SlrTable  (ACTION + GOTO + embedded Grammar)               ←── design output (serialized)
     │
     │  parse / parse_tokens       (slr/driver.rs)          ← item (d)
     ▼
ParseOutcome  (Accept{reductions} | Reject{position,found,state,expected})  ←── execution output

tokens ──▶ resolve_terminal (slr/symbols.rs) ──▶ grammar terminal stream ──▶ driver
```

The shape mirrors the lexer pipeline (parse → construct → serializable table →
runtime driver). The SLR table is built once per grammar and reused for every
token stream, exactly as the lex table is.

## The serializable parse table

`SlrTable` embeds the augmented `Grammar` plus the two tables:

```rust
pub struct SlrTable {
    pub version: u32,
    pub grammar: Grammar,
    pub action: Vec<BTreeMap<String, Action>>,   // action[state][terminal]
    pub goto:   Vec<BTreeMap<String, usize>>,     // goto[state][non-terminal]
}
```

`Action` serializes to a **compact string** — `s4` (shift→state 4), `r2`
(reduce by production 2), `acc` (accept) — so the table is representable in
both JSON and TOML (TOML has no tagged unions) and reads cleanly in a `viz`
dump. This follows ADR-006/ADR-013: JSON default, TOML opt-in, versioned. The
embedded grammar lets the execution interface render each reduction as a
production without re-reading the grammar file.

## Token → terminal resolution (ADR-010)

The execution interface receives the lexer's `⟨lexeme, pattern⟩` tokens. Each
resolves to one grammar terminal:

> the **lexeme** if it is a declared terminal (operators, punctuation,
> reserved words); otherwise the **pattern**/category name (the `id`/`num`
> open classes); otherwise the token is an error at that position.

`resolve_terminal` (in `slr/symbols.rs`) implements this; the driver calls it
lazily as it consumes input, so an unresolvable token surfaces as a syntax
error at exactly its position. The end of the stream is the synthetic `$`.

## Symbol table (the assignment's part-2 change)

`SymbolTable` is the shared state at the lexer↔parser boundary:

- **Seed.** `SymbolTable::with_reserved(words)` inserts each reserved word
  with category `PR` (Palavra-Reservada).
- **Reclassify.** `classify(token, open_classes)` turns a raw lexer token
  into the part-2 token: a lexeme already in the table returns its stored
  token (`<for, PR>`); a fresh lexeme whose pattern is an open class
  (default `{"id"}`) is interned and returns `<lexeme, id>`, recorded at row
  `n` — the assignment's `<id, n>`. Anything else (operators, `num`) passes
  through.

The `<id, n>` row is observable in the symbol-table dump
(`SymbolTable: Display`); the parser sees the category `id`, which resolves to
the `id` terminal. See ADR-012.

## CLI surface

A `grammar` subcommand group plus an integrated `compile` command. Exit codes
extend the lexer's policy with `5` for a non-SLR(1) grammar.

```text
lex-automata grammar build <GRAMMAR> --out <TABLE> [--format json|toml]
    0 ok · 2 grammar parse error · 5 not SLR(1) (conflict) · 3 internal · 4 I/O

lex-automata grammar parse <TABLE> <TOKENS> [--out <REPORT>]
    0 accept · 1 syntax error (reject) · 4 I/O
    <TOKENS> is the lexer's `<lexeme, pattern>` list; `-` reads stdin.

lex-automata grammar viz automaton <GRAMMAR> [--format ascii|dot]   # LR(0) automaton
lex-automata grammar viz table     <TABLE>   [--format ascii|dot]   # ACTION/GOTO matrix

lex-automata compile --defs <REGEX> --grammar <GRAMMAR> [--reserved <FILE>]
                     [--separator any|newline] [--open-class <NAME>...] <SOURCE>
    Lex <SOURCE> → reclassify through the symbol table → parse.
    Prints the token stream, the symbol table, and the parse report.
    0 ok · 1 lex error token or syntax error · 2 parse error · 5 conflict · 4 I/O
```

`compile` is the "integrated" demo the assignment asks for: it threads a
source program through the part-1 lexer, the part-2 symbol table, and the SLR
driver in one shot. See [data/README.md](../../data/README.md) for runnable
examples.

## Conflicts: not SLR(1)

`SlrTable::build` fails with a `ConflictError` the moment a cell would receive
two different actions:

- **shift/reduce** — a state both shifts a terminal and reduces on it (with
  that terminal in the reduced head's FOLLOW);
- **reduce/reduce** — two complete items whose FOLLOW sets overlap.

The error names the state, the lookahead terminal, and the offending
production(s). The remedy is to rewrite the grammar (encode precedence in its
shape, make optional constructs mandatory) — SLR does not resolve conflicts by
declared precedence. See ADR-011 and
[wiki/10-slr-parsing.md](../wiki/10-slr-parsing.md) §conflicts.

## Testing

- **Unit + doctests** inline in each module (`grammar/*`, `slr/*`).
- **Snapshot tests** in `crates/lex-automata-core/tests/slr.rs` pin the
  rendered ACTION/GOTO table and LR(0) automaton for the canonical expression
  grammar (regenerate with `INSTA_UPDATE=always`).
- **Black-box CLI tests** in `crates/lex-automata-cli/tests/cli.rs` exercise
  `grammar build|parse|viz` and `compile` end-to-end through the binary,
  including exit codes, against the `data/` fixtures.
