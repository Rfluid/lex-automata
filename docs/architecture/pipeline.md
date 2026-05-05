# Pipeline

The framework is a six-stage pipeline. Each stage has well-defined inputs,
outputs, and invariants, which keeps every algorithm independently testable.

```text
       Stage 1            Stage 2          Stage 3        Stage 4          Stage 5         Stage 6
     ┌─────────┐        ┌────────┐       ┌────────┐    ┌────────┐       ┌────────┐    ┌──────────┐
src ─▶│  parse  │─AST*─▶│  Aho   │─DFA*─▶│ minimi │───▶│ ε-union│──NFA─▶│ subset │─▶│ tabulate │─▶ table
     └─────────┘        └────────┘       └────────┘    └────────┘       └────────┘    └──────────┘
                                                                                                │
                                                                                          ┌────▼────┐
                                                                              input ────▶│ tokenize │─▶ tokens
                                                                                          └─────────┘
                                                                                              Stage 7
```

The numbered description below assumes the [notation](../reference/notation.md)
conventions (`&` for ε, `|` for alternation, `*`/`+`/`?`, `[a-z]` classes).

## Stage 1 — Parse

**Input.** Source text of the regex-defs file (UTF-8).

**Output.** `Vec<(String, RegexAst)>` — one entry per definition, in
declaration order.

**Procedure.** Strip comments and blank lines, split each remaining line on
the first `:`, parse the right-hand side as a regular expression. The parser
is recursive descent over the grammar in
[input-format.md](../reference/input-format.md).

**Invariants.**

- Every entry name is unique. Duplicates produce a `RegexError::DuplicateName`.
- Every AST is well-formed (closed parens, balanced classes, no dangling
  operators).
- Declaration order is preserved — later stages depend on it for tie-breaking.

## Stage 2 — Aho construction (ER → DFA)

**Input.** A single `RegexAst`.

**Output.** A `Dfa` whose language equals `L(AST)`.

**Procedure.** Aho's followpos algorithm — see
[algorithms/regex-to-dfa.md](algorithms/regex-to-dfa.md). The construction
produces a DFA directly, without going through an NFA first.

**Invariants.**

- The DFA is total over its alphabet (states have a transition for every
  symbol; missing edges go to a single sink state, which is the only
  non-final state with no outgoing edges to a non-sink).
- Exactly one start state.
- A non-empty set of final states unless `L(AST) = ∅`.

## Stage 3 — Minimization

**Input.** A `Dfa`.

**Output.** A `MinDfa` with the same language, fewest states, and a canonical
state numbering.

**Procedure.** Partition refinement — see
[algorithms/minimization.md](algorithms/minimization.md).

**Invariants.**

- `L(MinDfa) = L(Dfa)` (verified by property tests on random strings up to a
  bounded length).
- No two states are equivalent.
- States are numbered `0..N`, where `0` is the start state.

## Stage 4 — ε-Union

**Input.** `Vec<(String, MinDfa)>` — one minimized DFA per definition,
declaration order preserved.

**Output.** A single `Nfa` with:

- one fresh start state `q0`;
- for each input DFA `D_i`, an ε-transition from `q0` to `D_i`'s start state;
- every state of every input DFA carried over verbatim;
- final states tagged with the corresponding pattern name (declaration index).

**Procedure.** See [algorithms/union.md](algorithms/union.md).

**Invariants.**

- `L(Nfa) = ⋃ᵢ L(D_i)` after ignoring labels.
- A string is accepted in `Nfa` with label `name_i` iff it is accepted by
  `D_i` and (per declaration-order tie-breaking) is not accepted by any
  earlier `D_j` (`j < i`). Tie-breaking is enforced at Stage 5; Stage 4 only
  preserves all winning candidates.

## Stage 5 — Determinization

**Input.** The unioned `Nfa`.

**Output.** A `Dfa` with each final state carrying a single winning pattern
name.

**Procedure.** Subset construction with ε-closure — see
[algorithms/determinization.md](algorithms/determinization.md).

**Tie-breaking rule.** When a determinized state contains final states from
multiple input DFAs, the one with the smallest declaration index wins. This
implements the assignment's implicit "first matching pattern" rule.

**Invariants.**

- Total over the alphabet.
- Every reachable state is reachable from the start.
- Final-state labels are well-defined (one pattern per final state).

## Stage 6 — Tabulate

**Input.** The determinized `Dfa`.

**Output.** A `LexTable` — the implicit lex table required by the
assignment.

**Procedure.** A `LexTable` is a struct holding:

- the alphabet (sorted, deduplicated);
- the transition matrix `δ: state × symbol → state` as a 2D array;
- the start state index;
- a `final_pattern: Vec<Option<String>>` mapping each state to its pattern
  name (or `None` for non-final states).

The matrix layout makes each transition an `O(1)` array indexing, which keeps
the runtime tight.

**Invariants.**

- Indexing the matrix at `(state, symbol)` never panics for in-alphabet
  symbols.
- Rows and columns are sorted to make table dumps stable across runs.

## Stage 7 — Tokenize (execution interface)

**Input.** A `LexTable` and the source text.

**Output.** `Vec<Token>`, where each `Token = (lexeme, pattern)` or
`(lexeme, "erro!")` for unmatched lexemes.

**Procedure.** Longest-match driver:

1. Skip whitespace.
2. Starting at the current position, follow transitions while they exist. At
   each step, if the current state is final, remember (position, pattern).
3. When no further transition is possible, emit the longest remembered match
   and advance the cursor past it.
4. If no match was recorded but a delimiter / whitespace was found, emit
   `<lexeme, erro!>` for the consumed slice and advance past it.

The driver is `O(n)` in the input length: every character is examined at
most twice (once during the forward scan, once during cursor advance).

## Cross-stage invariants

These hold across the whole pipeline and are enforced by property tests:

- **Language preservation across (2)→(3).** `L(MinDfa) = L(Dfa)`.
- **Language preservation across (4)→(5).** `L(Dfa_final) = ⋃ᵢ L(MinDfa_i)`.
- **End-to-end equivalence with a reference path.** A second pipeline using
  Thompson's construction + subset + minimization is kept under
  `tests/reference.rs`. Any divergence between Aho's output and the reference
  output on the same regex is a bug.
