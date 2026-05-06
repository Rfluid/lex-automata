# lex-automata documentation

Documentation for the `lex-automata` lexical-analyzer-generator framework. The
original assignment statement is preserved verbatim in
[`statement/main.md`](../statement/main.md); these docs describe how the
framework satisfies it.

## Learning the theory

If you are new to formal languages, finite automata, or lexical
analysis, start at the **wiki**: a top-to-bottom pedagogical
introduction to every concept and algorithm the framework uses.

- [wiki/README.md](wiki/README.md) — index, recommended reading order.

The wiki is the *what and why*; the rest of `docs/` is the *how this
codebase implements it*. They cross-reference each other.

## Getting started

- [installation.md](getting-started/installation.md) — toolchain, build,
  install, optional dev tools.
- [usage.md](getting-started/usage.md) — end-to-end CLI walkthrough.
- [examples.md](getting-started/examples.md) — the two worked examples from
  the assignment.

## Architecture

- [overview.md](architecture/overview.md) — crate layout, module map, public
  surface.
- [pipeline.md](architecture/pipeline.md) — stage-by-stage from regex
  definitions to token stream, with invariants between stages.
- Algorithms (one page per construction):
    - [regex-to-dfa.md](architecture/algorithms/regex-to-dfa.md) — Aho's
      followpos construction (ER → DFA).
    - [minimization.md](architecture/algorithms/minimization.md) — partition
      refinement (Hopcroft).
    - [union.md](architecture/algorithms/union.md) — ε-union of automata.
    - [determinization.md](architecture/algorithms/determinization.md) —
      subset construction (NFA → DFA).

## Reference

- [cli.md](reference/cli.md) — full CLI reference for `lex-automata`.
- [input-format.md](reference/input-format.md) — grammar of the
  regex-definitions input file.
- [output-format.md](reference/output-format.md) — token list and lex-table
  serialization formats.
- [notation.md](reference/notation.md) — symbols and operators (`&` for ε,
  `*`, `+`, `?`, `|`, `[a-z]`).

## Operations

- [testing.md](operations/testing.md) — test layout (unit, integration,
  snapshot, property, CLI) and how to run the suite.

## Project internals

- [roadmap.md](project/roadmap.md) — phased delivery plan.
- [decisions.md](project/decisions.md) — design decisions (ADR-lite).
