# Worked examples

These reproduce the two examples from
[`statement/main.md`](../../statement/main.md). All commands assume
`lex-automata` is on `$PATH` (see [installation.md](installation.md)) and that
you are inside the repository root. The input files ship under
[`data/`](../../data/) — see [data/README.md](../../data/README.md).

## Example 1 — Identifiers and numbers

`data/id-num.regex`:

```
id:  [a-zA-Z]([a-zA-Z] | [0-9])*
num: [1-9]([0-9])* | 0
```

`data/id-num.txt`:

```
a
0
teste
21
alpha
3444
a43teste
```

Build and run:

```bash
lex-automata build data/id-num.regex --out id-num.table.json
lex-automata run   id-num.table.json data/id-num.txt --out id-num.tokens
```

`id-num.tokens`:

```
<a, id>
<0, num>
<teste, id>
<21, num>
<alpha, id>
<3444, num>
<a43teste, id>
```

(The statement prints lexemes such as `<a1, id>` and `<teste2, id>`; those
correspond to a slightly different source text — the framework reproduces the
canonical token form `<lexeme, pattern>` for whatever lexemes are present in
the input.)

## Example 2 — Words starting with `a` versus `b`

`data/ab.regex` reproduces the statement **verbatim**:

```
er1: a?(a | b)+
er2: b?(a | b)+
```

`data/ab.txt`:

```
aa
bbbba
ababab
bbbbb
```

Build and run:

```bash
lex-automata build data/ab.regex --out ab.table.json
lex-automata run   ab.table.json data/ab.txt --out ab.tokens
```

`ab.tokens`:

```
<aa, er1>
<bbbba, er1>
<ababab, er1>
<bbbbb, er1>
```

Every word is tagged `er1`. That is the **correct** output for these exact
definitions: `a?(a | b)+` and `b?(a | b)+` both denote the same language,
`(a | b)+` (every non-empty string over `{a, b}`). Since the two patterns
overlap completely, the declaration-order tie-break — first wins, see
[project/decisions.md](../project/decisions.md) ADR-003 — always selects
`er1`.

The statement's printed `er1/er2/er1/er2` reflects its *prose* ("words
starting with `a`" vs "words starting with `b`"), which the **anchored**
definitions in `data/ab-anchored.regex` capture:

```
er1: a(a | b)*
er2: b(a | b)*
```

```bash
lex-automata build data/ab-anchored.regex --out ab.table.json
lex-automata run   ab.table.json data/ab.txt
```

```
<aa, er1>
<bbbba, er2>
<ababab, er1>
<bbbbb, er2>
```

Now the languages are disjoint (anchored on the first character), so each
word lands in exactly one pattern.

## Visualizing the intermediate automata

Inspect the DFA for a single definition before union/determinization:

```bash
lex-automata viz dfa data/id-num.regex --name id
lex-automata viz dfa data/id-num.regex --name num
```

Render the final lex table:

```bash
lex-automata viz table id-num.table.json
```

For graphical output, pipe through Graphviz:

```bash
lex-automata viz dfa data/id-num.regex --name id --format dot | dot -Tpng -o id.png
```

## Negative examples

To exercise error reporting, feed input that no definition accepts:

`data/id-num-bad.txt`:

```
hello
123abc!
```

```bash
lex-automata run id-num.table.json data/id-num-bad.txt
```

Expected output (tokens that match are emitted as usual; failures are reported
inline):

```
<hello, id>
<123, num>
<abc, id>
<!, erro!>
```
