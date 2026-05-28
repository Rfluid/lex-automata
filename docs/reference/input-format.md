# Input format — regex definitions file

The regex-defs file is a UTF-8 text file holding a list of named regular
expressions. The format follows the assignment specification (see
[`statement/main.md`](../../statement/main.md), Anexo I). Every line that is
not blank and not a comment defines exactly one pattern in the form:

```
<name>: <regular expression>
```

## Lexical structure

- **Encoding.** UTF-8. The parser is byte-oriented for ASCII and tolerates
  UTF-8 inside character literals; it does not support multi-byte Unicode
  classes.
- **Line terminators.** `\n` or `\r\n`. Trailing whitespace on a line is
  ignored.
- **Blank lines.** Ignored.
- **Comments.** Lines whose first non-whitespace character is `#` are
  ignored.
- **Whitespace.** Inside the right-hand side, whitespace is **not**
  significant — `a | b` and `a|b` parse identically. Whitespace outside a
  character class never matters.

## Grammar (EBNF)

```ebnf
file       = { line } ;
line       = blank | comment | definition ;
blank      = { space } NEWLINE ;
comment    = { space } "#" { not-newline } NEWLINE ;
definition = { space } name { space } ":" { space } regex { space } NEWLINE ;

name       = letter { letter | digit | "_" | "-" } ;

regex      = alternation ;
alternation = concatenation { "|" concatenation } ;
concatenation = repetition { repetition } ;
repetition = atom [ "*" | "+" | "?" ] ;
atom       = "(" regex ")"
           | char-class
           | symbol ;

char-class = "[" range { range } "]" ;
range      = ascii-char | ascii-char "-" ascii-char ;

symbol     = "&"                       (* epsilon *)
           | escape
           | any-non-meta-char ;

escape     = "\" any-char ;            (* backslash + any literal *)

letter     = "a".."z" | "A".."Z" ;
digit      = "0".."9" ;
ascii-char = letter | digit | <any printable ASCII except "]" "-" "\\"> ;
```

## Operator precedence (highest → lowest)

1. `*`, `+`, `?` (postfix unary)
2. concatenation (juxtaposition)
3. `|` (alternation)

Use parentheses to override.

## Symbol literals

| Form               | Meaning                                            |
| ------------------ | -------------------------------------------------- |
| `a` (any non-meta) | Literal character.                                 |
| `&`                | ε (the empty string).                              |
| `\<x>`             | Literal `<x>` even if `<x>` is a metacharacter.    |
| `[a-z]`            | Any character in the inclusive range `a..z`.       |
| `[a-zA-Z0-9]`      | Several ranges in the same class — implicit union. |
| `[abc]`            | Character set without ranges.                      |

Metacharacters that **must** be escaped to be matched literally:
`* + ? | ( ) [ ] & \`. Inside a `[...]` class, only `]`, `-` (when
ambiguous), and `\` are special; everything else is a literal.

## Example

```
# Identifiers and numbers (Exemplo 1 from the assignment).
id:  [a-zA-Z]([a-zA-Z] | [0-9])*
num: [1-9]([0-9])* | 0

# Words starting with `a` or `b` (Exemplo 2 from the assignment).
er1: a?(a | b)+
er2: b?(a | b)+
```

## Errors

The parser reports errors with `path:line:column: message`. Common cases:

- `expected ':' after definition name` — first colon is missing.
- `unbalanced '(' / '['` — opening bracket without a closing match.
- `dangling operator '*' / '+' / '?'` — postfix operator with no operand.
- `duplicate definition name '<name>'` — two definitions share a name.

Escapes are permissive: `\<x>` always produces a literal `<x>` for any
`<x>`, so `\n` is the literal letter `n` and `\\` is a literal backslash.
A trailing `\` with no following character is the only escape-related
error (`trailing '\' with no character to escape`).

Errors are non-recoverable for the current line; the parser reports the
first error and exits with status `2`.

## Reserved names

The parser does not reserve any names. The string `erro!` is used in the
output format and is **not** a valid pattern name (definitions named
`erro!` would conflict with the error-token sentinel and are rejected at
compile time).
