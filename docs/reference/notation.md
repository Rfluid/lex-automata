# Notation

The framework uses the notation taught in the course (see
[`statement/main.md`](../../statement/main.md), §1 Anexo I), with one
non-traditional convention: ε (the empty string) is written **`&`**, not
`ε` and not `ϵ`.

## Symbols

| Symbol | Meaning                                          | Example                  |
| ------ | ------------------------------------------------ | ------------------------ |
| `&`    | ε — the empty string.                            | `a?` ≡ `a \| &`          |
| `[…]`  | Character class (union of literals and ranges).  | `[a-zA-Z0-9_]`           |
| `…-…`  | Inclusive range inside a character class.        | `[a-z]`, `[0-9]`         |
| `(…)`  | Grouping.                                        | `a(b\|c)`                |
| `\<x>` | Literal `<x>` (escapes a metacharacter).         | `\*` matches a literal `*` |

## Operators (highest → lowest precedence)

| Operator | Arity   | Meaning                          | Example          |
| -------- | ------- | -------------------------------- | ---------------- |
| `*`      | postfix | Kleene closure (zero or more).   | `a*`             |
| `+`      | postfix | Positive closure (one or more).  | `a+`             |
| `?`      | postfix | Optional (zero or one).          | `a?`             |
|  juxt.   | binary  | Concatenation.                   | `ab`             |
| `\|`     | binary  | Alternation (union).             | `a \| b`         |

Concatenation has higher precedence than alternation, so `ab|c` parses as
`(ab)|c`. Use parentheses when in doubt.

## Equivalences

The implementation handles `+` and `?` as first-class operators, but the
following identities hold and are used implicitly in the algorithm pages:

- `r?` ≡ `r | &`
- `r+` ≡ `r r*`
- `r* r*` ≡ `r*`
- `(r | s)*` ≡ `(r* s*)*`
- `&* ` ≡ `&` ≡ `& &`
- `r ε` ≡ `ε r` ≡ `r`

## Character class semantics

`[abc]` matches any single character in `{a, b, c}`. Ranges are inclusive
on both ends and use raw ASCII codepoints — e.g. `[A-z]` includes the
six punctuation characters between `Z` (0x5A) and `a` (0x61) and is almost
always a typo for `[A-Za-z]`.

Special characters inside a class:

- `]` closes the class. Escape with `\]` to match a literal `]`.
- `-` between two characters denotes a range. At the start or end of the
  class it is a literal.
- `\\` matches a literal backslash; everything else is a literal.

`^` is **not** a class-negation operator in this framework. The assignment
specifies positive classes only; if you need "any character except X", spell
the negation out explicitly. This is also called out in
[input-format.md](input-format.md).

## Token notation

Token lines follow the form:

```
<lexeme, pattern>
```

Failed matches use the literal pattern name `erro!`:

```
<lexema, erro!>
```

Both forms come from the assignment. The space after the comma is
significant — see [output-format.md](output-format.md) for the precise
grammar.

## Worked translations

| Course notation                    | Framework input             |
| ---------------------------------- | --------------------------- |
| `[a-zA-Z]([a-zA-Z] \| [0-9])*`     | `[a-zA-Z]([a-zA-Z]\|[0-9])*` |
| `[1-9]([0-9])* \| 0`               | `[1-9]([0-9])* \| 0`        |
| `a?(a \| b)+`                      | `a?(a\|b)+`                 |
| `(a \| ε)b`                        | `(a\|&)b`                   |
| literal `*`                        | `\*`                        |
| literal `&`                        | `\&`                        |
