# Input format — context-free grammar file (part 2)

The grammar file is a UTF-8 text file holding the productions of a
context-free grammar, one production per line, in the form the assignment
specifies (see [`statement/part2.md`](../../statement/part2.md)):

```
<non-terminal> ::= <production body>
```

It is the **design-interface** input of the SLR parser generator, the
syntactic-analysis analogue of the regex-defs file
([input-format.md](input-format.md)) used by the lexer generator.

> **Status.** Implemented (roadmap phases 10–18). `parse_grammar` produces
> the in-memory `Grammar` the SLR construction consumes; see
> [`docs/architecture/parser.md`](../architecture/parser.md).

## Lexical structure

- **Encoding.** UTF-8.
- **Line terminators.** `\n` or `\r\n`. Trailing whitespace is ignored.
- **Blank lines.** Ignored.
- **Comments.** Lines whose first non-whitespace character is `#` are
  ignored.
- **One production per line.** A line is `LHS ::= body`. The body may list
  several alternatives separated by `|`; each alternative is sugar for one
  production sharing the same left-hand side.
- **Whitespace separates symbols.** Inside a body, grammar symbols are
  whitespace-separated tokens. `E + T` is three symbols (`E`, `+`, `T`);
  `E+T` is **one** symbol named `E+T`. This is the opposite of the regex
  format and is what lets multi-character terminals like `id`, `num`, and
  reserved words appear literally.

## Terminals vs. non-terminals (no declaration needed)

The grammar needs no `%token` section. The classification is structural:

> **A symbol is a non-terminal iff it appears on the left-hand side of some
> production. Every other symbol in a body is a terminal.**

- The **start symbol** is the LHS of the **first** production in the file.
- The generator augments the grammar with a fresh start symbol `S'` and the
  production `S' ::= S` (Aho §4.6), so the input never has to spell the
  augmentation out.
- `&` denotes ε (the empty body), consistent with the lexer's notation —
  see [decisions.md](../project/decisions.md) ADR-004. A line
  `A ::= &` is an ε-production.
- `$` is reserved as the end-of-input marker and may not be used as a
  grammar symbol.

## Grammar (EBNF of the grammar file itself)

```ebnf
file        = { line } ;
line        = blank | comment | production ;
blank       = { space } NEWLINE ;
comment     = { space } "#" { not-newline } NEWLINE ;
production  = { space } lhs { space } "::=" { space } body
              { { space } "|" { space } body } { space } NEWLINE ;

lhs         = symbol ;
body        = "&" | symbol { space symbol } ;   (* "&" = ε (empty body) *)
symbol      = symbol-char { symbol-char } ;     (* any run of non-space, non-"|" chars *)
```

## Reserved-words file (optional)

A companion plain-text file lists the language's reserved words, one per
line (blank lines and `#` comments ignored). These words are pre-loaded into
the symbol table (see below) so the lexer/parser bridge can tag them `PR`.
Each reserved word should also appear as a terminal somewhere in the grammar
if the parser is expected to act on it.

```
# stmt.reserved — keywords of the toy statement language.
if
then
else
```

## How a token maps to a grammar terminal (execution interface)

The execution interface consumes the token list emitted by the lexer
(`⟨lexeme, pattern⟩` per line — part 1 output). Each token resolves to one
grammar terminal by this rule:

> If the token's **lexeme** is a declared terminal of the grammar, the
> terminal is that lexeme; otherwise the terminal is the token's **pattern
> name** (its lexical category).

This handles every case cleanly:

| Token (lexer output) | Grammar terminal | Why                                   |
| -------------------- | ---------------- | ------------------------------------- |
| `<+, plus>`          | `+`              | `+` is a terminal → match the lexeme. |
| `<(, lparen>`        | `(`              | punctuation → match the lexeme.       |
| `<if, PR>`           | `if`             | reserved word → match the lexeme.     |
| `<x, id>`            | `id`             | `x` is not a terminal → use category. |
| `<42, num>`          | `num`            | open class → use category.            |

A token whose lexeme and pattern are **both** undeclared terminals is a
syntax error at that position. The end of the token list is the synthetic
`$` terminal.

See [decisions.md](../project/decisions.md) ADR-010 for the rationale.

## Symbol table (the assignment's part-2 change)

The symbol table is shared state seeded with the reserved words:

1. **Seed.** Every reserved word is inserted with category `PR`
   (Palavra-Reservada).
2. **On each identifier-like lexeme during scanning:**
   - if the lexeme is already in the table, emit the **stored** token —
     e.g. a reserved word emits `<for, PR>`;
   - otherwise insert the lexeme and emit `<id, n>`, where `n` is the row
     it was stored at.

So `<for, PR>` (reserved) and `<id, 10>` (a fresh identifier at row 10) are
both produced by a single lookup-or-insert against this table. The table is
serializable and `viz`-able like every other artefact.

## Example — the canonical SLR expression grammar

```
# Aho §4.6's running example. Terminals: id + * ( )
E ::= E + T | T
T ::= T * F | F
F ::= ( E ) | id
```

Augmented internally to `E' ::= E`. `E` is the start symbol (first LHS).
This grammar is SLR(1); its full ACTION/GOTO table is worked out in
[wiki/10-slr-parsing.md](../wiki/10-slr-parsing.md).

## Errors

The grammar parser reports errors with `path:line: message`. Common cases:

- `missing '::=' on production line` — the separator is absent.
- `empty production body` — nothing (and no `&`) after `::=`.
- `start symbol must derive a sentence` — the first LHS has no production.
- `'$' is reserved as the end-of-input marker` — `$` used as a symbol.

Errors detected only at table-construction time (not parse time):

- `grammar is left-recursive in a way SLR cannot handle` — never; SLR
  handles left recursion. Listed to contrast with top-down methods.
- `shift/reduce conflict in state N on terminal t` — the grammar is not
  SLR(1). Reported with the offending state and lookahead.
- `reduce/reduce conflict in state N on terminal t`.
