# Determinization (subset construction)

Subset construction turns the unioned NFA from Stage 4 into a deterministic
finite automaton. It is the third of the four algorithms required by the
assignment. Reference: Aho, Lam, Sethi, Ullman — Dragon Book, §3.7.1.

## Inputs and output

- **Input.** An `Nfa` with ε-transitions and final-state labels carrying
  `(pattern_name, declaration_index)`.
- **Output.** A `Dfa` whose states are sets of NFA states; each final DFA
  state is labelled with a single winning `(pattern_name, declaration_index)`.

## Algorithm

The classic three-helper formulation:

- `ε-closure(s)` — set of NFA states reachable from `s` by ε-transitions
  (including `s` itself).
- `ε-closure(T)` — `⋃_{s ∈ T} ε-closure(s)`.
- `move(T, a)` — set of NFA states reachable from any state in `T` by a
  single `a`-transition.

```text
S = { ε-closure({q0}) }                  // sole start state, unmarked
add S as unmarked to the worklist W
while W is not empty:
    take T from W
    mark T
    for each input symbol a ∈ Σ:
        U = ε-closure(move(T, a))
        if U ≠ ∅:
            if U ∉ S:
                add U to S as unmarked, push to W
            δ(T, a) = U
```

## Final states and tie-breaking

A DFA state `T` is **final** iff `T ∩ Finals(NFA) ≠ ∅`. When `T` contains
final NFA states from multiple input definitions, pick the one with the
smallest declaration index:

```rust
let label = T.iter()
    .filter_map(|s| nfa.final_label(*s))
    .min_by_key(|lbl| lbl.declaration_index)
    .cloned();
```

This is what implements the assignment's implicit "first matching pattern"
rule. The choice is made once, at construction time, so the runtime lex
driver does not need to reason about it.

## Worked sketch

Given:

```
er1: a?(a | b)+
er2: b?(a | b)+
```

Both definitions accept `aa`. After union and determinization the start
state contains the start states of both `D_er1` and `D_er2`, and so do
several reachable states. Every final DFA state carries the label `er1`,
because `er1` precedes `er2` in declaration order. This matches the
expected output in [examples.md](../../getting-started/examples.md).

## Invariants

- The output DFA is total over its alphabet (the implementation adds an
  explicit sink state if any transition is missing).
- `L(Dfa_out) = L(Nfa_in)` (verified by property tests).
- Every reachable state is reachable from the start (the construction never
  produces unreachable states).
- Final-state labels are well-defined: exactly one pattern name per final
  state.

## Implementation notes

- DFA states are `BTreeSet<NfaStateId>` to keep state-identity stable across
  hash-map probes. We hash them once and key the worklist by that hash plus
  the underlying set.
- `ε-closure` is memoised per NFA state: it never changes, so the cache is
  populated lazily and reused everywhere. This is the dominant cost-saver
  for definitions that contain `*` / `+` / `?`.
- For small alphabets we represent state sets as bitmaps; this turns
  `move(T, a)` into a few `OR` operations.
- The determinized DFA is **not** minimized again by default. The
  per-definition DFAs were minimized in Stage 3, which keeps the union
  small; the post-determinization DFA is usually only marginally larger
  than its minimal form. If profiling shows a regression, an opt-in
  Stage 5.5 minimization is a one-line addition that re-uses the existing
  `minimize::minimize` function — but it must be invoked with
  label-preserving refinement (see the note in
  [minimization.md](minimization.md) §4).

## Tests

- Unit tests on small NFAs with hand-computed expected DFAs.
- A property test asserting `L(determinize(N)) = L(N)` on random NFAs of
  bounded size.
- A test asserting that, when two definitions cover overlapping languages,
  every accepting DFA state carries the label of the earliest-declared
  definition.
