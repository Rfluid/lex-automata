# Algorithm — ε-union of automata

ε-union takes several DFAs and produces one ε-NFA whose language is the
union of theirs, with **every accepting path tagged by which input DFA
accepted it**. This is the lex-generator-specific glue that turns
"a DFA per pattern" into "one DFA that recognises every pattern, and
remembers which one".

The framework runs this at _Stage 4_ of the pipeline. The ε-NFA it
produces is then determinized (Stage 5,
[subset-construction.md](subset-construction.md)) into the final lex
table.

> Framework's implementation-side notes:
> [`docs/architecture/algorithms/union.md`](../../architecture/algorithms/union.md).

## Cheat sheet

| Input  | A list of `(name, MinDfa)` pairs, in the _order they were declared_ in the regex-defs file.                                                                            |
| ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --- | ------------------------------ |
| Output | A single ε-NFA `N` such that `L(N) = ⋃ᵢ L(D_i)`. Every final state of every input DFA is preserved as a final state of `N`, tagged with `(name_i, declaration_index)`. |
| Time   | `O(Σᵢ                                                                                                                                                                  | D_i | )` — linear in the total size. |
| Space  | Same.                                                                                                                                                                  |

The construction is intentionally trivial. The non-trivial part is what
it preserves.

## The construction

```text
fn epsilon_union(parts: List<(name, MinDfa)>) -> Nfa {
    create a fresh state q0
    let N = Nfa::new(q0)               // empty NFA with start state q0
    for each (idx, (name, D)) in parts.enumerate():
        // copy D's states and edges into N under fresh ids
        renumber := N.absorb(D)
        // ε-edge from q0 to D's start, in N's renumbering
        N.add_epsilon(q0, renumber[D.start])
        // tag every final of D with this pattern's label and index
        for each f ∈ D.finals():
            N.tag_final(renumber[f], FinalLabel { name, index: idx })
    return N
}
```

In picture form, with two input DFAs `D1` and `D2`:

```text
              ε        ┌──────── D1 ────────┐
            ┌────────▶ │ s1   …   f1 (id1) │
─▶ q0  ─────┤          └────────────────────┘
            │
            │  ε       ┌──────── D2 ────────┐
            └────────▶ │ s2   …   f2 (id2) │
                       └────────────────────┘
```

The state `q0` is brand-new; it's the only addition outside of the
input DFAs (other than renumbering). Every transition from every input
DFA is reproduced verbatim under the renumbering.

## Why ε-union, not regex-level alternation

You could combine the per-pattern regexes into one big regex
`r1 | r2 | … | rn` and run Aho's construction on it. The languages
would be the same. Why don't we?

Three reasons, in order of importance:

1. **Pattern provenance survives.** A single big DFA built from
   `r1 | r2 | … | rn` has no notion of "this final state came from
   `r1`". After construction every final state would just say "final".
   The lex generator needs to know _which pattern_ matched the input,
   so it can emit `<lexema, pattern_name>`. The ε-union explicitly
   tags each final state with its origin.
2. **Per-definition visualization.** The assignment requires that each
   per-pattern DFA be inspectable on its own. We build them
   individually anyway; the ε-union just glues the results.
3. **Predictable performance.** Each per-pattern Aho construction is
   "small input → small DFA". A single combined regex of `n`
   alternatives could in principle generate a DFA exponential in the
   total regex size. By building and minimizing each piece in
   isolation, we keep that worst case isolated to one definition.

## What ε-union does _not_ do

ε-union does **not** enforce the "first declared pattern wins ties"
rule. It deliberately preserves _every_ accepting label for _every_
accepting input. So a string `w` that is accepted by both `D1` and `D2`
will reach final states with labels `(name1, 1)` and `(name2, 2)` in
the resulting ε-NFA.

The tie-breaking happens at the next stage,
[subset-construction.md](subset-construction.md), when those two final
states get merged into a single DFA state and the subset construction
picks the smallest-index label.

The reason for this split: ε-union is the right place to inspect _all_
candidate patterns (e.g. for a debug visualizer); subset construction
is the right place to commit to one. Doing both in ε-union would
discard information that another stage might want.

## A worked example

Suppose we have two patterns:

```text
er1: a?(a | b)+
er2: b?(a | b)+
```

Both accept any non-empty string of `a`s and `b`s; `er1` is preferred
for ambiguous matches because it appears first.

After Stage 2 (Aho) and Stage 3 (minimize), we have two minimal DFAs.
Sketch:

```text
D1 (er1):
   States: p0 (start), p1 (final)
   p0 -a→ p1     p0 -b→ p1
   p1 -a→ p1     p1 -b→ p1

D2 (er2):
   States: q0 (start), q1 (final)
   Same transition shape; symmetric.
```

After ε-union (Stage 4) we get:

```text
N:
   States: r0 (the fresh start), p0', p1' (renumbered from D1),
           q0', q1' (renumbered from D2)
   Start:  r0
   Finals: p1' tagged (er1, 0); q1' tagged (er2, 1)

   ε-edges: r0 →ε p0'    r0 →ε q0'
   a-edges: p0' →a p1'   p1' →a p1'
            q0' →a q1'   q1' →a q1'
   b-edges: p0' →b p1'   p1' →b p1'
            q0' →b q1'   q1' →b q1'
```

Every accepting path of length `n ≥ 1` exists _twice_: once through
`D1`'s subgraph (label `er1`), once through `D2`'s subgraph (label
`er2`).

After Stage 5 (subset construction):

- Start state of the new DFA is `ε-closure({r0}) = {r0, p0', q0'}`.
  Both `p0'` and `q0'` are present.
- Reading `a`: `move({r0, p0', q0'}, a) = {p1', q1'}`. ε-closure of
  that is the same. So `δ_DFA({r0, p0', q0'}, a) = {p1', q1'}`. This
  is a final DFA state — and it contains both `p1'` (label `er1`,
  index 0) and `q1'` (label `er2`, index 1). The smaller index wins:
  the DFA state is labelled `er1`.

So when the runtime sees the input `aa`, it advances through the DFA
twice and emits `<aa, er1>`. That matches the expected output in
[`docs/getting-started/examples.md`](../../getting-started/examples.md)
and the assignment.

## Invariants

The ε-union construction maintains:

- Exactly one start state, with no incoming edges. _(`q0` is fresh and
  nothing points to it.)_
- Every input DFA's transitions are reproduced exactly once, on
  renumbered states. _(`absorb` walks each DFA once.)_
- A string `w` reaches a final state with label `(name_i, i)` in `N`
  iff `w ∈ L(D_i)`. _(Because `q0 →ε D_i.start`, and `D_i` was a
  faithful representation of `L(D_i)`.)_
- The set of accepting `(label, path)` pairs for `w` is exactly
  `{ (name_i, i) : w ∈ L(D_i) }`. _(All paths of all matching DFAs
  survive.)_

## Edge cases

### A definition that accepts ε

If `D_i` accepts the empty string (its start is final), then in the
ε-union the path `q0 →ε D_i.start` lands directly at a final state. The
ε-NFA accepts `ε`, with label `(name_i, i)`. Tie-breaking applies as
usual: the earliest declared ε-accepting pattern wins.

Whether it's _useful_ to have a pattern that accepts ε is another
matter — most lexers reject this at parse time because it leads to
infinite loops in naive longest-match drivers. The framework's lex
driver is hardened against zero-width matches: if the longest match
has zero length, the driver advances by one character (emitting an
error token if no other match is found) so that progress is guaranteed.

### Two definitions with disjoint languages

The ε-union still works the same way — there's just no overlap between
the labelled subgraphs. Tie-breaking never fires. The result is a
"sum" automaton: each input string takes a path through exactly one
sub-DFA.

### A definition that accepts ∅

If `L(D_i) = ∅`, `D_i` has no final states (or all its final states are
unreachable). The ε-union still adds the ε-edge from `q0`, but no path
through `D_i` ever accepts anything. The pattern `i` is dead — the
generator emits a warning but does not error. Subset construction will
not produce any DFA state with label `i`.

## Pitfalls

- **Reusing state ids across DFAs.** Every `D_i` has its own state
  numbering starting at 0. If you copy them naively, two states
  numbered `0` collide. `absorb` allocates a renumbering map; _every_
  edge and every label lookup goes through it.
- **Forgetting to tag finals.** A trivial bug, but one that wipes out
  pattern provenance. The lexer would still recognise the language but
  could not say which pattern matched.
- **Tagging non-final states.** Less common, but harmless from the
  lexer's perspective; the runtime only looks at labels of final DFA
  states. Still, it bloats the data structures.
- **Adding a self-ε-edge on `q0`.** Don't. ε-self-loops are valid in
  general but here `q0` is just a fan-out hub; a self-ε-edge would
  close the closure machine on itself and cause subset construction to
  spin in a wider state set than necessary.

## Performance notes

- The construction is `O(Σᵢ |D_i|)` in time and space — every input
  state and edge is touched once.
- Pattern labels live in a `HashMap<StateId, FinalLabel>` so non-final
  states cost nothing.
- ε-transitions are stored in a separate adjacency list from labelled
  transitions, which makes ε-closure a fast pure-pointer walk during
  subset construction.

## Up next

The ε-NFA produced here goes straight into
[subset-construction.md](subset-construction.md) for determinization.
That's the stage where ambiguity between patterns is _resolved_ in
favour of the earliest declared one, and where the implicit lex table
finally takes shape.
