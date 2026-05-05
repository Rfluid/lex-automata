# DFA minimization (partition refinement)

Minimization collapses equivalent states so the resulting DFA has the fewest
states for its language. The framework uses **partition refinement** (Moore /
Hopcroft style); the description below targets Hopcroft's `O(|Σ| n log n)`
variant, which is what the implementation runs.

## Inputs and output

- **Input.** A total `Dfa` (Stage 2 output).
- **Output.** A `MinDfa` with the same language, no equivalent states, and a
  canonical state numbering.

## Algorithm

Two states `p` and `q` are **distinguishable** iff there exists some input
string that leads one to a final state and the other to a non-final state.
Minimization computes the equivalence-class partition under this relation
and quotients the DFA by it.

### 1. Initial partition

```text
P = { F, Q \ F }
```

where `F` is the set of final states and `Q` is the set of all states. (If
either side is empty, drop it.)

### 2. Refine

Maintain a worklist `W` initialised to a copy of `P`. Repeat:

```text
while W is not empty:
    pick any A ∈ W; W := W \ {A}
    for each input symbol c ∈ Σ:
        X := { s ∈ Q | δ(s, c) ∈ A }      // states whose c-edge lands in A
        for each Y ∈ P such that Y ∩ X ≠ ∅ and Y \ X ≠ ∅:
            replace Y in P with Y ∩ X and Y \ X
            if Y ∈ W:
                replace Y in W with Y ∩ X and Y \ X
            else:
                add the smaller of (Y ∩ X) and (Y \ X) to W
```

The "smaller of" rule is what brings the complexity down to `O(|Σ| n log n)`.
A simpler `O(n^2)` Moore-style refinement is also acceptable for the
assignment-scale inputs and is what the unit tests cross-check against.

### 3. Build the quotient DFA

For each block in the final partition, create one new state. The
transitions are:

```text
δ_new(block(s), c) = block(δ(s, c))
```

The new start state is the block containing the original start. A new state
is final iff its block contains at least one original final state (and, by
the partition invariant, every original state in the block is final).

### 4. Carry pattern labels

If the input DFA had per-final-state pattern labels (as it does in Stage 5
output, when minimization is applied to the post-determinization DFA — not
done in the default pipeline, but supported), the initial partition is
refined further: two final states are placed in different blocks if their
labels differ. This guarantees the quotient does not merge final states from
different patterns.

In the default pipeline, minimization runs at Stage 3 on each per-definition
DFA, before the union, so all final states share the same implicit label.

## Invariants

- `L(MinDfa) = L(Dfa)`.
- For any two distinct states `p, q` of `MinDfa`, there exists some input
  string accepted from one but not the other.
- `MinDfa` has the minimum possible number of states for `L(Dfa)`.

## Implementation notes

- The partition is represented as a `Vec<usize>` mapping `state → block_id`,
  plus a `Vec<Vec<usize>>` of block contents indexed by `block_id`. This
  makes both "what block is `s` in?" and "what states are in block `B`?"
  `O(1)` lookups.
- A standard pitfall is forgetting to make the input DFA total before
  minimizing. We rely on Stage 2's totality invariant (see
  [pipeline.md](../pipeline.md) §2). If you ever feed minimization a
  non-total DFA, add an explicit sink first.
- Hopcroft's algorithm depends on the symmetric-difference choice in the
  worklist update; the unit tests cover both branches.

## Tests

- Unit tests with hand-computed minimal DFAs for small expressions.
- A property test asserting `L(minimize(D)) = L(D)` on random regular
  expressions of bounded depth.
- A property test asserting that running minimization twice is idempotent:
  `minimize(minimize(D))` has the same number of states as `minimize(D)`.
