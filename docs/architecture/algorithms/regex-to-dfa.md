# Regex → DFA (Aho's followpos construction)

This is the construction prescribed by the assignment. It builds a DFA
directly from the regular expression syntax tree, without going through an
intermediate NFA. Reference: Aho, Lam, Sethi, Ullman — *Compilers: Principles,
Techniques, and Tools* (the "Dragon Book"), §3.9.5.

The framework also keeps a Thompson + subset reference path under
`tests/reference.rs` for cross-validation; that path is never invoked at
runtime.

## Inputs and output

- **Input.** A `RegexAst` for the regular expression `r`.
- **Output.** A `Dfa` whose language equals `L(r)`.

## Algorithm

### 1. Augment the syntax tree

Append a new end-marker leaf `#` to `r`, producing the augmented expression
`r#`. The end-marker is treated as a fresh symbol that does not appear
elsewhere; its only role is to label the unique accepting position.

### 2. Number the leaves (positions)

Walk the augmented tree left-to-right and assign each non-ε leaf a unique
position number `1..N`. ε leaves (`&`) are not assigned positions; they
contribute `nullable = true` and empty `firstpos`/`lastpos`/`followpos` sets,
so they never appear in computed transitions.

### 3. Compute `nullable`, `firstpos`, `lastpos`

For every internal node `n` of the syntax tree, compute three attributes
bottom-up:

| Node `n`            | `nullable(n)`                      | `firstpos(n)`                                                                  | `lastpos(n)`                                                                  |
| ------------------- | ---------------------------------- | ------------------------------------------------------------------------------ | ----------------------------------------------------------------------------- |
| ε leaf              | `true`                             | `∅`                                                                            | `∅`                                                                           |
| symbol leaf at `i`  | `false`                            | `{i}`                                                                          | `{i}`                                                                         |
| `c1 \| c2`          | `nullable(c1) ∨ nullable(c2)`      | `firstpos(c1) ∪ firstpos(c2)`                                                  | `lastpos(c1) ∪ lastpos(c2)`                                                   |
| `c1 · c2`           | `nullable(c1) ∧ nullable(c2)`      | `if nullable(c1) then firstpos(c1) ∪ firstpos(c2) else firstpos(c1)`           | `if nullable(c2) then lastpos(c1) ∪ lastpos(c2) else lastpos(c2)`             |
| `c1*`               | `true`                             | `firstpos(c1)`                                                                 | `lastpos(c1)`                                                                 |
| `c1+`               | `nullable(c1)`                     | `firstpos(c1)`                                                                 | `lastpos(c1)`                                                                 |
| `c1?`               | `true`                             | `firstpos(c1)`                                                                 | `lastpos(c1)`                                                                 |

`+` and `?` are normalized for clarity: `c+` ≡ `c · c*` and `c?` ≡ `c | &`.
The implementation handles them directly (table above) to avoid AST rewrites
that would inflate position numbering.

### 4. Compute `followpos`

`followpos(i)` is the set of positions that may immediately follow position
`i` in some string of `L(r#)`. Initialize every set to `∅`, then traverse the
tree once:

- For each node `c1 · c2` (concatenation): for every `i ∈ lastpos(c1)`, add
  every position in `firstpos(c2)` to `followpos(i)`.
- For each node `c1*` or `c1+` (closure): for every `i ∈ lastpos(c1)`, add
  every position in `firstpos(c1)` to `followpos(i)`.

Other nodes contribute nothing to `followpos`.

### 5. Build the DFA

Let `S` be the set of DFA states. Each state is a set of leaf positions.
Initialize `S = {firstpos(root)}` and mark it as the start state. Then:

```text
while there is an unmarked state T in S:
    mark T
    for each input symbol a (excluding the end-marker #):
        U = ⋃ { followpos(p) | p ∈ T and the leaf at p has symbol a }
        if U is not empty:
            if U ∉ S:
                add U to S as an unmarked state
            δ(T, a) = U
```

A state is **final** iff it contains the position of the end-marker `#`. The
DFA is total: missing transitions go to an implicit sink state.

### 6. Carry the alphabet

The alphabet is the multiset of symbols appearing in the leaves (excluding
`#` and ε). Character classes such as `[a-zA-Z]` are expanded into their
individual symbols at parse time; the AST never carries class nodes into
this stage.

## Invariants

- `L(output) = L(r)`.
- `output` is total over its alphabet.
- The number of DFA states is at most `2^N` where `N` is the number of
  positions, but in practice is usually `O(N)` for the regular definitions
  used in this assignment.

## Worked sketch

For `r = (a | b)*abb`, the augmented expression is `(a | b)*abb#` with leaf
positions:

```text
position:  1   2   3 4 5 6
leaf   :   a   b   a b b #
```

`firstpos(root) = {1, 2, 3}` becomes the start state. Computing `followpos`
and iterating produces a 5-state DFA that accepts exactly the strings ending
in `abb`. The full table appears in §3.9.5 of the Dragon Book and matches
the framework's output byte-for-byte (verified by a fixture under
`tests/dragon-book.rs`).

## Implementation notes

- The position-attribute pass is implemented as a single bottom-up traversal
  that returns a tuple `(nullable, firstpos, lastpos)`; `followpos` is a
  separate pass that mutates a single `Vec<HashSet<usize>>`.
- `firstpos`, `lastpos`, and `followpos` are stored as bitsets for
  cache-friendliness on small alphabets; this is invisible to callers.
- Character classes are expanded at parse time, so the symbol comparison in
  step 5 is a simple equality check on `char`. If you ever extend the parser
  to support multi-byte symbol categories (e.g. Unicode classes), revisit the
  alphabet representation in [`pipeline.md`](../pipeline.md) §6.

## Tests

- Unit tests on small expressions (`a`, `a | b`, `a*`, `(a | b)*abb`) with
  hand-computed expected DFAs.
- A property test asserting that the Aho-built DFA accepts the same strings
  as the reference Thompson + subset DFA on random regex / string pairs.
- A fixture replaying the Dragon Book worked example.
