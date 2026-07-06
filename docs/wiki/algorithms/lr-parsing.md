# Algorithm — The LR parsing driver (Aho algorithm 4.44 / fig 4.36)

The driver is the runtime half of the SLR parser, and it is the part
that *never changes*: it is completely **grammar-independent**. Hand it
any `ACTION`/`GOTO` table ([slr-table.md](slr-table.md)) and a token
stream ending in `$`, and the same tiny loop either accepts the input,
reports a syntax error, or — when accepting — emits the sequence of
reductions, which read in reverse is a **rightmost derivation** of the
input.

It walks a **stack of states** (with the matched grammar symbols
interleaved for readability) against the input. The state on top of the
stack plus the current input terminal index the `ACTION` table, and that
single lookup decides every step.

> Reference: Aho, Lam, Sethi, Ullman — Dragon Book, §4.6.3 (algorithm
> 4.44, fig 4.36). Framework's implementation-side notes:
> [`docs/architecture/parser.md`](../../architecture/parser.md).

## Cheat sheet

| Term            | Meaning                                                                          |
| --------------- | -------------------------------------------------------------------------------- |
| Stack           | A stack of **states** (symbols shown interleaved); top state drives each lookup. |
| `a`             | The current input terminal (the token list ends with the synthetic `$`).         |
| shift `t`       | Push symbol `a` then state `t`; advance the input.                               |
| reduce `A → β`  | Pop `2·|β|` entries; with `s'` now on top push `A` then `GOTO[s', A]`; emit `A → β`. |
| accept          | Stop — input is in the language.                                                  |
| error           | Empty `ACTION` cell — syntax error at `a`.                                        |
| Output          | The emitted reductions; reversed = a rightmost derivation.                       |

## The driver (fig 4.36 style)

```text
parse(ACTION, GOTO):
    push state 0 onto the stack
    a := first input terminal            # token list, ending in $
    loop:
        s := state on top of the stack
        case ACTION[s, a] of

          shift t:
              push a, then push state t
              a := next input terminal

          reduce (A → β):
              pop 2·|β| symbols off the stack      # one (symbol, state) pair per body symbol
              s' := state now on top
              push A, then push state GOTO[s', A]
              emit "A → β"                          # this is the parse output

          accept:
              return success                        # input ∈ L(G)

          otherwise:                                # empty cell
              report syntax error at a              # name the terminal / its position
              return failure
```

Three things to notice:

- The stack carries **states**; the grammar symbols shown interleaved
  are bookkeeping for humans. The states are what matter — `GOTO[s', A]`
  after a reduce is what threads the next state on.
- A reduce pops `2·|β|` entries because each body symbol contributed a
  `(symbol, state)` pair when it was shifted or GOTO'd on. An ε-body
  (`|β| = 0`) pops nothing and just pushes `A` and its GOTO.
- Reduce **emits** the production but does **not** consume input; only
  shift advances `a`. So a single input terminal can trigger a run of
  reductions before the next shift.

### Error reporting

The `otherwise` arm is reached whenever `ACTION[s, a]` is blank. A useful
implementation names the **offending terminal and its position** (and,
ideally, the set of terminals that *would* have been accepted in state
`s` — exactly the non-empty columns of that row). "Syntax error at `*`"
is far more actionable than a bare failure.

## Worked trace — accepting `id * id`

Input `id * id $`. The stack shows symbols interleaved with states; the
state on top is what drives each lookup.

```text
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

The reductions emitted, in order, are `r6, r4, r6, r3, r2`. **Reversed**
(`r2, r3, r6, r4, r6`) they trace a rightmost derivation:
`E ⇒ T ⇒ T*F ⇒ T*id ⇒ F*id ⇒ id*id`. This is the bottom-up promise from
page [09](../09-bottom-up-parsing.md) made concrete — see the
[expr.tokens](../../../data/expr.tokens) fixture.

## Worked trace — rejecting `id + * id`

Input `id + * id $`:

```text
 Stack          Input          ACTION
 0              id + * id $     s5
 0 id 5         + * id $        r6  F → id
 0 F 3          + * id $        r4  T → F
 0 T 2          + * id $        r2  E → T
 0 E 1          + * id $        s6
 0 E 1 + 6      * id $          ACTION[6, *] = error   ← reject
```

State 6 expects an *operand* (`id` or `(`) after the `+`; row 6 of the
table has entries only under `id` (s5) and `(` (s4), and nothing under
`*`. The driver hits the empty cell, stops, and reports a syntax error
at `*`. This is the [expr-bad.tokens](../../../data/expr-bad.tokens)
fixture.

## Why the output is a rightmost derivation in reverse

An LR parser is a **shift-reduce** parser, and each reduce replaces a
*handle* — the body `β` sitting on top of the stack — with its head `A`.
Reading the parse forward, every reduce undoes the *last* step of a
rightmost derivation (the handle is always the leftmost complete body in
the *current* right-sentential form, which corresponds to the rightmost
non-terminal expanded *last*). So the reductions, taken in the order
emitted and then **reversed**, replay the rightmost derivation from the
start symbol down to the input — which is exactly what the `id * id`
trace above shows: emit `r6 r4 r6 r3 r2`, reverse to
`E ⇒ T ⇒ T*F ⇒ T*id ⇒ F*id ⇒ id*id`. The driver thus produces a parse
*for free* as a side effect of recognising the string.

## Up next

The driver is the runtime; the other pages build the table it walks.

- [first-follow.md](first-follow.md) — FIRST & FOLLOW, the lookahead
  sets behind the reduce columns.
- [lr0-automaton.md](lr0-automaton.md) — the item sets and GOTO that
  become the states this stack tracks.
- [slr-table.md](slr-table.md) — the ACTION/GOTO table this driver
  consumes.
- [../10-slr-parsing.md](../10-slr-parsing.md) — the end-to-end SLR walkthrough.
