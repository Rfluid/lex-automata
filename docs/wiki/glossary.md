# Glossary

One-screen reference for the technical terms used throughout this wiki
and the codebase. Every entry links to the page where the concept is
introduced.

## A

- **Accept (a string).** A finite automaton accepts a string `w` if,
  starting at the start state and reading all of `w`, it can land in
  some final state. For a DFA this is unique; for an NFA it suffices
  that _some_ sequence of state choices works. See
  [04-finite-automata.md](04-finite-automata.md).
- **Aho's followpos construction.** A direct regex → DFA construction
  that bypasses the NFA stage. The assignment requires this. See
  [algorithms/aho-followpos.md](algorithms/aho-followpos.md).
- **Alphabet (`Σ`).** A finite, non-empty set of symbols. See
  [01-foundations.md](01-foundations.md).
- **Alternation.** The `|` regex operator. `a | b` denotes the language
  containing both `a` and `b`. See
  [03-regular-expressions.md](03-regular-expressions.md).
- **Ambiguity (in lexing).** When two patterns can match the same
  lexeme. Resolved by the _first declared pattern wins_ rule. See
  [07-lexical-analysis.md](07-lexical-analysis.md).
- **AST (Abstract Syntax Tree).** A tree representation of a parsed
  regex. The framework's regex parser produces an AST that the later
  stages consume. See [03-regular-expressions.md](03-regular-expressions.md).
- **Automaton.** A finite machine that recognises a language. The plural
  is _automata_.

## C

- **Character class (`[...]`).** A regex syntax for "any one of these
  characters". Internally expanded into an alternation of literals.
  See [03-regular-expressions.md](03-regular-expressions.md).
- **Closure (Kleene).** The `*` regex operator. `r*` denotes zero or
  more concatenated copies of strings in `L(r)`. See
  [01-foundations.md](01-foundations.md).
- **Closure properties.** Operations under which a language class is
  closed: e.g. regular languages are closed under union, concatenation,
  Kleene closure, intersection, complement. See
  [02-regular-languages.md](02-regular-languages.md).
- **Concatenation.** Stringing two strings together: `uv`. As a regex
  operator, juxtaposition denotes concatenation. See
  [01-foundations.md](01-foundations.md).
- **Co-reachable.** A state from which some final state can be reached.
  Non-co-reachable states are _dead_. See
  [04-finite-automata.md](04-finite-automata.md).

## D

- **DFA (Deterministic Finite Automaton).** A finite automaton whose
  transition function returns _exactly one_ state per `(state, symbol)`
  pair. See [04-finite-automata.md](04-finite-automata.md).
- **Dead state.** A non-co-reachable state — once you enter, you can
  never reach a final state. Equivalent to a sink. See
  [04-finite-automata.md](04-finite-automata.md).
- **Determinization.** The act of converting an NFA into an equivalent
  DFA. The standard algorithm is _subset construction_. See
  [algorithms/subset-construction.md](algorithms/subset-construction.md).
- **Distinguishable (states).** States `p` and `q` are distinguishable
  iff some input string leads one to a final state and the other to a
  non-final state. The negation of equivalence. See
  [algorithms/minimization.md](algorithms/minimization.md).

## E

- **ε (epsilon).** The empty string — the unique string of length zero.
  Written `&` in this framework's input syntax (course convention).
  See [01-foundations.md](01-foundations.md).
- **ε-closure.** Given an NFA state `s`, the set of all states reachable
  from `s` by ε-transitions only, including `s`. Lifted to a set:
  `ε-closure(T) = ⋃ ε-closure(s)`. See
  [05-epsilon-nfa.md](05-epsilon-nfa.md).
- **ε-NFA.** An NFA with ε-transitions allowed. Recognises exactly the
  same languages as plain NFAs and DFAs. See
  [05-epsilon-nfa.md](05-epsilon-nfa.md).
- **ε-transition.** An edge in an automaton labelled with `ε` — taken
  without consuming input. See [05-epsilon-nfa.md](05-epsilon-nfa.md).
- **ε-union.** The framework-specific construction that combines
  several DFAs into one ε-NFA recognising the union of their languages,
  with each pattern's identity preserved. See
  [algorithms/epsilon-union.md](algorithms/epsilon-union.md).
- **Equivalence (states).** `p ≡ q` iff for every input string `w`,
  `δ̂(p, w) ∈ F` iff `δ̂(q, w) ∈ F`. Future inputs cannot tell them
  apart. See [algorithms/minimization.md](algorithms/minimization.md).
- **Equivalence (DFAs / NFAs).** Two automata are equivalent iff
  `L(M1) = L(M2)`.
- **Equivalent (regex).** Two regexes `r1`, `r2` are equivalent iff
  `L(r1) = L(r2)`.

## F

- **Final state (a.k.a. accepting state).** A state such that, when the
  automaton ends in it after reading the input, the input is accepted.
  Conventionally drawn with a double circle. See
  [04-finite-automata.md](04-finite-automata.md).
- **`firstpos`.** In Aho's construction, the set of leaf positions
  that can begin a string in `L(node)`. See
  [algorithms/aho-followpos.md](algorithms/aho-followpos.md).
- **`followpos`.** In Aho's construction, the set of leaf positions
  that can immediately follow position `i` in some accepting string.
  See [algorithms/aho-followpos.md](algorithms/aho-followpos.md).

## H

- **Hopcroft's algorithm.** An `O(|Σ| n log n)` partition-refinement
  algorithm for DFA minimization. See
  [algorithms/minimization.md](algorithms/minimization.md).

## K

- **Kleene closure.** The `*` operator. See _Closure (Kleene)_.
- **Kleene's theorem.** Regex, ε-NFA, NFA, and DFA all describe exactly
  the regular languages. See [06-equivalences.md](06-equivalences.md).

## L

- **`lastpos`.** In Aho's construction, the set of leaf positions
  that can end a string in `L(node)`. See
  [algorithms/aho-followpos.md](algorithms/aho-followpos.md).
- **Language (`L`).** Any subset of `Σ*` — a set of strings. See
  [01-foundations.md](01-foundations.md).
- **Length (`|w|`).** The number of symbols in a string. `|ε| = 0`.
- **Lex table.** The framework's runtime representation of the lexer:
  a state-by-symbol transition table plus per-state final-pattern
  labels. See [`docs/architecture/pipeline.md`](../architecture/pipeline.md) §6.
- **Lexer / Lex / Lexical analyzer / Scanner / Tokenizer.**
  Interchangeable names for the program that turns source text into a
  stream of tokens. See [07-lexical-analysis.md](07-lexical-analysis.md).
- **Lexeme.** A specific substring of the source that matches some
  pattern. The first half of a `<lexeme, pattern>` token. See
  [07-lexical-analysis.md](07-lexical-analysis.md).
- **Longest match (a.k.a. maximal munch).** The lex driver picks the
  longest prefix of the remaining input that any pattern can match.
  See [07-lexical-analysis.md](07-lexical-analysis.md).

## M

- **Minimal DFA.** The DFA recognising a given language with the fewest
  possible states. Unique up to state renaming. See
  [algorithms/minimization.md](algorithms/minimization.md).
- **Move (`move(T, a)`).** Set of NFA states reachable from any state
  in `T` by a single `a`-transition. Used in subset construction. See
  [algorithms/subset-construction.md](algorithms/subset-construction.md).
- **Myhill–Nerode theorem.** A language is regular iff it has finitely
  many "right equivalence classes" under the indistinguishability
  relation. Equivalently, iff some DFA recognises it. The minimum DFA
  has one state per equivalence class. (Mentioned, not proved, in the
  wiki.)

## N

- **NFA (Non-deterministic Finite Automaton).** A finite automaton
  whose transition function returns _a set_ of next states (possibly
  empty, possibly several). See
  [04-finite-automata.md](04-finite-automata.md).
- **Nullable.** In Aho's construction, an attribute on AST nodes:
  `nullable(n)` is true iff `L(n)` contains `ε`. See
  [algorithms/aho-followpos.md](algorithms/aho-followpos.md).

## P

- **Partition refinement.** The minimization algorithm that starts with
  a coarse partition (`{F, Q \ F}`) and iteratively splits blocks until
  no two states in the same block are distinguishable. See
  [algorithms/minimization.md](algorithms/minimization.md).
- **Pattern.** The regex that describes a class of lexemes (e.g.
  identifiers). The "name" half of a `<lexeme, pattern>` token. See
  [07-lexical-analysis.md](07-lexical-analysis.md).
- **Position.** In Aho's construction, the index of a non-ε leaf in the
  augmented regex. See
  [algorithms/aho-followpos.md](algorithms/aho-followpos.md).
- **Powerset construction.** Synonym for _subset construction_.
- **Prefix.** A string `u` is a prefix of `w` iff `w = uv` for some
  `v`. Includes `ε` and `w`. See
  [01-foundations.md](01-foundations.md).

## R

- **Reachable (state).** A state for which some input string drives the
  automaton from the start to it. Unreachable states have no effect on
  the language. See [04-finite-automata.md](04-finite-automata.md).
- **Regex / Regular expression / ER.** A piece of syntax that denotes a
  regular language. See
  [03-regular-expressions.md](03-regular-expressions.md).
- **Regular language.** A language that satisfies any of the equivalent
  conditions in Kleene's theorem. See
  [02-regular-languages.md](02-regular-languages.md).

## S

- **Sigma star (`Σ*`).** The set of all finite strings over `Σ`,
  including `ε`. Always infinite for non-empty `Σ`. See
  [01-foundations.md](01-foundations.md).
- **Sink state.** A non-final state with all transitions looping back
  to itself. Used to make a partial DFA total. See
  [04-finite-automata.md](04-finite-automata.md).
- **Start state (`q0`).** Where an automaton begins processing each
  input string. See [04-finite-automata.md](04-finite-automata.md).
- **String (a.k.a. word).** A finite sequence of symbols. See
  [01-foundations.md](01-foundations.md).
- **Subset construction.** The standard algorithm for converting an NFA
  (or ε-NFA) into an equivalent DFA. Each DFA state is a set of NFA
  states. See
  [algorithms/subset-construction.md](algorithms/subset-construction.md).
- **Substring.** A contiguous slice of a string. Includes `ε` and the
  whole string.
- **Suffix.** A string `v` is a suffix of `w` iff `w = uv`. Includes
  `ε` and `w`.
- **Symbol.** A single element of the alphabet. In code, usually a
  Rust `char`. See [01-foundations.md](01-foundations.md).

## T

- **Thompson's construction.** A regex → ε-NFA construction by
  structural induction on the regex. The framework keeps it as a
  cross-validation reference. See
  [algorithms/thompson.md](algorithms/thompson.md).
- **Token.** A `<lexeme, pattern_name>` pair emitted by the lexer.
  Or `<lexeme, "erro!">` if no pattern matches.
  See [07-lexical-analysis.md](07-lexical-analysis.md).
- **Total DFA.** A DFA whose transition function is defined for every
  `(state, symbol)` pair. See
  [04-finite-automata.md](04-finite-automata.md).
- **Transition function (`δ`).** The rule for moving between states on
  a given input symbol. `δ : Q × Σ → Q` for DFAs; `δ : Q × Σ → 2^Q` for
  NFAs; `δ : Q × (Σ ∪ {ε}) → 2^Q` for ε-NFAs. See
  [04-finite-automata.md](04-finite-automata.md).
- **Trim.** A DFA from which all unreachable states have been removed.
  Most constructions are trim by accident.

## U

- **Union (of languages).** `L1 ∪ L2 = { w : w ∈ L1 or w ∈ L2 }`.
  Regular languages are closed under union. See
  [02-regular-languages.md](02-regular-languages.md).

## W

- **Word.** Synonym for _string_.
