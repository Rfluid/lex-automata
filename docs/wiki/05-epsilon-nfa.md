# 05 — ε-NFA

An **ε-NFA** is an NFA that may also have transitions labelled with `ε`
(the empty string). When the machine is in a state with an `ε`-edge, it
can move along that edge **without consuming any input symbol**. So
between any two real input characters, the machine may take any number
of `ε`-jumps.

This is a tiny extension of NFAs, but it's exactly what makes the
inductive constructions of automata from regex work cleanly. Once you
have ε-transitions, you can:

- Glue two automata in sequence (concatenation): add an ε-edge from
  every final state of the first to the start of the second.
- Glue two automata in parallel (union): add a fresh start state with
  ε-edges to both old start states.
- Implement Kleene closure: add ε-edges that loop back to the start and
  optionally skip the body.

That's the recipe behind Thompson's construction, and the framework's
ε-union stage uses the same trick to combine the per-pattern DFAs into a
single recogniser.

## Cheat sheet

An ε-NFA is a 5-tuple `M = (Q, Σ, δ, q0, F)` with

```text
δ : Q × (Σ ∪ {ε}) → 2^Q
```

The only change from an NFA is that `δ` now also accepts `ε` as a label.
Everything else — states, alphabet, start, finals — is the same.

## ε-closure

The central definition you need to be comfortable with is **ε-closure**.
For a single state `s`, `ε-closure(s)` is the set of every state
reachable from `s` *only* by ε-transitions, including `s` itself.

```text
ε-closure(s) = { s } ∪ { t : there is a path s →ε→ t1 →ε→ … →ε→ t through ε-edges }
```

For a set of states `T`, `ε-closure(T) = ⋃_{s ∈ T} ε-closure(s)`.

Computing it is a standard graph reachability — start at `s`, follow
ε-edges, collect every state you see. A small example:

```text
   ε       ε
 ┌───▶ q1 ───▶ q3
q0
 │ ε
 └───▶ q2
```

`ε-closure(q0) = {q0, q1, q2, q3}` — `q0` reaches `q1` and `q2` directly,
and from `q1` it reaches `q3`. None of those required reading any input.

## How an ε-NFA processes a string

Generalise the NFA's "set of current states" idea, applying ε-closure
at every step:

```text
S0 = ε-closure({q0})

at step i, after reading symbol a_i:
    S_i = ε-closure( ⋃_{s ∈ S_{i-1}} δ(s, a_i) )
```

i.e. take the current set, fire the symbol from every state, union the
results, then take the ε-closure of the whole thing — because after
arriving in any new state, the machine could ε-jump anywhere reachable
from it before the next symbol.

The ε-NFA **accepts** the input iff the final set `S_n` contains at
least one state of `F`.

## Why ε-NFAs do not add expressive power

It is a classical theorem that:

> Every ε-NFA is equivalent to some NFA without ε-transitions, which is
> equivalent to some DFA.

So ε-NFAs recognise exactly the regular languages — same as NFAs and
DFAs. The proof is constructive: the **subset construction** (in
[algorithms/subset-construction.md](algorithms/subset-construction.md))
converts an ε-NFA directly to a DFA by treating each "set of NFA
states, including ε-closure" as a single DFA state.

The take-away: ε-transitions are a *convenience for construction*. They
don't let the machine recognise more languages, but they make it
straightforward to build the machine compositionally from a regex.

## Why ε-edges help with composition

Building an ε-NFA from a regex `r` is by structural induction on `r`.
Suppose we have already built ε-NFAs `M1`, `M2` for the sub-regexes
`r1`, `r2`, each with one start state and one final state. Then:

### Concatenation `r1 r2`

```text
        M1                  M2
   ┌──────────┐         ┌──────────┐
─▶ │ q0   q1 │  ─ε─▶   │ q0'   q1'│ ─▶ accept
   └──────────┘         └──────────┘
```

Add a single ε-edge from `M1`'s final state to `M2`'s start state. The
new machine accepts `w1 w2` iff `M1` accepts `w1` and `M2` accepts `w2`.

### Alternation `r1 | r2`

```text
                 ┌── ε ─▶ M1 ─ε─┐
   new start ─▶ ─┤              ├─▶ new final
                 └── ε ─▶ M2 ─ε─┘
```

Add a fresh start state with ε-edges to both `M1`'s and `M2`'s start
states, and a fresh final state with ε-edges from both old finals. The
new machine accepts a string iff *either* sub-machine accepts it.

### Kleene closure `r*`

```text
              ┌──────── ε (loop) ──────┐
              │                        │
   new start ─┴─▶ ε ─▶ M ─ε─▶ new final
              │                        ▲
              └────────── ε ───────────┘   (skip — accept ε)
```

Add fresh start and final states. ε-edge from new start to old start
(enter the body). ε-edge from old final back to old start (loop). ε-edge
from new start directly to new final (zero copies — accept `ε`).
ε-edge from old final to new final.

Each operator on regex maps to a constant-size graft on ε-NFAs. That's
the structural recursion at the heart of [Thompson's
construction](algorithms/thompson.md).

## Where this codebase uses ε-NFAs

The framework actually keeps two paths from regex to DFA:

1. The **default path** is **Aho's followpos construction**, which goes
   regex → DFA directly, no NFA in between. That's what the assignment
   asks for.
2. The **reference path**, kept under `tests/reference.rs` for
   cross-validation, is **Thompson's construction → subset construction**,
   which takes regex → ε-NFA → DFA.

Both paths produce a DFA that recognises the same language, modulo
state numbering. If they ever disagree on a regex, that is a bug.

But there is one stage where ε-transitions are unavoidable in the
default path too: the **ε-union** stage of the lex generator. After
each per-pattern regex has been turned into a minimized DFA, the
generator combines them into a single recogniser by:

```text
(start)          ┌── ε ─▶ DFA1
   q0       ─────┤
                 ├── ε ─▶ DFA2
                 ├── ε ─▶ DFA3
                 └── ε ─▶ …
```

The ε-edges from `q0` say "the lexer might be matching any of these
patterns; try them all in parallel". The result is an ε-NFA with all of
each DFA's transitions plus the ε-fan-out from `q0`. Subset construction
then determinizes the whole thing into the lex table.

So the lifecycle of ε-transitions in this codebase:

```text
regex ─Aho─▶ DFA ─minimize─▶ MinDFA ─┐
                                     ├─union with ε─▶ ε-NFA ─subset─▶ DFA → lex table
regex ─Aho─▶ DFA ─minimize─▶ MinDFA ─┘
```

ε-transitions exist for one stage, just long enough to glue the per-pattern
DFAs together and remember which final state belongs to which pattern.

## Subtleties

### Spurious ε-cycles

If a sub-regex like `(ε)*` is built naively, you can end up with an
ε-cycle in the NFA. ε-closure handles this fine (it's just graph
reachability — visit each state once), but a hand-written algorithm can
loop forever if it doesn't keep a visited set.

### ε-closure must be applied *both* before stepping and after stepping

Strictly speaking the recurrence in the cheat sheet only applies it
after stepping; the *initial* set is `ε-closure({q0})`, which applies it
*before* stepping. Forgetting either breaks acceptance for inputs that
end with an ε-only path to a final state.

The pattern subset construction codes always look like:

```text
let start_state = ε-closure({q0_NFA});
for each symbol a:
    next = ε-closure(move(current, a));
```

Two ε-closures, one outside the loop, one inside.

### Final-state labelling survives

When the ε-union step glues several DFAs together, the final states of
the originals stay final in the glued ε-NFA, **with their pattern label
attached**. After subset construction a determinized state may contain
final states from several originals; the lex generator picks the
earliest declared one. We discuss this in
[07-lexical-analysis.md](07-lexical-analysis.md) and
[algorithms/epsilon-union.md](algorithms/epsilon-union.md).

## Up next

You now have all three machine variants — DFA, NFA, ε-NFA — and the
ε-closure operation. The next page proves that they are interchangeable
with regex: anything one of them can describe, the others can too. That
proof is non-trivial but constructive, and the constructions are exactly
what we use to build the lexer. Continue with
[06-equivalences.md](06-equivalences.md).
