# Algorithm — First & Follow sets (Aho §4.4.2)

`FIRST` and `FOLLOW` are the two terminal-set functions that turn a raw
LR(0) automaton into an **SLR(1)** parser. The automaton on its own
([lr0-automaton.md](lr0-automaton.md)) tells us *which* productions are
complete in a state; `FOLLOW` tells us *on which lookahead terminals* a
completed reduction is actually legal. Without it, a state holding a
complete item would reduce on every input — and would clash with any
shift it also wants to do. `FOLLOW` is exactly the refinement that
resolves those clashes.

Both functions are computed as **least fixpoints**: start with the
obvious seeds, then apply a handful of rules over and over until no set
grows any more.

> Reference: Aho, Lam, Sethi, Ullman — Dragon Book, §4.4.2.
> Framework's implementation-side notes:
> [`docs/architecture/parser.md`](../../architecture/parser.md).

## Cheat sheet

| Term         | Meaning                                                                                       |
| ------------ | --------------------------------------------------------------------------------------------- |
| `FIRST(X)`   | Terminals that can begin a string derived from `X` (plus ε if `X ⇒* ε`).                      |
| `FIRST(α)`   | Lifted to a string `α = X₁X₂…Xₖ`: accumulate `FIRST(Xᵢ)` while the prefix stays nullable.     |
| nullable `X` | `X ⇒* ε`, i.e. `ε ∈ FIRST(X)`.                                                                 |
| `FOLLOW(A)`  | Terminals that can appear immediately to the right of `A` in some sentential form (`A` a NT). |
| `$`          | The synthetic end-of-input marker; seeded into `FOLLOW(start)`.                                |
| Why SLR uses it | A complete item `A → α •` reduces **only** on `a ∈ FOLLOW(A)`, never on every column.       |

A symbol is a **non-terminal** iff it appears on a left-hand side; every
other body symbol is a **terminal** (this is the structural rule from
[grammar-format.md](../../reference/grammar-format.md)). `FIRST` is
defined for any symbol or string; `FOLLOW` only for non-terminals.

## The FIRST rules

`FIRST(X)` for a single symbol `X`:

1. **Terminal.** If `X` is a terminal, `FIRST(X) = { X }`.
2. **ε-production.** If `X → ε` is a production, add `ε` to `FIRST(X)`.
3. **Non-terminal.** For each production `X → Y₁ Y₂ … Yₖ`, add the
   contributions of the body left to right: add `FIRST(Y₁) \ {ε}`; if
   `Y₁` is nullable also add `FIRST(Y₂) \ {ε}`; and so on while every
   `Yᵢ` seen so far is nullable. If *all* of `Y₁…Yₖ` are nullable, add
   `ε` to `FIRST(X)` too.

`FIRST` of a *string* `α = X₁ X₂ … Xₖ` uses the same accumulation:

```text
FIRST(α):
    result := ∅
    for i = 1 .. k:
        add FIRST(Xᵢ) \ {ε} to result
        if ε ∉ FIRST(Xᵢ):           # Xᵢ not nullable → stop
            return result
    add ε to result                  # every Xᵢ was nullable
    return result
```

### Pseudocode (fixpoint)

```text
for every terminal a:  FIRST(a) := { a }
for every non-terminal X:  FIRST(X) := ∅
for every production X → ε:  add ε to FIRST(X)

repeat
    for each production X → Y₁ Y₂ … Yₖ:
        i := 1
        loop:
            add FIRST(Yᵢ) \ {ε} to FIRST(X)
            if ε ∉ FIRST(Yᵢ) or i = k:  break
            i := i + 1
        if ε ∈ FIRST(Yⱼ) for all j in 1..k:
            add ε to FIRST(X)
until no FIRST set changed
```

## The FOLLOW rules

`FOLLOW(A)` is defined for non-terminals only:

1. **Start.** Put `$` in `FOLLOW(S)` where `S` is the start symbol
   (`E` here — the augmentation `S' → S` makes this automatic, since
   `FIRST(β)` of the empty tail after `S` is `{ε}` and `S'` carries `$`).
2. **Interior.** For a production `A → α B β`, add `FIRST(β) \ {ε}` to
   `FOLLOW(B)`. (Whatever can start `β` can immediately follow `B`.)
3. **Tail / nullable tail.** For `A → α B β` where `β ⇒* ε` (including
   `A → α B`, where `β` is empty), add everything in `FOLLOW(A)` to
   `FOLLOW(B)`. (If nothing or only ε follows `B`, then whatever follows
   `A` also follows `B`.)

### Pseudocode (fixpoint)

```text
for every non-terminal A:  FOLLOW(A) := ∅
add $ to FOLLOW(S)

repeat
    for each production A → X₁ X₂ … Xₖ:
        for i = 1 .. k where Xᵢ is a non-terminal:
            let β = Xᵢ₊₁ … Xₖ                  # the tail after Xᵢ
            add FIRST(β) \ {ε} to FOLLOW(Xᵢ)
            if ε ∈ FIRST(β):                    # β nullable (or empty)
                add FOLLOW(A) to FOLLOW(Xᵢ)
until no FOLLOW set changed
```

Rule 3 is the one that propagates `$` outward: it fires across the
nullable tail and pushes `FOLLOW(A)` down into `FOLLOW(Xᵢ)`. Because it
reads `FOLLOW(A)` while still computing it, several passes are needed —
hence the `repeat … until no change` loop.

## Worked computation — the expression grammar

The augmented, numbered grammar:

```text
0:  E' → E
1:  E  → E + T
2:  E  → T
3:  T  → T * F
4:  T  → F
5:  F  → ( E )
6:  F  → id
```

Non-terminals are `E, T, F` (and `E'`). Terminals are `id + * ( )` and
the marker `$`. No production derives `ε`, so **nothing is nullable** —
which simplifies every accumulation (the inner loop never advances past
the first symbol).

### FIRST

Seed terminals with themselves, then iterate:

- `FIRST(F)`: from `F → ( E )` the body starts with the terminal `(`, so
  add `(`; from `F → id` add `id`. → `FIRST(F) = { (, id }`.
- `FIRST(T)`: from `T → T * F` the body starts with `T` (left
  recursion), contributing `FIRST(T)` to itself — no new info yet; from
  `T → F` add `FIRST(F) = { (, id }`. → `FIRST(T) = { (, id }`.
- `FIRST(E)`: from `E → E + T` the body starts with `E` (left recursion,
  no new info); from `E → T` add `FIRST(T) = { (, id }`.
  → `FIRST(E) = { (, id }`.

A second pass changes nothing — fixpoint. Final:

```text
FIRST(E) = FIRST(T) = FIRST(F) = { (, id }
```

The left-recursive productions (`E → E + T`, `T → T * F`) contribute the
non-terminal to its own FIRST set, which is why they add nothing new —
the real first symbols come from the non-recursive alternatives, which
all bottom out at `(` or `id`.

### FOLLOW

Seed `FOLLOW(E) = { $ }` (E is the start symbol). Then apply the rules
production by production:

- `E' → E`: `E` is at the tail, so add `FOLLOW(E')` — which is just `$`.
  `FOLLOW(E) ⊇ { $ }`. ✓ (already seeded)
- `E → E + T`:
  - `E` is followed by `β = + T`; `FIRST(+ T) = { + }`, so add `+` to
    `FOLLOW(E)`. → `FOLLOW(E) = { +, $ }`.
  - `T` is at the tail (`β` empty, nullable); add `FOLLOW(E)` to
    `FOLLOW(T)`.
- `E → T`: `T` is at the tail; add `FOLLOW(E)` to `FOLLOW(T)`.
- `T → T * F`:
  - `T` is followed by `β = * F`; `FIRST(* F) = { * }`, so add `*` to
    `FOLLOW(T)`.
  - `F` is at the tail; add `FOLLOW(T)` to `FOLLOW(F)`.
- `T → F`: `F` is at the tail; add `FOLLOW(T)` to `FOLLOW(F)`.
- `F → ( E )`: `E` is followed by `β = )`; `FIRST()) = { ) }`, so add `)`
  to `FOLLOW(E)`. → `FOLLOW(E) = { +, ), $ }`.
- `F → id`: no non-terminal in the body, nothing to do.

Now propagate to a fixpoint. With `FOLLOW(E) = { +, ), $ }` stable:

- `FOLLOW(T)` collects `FOLLOW(E) = { +, ), $ }` (from `E → E + T` and
  `E → T`) plus its own `*` (from `T → T * F`).
  → `FOLLOW(T) = { +, *, ), $ }`.
- `FOLLOW(F)` collects `FOLLOW(T) = { +, *, ), $ }` (from `T → T * F` and
  `T → F`). → `FOLLOW(F) = { +, *, ), $ }`.

One more pass changes nothing. Final:

```text
FOLLOW(E) = { +, ), $ }
FOLLOW(T) = { +, *, ), $ }
FOLLOW(F) = { +, *, ), $ }
```

Read `FOLLOW(E) = { +, ), $ }` concretely: an `E` is only ever followed
by a `+` (from `E → E + T`), a `)` (from `F → ( E )`), or end-of-input.
So a reduction *to* `E` is only sensible when the next token is one of
those three — which is precisely how the SLR table avoids the
shift/reduce clash in state 2 (see [slr-table.md](slr-table.md)).

## Why it works — termination and correctness

Both functions are computed as **monotone** operations over a **finite**
domain. Every rule only ever *adds* terminals (and ε) to a set; it never
removes. The universe of terminals is finite (`{ id, +, *, (, ), $ }`
plus ε), so each `FIRST`/`FOLLOW` set can grow only finitely many times.
A pass that adds nothing is the fixpoint, and it is reached after a
bounded number of passes. That is the same least-fixpoint argument that
underlies CLOSURE and the canonical collection
([lr0-automaton.md](lr0-automaton.md)) and the subset construction
(pages [05](../05-epsilon-nfa.md)/[06](../06-equivalences.md)).

Correctness is by induction on derivation length: `FIRST(X)` collects
exactly the terminals reachable as the first symbol of *some* derivation
from `X`, and `FOLLOW(A)` exactly those that can sit immediately right of
`A` in *some* sentential form.

### The nullable subtlety

The one place to be careful is the **nullable tail**. In `FIRST(α)` you
must keep accumulating *past* a symbol only while that symbol is
nullable, and add `ε` to the result only when the *whole* string is
nullable. In `FOLLOW`, rule 3 must fire whenever the tail `β` is nullable
(which includes the empty tail `A → α B`), propagating `FOLLOW(A)`
inward. Our expression grammar has no ε-productions, so nothing is
nullable and this subtlety never bites — but a grammar with `A → &`
(ε, [grammar-format.md](../../reference/grammar-format.md)) exercises it,
and getting it wrong silently drops lookaheads and manufactures phantom
conflicts.

## Up next

`FIRST`/`FOLLOW` are inputs to the table builder. The other algorithm
pages, and the page they all serve:

- [lr0-automaton.md](lr0-automaton.md) — LR(0) items: closure, GOTO, the
  canonical collection.
- [slr-table.md](slr-table.md) — SLR table construction; consumes
  `FOLLOW` to place reduce actions.
- [lr-parsing.md](lr-parsing.md) — the LR parsing driver.
- [../10-slr-parsing.md](../10-slr-parsing.md) — the end-to-end SLR walkthrough.
