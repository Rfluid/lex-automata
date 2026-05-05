# ε-Union of automata

The lex generator combines the per-definition DFAs into a single automaton
that accepts the union of their languages. The construction adds one fresh
start state and an ε-transition from it to each input DFA's start state. The
result is an NFA (because of the ε-edges); Stage 5 turns it back into a DFA.

## Inputs and output

- **Input.** `Vec<(String, MinDfa)>` — one minimized DFA per definition, in
  declaration order, where `String` is the pattern name. (e.g.
  `[("id", D1), ("num", D2)]`).
- **Output.** A single `Nfa` such that:
    - `L(Nfa) = ⋃ᵢ L(D_i)` (set-theoretic union of languages, ignoring labels);
    - every final state of every `D_i` is preserved as a final state in the
      `Nfa`, tagged with the corresponding pattern name and declaration
      index.

## Algorithm

```text
fn epsilon_union(parts: Vec<(String, MinDfa)>) -> Nfa {
    let q0 = fresh_state();                 // new start state
    let mut nfa = Nfa::new(q0);
    for (idx, (name, d)) in parts.into_iter().enumerate() {
        // Re-number every state of `d` to avoid collisions in the merged graph.
        let renumber = nfa.absorb(d);

        // ε-edge from the new start to this DFA's start.
        nfa.add_epsilon(q0, renumber[d.start]);

        // Carry final-state labels.
        for f in d.finals() {
            nfa.tag_final(renumber[f], FinalLabel { name: name.clone(), index: idx });
        }
    }
    nfa
}
```

`absorb` walks every state and edge of the input DFA and re-creates them in
the NFA under fresh indices, returning the renumbering map.

## Why ε-union, not direct disjunction in the regex?

Mathematically, `union(D1, D2, …, Dn)` recognises the same language as a DFA
built from the regex `r1 | r2 | … | rn`. The reasons we union the DFAs
explicitly are:

1. **Per-definition visualization.** The assignment requires that each
   definition's DFA be inspectable independently
   ([statement, item 4](../../../statement/main.md)). Building each DFA
   first gives us those artefacts for free.
2. **Per-pattern labels survive.** A direct alternation in regex space
   would erase which sub-expression matched. ε-union preserves the
   provenance of every accepting path.
3. **Construction stays linear in the number of definitions.** Each `D_i`
   is built and minimized in isolation, so an `n`-definition file has the
   same per-stage cost as `n` independent compilations.

## Invariants

- `Nfa` has exactly one start state, with no incoming edges.
- Every input DFA's transition is reproduced exactly once, on a renumbered
  state pair.
- A string `w` reaches a final state with label `(name_i, i)` iff `w ∈ L(D_i)`.
- The set of accepting (label, path) pairs for `w` is `{ (name_i, i) | w ∈ L(D_i) }`.

The "first wins" tie-breaking is **not** enforced at this stage. Stage 5
(determinization) collapses concurrent labels and selects the smallest
`index`. Doing it earlier would discard information that a downstream
visualizer might want.

## Implementation notes

- The NFA stores ε-transitions in a separate adjacency list from the
  regular transitions, so ε-closure (used by determinization) is a fast
  pure-pointer walk.
- Pattern labels live in a `HashMap<StateId, FinalLabel>`; states without
  an entry are non-final.
- If two definitions accept ε (i.e. `nullable = true` at the top level), the
  union accepts ε as well; tie-breaking still applies and the first
  declaration wins. This is exercised by a unit test.

## Tests

- A unit test asserting `L(union(D1, D2)) = L(D1) ∪ L(D2)` on small handmade
  cases.
- A property test sampling random regex pairs and checking language
  equivalence with a reference path that uses an explicit alternation node.
- A test checking that pattern labels survive: every final state of the
  union carries the pattern name of its source DFA.
