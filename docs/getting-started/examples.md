# Worked examples

These reproduce the two examples from
[`statement/main.md`](../../statement/main.md). All commands assume
`lex-automata` is on `$PATH` (see [installation.md](installation.md)) and that
you are inside the repository root.

## Example 1 — Identifiers and numbers

`examples/id-num.regex`:

```
id:  [a-zA-Z]([a-zA-Z] | [0-9])*
num: [1-9]([0-9])* | 0
```

`examples/id-num.txt`:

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
lex-automata build examples/id-num.regex --out id-num.table.json
lex-automata run   id-num.table.json examples/id-num.txt --out id-num.tokens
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

`examples/ab.regex`:

```
er1: a?(a | b)+
er2: b?(a | b)+
```

`examples/ab.txt`:

```
aa
bbbba
ababab
bbbbb
```

Build and run:

```bash
lex-automata build examples/ab.regex --out ab.table.json
lex-automata run   ab.table.json examples/ab.txt --out ab.tokens
```

`ab.tokens`:

```
<aa , er1>
<bbbba, er2>
<ababab, er1>
<bbbbb, er2>
```

The two regular definitions intersect on every word that contains both `a`
and `b`. Tie-breaking is resolved in declaration order: the first definition
in the file wins. See [project/decisions.md](../project/decisions.md) for the
rationale and an alternative (longest-match-priority) policy.

## Visualizing the intermediate automata

Inspect the DFA for a single definition before union/determinization:

```bash
lex-automata viz dfa examples/id-num.regex --name id
lex-automata viz dfa examples/id-num.regex --name num
```

Render the final lex table:

```bash
lex-automata viz table id-num.table.json
```

For graphical output, pipe through Graphviz:

```bash
lex-automata viz dfa examples/id-num.regex --name id --format dot | dot -Tpng -o id.png
```

## Negative examples

To exercise error reporting, feed input that no definition accepts:

`examples/id-num-bad.txt`:

```
hello
123abc!
```

```bash
lex-automata run id-num.table.json examples/id-num-bad.txt
```

Expected output (tokens that match are emitted as usual; failures are reported
inline):

```
<hello, id>
<123, num>
<abc, id>
<!, erro!>
```
