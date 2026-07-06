# Algorithm — Subset construction (NFA → DFA)

Subset construction (a.k.a. **powerset construction**) is the canonical
way to convert an NFA — with or without ε-transitions — into an
equivalent DFA. The new DFA's states are _sets of NFA states_: each
DFA state represents the set of NFA states the input could be in given
the prefix consumed so far.

In this framework, subset construction runs at _Stage 5_ of the
generator pipeline: after the per-pattern DFAs have been combined
(Stage 4) into one ε-NFA, this stage flattens that ε-NFA back into a
single deterministic recogniser. It is also used in the cross-validation
reference path (Thompson + subset).

> Reference: Aho, Lam, Sethi, Ullman — Dragon Book, §3.7.1.
> Framework's implementation-side notes:
> [`docs/architecture/algorithms/determinization.md`](../../architecture/algorithms/determinization.md).

## Cheat sheet

| Input  | An ε-NFA `N = (Q, Σ, δ, q0, F)`.                                       |
| ------ | ---------------------------------------------------------------------- | --- | ------------------- | --- | --------------------------- | --- | --- | --- | ---------------------------- |
| Output | A DFA `D` with `L(D) = L(N)`, where each DFA state is a subset of `Q`. |
| Time   | `O(                                                                    | Σ   | · 2^{               | Q   | })`worst case; typically`O( | Σ   | ·   | Q   | ^2)` for regex-derived NFAs. |
| Memory | One DFA state per _reachable_ subset. Worst case `2^{                  | Q   | }`; practically `O( | Q   | )`.                         |

The construction needs three helper operations:

| Helper         | Definition                                                             |
| -------------- | ---------------------------------------------------------------------- |
| `ε-closure(s)` | All states reachable from `s` by ε-transitions, including `s`.         |
| `ε-closure(T)` | `⋃_{s ∈ T} ε-closure(s)`. Lift to a set of states.                     |
| `move(T, a)`   | All states reachable from any state in `T` by a single `a`-transition. |

`ε-closure` is the only one specific to ε-NFAs. For ε-free NFAs, take
`ε-closure(s) = {s}`.

## The algorithm

```text
S = { ε-closure({q0}) }                  # the start state
mark S's only element as unmarked
queue := S

while queue is not empty:
    take T from queue
    for each input symbol a ∈ Σ:
        U = ε-closure( move(T, a) )
        if U is not empty:
            if U ∉ S:
                add U to S as unmarked
                push U to queue
            δ_D(T, a) = U

start state of D = ε-closure({q0})
final states of D = { T ∈ S : T ∩ F ≠ ∅ }
```

A few remarks:

- The two ε-closures matter. The _outer_ one (the start state) handles
  ε-transitions before we've read anything. The _inner_ one (inside the
  loop) handles ε-transitions after each symbol. Forgetting either
  breaks acceptance for inputs whose acceptance hinges on an ε-only
  path.
- `S` is built lazily — only states reachable from the start are
  enumerated. This is essential: building all `2^{|Q|}` subsets up
  front would be hopelessly expensive even for moderate `|Q|`.
- The DFA can be made **total** by adding a fresh sink state and
  routing missing transitions to it. The framework's Stage 5 always
  outputs a total DFA.

## Worked example: ε-NFA from `(a | b)*abb`

Suppose Thompson's construction produced the following ε-NFA for
`(a | b)* abb` (state numbers chosen for clarity; the real
construction may number them differently):

```text
States: 0..10
Start:  0
Final:  {10}

ε-edges:
  0 → 1, 0 → 7
  1 → 2, 1 → 4
  3 → 6
  5 → 6
  6 → 1, 6 → 7

a-edges: 2 → 3, 7 → 8
b-edges: 4 → 5, 8 → 9, 9 → 10
```

(Don't worry about whether this matches a specific Thompson trace; the
shape is right for `(a|b)*abb`.)

### Compute ε-closures (cached)

```text
ε-closure(0) = {0, 1, 2, 4, 7}   # 0 →ε 1, 1 →ε 2, 1 →ε 4, 0 →ε 7
ε-closure(1) = {1, 2, 4}
ε-closure(2) = {2}
ε-closure(3) = {3, 6, 1, 2, 4, 7} = {1, 2, 3, 4, 6, 7}
ε-closure(4) = {4}
ε-closure(5) = {5, 6, 1, 2, 4, 7} = {1, 2, 4, 5, 6, 7}
…
```

(In practice the implementation memoises these.)

### Determinize

Start with `T0 = ε-closure({0}) = {0, 1, 2, 4, 7}`.

For symbol `a`: states in `T0` with an `a`-edge are `2 → 3` and
`7 → 8`. So `move(T0, a) = {3, 8}`. Then
`ε-closure({3, 8}) = ε-closure(3) ∪ ε-closure(8) = {1, 2, 3, 4, 6, 7, 8}`.

Call this `T1`. `δ(T0, a) = T1`. Add `T1` to the queue.

For symbol `b`: states in `T0` with a `b`-edge are `4 → 5`. So
`move(T0, b) = {5}`. Then `ε-closure({5}) = {1, 2, 4, 5, 6, 7}`.

Call this `T2`. `δ(T0, b) = T2`. Add `T2`.

…and so on, until we reach a fixed point. The reachable subsets are:

```text
T0 = {0, 1, 2, 4, 7}                      ← start
T1 = {1, 2, 3, 4, 6, 7, 8}
T2 = {1, 2, 4, 5, 6, 7}
T3 = {1, 2, 4, 6, 7, 8, 9}
T4 = {1, 2, 4, 6, 7, 9, 10}               ← contains 10, hence final
```

Final transition table (after determinization):

```text
       a     b
T0:    T1    T2
T1:    T1    T3
T2:    T1    T2
T3:    T1    T4
T4:    T1    T2
```

`T4` is the unique final state. After minimization
([minimization.md](minimization.md)) `T0` and `T2` will collapse — they
are equivalent — leaving the 4-state DFA we expect for `(a|b)*abb`.

## Tie-breaking and pattern labels

In a _generic_ subset construction, NFA final states have no extra
labels; a DFA state is final iff its subset contains _any_ NFA final
state, and that's the end of the story.

In a **lex generator's** subset construction, each NFA final state
carries a `(pattern_name, declaration_index)` tag (added by the
ε-union stage; see [epsilon-union.md](epsilon-union.md)). When the
subset construction merges several NFA final states into one DFA state,
the algorithm picks the pattern with the **smallest declaration
index** as the DFA state's label:

```text
label(T) = the (name, idx) with smallest idx among
           { (name, idx) : s ∈ T ∧ s carries (name, idx) }
```

This is what implements the assignment's "first-declared pattern wins
ties" rule. The choice is made once, at construction time, so the
runtime never has to think about ambiguity.

If `T` contains no labelled state, it is non-final.

## Why subset construction works

The intuition is the **subset-as-state** reading of NFAs from
[04-finite-automata.md](../04-finite-automata.md): an NFA on an input
prefix `w` is "in some set of states", namely all states it could be in
after some sequence of choices for `w`. Two NFAs with the same set of
_reachable_ subsets behave identically on every input. Subset
construction explicitly makes that subset the new DFA state, and the
ε-closure handles the silent transitions between symbol reads.

Formally: by induction on `|w|`, after reading `w` the DFA is in state
`T` iff `T = { s ∈ Q_NFA : the NFA can reach s after reading w }`.
Since acceptance is "exists a final state in the reachable set", DFA
acceptance (does `T` contain a final NFA state?) coincides with NFA
acceptance.

So `L(D) = L(N)` by construction.

## Why the worst case is exponential

Every subset is a candidate DFA state. There are `2^{|Q|}` subsets, so
the DFA can have up to `2^{|Q|}` states. There exist NFAs (over fairly
artificial alphabets) where every subset is in fact reachable, so the
bound is tight.

In practice — for the regex-derived NFAs we feed it — the blow-up does
not happen. Most regex generate NFAs whose reachable subsets are
linear in the regex size. The framework relies on this empirically:
worst-case bounds are scary, average-case bounds are fine.

## Pitfalls

- **Forgetting the start ε-closure.** A common bug. The start DFA state
  must be `ε-closure({q0})`, not `{q0}`.
- **Forgetting ε-closure on `move`.** Another common bug. Every step
  must apply ε-closure after `move`.
- **Hashing sets without canonicalising.** When you key the worklist by
  the subset, two subsets with the same elements but different
  insertion orders must hash to the same bucket. Use a sorted /
  canonical representation.
- **Confusing "no transition" with "transition to ∅".** If `move(T, a)`
  is empty after ε-closure, the DFA simply has no `a`-edge from `T`
  (the implementation either omits it or adds a sink-state edge). Don't
  add `∅` as a real DFA state — it would be a state with no behaviour
  but takes up the index, and the lex driver would have to special-case
  it.

## Performance notes

- `ε-closure` is the dominant cost for regex-derived NFAs because most
  states have several ε-edges. The framework memoises `ε-closure(s)`
  per NFA state.
- `move(T, a)` is `O(|T|)` per call. With bitsets, it's a small number
  of `OR` operations.
- Subset states are stored as `BTreeSet<NfaStateId>` so equal sets hash
  the same way regardless of insertion order. Identity-tracking goes
  through a separate `HashMap<BTreeSet<…>, DfaStateId>`.

## Up next

The DFA produced by subset construction is correct but often has more
states than necessary. [minimization.md](minimization.md) collapses
equivalent states, producing the smallest DFA recognising the same
language.
