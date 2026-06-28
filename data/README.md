# Example lexical definitions and source texts

Ready-to-run fixtures for exercising the CLI end to end. From the repository
root, with the binary built (`just build` or `cargo build`):

```bash
BIN=target/debug/lex-automata

# Example 1 — identifiers and numbers (statement Anexo I/II).
$BIN build data/id-num.regex --out /tmp/id-num.json
$BIN run   /tmp/id-num.json   data/id-num.txt
```

| Definitions          | Source         | What it shows                                            |
| -------------------- | -------------- | ------------------------------------------------------- |
| `id-num.regex`       | `id-num.txt`   | Statement Example 1 — reproduced byte-for-byte.          |
| `id-num.regex`       | `id-num-bad.txt` | Error recovery: `123abc!` → `<123,num> <abc,id> <!,erro!>`. Exit code `1`. |
| `ab.regex`           | `ab.txt`       | Statement Example 2 **verbatim** — see the note below.  |
| `ab-anchored.regex`  | `ab.txt`       | Anchored variant that reproduces `er1/er2/er1/er2`.     |
| `mini.regex`         | `mini.txt`     | A small language: keywords vs identifiers (longest match + declaration order), integers, operators, parentheses. |
| `pairs.regex`        | —              | Minimization demo — `viz dfa --stage aho` shows 4 states, `--stage min` collapses the two equivalent states to 3. |

## The Example 2 caveat

The statement writes Example 2 as:

```
er1: a?(a | b)+
er2: b?(a | b)+
```

Both regular expressions accept the **same** language: `a?(a|b)+` and
`b?(a|b)+` are each equal to `(a|b)+` (every non-empty string over `{a, b}`).
Because they overlap completely, the framework's tie-break — *first
declaration wins*, [decisions.md](../docs/project/decisions.md) ADR-003 —
tags every accepted word `er1`:

```
$ lex-automata build data/ab.regex --out ab.json && lex-automata run ab.json data/ab.txt
<aa, er1>
<bbbba, er1>
<ababab, er1>
<bbbbb, er1>
```

That is the honest, correct output for those exact definitions. The
statement's printed `er1/er2/er1/er2` reflects its *prose* description ("words
starting with `a`" vs "words starting with `b`"), which the anchored
definitions in `ab-anchored.regex` capture faithfully:

```
$ lex-automata build data/ab-anchored.regex --out aba.json && lex-automata run aba.json data/ab.txt
<aa, er1>
<bbbba, er2>
<ababab, er1>
<bbbbb, er2>
```

## Visualizing

```bash
# Per-definition DFA as a transition table (ASCII) or Graphviz DOT.
lex-automata viz dfa data/id-num.regex --name id
lex-automata viz dfa data/id-num.regex --name num --format dot | dot -Tpng -o num.png

# Show the conversion and minimization steps independently.
lex-automata viz dfa data/pairs.regex --stage aho   # raw Aho followpos DFA — 4 states
lex-automata viz dfa data/pairs.regex --stage min   # minimized — 3 states

# The final lex table.
lex-automata viz table /tmp/id-num.json
lex-automata viz table /tmp/id-num.json --format dot | dot -Tpng -o table.png
```

## Part 2 — grammars and parsing

Fixtures for the SLR parser generator (part 2). The `grammar` and `compile`
subcommands (roadmap [phases 10–18](../docs/project/roadmap.md)) build,
parse, and visualize against these. The grammar file format is specified in
[grammar-format.md](../docs/reference/grammar-format.md).

| Grammar        | Companion files                                                  | What it shows                                                                 |
| -------------- | ---------------------------------------------------------------- | ----------------------------------------------------------------------------- |
| `expr.grammar` | `expr.tokens`                                                    | Aho §4.6's canonical SLR expression grammar; `expr.tokens` (`id + id * id`) is **accepted** with the wiki's reduction trace. |
| `expr.grammar` | `expr-bad.tokens`                                               | `id + * id` — **rejected** with a syntax error in state 6 on `*`. Exit code `1`. |
| `stmt.grammar` | `stmt.reserved`, `stmt.regex`, `stmt.src`, `stmt-bad.src`, `stmt.tokens` | The integrated lexer → symbol-table → parser demo (reserved words, `<if,PR>`/`<id,n>`). `stmt.src` is **accepted**; `stmt-bad.src` (`if x then = 1 …`) is **rejected**. |

`stmt.reserved` lists the keywords (`if then else`) pre-loaded into the
symbol table as `PR`; `stmt.regex` are the part-1 lexer definitions (no
keyword rules — keywords are matched as identifiers and reclassified by the
symbol table); `stmt.tokens` is the token list as it leaves the part-2
lexer+symbol-table for `stmt.src`.

```bash
BIN=target/debug/lex-automata

# Design interface — build the SLR parse table from a grammar.
$BIN grammar build data/expr.grammar --out /tmp/expr.json

# Execution interface — parse a lexer-style token list against the table.
$BIN grammar parse /tmp/expr.json data/expr.tokens          # accepts
$BIN grammar parse /tmp/expr.json data/expr-bad.tokens      # rejects in state 6 on `*`

# Integrated — lex -> symbol table -> parse, in one command.
$BIN compile --defs data/stmt.regex --grammar data/stmt.grammar \
    --reserved data/stmt.reserved data/stmt.src               # accepts
$BIN compile --defs data/stmt.regex --grammar data/stmt.grammar \
    --reserved data/stmt.reserved data/stmt-bad.src           # rejects

# Visualize the LR(0) automaton or the ACTION/GOTO table.
$BIN grammar viz automaton data/expr.grammar
$BIN grammar viz table /tmp/expr.json --format dot | dot -Tpng -o parse-table.png
```
