# Algorithm — SLR table construction (Aho algorithm 4.38)

The SLR table is where the two halves of the construction meet: the
**canonical collection** of LR(0) item sets
([lr0-automaton.md](lr0-automaton.md)) supplies the states and
transitions, and the **FOLLOW** sets ([first-follow.md](first-follow.md))
supply the lookaheads that decide *when* a completed item may reduce.
Algorithm 4.38 reads both and emits two tables, **ACTION** (indexed by
state × terminal) and **GOTO** (indexed by state × non-terminal). The
output is a flat, grammar-independent artefact the driver
([lr-parsing.md](lr-parsing.md)) walks.

> Reference: Aho, Lam, Sethi, Ullman — Dragon Book, §4.6.3 (algorithm
> 4.38). Framework's implementation-side notes:
> [`docs/architecture/parser.md`](../../architecture/parser.md).

## Cheat sheet

| Term            | Meaning                                                                              |
| --------------- | ------------------------------------------------------------------------------------ |
| Inputs          | Canonical collection `{I₀…Iₙ}` + the GOTO function + `FOLLOW(A)` for every NT `A`.    |
| Outputs         | `ACTION[state, terminal]` and `GOTO[state, non-terminal]`.                            |
| shift `j`       | Push the terminal and state `j`; consume the input symbol.                            |
| reduce `n`      | Reduce by production `n` (`A → α`); emitted on every `a ∈ FOLLOW(A)`.                 |
| accept          | Reached only at `S' → S •` on `$`.                                                    |
| error           | Any cell left blank.                                                                  |
| SLR refinement  | Reduce only on `FOLLOW(A)`, **not** every terminal column (the LR(0) behaviour).      |

## The five rules

The augmented, numbered grammar (reduce entries name these numbers):

```text
0:  E' → E         (accept rule; never an ordinary reduce)
1:  E  → E + T
2:  E  → T
3:  T  → T * F
4:  T  → F
5:  F  → ( E )
6:  F  → id
```

For each state `Iᵢ`:

1. **Shift.** If `A → α • a β ∈ Iᵢ` with `a` a *terminal* and
   `GOTO(Iᵢ, a) = Iⱼ`, set `ACTION[i, a] = shift j`.
2. **Reduce.** If `A → α • ∈ Iᵢ` (a complete item, `A ≠ S'`), set
   `ACTION[i, a] = reduce (A → α)` **for every `a ∈ FOLLOW(A)`**. ← the
   SLR refinement: only on FOLLOW, not every column.
3. **Accept.** If `S' → S • ∈ Iᵢ`, set `ACTION[i, $] = accept`.
4. **GOTO.** If `GOTO(Iᵢ, A) = Iⱼ` for a *non-terminal* `A`, set
   `GOTO[i, A] = j`.
5. **Error.** Every entry left undefined is an error.

### Pseudocode (the construction loop)

```text
build_slr_table(C = {I₀…Iₙ}, GOTO, FOLLOW):
    for each state Iᵢ in C:
        for each item in Iᵢ:
            case item of
              A → α • a β  with a a terminal:           # rule 1: shift
                  let j = index of GOTO(Iᵢ, a)
                  set ACTION[i, a] := shift j            (conflict if already set ≠)
              A → α •      with A ≠ S':                  # rule 2: reduce
                  for each a in FOLLOW(A):
                      set ACTION[i, a] := reduce (A → α) (conflict if already set ≠)
              S' → S •:                                  # rule 3: accept
                  set ACTION[i, $] := accept
        for each non-terminal A:                         # rule 4: goto
            if GOTO(Iᵢ, A) = Iⱼ:
                set GOTO[i, A] := j
    # rule 5: every untouched cell stays empty = error
```

"`set X := v (conflict if already set ≠)`" is the whole conflict story:
if a cell is assigned two *different* actions, the grammar is **not
SLR(1)** (see [Conflicts](#conflicts-when-a-grammar-is-not-slr1)).

## SLR vs. LR(0) — what FOLLOW buys

In a pure **LR(0)** table, a state with a complete item `A → α •`
reduces on **every** terminal column. That is reckless: if the same
state also wants to *shift* some terminal, the reduce splatters across
that column too, and the table has an unavoidable conflict — even for
grammars that are perfectly unambiguous.

**SLR** narrows rule 2 to fire *only* on `a ∈ FOLLOW(A)`. Since `a` is a
terminal that can actually appear after an `A`, reducing on it is sound;
reducing on anything else was never sensible. That single restriction is
enough to make the expression grammar conflict-free.

## The full SLR table

Filling all 12 states (`s` = shift, `r` = reduce by that production
number, `acc` = accept; blank = error):

```text
        |              ACTION                 |     GOTO
 state  | id    +    *    (    )    $          |  E    T    F
 -------+-------------------------------------+----------------
   0    | s5             s4                    |  1    2    3
   1    |       s6                    acc      |
   2    |       r2   s7        r2     r2       |
   3    |       r4   r4        r4     r4       |
   4    | s5             s4                    |  8    2    3
   5    |       r6   r6        r6     r6       |
   6    | s5             s4                    |       9    3
   7    | s5             s4                    |            10
   8    |       s6            s11              |
   9    |       r1   s7        r1     r1       |
  10    |       r3   r3        r3     r3       |
  11    |       r5   r5        r5     r5       |
```

Notice each reduce row fills *exactly* the FOLLOW columns of the
reduced non-terminal: row 2 (reduce `E → T`) has `r2` under
`FOLLOW(E) = { +, ), $ }` and nothing under `id`, `(`; row 3 (reduce
`T → F`) and rows 5, 10, 11 fill `FOLLOW(T) = FOLLOW(F) = { +, *, ), $ }`.
That is rule 2 in action.

## State 2 in detail — how FOLLOW resolves what LR(0) cannot

State `I2` holds two items:

```text
I2:  E → T •            (complete — wants to reduce by 2: E → T)
     T → T • * F        (dot before `*` — wants to shift `*`)
```

- `T → T • * F` has the dot before the terminal `*`, and
  `GOTO(I2, *) = I7`. Rule 1 ⇒ `ACTION[2, *] = shift 7` (s7).
- `E → T •` is complete with `A = E`, so rule 2 places
  `reduce (E → T)` on every `a ∈ FOLLOW(E) = { +, ), $ }`. ⇒
  `ACTION[2, +] = ACTION[2, )] = ACTION[2, $] = r2`.

Crucially `*` is **not** in `FOLLOW(E)`, so the reduce never touches the
`*` column — leaving the shift unchallenged. A naïve LR(0) table would
reduce on *every* column, including `*`, colliding with the shift and
producing a shift/reduce conflict for a grammar that has none. The
arithmetic intuition matches: seeing `T` then `*` (as in `T * F`) we
must keep building a bigger `T`, so we shift; seeing `T` then `+`, `)`,
or end-of-input, the `T` is a finished `E`, so we reduce. **FOLLOW is
exactly the information that distinguishes these two cases**, and that is
SLR captured in a single cell.

## Conflicts — when a grammar is not SLR(1)

A cell asked to hold two *different* actions is a conflict, and means the
grammar is **not SLR(1)**:

- **shift/reduce conflict** — a state has both `A → α • a β` (wants to
  shift `a`) and a complete item `B → γ •` with `a ∈ FOLLOW(B)` (rule 2
  wants to reduce on `a`). The dangling-else grammar (page
  [08](../08-context-free-grammars.md)) produces exactly this on `else`.
- **reduce/reduce conflict** — a state has two complete items `A → α •`
  and `B → β •` whose FOLLOW sets share a terminal `a`; rule 2 fires
  twice on the same cell with different productions.

SLR's recourse is to **rewrite the grammar** until the conflict
disappears, or to move to a stronger method (LALR / canonical LR, which
carry per-item lookahead instead of the coarse FOLLOW set). The
framework's contract is to accept an SLR(1) grammar and, when one is
not, report the offending state and lookahead clearly — e.g.
`shift/reduce conflict in state N on terminal t` — as documented in
[grammar-format.md](../../reference/grammar-format.md). Our expression
grammar has no conflicts.

## Up next

The table is the deliverable the driver consumes.

- [first-follow.md](first-follow.md) — FIRST & FOLLOW, the lookahead
  sets that gate rule 2.
- [lr0-automaton.md](lr0-automaton.md) — the item sets and GOTO this
  table is built from.
- [lr-parsing.md](lr-parsing.md) — the LR parsing driver that walks the
  finished table.
- [../10-slr-parsing.md](../10-slr-parsing.md) — the end-to-end SLR walkthrough.
