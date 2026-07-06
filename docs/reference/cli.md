# CLI reference

The `lex-automata` binary exposes three subcommands. All flags follow the
standard GNU long-option style (`--flag value` or `--flag=value`) plus
short aliases where listed.

```text
lex-automata [GLOBAL OPTIONS] <COMMAND>

Commands:
    build  Compile a regex-defs file into a lexical-analysis table.
    run    Tokenize a source text against a previously built table.
    viz    Visualize an intermediate DFA or the final lex table.

Global options:
    -v, --verbose          Increase log verbosity (can be repeated).
    -q, --quiet            Silence informational output (errors still print).
        --color <mode>     auto|always|never (default: auto).
    -h, --help             Print help.
    -V, --version          Print version.
```

Logging is also controlled by `RUST_LOG` (see [usage.md](../getting-started/usage.md)).

## `lex-automata build`

```text
lex-automata build <DEFS> --out <TABLE> [--format <FMT>]

Arguments:
    <DEFS>                 Path to the regex-defs file. See
                           reference/input-format.md.

Options:
    -o, --out <TABLE>      Where to write the compiled table. Required.
        --format <FMT>     json (default) | toml.
        --keep-intermediate <DIR>
                           Also write the per-definition DFAs and the
                           pre-determinization NFA into <DIR>, one file per
                           artefact. Useful for grading and debugging.
```

**Exit codes.**

| Code | Meaning                                                    |
| ---- | ---------------------------------------------------------- |
| `0`  | Table written successfully.                                |
| `2`  | Parse error in the regex-defs file (line/column reported). |
| `3`  | Internal pipeline error (should not happen — file a bug).  |
| `4`  | I/O error reading `<DEFS>` or writing the output.          |

## `lex-automata run`

```text
lex-automata run <TABLE> <INPUT> [--out <TOKENS>]

Arguments:
    <TABLE>                Path to the compiled lex table.
    <INPUT>                Path to the source text. Use `-` for stdin.

Options:
    -o, --out <TOKENS>     Where to write the token list. Defaults to stdout.
        --separator <SEP>  Whitespace policy: any (default — split on any
                           Unicode whitespace) | newline (split on \n only).
        --error-mode <M>   stop (exit on first <_, erro!>) | continue
                           (default — emit all tokens including errors).
```

**Exit codes.**

| Code | Meaning                                                                                                     |
| ---- | ----------------------------------------------------------------------------------------------------------- |
| `0`  | All lexemes recognised. (Or `--error-mode continue` and we made it through.)                                |
| `1`  | At least one `<_, erro!>` was emitted. Returned even with `--error-mode continue` so CI can catch failures. |
| `4`  | I/O error reading `<TABLE>`/`<INPUT>` or writing the output.                                                |

## `lex-automata viz dfa`

```text
lex-automata viz dfa <DEFS> [--name <ID>] [--stage <STAGE>] [--format <FMT>]

Arguments:
    <DEFS>                 Path to the regex-defs file.

Options:
    -n, --name <ID>        Render only the DFA for the named definition.
                           If omitted, every definition's DFA is rendered
                           in declaration order, separated by a blank line.
        --stage <STAGE>    Which construction stage to render:
                           min (default — the minimized DFA) | aho (the raw
                           Aho followpos DFA, before minimization). Rendering
                           both lets you demonstrate the conversion and the
                           minimization steps independently.
    -f, --format <FMT>     ascii (default) | dot.
```

`ascii` produces a transition table: rows are state IDs, columns are input
symbols, the rightmost column is the `final` marker (`*` for accepting
states). `dot` produces a Graphviz `digraph` suitable for piping into `dot`.

## `lex-automata viz table`

```text
lex-automata viz table <TABLE> [--format <FMT>]

Arguments:
    <TABLE>                Path to the compiled lex table.

Options:
    -f, --format <FMT>     ascii (default) | dot.
```

The `ascii` form mirrors the layout of the per-definition DFA dump but adds
a trailing column with the pattern name for each final state. The `dot` form
labels final-state nodes with `state / pattern`.

## `lex-automata grammar` (part 2 — SLR parser)

The `grammar` group is the syntactic-analysis counterpart of `build`/`run`:
it compiles a context-free grammar into an SLR parse table and runs that
table over a token stream. See
[grammar-format.md](grammar-format.md) and
[../architecture/parser.md](../architecture/parser.md).

```text
lex-automata grammar build <GRAMMAR> --out <TABLE> [--format <FMT>]

Arguments:
    <GRAMMAR>              Path to the grammar file (reference/grammar-format.md).

Options:
    -o, --out <TABLE>      Where to write the compiled SLR parse table. Required.
        --format <FMT>     json (default) | toml.
```

**Exit codes.** `0` table written · `2` grammar parse error · `5` grammar is
not SLR(1) (shift/reduce or reduce/reduce conflict — state and lookahead
reported) · `3` internal · `4` I/O.

```text
lex-automata grammar parse <TABLE> <TOKENS> [--out <REPORT>]

Arguments:
    <TABLE>                Path to the compiled SLR parse table.
    <TOKENS>               Lexer token list (`<lexeme, pattern>` per line, as
                           emitted by `run`). Use `-` for stdin.

Options:
    -o, --out <REPORT>     Where to write the parse report. Defaults to stdout.
```

**Exit codes.** `0` accepted · `1` syntax error (the rejected token's
position, the offending terminal, and the expected set are reported) · `4`
I/O.

```text
lex-automata grammar viz automaton <GRAMMAR> [--format ascii|dot]
lex-automata grammar viz table     <TABLE>   [--format ascii|dot]
```

`viz automaton` lists the LR(0) item sets and GOTO edges (or a DOT state
graph); `viz table` renders the ACTION/GOTO matrix (or a DOT shift/goto
graph). `ascii` is the default.

## `lex-automata compile` (part 2 — integrated)

Lex a source program, reclassify its tokens through the symbol table
(reserved words → `PR`, identifiers → `<id, n>`), then parse the result —
the full part-1 + part-2 pipeline in one command.

```text
lex-automata compile --defs <REGEX> --grammar <GRAMMAR> [--reserved <FILE>]
                     [--separator any|newline] [--open-class <NAME>...] <SOURCE>

Options:
        --defs <REGEX>     Regex-defs file (the lexer's input). Required.
        --grammar <GRAMMAR> Grammar file (the parser's input). Required.
        --reserved <FILE>  Reserved-words file: one word per line, seeded into
                           the symbol table with category PR.
        --separator <SEP>  Lexer whitespace policy: any (default) | newline.
        --open-class <NAME> Lexical categories interned as identifiers
                           (repeatable; default: id).
    -o, --out <REPORT>     Where to write the report. Defaults to stdout.

Arguments:
    <SOURCE>               Source program. Use `-` for stdin.
```

The report prints the classified token stream, the symbol table, and the
parse result.

**Exit codes.** `0` ok · `1` a lexer `erro!` token or a syntax error · `2`
regex/grammar parse error · `5` grammar not SLR(1) · `4` I/O.

## Shell completions

Generate completion scripts for your shell:

```bash
lex-automata generate-completions bash > /etc/bash_completion.d/lex-automata
lex-automata generate-completions zsh  > ~/.zsh/completions/_lex-automata
lex-automata generate-completions fish > ~/.config/fish/completions/lex-automata.fish
```

(`generate-completions` is provided by `clap_complete`; see
[usage.md](../getting-started/usage.md) for activation tips.)
