# 04 — Finite automata

A **finite automaton** is the simplest model of computation: a tiny
machine with a finite set of *states*, a single *current* state, and a
rule for moving from state to state when it reads a symbol. The machine
reads one input string left-to-right, possibly changing state on every
symbol, and at the end accepts or rejects the string based on which
state it ended in.

That's it. No tape it can write to, no counter, no stack — finite
memory only. Despite its simplicity, this model is exactly powerful
enough to recognise the regular languages, which is why it is the
computational engine of every lexer.

## Cheat sheet

A **deterministic finite automaton** (DFA) is a 5-tuple
`M = (Q, Σ, δ, q0, F)`:

| Symbol   | Name           | What it is                                                              |
| -------- | -------------- | ----------------------------------------------------------------------- |
| `Q`      | State set      | Finite, non-empty.                                                      |
| `Σ`      | Alphabet       | The input alphabet (same one we've been using).                         |
| `δ`      | Transition fn  | A function `Q × Σ → Q`. Given a state and a symbol, returns *one* state. |
| `q0 ∈ Q` | Start state    | Where the machine begins.                                               |
| `F ⊆ Q`  | Final states   | The accepting states.                                                   |

A **non-deterministic finite automaton** (NFA) is the same, except `δ`
is `Q × Σ → 2^Q` — it can return *a set of* possible next states for the
same input, including the empty set.

The key word in DFA is *deterministic*: from any state and symbol, the
next state is uniquely determined. From an NFA's state and symbol, there
may be zero, one, or several possible next states, all explored in
parallel.

## How a DFA processes a string

```text
δ̂(q, ε)    = q
δ̂(q, w·a)  = δ(δ̂(q, w), a)
```

`δ̂` ("delta-hat") is the *extended* transition function. It chases
through a whole string starting from `q`. The DFA **accepts** a string
`w` iff `δ̂(q0, w) ∈ F` — i.e. starting at the start state and reading
all of `w` lands you in some final state.

The **language of `M`** is `L(M) = { w ∈ Σ* : M accepts w }`.

A picture is easier to read. Here is a 4-state DFA that recognises
`(a|b)* abb`:

```text
        a            b
   ┌───────┐      ┌───────┐
   ▼       │      ▼       │
 ┌────┐ a ┌────┐ b ┌────┐ b ┌────┐
─▶│ q0 │──▶│ q1 │──▶│ q2 │──▶│ q3*│
 └────┘    └────┘    └────┘    └────┘
   │ b       a △       a △       a △
   └─────────┘ │       │ │       │ │
               └───────┘ └───────┘ │
                                   └─loops on a, b? No: q3 is final;
                                     reading more flips back to q0/q1.
```

(The above ASCII drawing is illustrative — the real DFA loops back to
intermediate states on extra characters; we'll work it out fully in the
Aho followpos page.)

The crucial point: starting at `q0`, after reading any string `w` you
land in *exactly one* state, and the question "does `w` belong to the
language?" is just "is that state final?".

## Worked DFA example, by hand

Let's design a DFA over `Σ = {a, b}` that accepts strings *with an even
number of `a`s*.

```text
States: q0 (even a's so far), q1 (odd a's so far).
Start:  q0.
Final:  {q0}.
δ(q0, a) = q1     δ(q0, b) = q0
δ(q1, a) = q0     δ(q1, b) = q1
```

Trace input `abba`:

```text
q0 -a→ q1 -b→ q1 -b→ q1 -a→ q0   (accept; q0 ∈ F)
```

Trace input `aab`:

```text
q0 -a→ q1 -a→ q0 -b→ q0          (accept)
```

Trace input `ab`:

```text
q0 -a→ q1 -b→ q1                 (reject; q1 ∉ F)
```

Two states, deterministic, totally linear in input length. That is the
shape every regular-language recogniser eventually reduces to.

## NFA — non-determinism

An NFA loosens the DFA by letting `δ(q, a)` return any subset of `Q`,
including `∅`. Acceptance is changed accordingly:

> The NFA **accepts** `w` iff *some* sequence of state choices, one per
> input symbol, ends in a final state.

You can read this two ways:

1. **Existential.** There exists a way to walk the machine to a final
   state. (Like a search problem.)
2. **Subset.** At each step, instead of being "in one state", the
   machine is "in a set of states" — every state it could possibly be in
   given the input so far. It accepts iff that set ever contains a final
   state when the input is exhausted.

The subset reading is the one that drives the *subset construction*
([algorithms/subset-construction.md](algorithms/subset-construction.md)),
which converts an NFA to a DFA by treating "set of NFA states" as a
single DFA state.

### Why bother with NFAs?

NFAs are *easier to construct* from a regex than DFAs. Thompson's
construction reads the regex syntax tree bottom-up and produces a small
NFA in one pass — every regex of size `n` becomes an NFA with at most
`2n` states. They are also easier to *combine*: gluing two NFAs together
(union, concatenation, closure) is a constant-time operation; the same
operations on DFAs require a full rebuild.

DFAs, on the other hand, are *easier to run*. A DFA on input `w` runs in
`O(|w|)` time with constant memory. An NFA needs to track a *set* of
current states, which is more bookkeeping per step.

So the standard pipeline is: build an NFA (cheap, conceptual), then
determinize (mechanical), then run (fast). Aho's followpos shortcuts
the first two steps and gives you the DFA directly — but the resulting
DFA is the same one, modulo state numbering and minimization.

## Total vs. partial DFAs

A DFA's transition function `δ` is supposed to be defined for every
`(state, symbol)` pair. A DFA is **total** when this is so. Some books
allow `δ` to be partial — undefined for some pairs — and have the
machine implicitly reject if it tries to take an undefined transition.

The two are interconvertible: to make a partial DFA total, add a single
**sink state** `q_sink ∉ F` and route every undefined transition to it.
`q_sink` loops to itself on every symbol, so once you fall in you can
never leave. The framework works with total DFAs throughout, because it
keeps invariants simple — every `δ(q, a)` is a real state, no special
cases.

## Reachability and trim

A state is **reachable** from `q0` if there is some string that brings
you to it. States that are unreachable from `q0` cannot affect
acceptance — they may as well not exist. **Trimming** a DFA means
removing all unreachable states. Most constructions produce trim DFAs
by accident; if any don't, a single BFS from `q0` cleans up.

A state is **co-reachable** if some final state is reachable from it.
Non-co-reachable states are "dead": once you enter, you can never reach
a final state. They are functionally equivalent to a sink. Minimization
([algorithms/minimization.md](algorithms/minimization.md)) collapses
all dead states into one.

## DFA equivalence and equivalent states

Two DFAs are **equivalent** when they recognise the same language:
`L(M1) = L(M2)`. Different machines can be equivalent — there are
infinitely many DFAs for any given regular language.

Among states *within a single DFA*, two states `p` and `q` are
**equivalent** iff for every string `w`,

```text
δ̂(p, w) ∈ F  ⇔  δ̂(q, w) ∈ F
```

i.e. `p` and `q` are indistinguishable by any future input. Minimization
quotients the DFA by this equivalence relation: one block per
equivalence class, all states in a block fused into one.

## How big can a DFA get?

| Source                       | DFA size                                      |
| ---------------------------- | --------------------------------------------- |
| NFA with `n` states          | up to `2^n` states (one per non-empty subset) |
| Regex of size `n` via Aho    | typically `O(n)`; worst case `2^n`            |
| After minimization           | the *minimum* over all equivalent DFAs        |

The exponential blow-up is real but rare in practice. For the patterns a
lexer cares about, both Aho's construction and subset construction
produce DFAs of size linear in the regex.

## Up next

We now have DFAs and NFAs. The next page introduces a small but pivotal
extension to NFAs: ε-transitions, which let the machine change state
*without consuming input*. They are the glue we need to compose smaller
NFAs into bigger ones. Continue with [05-epsilon-nfa.md](05-epsilon-nfa.md).
