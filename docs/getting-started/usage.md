# Usage

The `lex-automata` CLI exposes the two interfaces required by the assignment:

- **Design** — turn a file of regular definitions into a lexical-analysis
  table.
- **Execution** — run a previously generated table against a source text and
  emit tokens.

A third subcommand visualizes intermediate automata and the final table.

## Subcommands at a glance

| Command                                            | Purpose                                                                |
| -------------------------------------------------- | ---------------------------------------------------------------------- |
| `lex-automata build <regex-defs> --out <table>`    | Compile regular definitions into a lex table.                          |
| `lex-automata run <table> <input> --out <tokens>`  | Tokenize a source text against a previously built table.               |
| `lex-automata viz dfa <regex-defs> [--name <id>]`  | Render the DFA for one (or all) regular definitions.                   |
| `lex-automata viz table <table>`                   | Render the lex table.                                                  |

See [reference/cli.md](../reference/cli.md) for full flag documentation.

## End-to-end example

`identifiers.regex`:

```
id:  [a-zA-Z]([a-zA-Z]|[0-9])*
num: [1-9]([0-9])* | 0
```

`source.txt`:

```
a 0 teste 21 alpha 3444 a43teste
```

### 1. Build the lex table

```bash
lex-automata build identifiers.regex --out identifiers.table.json
```

Internally this:

1. parses each `name: ER` line into a regex AST;
2. converts every AST to a DFA via Aho's followpos construction;
3. minimizes each DFA;
4. ε-unions all minimized DFAs through a fresh start state, producing an NFA;
5. determinizes the NFA into a single DFA, recording per-final-state which
   pattern (definition name) won;
6. serializes the result as the implicit lex table.

See [architecture/pipeline.md](../architecture/pipeline.md) for invariants
between the stages.

### 2. Inspect the table

```bash
lex-automata viz table identifiers.table.json
```

Output is the transition matrix with row labels (states) and column labels
(input characters / character classes), plus a final-state column listing the
matched pattern. Pass `--format dot` to emit Graphviz DOT.

### 3. Tokenize the input

```bash
lex-automata run identifiers.table.json source.txt --out tokens.txt
```

`tokens.txt`:

```
<a, id>
<0, num>
<teste, id>
<21, num>
<alpha, id>
<3444, num>
<a43teste, id>
```

If the input contains a lexeme that no pattern matches, the corresponding line
is `<lexema, erro!>`. See [reference/output-format.md](../reference/output-format.md)
for the precise grammar of the token list.

## Visualizing a single regular definition

To inspect the DFA for a single ER before union/determinization:

```bash
lex-automata viz dfa identifiers.regex --name id
```

Output is a transition table over the alphabet of that definition. Use
`--format dot` to emit Graphviz DOT for graphical rendering:

```bash
lex-automata viz dfa identifiers.regex --name id --format dot | dot -Tpng -o id.png
```

Omit `--name` to render every definition's DFA in turn.

## Logging

Set `RUST_LOG` to control verbosity. Useful presets:

- `RUST_LOG=info` — top-level pipeline stages only.
- `RUST_LOG=lex_automata_core=debug` — every construction step.
- `RUST_LOG=lex_automata_core=trace` — emits per-state followpos and
  ε-closure sets (verbose).
