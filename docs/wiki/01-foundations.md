# 01 — Foundations: alphabets, strings, languages

Every page later in this wiki assumes you can read and use the vocabulary
introduced here. None of these definitions are deep — they are mostly
about giving precise names to ordinary objects.

## Cheat sheet

| Concept      | Notation     | What it is                                            |
| ------------ | ------------ | ----------------------------------------------------- | --- | --------------------------- | --- | ----- |
| Alphabet     | `Σ` (Sigma)  | A finite, non-empty set of symbols.                   |
| Symbol       | `a, b, c, …` | A single element of `Σ`.                              |
| String       | `w`          | A finite sequence of symbols from `Σ`. Order matters. |
| Empty string | `ε` (or `&`) | The string of length zero.                            |
| Length       | `            | w                                                     | `   | Number of symbols in `w`. ` | ε   | = 0`. |
| `Σ*`         | "sigma star" | The set of _all_ strings over `Σ`, including `ε`.     |
| Language     | `L`          | A subset of `Σ*` — i.e. some collection of strings.   |

This codebase writes ε as the literal character **`&`**, because that's
the convention the assignment uses. The wiki uses `ε` in math and `&` in
inputs to the parser; the two are interchangeable.

## Alphabets and symbols

An **alphabet** `Σ` is just a set of symbols you've decided to work with.
It must be finite. Common examples:

- `Σ = {0, 1}` — the binary alphabet.
- `Σ = {a, b}` — the toy alphabet used in textbook examples.
- `Σ = {a, b, c, …, z}` — lower-case ASCII letters.
- The set of printable ASCII characters — what a real lexer might see.

A **symbol** is a single element of `Σ`. The framework treats symbols as
Rust `char`s; character classes like `[a-z]` are just shorthand for
"any one of the symbols `a`, `b`, `c`, …, `z`".

## Strings

A **string** (a.k.a. _word_) is a finite sequence of symbols. We usually
write it by juxtaposition with no commas, so over `Σ = {a, b}`:

```text
ε        // the empty string
a
b
ab
aabba
```

The **length** of a string `w`, written `|w|`, is the number of symbols
in it. `|ε| = 0`, `|a| = 1`, `|aabba| = 5`.

### Concatenation

If `u` and `v` are strings, their **concatenation** `uv` is just `u`
followed by `v`. So if `u = ab` and `v = ba`, then `uv = abba`.

Concatenation has these properties:

- _Associative_: `(uv)w = u(vw)`.
- _Identity element_: `εw = wε = w`. The empty string is the identity.
- _Not commutative_: `ab ≠ ba`.

### Powers

`w^n` means _`w` concatenated with itself `n` times_:

- `w^0 = ε`
- `w^1 = w`
- `w^n = w · w^{n-1}` for `n ≥ 1`

So `(ab)^3 = ababab` and `(ab)^0 = ε`.

### Substrings, prefixes, suffixes

Given `w = abcde`:

- A **prefix** is what `w` starts with: `ε, a, ab, abc, abcd, abcde`.
- A **suffix** is what `w` ends with: `ε, e, de, cde, bcde, abcde`.
- A **substring** is any contiguous slice: `bcd`, `c`, `ε`, etc.

The empty string is a prefix, suffix, and substring of every string.

## Σ\* — the set of all strings

`Σ*` ("sigma star") is the set of every finite string over `Σ`, including
`ε`. It is **always infinite** (assuming `Σ` is non-empty), even though
`Σ` itself is finite.

For `Σ = {a, b}`:

```text
Σ* = { ε, a, b, aa, ab, ba, bb, aaa, aab, aba, …, ababbab, … }
```

`Σ+` is the same thing minus `ε`: `Σ+ = Σ* \ {ε}` — the set of
_non-empty_ strings.

## Languages

A **language** `L` over `Σ` is just a subset of `Σ*`. That's it — any
collection of strings is a language. Different examples:

- `L = ∅` — the empty language. No strings.
- `L = {ε}` — the language whose only string is the empty string.
  _(These are not the same!)_
- `L = {a, ab, abb, abbb, abbbb, …}` — strings starting with `a` followed
  by zero or more `b`s.
- `L = { w ∈ {a,b}* : |w| is even }` — all even-length strings.
- `L = { binary strings that, read as a number, are prime }` — yes,
  that's a language too. Most languages are not "describable" — but the
  ones we care about in this course are.

Languages can be infinite (most are) or finite. `L = {a, ab, abb}` is a
language; so is `L = ∅`.

### Operations on languages

We can combine languages just like we combine sets, plus a couple of
operations specific to strings:

| Operation        | Definition                                  | Notation             |
| ---------------- | ------------------------------------------- | -------------------- |
| Union            | strings in _either_ `L1` or `L2`            | `L1 ∪ L2`            |
| Intersection     | strings in _both_                           | `L1 ∩ L2`            |
| Complement       | `Σ*` minus `L`                              | `L̄` or `Σ* \ L`      |
| Concatenation    | `{ uv : u ∈ L1, v ∈ L2 }`                   | `L1 · L2` or `L1 L2` |
| Power            | `L^0 = {ε}`, `L^n = L · L^{n-1}`            | `L^n`                |
| Kleene closure   | `L^0 ∪ L^1 ∪ L^2 ∪ …` — zero or more copies | `L*`                 |
| Positive closure | `L^1 ∪ L^2 ∪ …` — one or more copies        | `L+`                 |

A few worth pausing on:

- **Concatenation of languages** is _every possible_ concatenation, one
  string from each set. If `L1 = {a, b}` and `L2 = {c, d}` then
  `L1 · L2 = {ac, ad, bc, bd}`.
- **`L*`** is the most important operation in the wiki. It contains `ε`
  (because of `L^0`) and any concatenation of any number of `L`-strings.
  `{a}* = {ε, a, aa, aaa, …}`. `∅* = {ε}` (yes — the closure of nothing
  is `{ε}`, because `L^0 = {ε}` always).

These three operations — **union**, **concatenation**, and **Kleene
closure** — are exactly the operations we'll need to build _regular
expressions_ in [03-regular-expressions.md](03-regular-expressions.md).

## Sanity check

Convince yourself of each of the following before moving on:

1. `ε ≠ ∅`. The empty string is one specific string of length zero. The
   empty language is a set with no strings in it at all. `{ε}` is a
   language containing one string; `∅` is a language containing none.
2. `|Σ*|` is infinite, but `|Σ|` is finite. The same alphabet generates
   infinitely many strings.
3. `L · {ε} = L`, but `L · ∅ = ∅`. Concatenating with the language
   containing only the empty string is a no-op; concatenating with the
   empty language gives nothing.
4. `(L*)* = L*`. Iterating Kleene closure once is the same as iterating
   it many times — every string in the left side is already a
   concatenation of `L`-strings, hence already in `L*`.

If those feel obvious, you have the vocabulary you need. Continue with
[02-regular-languages.md](02-regular-languages.md), where we pick out the
specific subset of languages we can actually compute with.
