# Algorithm — LR(0) items: closure, GOTO, canonical collection (Aho fig 4.32 & 4.33)

The LR(0) automaton is the skeleton every LR parser walks. Its states
are **sets of items**, and it is built by exactly the same
worklist/fixpoint shape as the subset construction
([subset-construction.md](subset-construction.md), pages
[05](../05-epsilon-nfa.md)/[06](../06-equivalences.md)) — only here the
"states" are sets of *items* rather than sets of NFA states, and the
transition is `GOTO` rather than `ε-closure ∘ move`.

An **LR(0) item** is a production with a dot somewhere in its body:
`A → α • β`. The dot records *how much of the body is already on the
parse stack*. `A → •αβ` means "we might be about to recognise an `A`";
`A → αβ•` (dot at the far right) means "we have a complete `A` on the
stack and can reduce."

> Reference: Aho, Lam, Sethi, Ullman — Dragon Book, §4.6.2 (fig 4.32,
> 4.33). Framework's implementation-side notes:
> [`docs/architecture/parser.md`](../../architecture/parser.md).

## Cheat sheet

| Term                 | Meaning                                                                           |
| -------------------- | --------------------------------------------------------------------------------- |
| LR(0) item           | A production with a dot: `A → α • β`.                                              |
| Kernel item          | `S' → •S`, plus every item whose dot is **not** at the left end.                  |
| Closure item         | An item `B → •γ` added by CLOSURE because the dot precedes a non-terminal.         |
| CLOSURE(I)           | Add `B → •γ` for every `A → α•Bβ ∈ I` and every `B → γ`, transitively.            |
| GOTO(I, X)           | State reached from `I` after symbol `X`: advance the dot past every `X`, re-close. |
| Canonical collection | All item sets reachable from `I₀ = CLOSURE({S'→•S})` by GOTO. The automaton's states. |

The augmented, numbered grammar (the dot rides on these productions):

```text
0:  E' → E
1:  E  → E + T
2:  E  → T
3:  T  → T * F
4:  T  → F
5:  F  → ( E )
6:  F  → id
```

## CLOSURE (fig 4.32)

If the dot sits just before a non-terminal `B` (`A → α • B β`), then
recognising the rest of this item could start with *any* production of
`B`, so every `B → γ` enters the set with the dot at its left end:
`B → •γ`. Repeat until nothing new appears — a fixpoint.

```text
CLOSURE(I):
    repeat
        for each item A → α • B β in I:
            for each production B → γ:
                if B → •γ ∉ I:
                    add B → •γ to I
    until no item was added to I
    return I
```

The items present *before* closure are the **kernel**; the ones closure
adds (all of the form `B → •γ`) are **closure items**. The distinction
matters for storage (you only need to remember kernels — closure is
re-derivable) and is exactly the kernel/closure split from the cheat
sheet in [../10-slr-parsing.md](../10-slr-parsing.md).

## GOTO (the transition function)

`GOTO(I, X)` is the DFA transition on a grammar symbol `X` (terminal or
non-terminal). Take every item with the dot just before `X`, slide the
dot past `X`, then close the result.

```text
GOTO(I, X):
    J := ∅
    for each item A → α • X β in I:
        add A → α X • β to J         # advance the dot past X
    return CLOSURE(J)
```

`GOTO` on a *terminal* drives shifts and the ACTION table; `GOTO` on a
*non-terminal* drives the GOTO table. Both come from the same function.

## Canonical collection (fig 4.33)

The set of all reachable item sets — the automaton's states — is grown
by a worklist fixpoint from the start state `I₀ = CLOSURE({S' → •S})`:

```text
canonical_collection(G'):
    C := { CLOSURE({ S' → •S }) }
    repeat
        for each item set I in C:
            for each grammar symbol X:
                J := GOTO(I, X)
                if J ≠ ∅ and J ∉ C:
                    add J to C
    until no item set was added to C
    return C
```

Two item sets are the **same state** iff they contain the same items —
so re-deriving an existing set (e.g. several states GOTO into `I2` on
`T`) merges rather than duplicates. This is the identity-by-contents
rule that the subset construction uses for sets of NFA states.

## Hand-building the automaton

### `I₀ = CLOSURE({ E' → •E })`

Start with the kernel `E' → •E`. The dot precedes `E`, a non-terminal,
so add every `E → •γ`. That introduces dots before `E` (again — already
covered) and before `T`, so add every `T → •γ`; those introduce a dot
before `F`, so add every `F → •γ`. Tracing each addition:

```text
CLOSURE({ E' → •E }) =
    E' → • E                    kernel
    E  → • E + T                added: dot precedes E
    E  → • T                    added: dot precedes E
    T  → • T * F                added: dot precedes T
    T  → • F                    added: dot precedes T
    F  → • ( E )                added: dot precedes F
    F  → • id                   added: dot precedes F
```

No further dots precede an unexpanded non-terminal, so this is the
fixpoint. Call it `I0`.

### `GOTO(I₀, T) = I₂`

Items in `I0` with the dot before `T`: `E → •T` and `T → •T * F`.
Advance the dot past `T`:

```text
J = { E → T •,  T → T • * F }
GOTO(I0, T) = CLOSURE(J) = { E → T •,  T → T • * F }   = I2
```

Closure adds nothing (the remaining dot in `T → T • * F` precedes the
terminal `*`). This is `I2`.

### `GOTO(I₀, '(') = I₄`

Items in `I0` with the dot before `(`: just `F → •( E )`. Advance:

```text
J = { F → ( • E ) }
```

Now the dot precedes `E`, so closure re-introduces the whole `E`/`T`/`F`
cascade:

```text
GOTO(I0, '(') = CLOSURE(J) =
    F → ( • E )
    E → • E + T
    E → • T
    T → • T * F
    T → • F
    F → • ( E )
    F → • id                                          = I4
```

That is `I4`. Note `I4` reuses the same closure body as `I0` but with a
different kernel — which is why GOTO from `I4` on `T`, `F`, `(`, `id`
lands back in `I2`, `I3`, `I4`, `I5`.

## The full canonical collection — 12 states

Continuing the worklist to a fixpoint yields **12 states** `I0..I11`:

```text
I0:  E'→•E  E→•E+T  E→•T  T→•T*F  T→•F  F→•(E)  F→•id
I1:  E'→E•  E→E•+T                                  (goto from I0 on E)
I2:  E→T•   T→T•*F                                  (on T)
I3:  T→F•                                           (on F)
I4:  F→(•E) E→•E+T  E→•T  T→•T*F  T→•F  F→•(E) F→•id (on `(`)
I5:  F→id•                                          (on id)
I6:  E→E+•T T→•T*F  T→•F  F→•(E)  F→•id              (from I1 on `+`)
I7:  T→T*•F F→•(E)  F→•id                            (from I2 on `*`)
I8:  F→(E•) E→E•+T                                  (from I4 on E)
I9:  E→E+T• T→T•*F                                  (from I6 on T)
I10: T→T*F•                                          (from I7 on F)
I11: F→(E)•                                          (from I8 on `)`)
```

The GOTO transitions among them:

```text
I0  --E-->I1  --T-->I2  --F-->I3  --(-->I4  --id-->I5
I1  --+-->I6
I2  --*-->I7
I4  --E-->I8  --T-->I2  --F-->I3  --(-->I4  --id-->I5
I6  --T-->I9  --F-->I3  --(-->I4  --id-->I5
I7  --F-->I10 --(-->I4  --id-->I5
I8  --+-->I6  --)-->I11
I9  --*-->I7
```

States with the dot at the far right (`I3, I5, I9, I10, I11`, and the
special `I1` whose `E' → E •` means accept) are where **reductions**
happen; the rest are shift states. *Which* lookaheads make each
reduction legal is decided by `FOLLOW`
([first-follow.md](first-follow.md)) when the table is built
([slr-table.md](slr-table.md)).

## Why it works — termination

There are finitely many productions and each has finitely many dot
positions, so there are **finitely many distinct items**. A state is a
set of items, so there are at most `2^(#items)` possible states — a
finite ceiling. CLOSURE only ever adds items (monotone over a finite
domain ⇒ it stops), and the canonical-collection loop only ever adds
*new* item sets, identifying any set it has seen before by contents.
Both loops therefore reach a fixpoint after a bounded number of steps.
Same argument, same shape as subset construction — just over items.

## Up next

The automaton is the skeleton; the next page hangs actions on it.

- [first-follow.md](first-follow.md) — FIRST & FOLLOW, the lookahead
  sets that gate reductions.
- [slr-table.md](slr-table.md) — turning these item sets + FOLLOW into
  the ACTION/GOTO table.
- [lr-parsing.md](lr-parsing.md) — the LR parsing driver.
- [../10-slr-parsing.md](../10-slr-parsing.md) — the end-to-end SLR walkthrough.
