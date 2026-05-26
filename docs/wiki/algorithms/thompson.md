# Algorithm — Thompson's construction (regex → ε-NFA)

Thompson's construction is the simplest way to turn a regex into an
automaton. It is a one-pass recursion over the regex syntax tree, with
a fixed graft-rule per operator. The result is an ε-NFA whose size is
linear in the size of the regex.

The framework does **not** use this construction at runtime — the
assignment requires Aho's followpos construction
([aho-followpos.md](aho-followpos.md)) — but it keeps a Thompson +
subset reference path under `tests/reference.rs` for cross-validation.
This is also the easiest construction to learn first, which is why it
appears first here.

> Reference: Aho, Lam, Sethi, Ullman — _Compilers: Principles,
> Techniques, and Tools_ (the "Dragon Book"), §3.7.4.

## Cheat sheet

| Input  | A regex `r`.                                                                    |
| ------ | ------------------------------------------------------------------------------- | --- | ------------------------------------------ | --- | -------------- |
| Output | An ε-NFA `N` with one start state and one final state, such that `L(N) = L(r)`. |
| Size   | The NFA has at most `2                                                          | r   | `states and`4                              | r   | ` transitions. |
| Time   | `O(                                                                             | r   | )` to build, walking the syntax tree once. |

The "one start, one final" invariant is the key to the construction's
simplicity: every sub-machine has a single entry and a single exit, so
gluing two of them together is always trivially well-defined.

## The constructions, by case

We do structural induction on the regex. For each form of regex `r` we
exhibit an ε-NFA `N(r)`.

### Base: `ε` (empty string)

```text
─▶ (start) ── ε ──▶ (final)
```

A start state with a single ε-edge to the final state. Accepts only
`ε`.

### Base: `a` for `a ∈ Σ`

```text
─▶ (start) ── a ──▶ (final)
```

A single labelled edge. Accepts only `a`.

(For `∅` you can use a start and final state with no edge between them;
in our framework `∅` is not part of the surface syntax, so we don't
implement this case.)

### Inductive: `r1 r2` (concatenation)

Build `N(r1)` and `N(r2)` recursively. Then **merge `N(r1)`'s final state
with `N(r2)`'s start state**, or equivalently, add a single ε-edge from
`N(r1).final` to `N(r2).start`:

```text
       N(r1)                       N(r2)
   ┌──────────┐               ┌──────────┐
─▶ │ s1   f1  │ ── ε ──▶  ─▶  │ s2   f2  │
   └──────────┘               └──────────┘

   N(r1 r2): start = s1, final = f2.
```

Why correct: a path from `s1` to `f2` must pass through `f1` (the only
exit of `N(r1)`) and then `s2` (the only entry of `N(r2)`); i.e. a path
in `N(r1 r2)` exists for `w` iff `w = w1 w2` with paths in each
sub-machine for `w1` and `w2`.

### Inductive: `r1 | r2` (alternation)

Add a fresh start state and fresh final state. Add ε-edges from the new
start to both sub-machine starts, and from both sub-machine finals to
the new final:

```text
                    N(r1)
                ┌──────────┐
            ε   │ s1   f1  │   ε
         ┌─────▶└──────────┘─────┐
        │                          ▼
─▶ (S) ─┤                          ─▶ (F)
        │                          ▲
        │ ε   ┌──────────┐   ε    │
         └────▶│ s2   f2  │──────┘
              └──────────┘
                    N(r2)
```

Why correct: a path from `S` to `F` must enter exactly one of the
sub-machines (because the only edges out of `S` are ε to `s1` and `s2`,
and the only edges into `F` are ε from `f1` and `f2`). So the path
exists for `w` iff some sub-machine accepts `w`.

### Inductive: `r*` (Kleene closure)

Add a fresh start and fresh final. ε-edge from new start to old start
(enter the body). ε-edge from old final back to old start (loop). ε-edge
from new start directly to new final (zero copies). ε-edge from old
final to new final (one or more copies).

```text
                     ┌── ε (loop) ──┐
                     │              │
            ε   ┌────▼──────┐  ε   │
       ┌───────▶│ s    f    │──────┘
       │        └───────────┘
       │              │
─▶ (S) ┤              │ ε
       │              ▼
       │             (F)
       │              ▲
       └────── ε ─────┘   (skip body — accept ε)
```

Why correct: a path from `S` to `F` either skips the body (accept ε),
or enters the body, makes some number of trips through it (using the
ε loop from `f` back to `s`), and exits once.

### Inductive: `r+` and `r?` (sugar)

The framework parses `+` and `?` as first-class operators. They reduce
to existing cases:

- `r+ ≡ r r*` — reuse concatenation and `*`.
- `r? ≡ r | ε` — reuse alternation and the ε base case.

In the implementation it can be slightly more efficient to handle them
directly with their own grafts, but the recursion shape is the same.

## A worked example: `(a | b)* abb`

We build it bottom-up. Each box is a labelled NFA; arrows out of each
box point to the next sub-construction.

### Step 1: leaves

Three NFAs for the three symbols:

```text
N(a):  ─▶ (1) ─a─▶ (2)
N(b):  ─▶ (3) ─b─▶ (4)
N(a):  ─▶ (5) ─a─▶ (6)
N(b):  ─▶ (7) ─b─▶ (8)
N(b):  ─▶ (9) ─b─▶ (10)
```

(We renumbered states; in code we'd use a fresh-id allocator.)

### Step 2: alternation `a | b`

Build `N(a | b)` from `N(a)` and `N(b)`:

```text
            ε      a      ε
         ┌─▶ 1 ──▶ 2 ──▶─┐
─▶ (11) ─┤                ├─▶ (12)
         └─▶ 3 ──▶ 4 ──▶─┘
            ε      b      ε
```

### Step 3: closure `(a | b)*`

Wrap step 2 in a Kleene closure:

```text
                ε        N(a|b)         ε
       ┌────▶ (11) ──────...────── (12) ────┐
       │              ε                      │
─▶(13)─┤              └──── ε ────┐          ▼
       │                          │        (14)
       └──────────── ε ───────────┴──────────▲

   (the ε loop from 12 back to 11 lets you go through the body again;
   the direct ε from 13 to 14 lets you skip the body for zero copies)
```

### Step 4: concatenation `(a|b)* a b b`

Glue the closure to `N(a)`, then `N(b)`, then `N(b)`, by a single
ε-edge from each final to the next start. (Or merge them; both ways
produce equivalent ε-NFAs.)

The result has roughly 14 + 6 + 2 + 2 + 2 ≈ 22 states. The ε-edges
make the graph dense, but each individual graft is constant-cost.

### Step 5: cross-check

Convert the resulting ε-NFA to a DFA using
[subset construction](subset-construction.md) and compare against the
DFA produced by [Aho's followpos](aho-followpos.md) on the same regex.
They should accept exactly the same strings — that's the framework's
_reference path_ check.

## Why we don't run the ε-NFA directly

You _could_ run the ε-NFA at lex-time. The driver would maintain a set
of currently-active states and update it character by character. This
works but has costs:

- **Bookkeeping.** Each step is `O(|S|)` work, where `|S|` is the active
  set, instead of `O(1)` for a DFA.
- **Cache locality.** A flat DFA transition table is one indexed read
  per character. An ε-NFA driver visits a hash set of states and
  performs ε-closure repeatedly, which is much harder to predict.
- **Ambiguity.** Tagging _which pattern_ matched is messier when several
  states are simultaneously active.

So in practice we **always** determinize before running. The ε-NFA is
a build-time intermediate, never a runtime artefact.

## Implementation notes

- The construction is naturally recursive on the regex AST. A purely
  functional implementation builds a brand-new NFA per operator and
  composes them. A more efficient one allocates the states up-front
  using a counter and adds edges by mutation.
- The "one start, one final" invariant is convenient but optional. Some
  variants use multiple final states with no ε-collapsing; they
  accept the same languages.
- When the framework's reference path runs Thompson + subset, it
  intentionally uses _different_ state-numbering conventions from Aho's
  path so that bugs that depend on numbering don't accidentally pass.

## Pitfalls

- **Forgetting an ε-loop in `*`.** If you build `r*` without the
  feedback loop, the resulting NFA accepts only `ε` and one copy of
  `r`, not arbitrary copies. (The body without the loop is just `ε | r`,
  i.e. `r?`.)
- **Sharing states between sub-machines.** Each recursive call must
  allocate _fresh_ states. If two sub-NFAs accidentally share an inner
  state, edges added for one show up in the other and the language is
  no longer the union/concatenation/closure you intended.
- **Forgetting the ε-edge to the new final in `*`.** Without it, the
  closure NFA never accepts `ε` (zero copies).

## Where to read more

- Dragon Book §3.7.4 (Thompson's construction).
- Sipser, _Introduction to the Theory of Computation_, §1.3.
- The framework's implementation lives under
  `tests/reference.rs` (a deliberately separate path from production
  code).
- The follow-up algorithm —
  [subset construction](subset-construction.md) — is what turns the
  ε-NFA into a runnable DFA.

## Up next

[aho-followpos.md](aho-followpos.md). Aho's construction is the one the
assignment requires; it builds the DFA directly, skipping the ε-NFA
intermediate.
