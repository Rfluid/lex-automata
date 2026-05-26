# Algorithm — DFA minimization (partition refinement)

For every regular language there is a _unique_ minimum DFA (up to
state renaming). DFA minimization computes it.

The framework runs minimization at _Stage 3_ of the pipeline: each
per-pattern DFA is shrunk before being unioned with the others. This
keeps the union small and, in turn, keeps subset construction tractable.

> Reference: Aho, Lam, Sethi, Ullman — Dragon Book, §3.9.6 (table-filling)
> and Hopcroft 1971 (`O(|Σ| n log n)` partition refinement).
> Framework's implementation-side notes:
> [`docs/architecture/algorithms/minimization.md`](../../architecture/algorithms/minimization.md).

## Cheat sheet

| Input   | A _total_ DFA `D = (Q, Σ, δ, q0, F)`.                                  |
| ------- | ---------------------------------------------------------------------- | --- | --- | --- | ----------------- | --- | --- | --- | ----- | --- | -------------- |
| Output  | The minimum DFA `D_min` with `L(D_min) = L(D)`, fewest states.         |
| Time    | `O(                                                                    | Σ   | ·   | Q   | ^2)`(Moore) or`O( | Σ   | ·   | Q   | · log | Q   | )` (Hopcroft). |
| Pre-req | `D` must be **total** — every `(state, symbol)` pair has a transition. |

The output DFA is unique up to state renaming (a non-trivial theorem,
sometimes called the **Myhill–Nerode theorem**). Equivalent DFAs
produced by different routes — Aho's followpos vs. Thompson + subset —
_will not_ generally have the same number of states, but after
minimization they will, and the resulting state graphs will be
isomorphic.

## The state-equivalence relation

Two states `p` and `q` of `D` are **equivalent** (`p ≡ q`) iff for every
input string `w`,

```text
δ̂(p, w) ∈ F  ⇔  δ̂(q, w) ∈ F
```

Read: starting from `p` and starting from `q`, every input string ends
up either both at final states or both at non-final states. There is
no input that distinguishes them. Future inputs cannot tell `p` and `q`
apart.

If `p ≡ q` then merging them changes nothing about the DFA's accepted
language — they are interchangeable.

Minimization computes the **equivalence classes** of `≡` and quotients
the DFA: one new state per class.

## Distinguishability — the dual viewpoint

Two states are **distinguishable** iff some input string sends one to
a final state and the other to a non-final state. So `p ≡ q` iff `p`
and `q` are _not_ distinguishable.

The reason this dual viewpoint is useful: it gives a fixed-point
algorithm. Start by saying "every final state is distinguishable from
every non-final state" — that's a length-zero distinguishing input.
Then iteratively extend: if `p` and `q` are not yet distinguishable but
`δ(p, a)` and `δ(q, a)` are distinguishable for some symbol `a`, then
`p` and `q` are distinguishable too. Iterate until no new pairs get
marked.

That's the **table-filling** (Moore) algorithm. The same fixed point
can be reached top-down by **partition refinement** — start with the
two-block partition `{F, Q \ F}` and repeatedly split blocks based on
the same observation, until no block can be split further.

## Partition refinement

This is the algorithm the framework runs.

```text
P = { F, Q \ F }                         # initial partition; drop empty blocks
W = a copy of P                          # worklist of "splitters"

while W is not empty:
    pick any A ∈ W
    W := W \ {A}
    for each input symbol c ∈ Σ:
        X := { s ∈ Q : δ(s, c) ∈ A }     # states whose c-edge lands in A
        for each block Y ∈ P with Y ∩ X ≠ ∅ and Y \ X ≠ ∅:
            replace Y in P with Y ∩ X and Y \ X
            if Y ∈ W:
                replace Y in W with Y ∩ X and Y \ X
            else:
                add the smaller of (Y ∩ X), (Y \ X) to W

# Build quotient DFA:
new_state(s) = block of s in P
δ_new(block(s), c) = block(δ(s, c))
new_start = block(q0)
new_finals = { block(f) : f ∈ F }
```

The "smaller of" trick in the worklist update is what brings Hopcroft's
complexity down to `O(|Σ| · |Q| · log |Q|)`. A simpler `O(|Σ| · |Q|^2)`
Moore-style refinement (always re-add `Y ∩ X` and `Y \ X`) is also
correct and is what unit tests usually cross-check against.

## Why this works

We want to compute the equivalence classes of `≡`. The key property:

> **Refinement preserves equivalence.** If `p ≡ q`, they are in the
> same partition class throughout the algorithm.

In other words: partition refinement only ever splits blocks — it never
merges them. So the final partition is a _refinement_ of the
true ≡-partition, meaning each true class is contained inside a single
final block. The other direction (no spurious splits) follows from the
splitting rule: we only split `Y` when _some_ element of `Y` is `≡`-distinguishable
from another element of `Y`, witnessed by the splitter `A` and the symbol
`c`. So the final partition is exactly the ≡-partition.

The quotient DFA has one state per class, and acceptance and transitions
are well-defined because:

- Two ≡-equivalent states have the same `acceptance` (one is final iff
  the other is — by definition).
- Two ≡-equivalent states `p ≡ q` have `δ(p, c) ≡ δ(q, c)` for every
  `c` — otherwise some string `cw` distinguishes them.

So the DFA's structure pushes through the quotient cleanly.

## Worked example

Take the DFA produced by Aho's construction for `(a | b)* abb`:

```text
States: A, B, C, D
Start:  A
Final:  {D}

       a    b
   A:  B    A
   B:  B    C
   C:  B    D
   D:  B    A
```

Initial partition: `{ {D}, {A, B, C} }`. Two blocks.

Worklist: `[{D}, {A, B, C}]`.

Take `A = {D}`:

- For `a`: `X = { s : δ(s, a) ∈ {D} } = ∅` (none of `A, B, C, D` go to
  `D` on `a`). Nothing to split.
- For `b`: `X = { s : δ(s, b) ∈ {D} } = {C}` (only `C` goes to `D` on
  `b`). Block `{A, B, C}` intersects `X = {C}` and `{A, B}` is the
  rest. Both non-empty, so split: `P = { {D}, {A, B}, {C} }`. Worklist
  add: `{C}` is smaller than `{A, B}`, so add `{C}`. Worklist:
  `[{A, B, C} ?, {C}]` — but `{A, B, C}` was already taken; the actual
  state of the worklist depends on whether you queue or stack the
  initial blocks. Let's continue with `{C}`.

Take `A = {C}`:

- For `a`: `X = { s : δ(s, a) ∈ {C} } = ∅`. Nothing.
- For `b`: `X = { s : δ(s, b) ∈ {C} } = {B}`. Block `{A, B}` splits
  into `{B}` and `{A}`. `P = { {D}, {C}, {B}, {A} }`. Worklist add:
  `{B}` smaller than `{A}` (both single), add `{B}`.

Take `A = {B}`:

- For `a`: `X = { s : δ(s, a) ∈ {B} } = {A, B, C, D}`. All four states
  go to `B` on `a`. `X` intersects every singleton block but doesn't
  _split_ any of them (each block is fully inside `X`). No change.
- For `b`: `X = { s : δ(s, b) ∈ {B} } = ∅`. Nothing.

Worklist is empty. Final partition: `{ {A}, {B}, {C}, {D} }`. Every
state is its own block, so the DFA is already minimal — no states get
merged.

Now consider the post-determinization DFA from
[subset-construction.md](subset-construction.md), which had
`T0, T1, T2, T3, T4`. There we observed `T0` and `T2` differ only by
having distinct subset names; they have the same outgoing transitions.
Partition refinement collapses them in one step: at the moment we split
on a successor block, both `T0` and `T2` send the same symbol to the
same target block, so they stay together. The resulting minimal DFA is
the 4-state DFA above.

## Edge case: pattern-labelled finals

When minimization runs _after_ the union (Stage 5 output) — which the
default pipeline does _not_ do, but the framework supports as an opt-in —
final states carry pattern labels. Two final states with **different
labels** must not be merged, because that would erase the
"which-pattern-matched" information.

The fix is to use a finer initial partition. Instead of
`{F, Q \ F}`, start with one block per pattern label:

```text
P = { Q \ F } ∪ { { f ∈ F : label(f) = ℓ } : ℓ is a label }
```

The rest of the algorithm is unchanged. The framework's implementation
exposes this as a flag on the `minimize` function; see
[`docs/architecture/algorithms/minimization.md`](../../architecture/algorithms/minimization.md)
§4.

## Edge case: the input DFA must be total

Partition refinement assumes `δ(s, c)` is defined for _every_ state and
symbol. If the input DFA is partial, the standard fix is to add an
explicit sink state and route every missing transition there before
minimizing.

The framework's Stage 2 (Aho's construction) already produces total
DFAs, so this is automatic in our pipeline. If you ever feed a custom
DFA into minimize and get incorrect output, missing transitions are the
first thing to check.

## Pitfalls

- **Forgetting that `Q \ F` may be empty.** If every state is final,
  the initial partition is just `{F}`. The framework drops empty blocks
  from `P`.
- **Forgetting that `F` may be empty.** If no state is final, the
  language is `∅`; the minimum DFA has one state and no final states.
- **Mutating `P` while iterating.** The inner "for each `Y ∈ P`" must
  be implemented carefully so newly inserted blocks don't get visited
  in the same pass. Either snapshot `P` before iterating or use an
  index that does not advance into the new blocks.
- **Picking the wrong "smaller of" in Hopcroft.** Using the larger
  block keeps the algorithm correct but loses the `n log n` bound.

## Why minimization is worth doing

The two reasons:

1. **Speed.** Smaller DFA → smaller transition table → fewer cache
   misses at runtime. Even a 50%-smaller DFA can be measurably faster.
2. **Canonicalisation.** Minimization gives a canonical form for any
   regular language. If you minimize two DFAs and get isomorphic graphs,
   they recognise the same language. The framework's tests use this:
   the Aho path and the Thompson + subset path must produce DFAs that
   are isomorphic after minimization.

## Up next

We have minimal per-pattern DFAs. The next stage glues several of them
into one ε-NFA, with each pattern's identity preserved.
[epsilon-union.md](epsilon-union.md).
