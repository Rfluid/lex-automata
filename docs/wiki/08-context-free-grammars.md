# 08 — Context-free grammars

Pages 01–07 were about *regular* languages: what regular expressions and
finite automata can describe, and how the framework turns regexes into a
lexer. That is exactly the right power for *tokens* — identifiers, numbers,
operators. It is **not** enough for *structure*.

A finite automaton has finite memory. It cannot count to an arbitrary depth,
so it cannot check that every `(` has a matching `)` when nesting can be
arbitrarily deep. The classic proof (the pumping lemma for regular
languages) shows `{ (ⁿ )ⁿ | n ≥ 0 }` is **not** regular. Yet balanced
parentheses are the heart of every programming language's syntax. We need a
more powerful description: **context-free grammars** (CFGs), the subject of
the *parser* — part 2 of this framework.

This page introduces grammars, derivations, and parse trees. Page
[09](09-bottom-up-parsing.md) explains *bottom-up* parsing, and page
[10](10-slr-parsing.md) builds the SLR parser the assignment requires.

## Cheat sheet

| Term            | Meaning                                                                                  |
| --------------- | ---------------------------------------------------------------------------------------- |
| Grammar `G`     | A 4-tuple `(N, T, P, S)`: non-terminals, terminals, productions, start symbol.           |
| Terminal        | A symbol that appears in the input (a *token* from the lexer). Lowercase / literal here. |
| Non-terminal    | A symbol that stands for a *set of strings* and can be rewritten. Appears on a LHS.      |
| Production      | A rewrite rule `A → α`, where `A ∈ N` and `α ∈ (N ∪ T)*`.                                |
| Start symbol    | The non-terminal a full sentence derives from. First LHS in our file format.             |
| Derivation      | A sequence of rewrites `S ⇒ … ⇒ w` producing a terminal string `w`.                      |
| Sentential form | Any string of terminals/non-terminals reachable from `S` (a derivation step).            |
| Sentence        | A sentential form with **no** non-terminals — i.e. a string in `L(G)`.                    |
| `L(G)`          | The language of `G`: every sentence derivable from `S`.                                  |
| ε (`&`)         | The empty string. A production `A → &` is an *ε-production*.                              |

In this framework a symbol is a **non-terminal iff it appears on the
left-hand side of some production**; every other symbol in a body is a
**terminal**. No separate declaration is needed — see
[grammar-format.md](../reference/grammar-format.md).

## What a production means

A production `A → α` reads: "an `A` may be replaced by `α`." Several
productions for the same `A` are alternatives, written with `|`:

```
E → E + T | T
```

means `E → E + T` **or** `E → T`. Reading a grammar is reading a recursive
definition of a set of strings. `E → E + T | T` says: "an expression is an
expression, a `+`, and a term — or just a term." The self-reference (`E` on
both sides) is what gives a grammar its unbounded reach, the thing finite
automata lack.

## Derivations: how a grammar generates a string

Start from `S` and repeatedly replace one non-terminal using a production
until only terminals remain. Each replacement is a step, written `⇒`. For

```
E → E + T | T
T → T * F | F
F → ( E ) | id
```

one derivation of `id + id * id`:

```
E ⇒ E + T          (E → E + T)
  ⇒ T + T          (E → T)
  ⇒ F + T          (T → F)
  ⇒ id + T         (F → id)
  ⇒ id + T * F     (T → T * F)
  ⇒ id + F * F     (T → F)
  ⇒ id + id * F    (F → id)
  ⇒ id + id * id   (F → id)
```

### Leftmost and rightmost derivations

At each step we choose *which* non-terminal to expand. Two disciplined
choices matter:

- **Leftmost derivation** (`⇒ₗₘ`): always expand the leftmost non-terminal.
- **Rightmost derivation** (`⇒ᵣₘ`): always expand the rightmost
  non-terminal. Also called a *canonical* derivation.

Rightmost derivations are the ones bottom-up (LR/SLR) parsers care about: an
LR parser discovers a rightmost derivation **in reverse**. Hold onto that —
it is the central idea of page [09](09-bottom-up-parsing.md).

## Parse trees

A **parse tree** records the structure of a derivation while *forgetting the
order* in which non-terminals were expanded. The root is `S`; each interior
node is a non-terminal whose children, left to right, are the body of the
production used; leaves are terminals (or ε). The leaves read left to right
spell the derived string (the *yield*).

For `id + id * id` with the grammar above:

```
            E
          / | \
         E  +  T
         |   / | \
         T  T  *  F
         |  |     |
         F  F     id
         |  |
        id  id
```

The tree captures that `*` binds tighter than `+` (the `id * id` is grouped
into a single `T` before the `+` applies). That precedence is **built into
the grammar's shape**, not into any separate rule.

## Ambiguity

A grammar is **ambiguous** if some sentence has **two different parse trees**
(equivalently, two different leftmost derivations). The textbook example:

```
E → E + E | E * E | ( E ) | id
```

Here `id + id * id` has two trees — one grouping `(id + id) * id`, one
grouping `id + (id * id)`. The grammar does not say which, so it is
ambiguous.

Why it matters: a parser must produce *one* tree. Ambiguity shows up later
as a **conflict** in the parse table (page [10](10-slr-parsing.md)). Two
fixes:

1. **Rewrite** the grammar to encode precedence/associativity in its shape —
   the layered `E / T / F` grammar above is the unambiguous rewrite of the
   `E → E + E` one.
2. **Resolve** conflicts with declared precedence (what tools like yacc do).
   SLR, as the assignment scopes it, takes route 1: feed it an unambiguous
   grammar.

### The dangling-else

The most famous natural ambiguity:

```
S → if E then S | if E then S else S | other
```

`if a then if b then s1 else s2` — does the `else` bind to the first or
second `if`? Real languages pick "nearest `if`." Our demo grammar
([data/stmt.grammar](../../data/stmt.grammar)) sidesteps it by making `else`
**mandatory**, which removes the ambiguity entirely.

## The four pieces, on our file format

A grammar file ([grammar-format.md](../reference/grammar-format.md)) gives
all four components implicitly:

```
E ::= E + T | T      # productions for E   (E is the start symbol: first LHS)
T ::= T * F | F      # productions for T
F ::= ( E ) | id     # productions for F
```

- `N = { E, T, F }` — the symbols seen on a LHS.
- `T = { +, *, (, ), id }` — every other symbol in a body.
- `P` — the six productions (`|` expands to separate productions).
- `S = E` — the first LHS.
- `::=` is the file's spelling of `→`; `&` is ε.

The generator then **augments** `G` with `E' → E` so the parser has a unique
accept rule (page [10](10-slr-parsing.md)).

## Where this sits in the Chomsky hierarchy

Recall page [02](02-regular-languages.md): regular ⊂ context-free ⊂
context-sensitive ⊂ recursively-enumerable. CFGs are strictly more powerful
than regex — every regular language is context-free, but `{ (ⁿ )ⁿ }` is
context-free and not regular. That extra power is exactly nested structure,
and it is recognised not by a finite automaton but by a finite automaton
**plus a stack** — a *pushdown automaton*. An LR parser **is** a pushdown
automaton driven by a table; building that table is what part 2 does.

## Up next

- [09-bottom-up-parsing.md](09-bottom-up-parsing.md) — shift-reduce parsing,
  handles, and why a stack + a DFA of "items" recognises a CFG.
- [10-slr-parsing.md](10-slr-parsing.md) — the LR(0) automaton, First/Follow,
  and the SLR table the assignment requires.
