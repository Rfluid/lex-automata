# 06 — Equivalences (Kleene's theorem)

We have introduced four ways to describe a regular language:

1. A regex.
2. A DFA.
3. An NFA.
4. An ε-NFA.

The point of this page is that **all four describe exactly the same
class of languages** — the regular languages — and that the conversions
between them are constructive, finite, and implementable. This result is
**Kleene's theorem**.

The point is not the proof per se. It's that every conversion in the
proof is *the algorithm* used somewhere in this framework. Once you've
read this page you'll know where each algorithm fits and what its job is.

## Cheat sheet

```
            Thompson's construction
            (and Aho's followpos)
   regex  ───────────────────────▶  ε-NFA / NFA / DFA
     ▲                                   │
     │                                   │ subset construction
     │                                   │ (a.k.a. powerset construction)
     │                                   ▼
     └─────────────────────────────  DFA
            state-elimination
            (regex from automaton)

   DFA  ──────── minimization ────────▶ minimal DFA  (still a DFA)
   ε-NFA ────── ε-elimination ────────▶ NFA          (still an ε-NFA)
```

Every arrow is an algorithm. They preserve the language exactly. None
of them increases expressive power. The ones we implement in this
framework are emphasised in the diagram; the inverse direction (DFA →
regex) is mentioned for completeness but not used.

## The chain of equivalences

> **Theorem (Kleene).** A language is regular iff there is a regex that
> denotes it, iff there is an ε-NFA that recognises it, iff there is an
> NFA that recognises it, iff there is a DFA that recognises it.

This is four "iff"s — really eight implications. The proof shows each
direction is achievable by a finite construction:

| From    | To      | Construction                                              |
| ------- | ------- | --------------------------------------------------------- |
| regex   | ε-NFA   | Thompson's construction                                   |
| regex   | DFA     | Aho's followpos construction *(direct, no NFA)*           |
| ε-NFA   | NFA     | ε-elimination — replace each ε-edge by *closure*-collapse |
| NFA     | DFA     | Subset construction (powerset construction)               |
| DFA     | NFA     | An NFA is just a more general object; a DFA *is* an NFA   |
| DFA     | regex   | State elimination, or Brzozowski's method                 |

In the framework we use:

- **regex → DFA via Aho's followpos.** ([algorithms/aho-followpos.md](algorithms/aho-followpos.md))
- **regex → ε-NFA via Thompson's**, kept as a *cross-check* under
  `tests/reference.rs`. ([algorithms/thompson.md](algorithms/thompson.md))
- **ε-NFA → DFA via subset construction**, used after the
  ε-union stage. ([algorithms/subset-construction.md](algorithms/subset-construction.md))
- **DFA → minimal DFA via partition refinement**, used to keep the
  per-pattern DFAs compact before the union.
  ([algorithms/minimization.md](algorithms/minimization.md))
- **DFA + … + DFA → ε-NFA via ε-union**, the lex-generator-specific glue
  that combines per-pattern DFAs into a single one tagged with which
  pattern matched. ([algorithms/epsilon-union.md](algorithms/epsilon-union.md))

We do **not** convert DFA → regex anywhere in the framework. It's a
useful theoretical tool (you would use it to *prove* that some
particular DFA recognises some particular language) but not part of the
lex-generator pipeline.

## Why we want all of these

A language is just a set of strings. So why represent it five different
ways? Because each representation is good at different things:

| Representation  | Good at                                                                  | Bad at                              |
| --------------- | ------------------------------------------------------------------------ | ----------------------------------- |
| regex           | Concise, human-readable, declarative                                     | Running on input — needs translation |
| ε-NFA           | Compositional construction (one operator → one graft)                    | Running — many states active at once |
| NFA             | Slightly easier to determinize than ε-NFA                                | Still parallel; uses sets at runtime |
| DFA             | Linear-time, constant-memory recognition                                 | Hard to compose; can blow up in size |
| Minimal DFA     | All of DFA + smallest possible state count                               | Same as DFA                          |

The standard recipe — the one this framework follows — is to use the
left-hand representations for *building* the recogniser, then translate
through the chain to the right-hand DFA for *running* it. Each
translation is an opportunity to either keep the same language or to
detect a bug (because the languages must be preserved across every
arrow).

## Property: language preservation

Every algorithm in the chain has a non-trivial *correctness theorem*
attached. When implementing them, the framework relies on:

```text
L(thompson(r))         = L(r)
L(aho_followpos(r))    = L(r)
L(subset(N))           = L(N)
L(minimize(D))         = L(D)
L(epsilon_union(D1,…,Dn)) = L(D1) ∪ … ∪ L(Dn)
```

These are the cross-stage invariants tested by property-based tests.
Whenever a refactor breaks one, you know exactly which stage to inspect.

## Closure properties revisited

We listed closure properties of regular languages on
[02-regular-languages.md](02-regular-languages.md). Each closure proof
is just one of these constructions:

- **Union closure.** Build NFAs for `L1` and `L2` (Thompson). Glue them
  with a fresh start and ε-edges (ε-union). The result accepts
  `L1 ∪ L2`.
- **Concatenation closure.** Same idea, ε-edge from the final of `M1`
  to the start of `M2`.
- **Closure under `*`.** Add a fresh start + final + ε-edges as in the
  Kleene case from [05-epsilon-nfa.md](05-epsilon-nfa.md).
- **Complement closure.** Run subset construction to get a *total* DFA.
  Flip the final-state set: `F' = Q \ F`. Done.
- **Intersection closure.** Build the *product DFA*: states are pairs
  `(q1, q2)`, transitions step in parallel; finals are pairs that are
  final in both. Or: `L1 ∩ L2 = Σ* \ ((Σ* \ L1) ∪ (Σ* \ L2))`, using
  union and complement closures.

Every one of these proofs is also an *algorithm* you could implement.
The framework only needs union and a few of the constructions; the
others are part of the conceptual toolkit you might reach for if the
framework grew.

## Sanity check

Before continuing, convince yourself that:

1. A DFA is an NFA. (The `δ` of a DFA returns one state; an NFA's `δ`
   returns a set; `{q}` is a set.)
2. An NFA is an ε-NFA. (Just don't use any ε-edges.)
3. So "ε-NFA" is the most general representation, and "regex" is the
   most concise.
4. The conversions are *not all* size-preserving. Subset construction
   can take an NFA with `n` states and produce a DFA with up to `2^n`
   states. That is the worst case; in practice it rarely matters, but
   when it does, it's the explanation.
5. Minimization is *idempotent*: `minimize(minimize(D))` has exactly
   the same number of states as `minimize(D)`.

If those feel right, you have the bird's-eye view. Time to read the
algorithms in detail.

## Up next

Now that we know the four representations are equivalent, the next page
explains what we *use* them for: a lexical analyzer. After that, the
algorithm pages cover each conversion in detail, with worked examples.

Continue with [07-lexical-analysis.md](07-lexical-analysis.md), then
read the algorithm pages in this order:

1. [algorithms/thompson.md](algorithms/thompson.md) (warm-up — the easy
   construction)
2. [algorithms/aho-followpos.md](algorithms/aho-followpos.md) (the one
   the assignment requires)
3. [algorithms/subset-construction.md](algorithms/subset-construction.md)
4. [algorithms/minimization.md](algorithms/minimization.md)
5. [algorithms/epsilon-union.md](algorithms/epsilon-union.md)
