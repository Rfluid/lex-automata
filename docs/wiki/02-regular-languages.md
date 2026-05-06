# 02 — Regular languages

In [01-foundations.md](01-foundations.md) we said a *language* is just a
set of strings. Most languages are too complicated to compute with in any
practical sense. The **regular** languages are a well-behaved subset
that:

- can be described compactly (by a *regular expression*),
- can be recognised by a tiny machine with finite memory (a *finite
  automaton*), and
- are closed under most natural operations.

That triple — *describe, recognise, combine* — is what makes them the
right tool for the job of a lexical analyzer.

## Cheat sheet

| Term                | Definition                                                                         |
| ------------------- | ---------------------------------------------------------------------------------- |
| Regular language    | One that can be described by a regular expression *(equivalently, by a DFA / NFA)*.|
| Regular set         | Same thing. "Regular set" and "regular language" are interchangeable.              |
| Closed under op `⊗` | If `L1` and `L2` are regular, then `L1 ⊗ L2` is also regular.                      |

## Three equivalent definitions

A language `L ⊆ Σ*` is **regular** iff *any* of the following hold; the
three are provably equivalent (we show the constructions in
[06-equivalences.md](06-equivalences.md)):

1. There is a **regular expression** that denotes `L`. *(Inductive
   definition; see below.)*
2. There is a **deterministic finite automaton** (DFA) that accepts
   exactly the strings in `L`.
3. There is a **non-deterministic finite automaton** (NFA), with or
   without ε-transitions, that accepts exactly the strings in `L`.

Different proofs prefer different definitions. For *building* a lexer we
mostly use (1) → (2) directly — that's what Aho's followpos construction
does — but the path through NFAs (Thompson's construction + subset
construction) is the classic textbook route, and the framework keeps it
as a cross-check.

## Inductive definition (regex flavour)

This is one half of definition (1) above, written as a recipe that
generates exactly the regular languages over `Σ`:

**Base cases.**

- `∅` is regular.
- `{ε}` is regular.
- For every symbol `a ∈ Σ`, the singleton language `{a}` is regular.

**Inductive cases.** If `L1` and `L2` are regular, so are:

- `L1 ∪ L2` (union)
- `L1 · L2` (concatenation)
- `L1*` (Kleene closure)

**Closure principle.** A language is regular iff it can be built by some
finite chain of these rules. Nothing else is regular.

The three operations — union, concatenation, Kleene closure — are
sometimes called the **regular operations**. They map regular languages
to regular languages, by construction.

## Examples

### Regular

- `{a}` — base case.
- `{ab, ba}` — union of two singletons, each formed by concatenation.
- `{a^n : n ≥ 0} = {a}*` — one Kleene closure on top of a singleton.
- `{w ∈ {a,b}* : w ends in abb}` — describable as `(a|b)* abb`.
- Identifiers (letter followed by letters or digits, any length).
- Decimal integer literals.
- Any *finite* language is regular: list its strings, union them.

If a real-world lexer cares about it, it is almost always regular. The
cases where you want context-free power show up at the parser, not at
the tokenizer.

### Not regular

These are **not** regular and cannot be matched by a finite automaton:

- `{a^n b^n : n ≥ 0}` — same number of `a`s as `b`s, in order. A finite
  automaton has only finitely many states; it cannot count arbitrarily
  high.
- `{ww : w ∈ {a,b}*}` — strings that are exactly two copies of some
  string. Same problem: needs unbounded memory.
- Balanced parentheses of arbitrary depth.

The standard tool for proving non-regularity is the **pumping lemma** —
out of scope for this wiki, but worth knowing the name. The intuition is
*"a finite automaton has at most `|Q|` states, so on any sufficiently
long input it must repeat a state — and that repetition can be pumped
without changing acceptance"*.

## Closure properties

These are the operations we will rely on when building the lexer. *All
of them preserve regularity.* If `L1` and `L2` are regular over `Σ`,
then so are:

| Operation                   | Notes                                                                |
| --------------------------- | -------------------------------------------------------------------- |
| `L1 ∪ L2` (union)           | Used by the lex generator to combine per-pattern DFAs.               |
| `L1 ∩ L2` (intersection)    | Useful in proofs; not directly used by this framework.               |
| `Σ* \ L1` (complement)      | Total DFA + flip the final-state set.                                |
| `L1 · L2` (concatenation)   | Used implicitly by every regex with juxtaposition.                   |
| `L1*` (Kleene closure)      | The whole point of `*` in the regex syntax.                          |
| Reversal `L1^R`             | Take every string in `L1` and reverse it.                            |
| Homomorphism / substitution | Map symbols to strings; apply pointwise.                             |

The proofs are all *constructive*: given automata for `L1` and `L2`, one
builds an automaton for the combined language. We do exactly that for
union in [algorithms/epsilon-union.md](algorithms/epsilon-union.md).

## Why "regular"?

Two reasons that explain the name and the importance:

1. **Tight expressivity.** Regular languages are the smallest class of
   languages that contains `∅`, `{ε}`, every singleton `{a}`, and is
   closed under union, concatenation, and Kleene closure. They are
   exactly *what regular expressions can describe*.
2. **Tight machine model.** Regular languages are exactly *what a finite
   automaton can recognise* — a machine with constant memory that scans
   the input left-to-right once. So if your problem is regular, you can
   solve it in linear time and constant space. That's the asymptotics a
   tokenizer wants.

## The Chomsky hierarchy (briefly)

For context, regular languages are the lowest tier in a four-level
classification of formal languages:

| Tier | Class                | Recognised by                  | Generated by              |
| ---- | -------------------- | ------------------------------ | ------------------------- |
| 3    | Regular              | Finite automaton               | Regular grammar / regex   |
| 2    | Context-free         | Pushdown automaton             | Context-free grammar      |
| 1    | Context-sensitive    | Linear-bounded Turing machine  | Context-sensitive grammar |
| 0    | Recursively enumerable | Turing machine               | Unrestricted grammar      |

Each tier strictly contains the one below it. Tokenizers operate at
tier 3 (regular). Parsers (the next phase of a compiler, after the
lexer) operate at tier 2 (context-free). Beyond that is theory of
computation, not compiler construction.

The framework only ever deals with tier 3.

## Up next

The next page nails down precisely *what regex syntax means*, so that
when we say "the regex `(a|b)* abb` denotes the language of strings
ending in `abb`" you have a formal grounding for that claim. Continue
with [03-regular-expressions.md](03-regular-expressions.md).
