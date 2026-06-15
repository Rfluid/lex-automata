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

## Shell completions

Generate completion scripts for your shell:

```bash
lex-automata generate-completions bash > /etc/bash_completion.d/lex-automata
lex-automata generate-completions zsh  > ~/.zsh/completions/_lex-automata
lex-automata generate-completions fish > ~/.config/fish/completions/lex-automata.fish
```

(`generate-completions` is provided by `clap_complete`; see
[usage.md](../getting-started/usage.md) for activation tips.)
