# 10 — SLR parsing

This is the page the assignment's part 2 is built on. We have grammars (page
[08](08-context-free-grammars.md)) and the bottom-up, shift-reduce mechanism
(page [09](09-bottom-up-parsing.md)). Now we build the actual machine: the
**LR(0) automaton** of item sets, the **First/Follow** sets, and the **SLR
parse table** that drives a stack-based parser. Everything is worked end to
end on the expression grammar.

The five algorithms the assignment names map onto this page exactly:

| Assignment item                  | Section here                          | Algorithm page                                       |
| -------------------------------- | ------------------------------------- | ---------------------------------------------------- |
| (a) First & Follow (§4.4.2)      | [First & Follow](#first-and-follow)   | [algorithms/first-follow.md](algorithms/first-follow.md) |
| (b) Closure (fig 4.32)           | [Closure & GOTO](#closure-and-goto)   | [algorithms/lr0-automaton.md](algorithms/lr0-automaton.md) |
| (c) Canonical collection (4.33)  | [The LR(0) automaton](#the-lr0-automaton) | [algorithms/lr0-automaton.md](algorithms/lr0-automaton.md) |
| (e) SLR table (alg 4.38)         | [Building the SLR table](#building-the-slr-table) | [algorithms/slr-table.md](algorithms/slr-table.md) |
| (d) LR parsing (alg 4.44)        | [Driving the parser](#driving-the-parser) | [algorithms/lr-parsing.md](algorithms/lr-parsing.md) |

## Cheat sheet

| Term                | Meaning                                                                                  |
| ------------------- | ---------------------------------------------------------------------------------------- |
| Augmented grammar   | `G` plus a fresh start `S' → S`, so accept = "reduce by `S' → S`".                        |
| LR(0) item          | A production with a dot: `A → α • β`. Dot = how much is on the stack.                     |
| Kernel item         | `S' → •S` plus any item whose dot is **not** at the left end.                             |
| CLOSURE(I)          | Add `B → •γ` for every `A → α•Bβ ∈ I`, transitively. "Which productions could start here." |
| GOTO(I, X)          | The state reached from `I` after the symbol `X`. Drives both the automaton and GOTO table. |
| Canonical collection | The set of all reachable item sets `{I₀, …, Iₙ}` — the LR(0) automaton's states.        |
| FIRST(α)            | The terminals that can begin a string derived from `α` (plus ε if `α ⇒* ε`).             |
| FOLLOW(A)           | The terminals that can appear immediately to the right of `A` in some sentential form.    |
| ACTION / GOTO table | shift/reduce/accept on terminals; state transitions on non-terminals.                     |

## Augment the grammar

Before anything, add a fresh start symbol. For

```
E → E + T | T
T → T * F | F
F → ( E ) | id
```

the augmented grammar is the same plus `E' → E`. Number the productions —
the table's `reduce` entries refer to them:

```
0:  E' → E         (accept rule; never an ordinary reduce)
1:  E  → E + T
2:  E  → T
3:  T  → T * F
4:  T  → F
5:  F  → ( E )
6:  F  → id
```

Why augment? It gives a **single** production whose reduction means "the
whole input is a valid `E`." Reducing by `E' → E` with the input exhausted is
*accept*. Without the fresh symbol, accept and an ordinary `E`-reduction
would be indistinguishable.

## First and Follow

These two functions (assignment item **a**, Aho §4.4.2) are what upgrades the
raw LR(0) automaton to SLR: they decide, for a completed item `A → β •`, on
*which* lookahead terminals the reduction is legal.

**FIRST(α)** = the set of terminals that can begin a string derived from `α`
(include ε if `α` can derive ε). **FOLLOW(A)** = the set of terminals that
can immediately follow `A` in some sentential form (include `$`, the
end-marker, if `A` can be the rightmost symbol). Full rules and a worked
fixpoint computation are in
[algorithms/first-follow.md](algorithms/first-follow.md). For our grammar:

```
FIRST(E) = FIRST(T) = FIRST(F) = { (, id }

FOLLOW(E) = { +, ), $ }
FOLLOW(T) = { +, *, ), $ }
FOLLOW(F) = { +, *, ), $ }
```

Read FOLLOW(E) = `{ +, ), $ }` as: an `E` is only ever followed by a `+`
(from `E → E + T`), a `)` (from `F → ( E )`), or end-of-input. So a
reduction *to* `E` is only sensible when the next token is one of those.

## Closure and GOTO

An **item** `A → α • β` is a production with a dot recording how much of the
body is already on the stack. Two operations build the automaton from items.

### CLOSURE (assignment item b, fig 4.32)

If the dot sits just before a non-terminal `B` (`A → α • B β`), then we might
be about to start *any* production for `B`, so add `B → • γ` for every
`B → γ`. Repeat until nothing new appears (a fixpoint). Example:

```
CLOSURE({ E' → • E }) =
    E' → • E
    E  → • E + T        added because dot precedes E
    E  → • T
    T  → • T * F        added because dot precedes T
    T  → • F
    F  → • ( E )        added because dot precedes F
    F  → • id
```

### GOTO (the transition function)

`GOTO(I, X)` = take every item in `I` with the dot *before* `X`, advance the
dot past `X`, then take the closure. This is literally the DFA transition on
symbol `X`. Example:

```
GOTO(I₀, T) = CLOSURE({ E → T •,  T → T • * F }) = { E → T •,  T → T • * F }
```

(no new items — neither dot precedes a non-terminal). Both operations are
spelled out with pseudocode in
[algorithms/lr0-automaton.md](algorithms/lr0-automaton.md).

## The LR(0) automaton

The **canonical collection** (assignment item **c**, fig 4.33) is the set of
all item sets reachable from `I₀ = CLOSURE({S' → •S})` by GOTO — a worklist
fixpoint, exactly like subset construction (page
[05](05-epsilon-nfa.md)/[06](06-equivalences.md)) but over *items* instead of
NFA states. For our grammar it has **12 states**:

```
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

```
I0  --E-->I1  --T-->I2  --F-->I3  --(-->I4  --id-->I5
I1  --+-->I6
I2  --*-->I7
I4  --E-->I8  --T-->I2  --F-->I3  --(-->I4  --id-->I5
I6  --T-->I9  --F-->I3  --(-->I4  --id-->I5
I7  --F-->I10 --(-->I4  --id-->I5
I8  --+-->I6  --)-->I11
I9  --*-->I7
```

States with the dot at the far right (`I3, I5, I9, I10, I11`, and the special
`I1`) are where reductions happen. The rest are shift states.

## Building the SLR table

Algorithm 4.38 (assignment item **e**) fills two tables, ACTION and GOTO,
from the canonical collection and the FOLLOW sets. For each state `Iᵢ`:

1. **Shift.** If `A → α • a β ∈ Iᵢ` with `a` a *terminal* and
   `GOTO(Iᵢ, a) = Iⱼ`, set `ACTION[i, a] = shift j`.
2. **Reduce.** If `A → α • ∈ Iᵢ` (complete item, `A ≠ S'`), set
   `ACTION[i, a] = reduce (A → α)` **for every `a ∈ FOLLOW(A)`**. ← the SLR
   refinement: only on Follow, not every column.
3. **Accept.** If `S' → S • ∈ Iᵢ`, set `ACTION[i, $] = accept`.
4. **GOTO.** If `GOTO(Iᵢ, A) = Iⱼ` for a *non-terminal* `A`, set
   `GOTO[i, A] = j`.
5. Every undefined entry is **error**.

If any cell would get two different actions, the grammar is **not SLR(1)** —
that is a shift/reduce or reduce/reduce **conflict** (see below). Our grammar
has none. The resulting table (`s` = shift, `r` = reduce by that production
number, `acc` = accept; blank = error):

```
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

Look at **state 2**: it holds `E → T •` (complete) and `T → T • * F` (dot
before `*`). On `*` it *shifts* (s7); on `+`, `)`, `$` — the FOLLOW(E) set —
it *reduces* by `E → T` (r2). The LR(0) automaton alone could not make that
call (it would reduce on *every* input and conflict with the shift); FOLLOW
is exactly what resolves it. That is SLR in one cell.

## Driving the parser

Algorithm 4.44 (assignment item **d**) is a tiny, grammar-independent loop
over a **stack of states** and the input (ending in `$`). Let `s` be the
state on top of the stack and `a` the current input terminal:

- `ACTION[s, a] = shift t` → push `a` then state `t`; advance input.
- `ACTION[s, a] = reduce A → β` → pop `2·|β|` items (a symbol+state pair per
  body symbol); with `s'` now on top, push `A` then `GOTO[s', A]`. Emit the
  production (this is the parse output).
- `ACTION[s, a] = accept` → done, input is in the language.
- otherwise → **syntax error** at `a`.

The pseudocode and error handling are in
[algorithms/lr-parsing.md](algorithms/lr-parsing.md).

### Worked trace — accepting `id * id`

Input `id * id $`. The stack shows symbols interleaved with states; the state
on top is what drives each lookup.

```
 Stack                  Input        ACTION            Output (reduction)
 0                      id * id $    s5
 0 id 5                 * id $       r6  F → id         F → id
 0 F 3                  * id $       r4  T → F          T → F
 0 T 2                  * id $       s7
 0 T 2 * 7              id $         s5
 0 T 2 * 7 id 5         $            r6  F → id         F → id
 0 T 2 * 7 F 10         $            r3  T → T * F      T → T * F
 0 T 2                  $            r2  E → T          E → T
 0 E 1                  $            acc               accept
```

The reductions emitted, **reversed**, are the rightmost derivation:
`E ⇒ T ⇒ T*F ⇒ T*id ⇒ F*id ⇒ id*id`. Reverse of the emit order — that is
the bottom-up promise from page [09](09-bottom-up-parsing.md) made concrete.

### Worked trace — rejecting `id + * id`

Input `id + * id $`:

```
 Stack          Input          ACTION
 0              id + * id $     s5
 0 id 5         + * id $        r6  F → id
 0 F 3          + * id $        r4  T → F
 0 T 2          + * id $        r2  E → T
 0 E 1          + * id $        s6
 0 E 1 + 6      * id $          ACTION[6, *] = error   ← reject
```

State 6 expects an operand (`id` or `(`) after the `+`; it has no entry for
`*`. The parser stops and reports a syntax error at `*`. This is the
[expr-bad.tokens](../../data/expr-bad.tokens) fixture.

## Conflicts: when a grammar is not SLR(1)

Two cells can collide during table construction:

- **shift/reduce conflict** — a state has both `A → α • a β` (wants to shift
  `a`) and `B → γ •` with `a ∈ FOLLOW(B)` (wants to reduce). The dangling-else
  grammar (page [08](08-context-free-grammars.md)) produces exactly this on
  `else`.
- **reduce/reduce conflict** — a state has two complete items `A → α •` and
  `B → β •` whose FOLLOW sets share a terminal.

SLR's recourse is to **rewrite the grammar** until the conflict disappears
(encode precedence in the grammar's shape, make `else` mandatory, etc.) or to
move to a stronger method (LALR/canonical LR, which carry per-item
lookahead). For this assignment, feeding the generator an SLR(1) grammar and
reporting conflicts clearly when one is not is the contract — see
[grammar-format.md](../reference/grammar-format.md).

## How the framework implements it

The theory above maps to the codebase's part-2 pipeline as described in
[`docs/architecture/parser.md`](../architecture/parser.md):

```
grammar.txt ─▶ parse ─▶ First/Follow ─▶ LR(0) items ─▶ SLR table ─▶ parse-table file
                                                                         │
                                          tokens ──▶ LR driver ──▶ accept / reductions / error
```

The split mirrors part 1: a **design interface** that compiles a grammar into
a serializable parse table, and an **execution interface** that runs the
table over a token stream. The symbol-table change (`<for, PR>` /
`<id, n>`) lives at the lexer↔parser boundary — see
[grammar-format.md](../reference/grammar-format.md) and
[parser.md](../architecture/parser.md).

## Up next — the algorithm pages

Each step has a dedicated page with pseudocode, a hand-run example, and
correctness notes:

1. [algorithms/first-follow.md](algorithms/first-follow.md) — First & Follow.
2. [algorithms/lr0-automaton.md](algorithms/lr0-automaton.md) — closure, GOTO,
   canonical collection.
3. [algorithms/slr-table.md](algorithms/slr-table.md) — SLR table construction.
4. [algorithms/lr-parsing.md](algorithms/lr-parsing.md) — the LR parsing
   driver.
