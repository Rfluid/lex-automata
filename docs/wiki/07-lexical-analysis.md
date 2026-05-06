# 07 — Lexical analysis

A **lexical analyzer** (lexer, scanner, tokenizer) is the first phase of
a compiler. Its job is mechanical:

1. Read the source text character by character.
2. Group consecutive characters into the largest meaningful unit it
   knows about.
3. Tag each unit with which kind of pattern it matched.
4. Emit the resulting *tokens* to the next compiler phase (the parser).
5. Report an error if it reaches characters that don't form any valid
   pattern.

The patterns ("an identifier looks like…", "an integer literal looks
like…", "this is the keyword `if`") are exactly what regular expressions
are good at describing. Recognising the patterns at runtime is exactly
what finite automata are good at. The whole pipeline is the marriage of
the previous six pages of theory.

This page nails down the vocabulary, the longest-match rule that drives
real lexers, and how the framework's six pipeline stages fit together.

## Cheat sheet — terminology

| Term       | Meaning                                                                                       |
| ---------- | --------------------------------------------------------------------------------------------- |
| Pattern    | The regex that describes a class of lexemes (e.g. `[a-zA-Z][a-zA-Z0-9]*` is the *id* pattern). |
| Lexeme     | A specific substring of the source that matches some pattern (e.g. `count`, `42`, `;`).        |
| Token      | A pair `<lexeme, pattern-name>` — the lexer's output unit.                                     |
| Token kind | Same as pattern name — the *category* the lexeme belongs to.                                   |

The assignment writes tokens as `<lexema, padrão>` and uses
`<lexema, erro!>` when no pattern matches. We use the same convention.

So if the input is `count = 42` and the patterns are `id`, `op`, `num`:

```text
<count, id>
<=, op>
<42, num>
```

The lexer doesn't care what `count` *means*. It just classifies it.

## What a lexer is *not*

It's worth pinning these down so the scope is clear:

- **Not a parser.** A parser handles nested structure, balanced parens,
  and any rule that requires unbounded memory. Lexers stay regular.
  Things like "matched parentheses to arbitrary depth" are *not* a
  lexer's job — they go to the parser.
- **Not a type-checker.** A lexer says "this is an identifier"; whether
  it's a *valid* one — declared, well-typed, in scope — is a later
  phase.
- **Not aware of meaning.** `if`, `else`, `while`, and most keywords are
  often handled by the lexer in two steps: first match as identifier,
  then post-process to upgrade reserved words. Some lexers add explicit
  patterns for keywords (with higher priority than `id`); both designs
  work.

## The two interfaces this framework exposes

The assignment splits the system into two interfaces; the rest of the
docs follow that split.

### Generator interface — *build the lexer*

> Input: a file of named regexes (the regex-defs file).
> Output: a *lex table* (an implicit DFA representation) that can
> be saved and reused.

This is a one-time operation per language. You write the regexes once,
build the table once, and reuse the table for every program you want to
tokenize.

### Execution interface — *run the lexer*

> Input: a lex table + a source text.
> Output: a list of tokens, plus error tokens for any unmatched
> characters.

This runs once per source program. It's the hot path — you want it
linear in input size.

## How patterns are matched at runtime

Two questions arise the moment you have more than one pattern:

1. **When more than one pattern can match the same lexeme**, which wins?
2. **When a pattern can match a short prefix and a longer one**, which
   length wins?

The standard answers, used by every classical lexer including this one:

### Longest match (a.k.a. maximal munch)

At every position, take the *longest* prefix of the remaining input
that any pattern can match. That's the lexeme.

Why longest? Because shorter prefixes generally turn the input into
nonsense. Matching `==` as a single `==` token is correct; matching it
as two `=` tokens would force the parser to disambiguate at parse time,
which is exactly what the lexer is trying to spare it.

### Earliest declared pattern wins ties

When two patterns match the same longest prefix, the one **declared
first in the regex-defs file** wins. This is the assignment's implicit
rule and matches the convention used by classical tools (lex, flex).

Why declaration order? Because it lets you put more-specific patterns
above more-general ones. For example:

```text
if:    if
id:    [a-zA-Z][a-zA-Z0-9]*
```

Both `if` and `id` match the lexeme `if`. The earlier-declared `if`
pattern wins, so the lexer emits `<if, if>` (a keyword token) rather
than `<if, id>` (an identifier).

If `id` had been declared first, the keyword `if` would be classified
as an identifier — almost always wrong.

## How the framework implements those rules

The "longest match" rule lives in the **runtime driver** (Stage 7 of
the pipeline; see
[`docs/architecture/pipeline.md`](../architecture/pipeline.md) §7). The
driver does:

```text
1. Skip whitespace.
2. Start in the DFA's start state, cursor at current input position.
3. Walk the DFA forward, advancing the cursor one character at a time.
4. Each time you reach a final state, remember (cursor position, pattern).
5. When the DFA can't take another transition, emit the *last* remembered
   match (longest, since cursor was monotonically increasing).
6. Advance the cursor past the matched lexeme. Repeat from step 1.
7. If no match was ever recorded but you consumed at least one
   character, emit <consumed, erro!>.
```

The "earliest declared pattern wins" rule lives in the **determinization
stage** (Stage 5). When subset construction merges several NFA final
states into a single DFA state, that DFA state ends up tagged with the
pattern name of the *earliest declared* original pattern. After that
point, the runtime never has to think about ties — there is exactly one
pattern label per DFA final state.

This separation is the key idea behind a *fast* lexer. All the policy
decisions about ambiguity are baked into the DFA at *generation* time.
At *execution* time the DFA is just a state machine, walked once per
character, no decisions to make.

## The six stages of the generator, retold

The pipeline diagram from
[`docs/architecture/pipeline.md`](../architecture/pipeline.md) is:

```text
src ─▶ parse ─▶ Aho ─▶ minimize ─▶ ε-union ─▶ subset ─▶ tabulate ─▶ table
```

Now that we have the theory, here is *why* each stage is there:

| Stage         | Algorithm                  | What it does                                               | Why                                                                   |
| ------------- | -------------------------- | ---------------------------------------------------------- | --------------------------------------------------------------------- |
| 1. Parse      | Recursive descent          | regex-defs text → list of (name, AST)                      | All later stages take ASTs, not strings.                              |
| 2. Aho        | followpos construction     | one AST → one DFA                                          | Direct regex → DFA, as the assignment requires.                       |
| 3. Minimize   | partition refinement       | one DFA → smaller equivalent DFA                           | Keeps the union small.                                                |
| 4. ε-union    | fresh start + ε-edges      | several DFAs → one ε-NFA                                   | Combines patterns into a single recogniser, preserving labels.        |
| 5. Subset     | subset construction        | ε-NFA → DFA                                                | The runtime needs determinism; also where tie-breaking happens.        |
| 6. Tabulate   | array layout               | DFA → flat lex-table struct                                | `O(1)` lookup at runtime.                                              |

Then the runtime adds the seventh stage:

| Stage      | Algorithm        | What it does                                | Why                                              |
| ---------- | ---------------- | ------------------------------------------- | ------------------------------------------------ |
| 7. Tokenize | longest-match driver | source text + lex table → list of tokens | Apply the policy decisions above on real input.  |

Each algorithmic stage has its own page in this wiki, covering theory
and a worked example, and a corresponding page in
[`docs/architecture/algorithms/`](../architecture/algorithms/) covering
the implementation.

## Worked example — small lexer end-to-end

Take the assignment's first example, the regex-defs file:

```text
id:  [a-zA-Z]([a-zA-Z] | [0-9])*
num: [1-9]([0-9])* | 0
```

And source input:

```text
a 0 teste 21
```

Stage 1 — Parse. We get two ASTs, one per definition.

Stage 2 — Aho. Two DFAs, one per AST. `D_id` recognises identifiers,
`D_num` recognises numbers. Each is small (≈3–5 states).

Stage 3 — Minimize. Each DFA is minimized separately; for these inputs
they are already minimal so nothing changes.

Stage 4 — ε-union. Fresh start `q0` with two ε-edges, one to each DFA's
start. Final states of `D_id` keep the label `id`; those of `D_num`
keep `num`. The result is a single ε-NFA.

Stage 5 — Subset. The ε-NFA is determinized into one DFA. Final states
inherit `id` or `num` according to which sub-DFA they came from. There
is no overlap between the languages here, so no tie-breaking is
needed.

Stage 6 — Tabulate. The DFA is flattened into a transition table indexed
by `(state, char)`.

Stage 7 — Tokenize. The driver walks the table over the source:

```text
position 0: 'a'           → final, pattern=id    [longest match: 1 char "a"]
position 2: '0'           → final, pattern=num   [longest match: 1 char "0"]
position 4: 't'           → 'teste' all readable [longest match: 5 chars "teste"]
position 10: '2', '1'     → both readable        [longest match: 2 chars "21"]
```

emitting:

```text
<a, id>
<0, num>
<teste, id>
<21, num>
```

This matches the assignment's expected output.

## Common errors a lexer reports

The framework emits `<lexema, erro!>` when the longest-match driver
cannot match any prefix of the next non-whitespace input. Real-world
causes:

- Unknown character. Source contains `@` but no pattern includes it.
- Bad numeric literal. e.g. `00xyz` if `num` is `[1-9][0-9]* | 0` —
  parses `0` as a token, then `0xyz` is unmatched (since `0xyz` doesn't
  match `id` either).
- Truncated string literal. (Out of scope for this assignment, but
  illustrative.)

The error token still advances the cursor past the offending lexeme so
that lexing can continue and report all errors in one pass — a basic
form of error recovery.

## Up next

You now have the conceptual story end-to-end. The remaining pages are
the algorithm details, one per pipeline stage. They are independent of
each other — read them in any order — but the recommended sequence is:

1. [algorithms/thompson.md](algorithms/thompson.md) — gentle intro to
   regex → automaton.
2. [algorithms/aho-followpos.md](algorithms/aho-followpos.md) — the
   construction the assignment requires.
3. [algorithms/subset-construction.md](algorithms/subset-construction.md)
   — NFA → DFA.
4. [algorithms/minimization.md](algorithms/minimization.md) — DFA → minimal
   DFA.
5. [algorithms/epsilon-union.md](algorithms/epsilon-union.md) — combining
   per-pattern DFAs into a single recogniser.
