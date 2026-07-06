# Wiki — formal languages, automata, and lexical analysis

This wiki teaches the theory behind the `lex-automata` framework. It is
written for readers who are new to formal languages: every term is defined
on first use, every algorithm is motivated before it is stated, and every
page links to the next.

If you already know the theory and just want the framework's specifics,
read [`docs/architecture/`](../architecture/) instead. The two are
companions:

| Question                                            | Read this                           |
| --------------------------------------------------- | ----------------------------------- |
| What is a regular expression? What does it mean?    | This wiki                           |
| How does _this codebase_ parse and represent regex? | `architecture/`                     |
| Why does subset construction work?                  | This wiki                           |
| What is the exact API of `Dfa::determinize()`?      | `architecture/`                     |
| How do I run the CLI?                               | `getting-started/` and `reference/` |

## Recommended reading order

The pages are numbered. They build on each other — read top-to-bottom on
your first pass.

1. [01-foundations.md](01-foundations.md) — alphabets, strings, languages.
   The vocabulary every later page assumes.
2. [02-regular-languages.md](02-regular-languages.md) — what makes a
   language _regular_, where it sits in the Chomsky hierarchy, and the
   closure properties we will rely on.
3. [03-regular-expressions.md](03-regular-expressions.md) — regex syntax
   and semantics, including the course-specific notation (`&` for ε).
4. [04-finite-automata.md](04-finite-automata.md) — DFAs and NFAs, the
   computational devices that recognise regular languages.
5. [05-epsilon-nfa.md](05-epsilon-nfa.md) — NFAs with ε-transitions and the
   ε-closure operation that the determinization algorithm uses.
6. [06-equivalences.md](06-equivalences.md) — Kleene's theorem: regex,
   NFA, ε-NFA, and DFA all describe exactly the regular languages.
7. [07-lexical-analysis.md](07-lexical-analysis.md) — what a _lexical
   analyzer_ (a.k.a. lexer / tokenizer / scanner) actually does, and how
   the four algorithms below fit together to build one.
8. [08-context-free-grammars.md](08-context-free-grammars.md) — context-free
   grammars, derivations, parse trees, and ambiguity: the syntactic layer
   above the lexer.
9. [09-bottom-up-parsing.md](09-bottom-up-parsing.md) — shift-reduce parsing,
   handles, viable prefixes, and LR(0) items.
10. [10-slr-parsing.md](10-slr-parsing.md) — the LR(0) automaton, First/Follow,
    and the SLR ACTION/GOTO table, end to end.

## Algorithms

Each page explains the algorithm conceptually, walks through a small
example by hand, and discusses correctness. The framework's
implementation-side notes are in
[`docs/architecture/algorithms/`](../architecture/algorithms/).

- [algorithms/thompson.md](algorithms/thompson.md) — _Thompson's
  construction_: regex → ε-NFA. Useful as a first introduction; the
  framework keeps it as a cross-validation reference.
- [algorithms/aho-followpos.md](algorithms/aho-followpos.md) — _Aho's
  followpos construction_: regex → DFA, directly. The algorithm the
  assignment requires.
- [algorithms/subset-construction.md](algorithms/subset-construction.md) —
  ε-NFA → DFA via _subset construction_ (a.k.a. _powerset construction_).
- [algorithms/minimization.md](algorithms/minimization.md) — _partition
  refinement_ (Moore / Hopcroft): collapses a DFA to its smallest
  equivalent.
- [algorithms/epsilon-union.md](algorithms/epsilon-union.md) — gluing
  several DFAs into one ε-NFA that recognises the union of their
  languages, while preserving the _which pattern matched_ information a
  lexer needs.
- [algorithms/first-follow.md](algorithms/first-follow.md) — computing the
  _FIRST_ and _FOLLOW_ sets to a fixed point (Aho §4.4.2).
- [algorithms/lr0-automaton.md](algorithms/lr0-automaton.md) — _closure_,
  _GOTO_, and the _canonical collection_ of LR(0) item sets.
- [algorithms/slr-table.md](algorithms/slr-table.md) — building the _SLR
  ACTION/GOTO table_ from the LR(0) automaton and the FOLLOW sets, and
  detecting conflicts.
- [algorithms/lr-parsing.md](algorithms/lr-parsing.md) — the table-driven
  _LR parsing_ loop: a stack of states recognising the input and emitting
  the reverse rightmost derivation.

## Other pages

- [glossary.md](glossary.md) — one-screen reference for the technical
  terms used throughout the wiki and the codebase.

## How to use this wiki

- **First read.** Go top-to-bottom. The numbered pages take ~30–45 minutes
  combined; the algorithm pages another hour.
- **As a reference.** Most pages have a _Cheat sheet_ near the top —
  defined terms, key formulas, and the operation's signature. If you only
  need a refresher, that's enough.
- **While reading code.** Each algorithm page links to its
  framework-specific counterpart in `docs/architecture/algorithms/`. Use
  the wiki page to understand _why_ the code does what it does, and the
  architecture page to find the function.

If something is unclear, that is a documentation bug — open an issue or
PR on the repo. The goal is for someone meeting these ideas for the first
time to walk out understanding them well enough to debug the code.
