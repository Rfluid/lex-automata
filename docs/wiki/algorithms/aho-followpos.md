# Algorithm — Aho's followpos construction (regex → DFA, direct)

Aho's construction goes straight from a regex to a DFA without an
intermediate NFA. It is the construction the assignment requires
(item 1.a in [`statement/main.md`](../../../statement/main.md)).

The trick is to think of the regex's leaves as **positions** in the
final language: every accepting string of `L(r)` corresponds to a
specific sequence of positions in `r` that "produce" it. Once you know
which positions can come first (`firstpos`), which can come last
(`lastpos`), and which can immediately follow which (`followpos`), the
DFA almost falls out: states are sets of positions, transitions move
through `followpos`, and a state is final iff it contains the position
of an end-marker `#`.

> Reference: Aho, Lam, Sethi, Ullman — Dragon Book, §3.9.5.
> Framework's implementation-side notes:
> [`docs/architecture/algorithms/regex-to-dfa.md`](../../architecture/algorithms/regex-to-dfa.md).

## Cheat sheet

| Input    | A regex `r` (as a parsed AST).                                               |
| -------- | ---------------------------------------------------------------------------- | --- | ----------------------------------------- | --- | ------------- |
| Output   | A DFA `D` with `L(D) = L(r)`.                                                |
| Time     | `O(                                                                          | r   | · 2^p)`worst case where`p`= positions;`O( | r   | ^2)` typical. |
| Notation | `&` for ε in the framework / `ε` in math; the algorithm assumes a fresh `#`. |

The construction has five conceptual steps:

1. Augment the regex with a fresh end-marker.
2. Number the leaves (positions).
3. Compute, for every node of the syntax tree, the attributes
   `nullable`, `firstpos`, `lastpos`.
4. Compute, for every leaf position `i`, the set `followpos(i)`.
5. Treat sets of positions as DFA states; build transitions using
   `followpos`.

We walk through each step, then do a worked example.

## Step 1: augment the regex

Take `r` and append a fresh symbol `#` to it: the augmented expression
is `r' = r · #`. The end-marker `#` does not appear anywhere else in
the alphabet — it's a fresh sentinel.

Why: `#` will mark the unique "end of input" position. A DFA state will
be **final** iff it contains the position of `#`. This neatly turns
"recognise `L(r)`" into "in the augmented expression, can a sequence of
positions ending at `#` produce a given string?".

## Step 2: number the leaves

Walk the augmented syntax tree left-to-right. Every non-`ε` leaf gets
a unique position number `1, 2, …, n`. The position of `#` is `n`.

ε-leaves are _not_ assigned positions: they cannot contribute to any
string, and treating them as positions would just clutter every set
with positions that nothing depends on. They contribute `nullable =
true` and empty `firstpos`/`lastpos`/`followpos` instead — see step 3.

For `r' = (a | b)* a b b #` the positions are:

```text
position:   1 2   3 4 5 6
leaf    :   a b   a b b #
```

(Position `1` and `2` are inside the `(a|b)*`; positions `3`, `4`, `5`
are the trailing `abb`; position `6` is the end-marker.)

## Step 3: compute `nullable`, `firstpos`, `lastpos`

For every internal node `n` of the syntax tree, compute three
attributes by structural induction. They're each defined for the
sub-language of `n`:

- `nullable(n)` — does `L(n)` contain `ε`?
- `firstpos(n)` — the set of positions that can be the _first_ symbol
  of some string in `L(n)`.
- `lastpos(n)` — the set of positions that can be the _last_ symbol
  of some string in `L(n)`.

The recurrence:

| Node `n`           | `nullable(n)`                 | `firstpos(n)`                                                        | `lastpos(n)`                                                      |
| ------------------ | ----------------------------- | -------------------------------------------------------------------- | ----------------------------------------------------------------- |
| ε leaf             | `true`                        | `∅`                                                                  | `∅`                                                               |
| symbol leaf at `i` | `false`                       | `{i}`                                                                | `{i}`                                                             |
| `c1 \| c2`         | `nullable(c1) ∨ nullable(c2)` | `firstpos(c1) ∪ firstpos(c2)`                                        | `lastpos(c1) ∪ lastpos(c2)`                                       |
| `c1 · c2`          | `nullable(c1) ∧ nullable(c2)` | `if nullable(c1) then firstpos(c1) ∪ firstpos(c2) else firstpos(c1)` | `if nullable(c2) then lastpos(c1) ∪ lastpos(c2) else lastpos(c2)` |
| `c1*`              | `true`                        | `firstpos(c1)`                                                       | `lastpos(c1)`                                                     |
| `c1+`              | `nullable(c1)`                | `firstpos(c1)`                                                       | `lastpos(c1)`                                                     |
| `c1?`              | `true`                        | `firstpos(c1)`                                                       | `lastpos(c1)`                                                     |

Reading the table: in concatenation, the first symbol of a `c1 · c2`
string is the first symbol of `c1` _unless `c1` can match ε_, in which
case the first symbol could come from `c2`. Similarly for the last
symbol. In alternation, both alternatives contribute. Closure leaves
the body's `firstpos`/`lastpos` unchanged: the first symbol of `r*` is
either nothing (handled by `nullable = true`) or the first symbol of
some copy of `r`, which is in `firstpos(r)`.

`+` and `?` are handled directly (rather than rewritten to `r r*` and
`r | ε`) because rewriting would inflate the position numbering.

## Step 4: compute `followpos`

`followpos(i)` is the set of positions that may immediately follow
position `i` in some string of `L(r')`.

Initialise every `followpos(i)` to `∅`, then traverse the tree once:

- For every concatenation node `c1 · c2`: for every `i ∈ lastpos(c1)`,
  add every position in `firstpos(c2)` to `followpos(i)`. _(Because
  after consuming a string ending at position `i` in `c1`, the next
  step is something that can start `c2`.)_
- For every closure node `c1*` or `c1+`: for every `i ∈ lastpos(c1)`,
  add every position in `firstpos(c1)` to `followpos(i)`. _(Because
  after one copy of `c1`, the next step can be a fresh copy of `c1`.)_
- All other nodes contribute nothing to `followpos`.

`followpos` is the algorithm's heart. Once you have it, you've encoded
_every possible step_ in the regex's left-to-right reading: from any
position `i`, the symbol you read next at the same level must come
from some position in `followpos(i)`.

## Step 5: build the DFA

States of the DFA are _sets of positions_. The start state is
`firstpos(root)`. Then iteratively:

```text
S = { firstpos(root) }                  # set of states, starting one
mark firstpos(root) as unmarked
while there is an unmarked state T in S:
    mark T
    for each symbol a ∈ Σ (not #):
        U = ⋃ { followpos(p) | p ∈ T and the leaf at p has symbol a }
        if U ≠ ∅:
            if U ∉ S:
                add U to S as unmarked
            δ(T, a) = U
```

A state `T` is **final** iff it contains the position of `#`. Missing
transitions go to an implicit sink state.

That's the whole DFA. Each of its states is a set of positions; the
start is `firstpos(root)`; transitions are computed once per
(state, symbol) pair.

## Worked example: `(a | b)* a b b`

This is the canonical Dragon Book example. We work it through to
illustrate every step.

### Augment

```text
r' = (a | b)* a b b #
```

### Number leaves

```text
position:   1 2   3 4 5 6
leaf    :   a b   a b b #
```

### `nullable`, `firstpos`, `lastpos`

Working bottom-up:

| Node            | `nullable`    | `firstpos` | `lastpos` |
| --------------- | ------------- | ---------- | --------- | ------ |
| `a` at 1        | F             | {1}        | {1}       |
| `b` at 2        | F             | {2}        | {2}       |
| `a              | b`            | F          | {1, 2}    | {1, 2} |
| `(a             | b)\*`         | T          | {1, 2}    | {1, 2} |
| `a` at 3        | F             | {3}        | {3}       |
| `(a             | b)\* · a`     | F          | {1, 2, 3} | {3}    |
| `b` at 4        | F             | {4}        | {4}       |
| `(a             | b)\* a · b`   | F          | {1, 2, 3} | {4}    |
| `b` at 5        | F             | {5}        | {5}       |
| `(a             | b)\* a b · b` | F          | {1, 2, 3} | {5}    |
| `#` at 6        | F             | {6}        | {6}       |
| root: above · # | F             | {1, 2, 3}  | {6}       |

### `followpos`

Apply the rules:

- `(a | b)*` is a closure node. `lastpos = {1, 2}`, `firstpos = {1, 2}`.
  So position 1 and 2 each get `firstpos = {1, 2}` added to their
  `followpos`.
- `(a | b)* · a` is a concatenation. `lastpos(left) = {1, 2}`,
  `firstpos(right) = {3}`. Add `{3}` to `followpos(1)` and
  `followpos(2)`.
- `(a | b)* a · b` is a concatenation. `lastpos(left) = {3}`,
  `firstpos(right) = {4}`. Add `{4}` to `followpos(3)`.
- `(a | b)* a b · b` is a concatenation. `lastpos(left) = {4}`,
  `firstpos(right) = {5}`. Add `{5}` to `followpos(4)`.
- root concatenation. `lastpos(left) = {5}`, `firstpos(right) = {6}`.
  Add `{6}` to `followpos(5)`.

Final table:

| Position `i` | Leaf | `followpos(i)` |
| ------------ | ---- | -------------- |
| 1            | a    | {1, 2, 3}      |
| 2            | b    | {1, 2, 3}      |
| 3            | a    | {4}            |
| 4            | b    | {5}            |
| 5            | b    | {6}            |
| 6            | #    | ∅              |

### Build the DFA

Start state: `firstpos(root) = {1, 2, 3}`. Call it `A`.

For each symbol:

- `a`: positions in `A` whose leaf is `a` → 1, 3. Their followpos:
  `{1,2,3} ∪ {4} = {1, 2, 3, 4}`. Call it `B`. So `δ(A, a) = B`.
- `b`: positions in `A` whose leaf is `b` → 2. Followpos:
  `{1, 2, 3}`. That's `A` again! `δ(A, b) = A`.

Continue with `B`:

- `a`: positions in `B` whose leaf is `a` → 1, 3. Followpos:
  `{1,2,3,4}`. That's `B` again. `δ(B, a) = B`.
- `b`: positions in `B` whose leaf is `b` → 2, 4. Followpos:
  `{1,2,3} ∪ {5} = {1, 2, 3, 5}`. Call it `C`. `δ(B, b) = C`.

Continue with `C`:

- `a`: positions whose leaf is `a` in `C` → 1, 3. Followpos:
  `{1,2,3,4} = B`. `δ(C, a) = B`.
- `b`: positions whose leaf is `b` in `C` → 2, 5. Followpos:
  `{1,2,3} ∪ {6} = {1, 2, 3, 6}`. Call it `D`. `δ(C, b) = D`.

Continue with `D`:

- `a`: positions whose leaf is `a` in `D` → 1, 3. Followpos:
  `{1,2,3,4} = B`. `δ(D, a) = B`.
- `b`: positions whose leaf is `b` in `D` → 2. Followpos:
  `{1,2,3} = A`. `δ(D, b) = A`.

Final states: any state containing position 6. That's just `D`.

The whole DFA, compactly:

```text
   States: A = {1,2,3}, B = {1,2,3,4}, C = {1,2,3,5}, D = {1,2,3,6}*
   Final:  D
   Start:  A

   δ:
      a    b
   A: B    A
   B: B    C
   C: B    D
   D: B    A
```

You can verify by tracing strings: `abb` is `A -a→ B -b→ C -b→ D`,
which lands in the final state. `abba` ends at `A`, not final. `aabb`
ends at `D`, final.

This matches the Dragon Book's worked example byte-for-byte.

## Why this works

The intuition: every accepting string of `L(r')` corresponds to walking
through positions of the augmented expression — each input symbol is
"produced" by some leaf. The DFA's state, after reading some prefix `w`,
is _the set of positions that could produce the next symbol of any
extension `w'` such that `w w' ∈ L(r')`_.

- Initially, we haven't read anything; the next symbol must be in
  `firstpos(root)`. That's the start state.
- After reading a symbol `a`, the next symbol could be at any position
  in `followpos(p)` where `p` is one of the positions whose leaf is `a`
  _and_ which was active before. That's exactly the transition rule.
- Acceptance happens when we're done: the next symbol _could_ be the
  end-marker, i.e. position 6 is in our current state.

The size of the DFA is bounded by `2^n` (subsets of `n` positions) but
in practice is `O(n)` for typical regex.

## Pitfalls

- **Forgetting to augment.** Without `#`, you have no way to mark
  acceptance. The algorithm is conventionally explained on `r · #`, not
  on `r`; the `#` is part of the recipe.
- **Counting positions of ε leaves.** Don't. `&` leaves don't carry a
  position; they just contribute `nullable = true` and empty
  position sets. The framework's parser strips them appropriately
  (alternatively, you can build the AST so `&` is a recognised node and
  the position-numbering pass skips it).
- **Mixing up `firstpos` and `lastpos` in concatenation.** They are not
  symmetric: `firstpos` of `c1 · c2` looks at `c1` first (with `c2` as
  fallback if `c1` is nullable); `lastpos` looks at `c2` first. Read
  the table carefully.
- **Skipping the closure rule for `+`.** `+` is similar to `*` for
  `firstpos`/`lastpos` but _not_ for `nullable`: `r+` is nullable iff
  `r` is, while `r*` is always nullable.

## Implementation notes (framework)

For implementation-level details — including how `firstpos`, `lastpos`,
and `followpos` are stored as bitsets and how character classes are
expanded at parse time — see
[`docs/architecture/algorithms/regex-to-dfa.md`](../../architecture/algorithms/regex-to-dfa.md).

## Up next

We now have a DFA, directly from the regex. The next two algorithms
shape it for use:

- [minimization.md](minimization.md) shrinks each per-pattern DFA to the
  smallest equivalent before union — keeps the union small.
- [epsilon-union.md](epsilon-union.md) glues several DFAs together so
  they recognise the union of their languages, with each pattern's
  identity preserved.
- [subset-construction.md](subset-construction.md) finally
  re-determinizes the result.

If you'd like to see the alternative regex → automaton route first,
read [thompson.md](thompson.md).
