# Output formats

`lex-automata` produces two persistent artefacts:

1. The **lex table** — design output of `build`, consumed by `run` and `viz table`.
2. The **token list** — execution output of `run`.

This page specifies both.

## Lex table

Default serialization is JSON. TOML is available via `--format toml`.

### JSON schema (informal)

```jsonc
{
    "version": 1,
    "alphabet": ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "A", "B", /* ... */ "z"],
    "start": 0,
    "transitions": [
        // states[i][j] = next state when reading alphabet[j] from state i
        // -1 (or null) means no transition (implicit sink).
        [1, 1, /* ... */ 1, 2, 2, /* ... */ 2, -1, -1 /* ... */],
        // ... one row per state
    ],
    "finals": {
        // state-id (as string) -> pattern name
        "1": "num",
        "2": "id",
    },
}
```

### Field reference

| Field         | Type                           | Meaning                                                                                                                       |
| ------------- | ------------------------------ | ----------------------------------------------------------------------------------------------------------------------------- |
| `version`     | integer                        | Schema version; bump on incompatible changes.                                                                                 |
| `alphabet`    | array of single-char strings   | Sorted, deduplicated input alphabet. Indexes columns of `transitions`.                                                        |
| `start`       | integer                        | Index of the start state.                                                                                                     |
| `transitions` | 2D array of integers           | `transitions[s][c]` is the next state when reading `alphabet[c]` from state `s`. `-1` (or `null`) marks a missing transition. |
| `finals`      | object {state-id → pattern-id} | Maps each final state to its winning pattern name (declaration order).                                                        |

The implicit sink state is **not** stored. A consumer reading `-1` (or
`null`) treats it as an immediate "no transition".

### Stability guarantees

- `alphabet` is sorted lexicographically. Two builds of the same regex-defs
  file produce byte-identical tables.
- State numbering is canonical: `0` is always the start, and the remaining
  states follow a deterministic BFS order from the start.
- Stage 5's tie-breaking rule (declaration order wins) is applied at build
  time; it never affects runtime behaviour.

## Token list

The token list is plain UTF-8 text. One token per line, in input order.

### Grammar

```
token-list  = { token-line } ;
token-line  = "<" lexeme ", " pattern ">" NEWLINE
            | "<" lexeme ", erro!>" NEWLINE ;

lexeme      = <any sequence of non-whitespace characters from the input> ;
pattern     = <a name from the regex-defs file> ;
```

### Examples

For the identifier/number example (Anexo II.1):

```
<a, id>
<0, num>
<teste, id>
<21, num>
<alpha, id>
<3444, num>
<a43teste, id>
```

For an input that contains an unrecognised lexeme:

```
<hello, id>
<!, erro!>
```

### Whitespace and lexeme boundaries

The default lexeme separator is "any Unicode whitespace" (driven by
`char::is_whitespace`). Use `--separator newline` to change the policy to
"split only on `\n`". Whitespace itself is never emitted as a token.

Inside each candidate slice the driver runs **maximal munch with error
recovery**:

1. From the current position it follows transitions as far as it can and
   emits the **longest accepted prefix** as a token, then resumes right after
   it. (A token always consumes at least one character — zero-length matches
   from a nullable definition are ignored.)
2. When no prefix is accepted at the current position, it consumes a run of
   characters that cannot begin any match and emits it as a single
   `<run, erro!>` token, then re-synchronizes at the next position where a
   real token could start.

So a messy slice is split, not failed wholesale: with `id`/`num` defined,
`123abc!` tokenizes as `<123, num> <abc, id> <!, erro!>`.

### Escape handling in the token list

The tokens use literal angle brackets and a comma-space separator to match
the assignment's notation exactly. If a lexeme contains the literal
substring `, ` (comma + space), the token line is unambiguous because the
final `>` always closes the line; consumers should parse from the right.

### Exit-code coupling

`lex-automata run` exits `1` whenever **any** `<_, erro!>` token was
produced, regardless of `--error-mode`. This makes the tool easy to use as
a CI gate without parsing the token list.
