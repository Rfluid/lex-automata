# Design decisions (ADR-lite)

A running log of decisions that shape the framework. Each entry captures
the context, the chosen option, and the rejected alternatives. New
decisions are appended; existing ones are not rewritten — they are
superseded by a new entry that links back.

The format is informal: enough to recover the _why_ months later, not
enough to be a process tax.

---

## ADR-001 — Two-crate workspace, library + CLI

**Context.** The assignment requires two interfaces (design + execution).
Both fit naturally on the same algorithm core.

**Decision.** Split into a pure library `lex-automata-core` and a thin
binary `lex-automata-cli`. The library never touches the filesystem; the
CLI never reasons about regex semantics.

**Consequences.**

- The library is unit-testable on `&str` and in-memory values.
- The CLI shrinks to argument parsing, file I/O, and rendering.
- A future GUI or web frontend is a new crate next to the CLI without
  changes to the library.

**Alternatives considered.**

- One crate with `lib.rs` + `main.rs`. Cheaper to set up but loses the
  hard "no I/O in the library" boundary; the discipline is hard to
  enforce in review.
- Many small crates (`regex`, `nfa`, `dfa`, `build`, `lex`, `viz`). Tight
  inter-dependencies would make every change ripple through several
  manifests for no real benefit at this scale.

---

## ADR-002 — Aho's followpos as the primary ER → DFA path

**Context.** The assignment names "the algorithm presented in Aho's book"
(the Dragon Book, §3.9.5).

**Decision.** Make Aho's followpos construction the primary path. Keep a
Thompson + subset construction in `tests/reference.rs` as a cross-check
oracle for property tests, but do not invoke it from the runtime pipeline.

**Consequences.**

- The runtime path matches what graders will compare against.
- Property tests gain a strong oracle without complicating the public
  surface.
- A second construction is one `cargo test` flag away if a regression in
  Aho's path is suspected.

---

## ADR-003 — Tie-breaking by declaration order at determinization time

**Context.** When two regular definitions accept overlapping languages, a
single lexeme may be a valid match for several patterns. The assignment
expects a deterministic answer.

**Decision.** Tag each final state of the unioned NFA with the
_declaration index_ of its source definition (Stage 4). At
determinization (Stage 5), when a DFA state contains finals from multiple
definitions, keep the one with the smallest index.

**Consequences.**

- Users get the standard "first matching pattern wins" behaviour without
  surprises.
- The decision is made once, at compile time. The runtime tokenizer sees
  one pattern per final state.
- Reordering definitions in the regex-defs file is a meaningful semantic
  change, which matches the assignment's spirit.

**Alternatives considered.**

- "Longest match wins, ties broken by declaration order" — equivalent for
  the assignment's examples, more complex to implement, and not what the
  course examples expect on `aa` (which the statement assigns to `er1`,
  i.e. declaration order).
- Asking the user to explicitly resolve overlaps. Too noisy for the
  assignment scale.

---

## ADR-004 — `&` for ε

**Context.** The assignment specifies `&` as the symbol for ε (see
[`statement/main.md`](../../statement/main.md), Observações).

**Decision.** Adopt `&` everywhere — parser, error messages, docs, tests.
Reject `ε`, `\e`, and `epsilon` as alternatives even when they would be
unambiguous.

**Consequences.**

- Examples in the docs match the course conventions exactly.
- The parser keeps `&` as a metacharacter; matching a literal `&` requires
  `\&`.

---

## ADR-005 — Total DFAs with an explicit sink

**Context.** Several stages need to walk a DFA assuming every transition
exists (minimization, table-based runtime).

**Decision.** Every `Dfa` produced by Stage 2 and Stage 5 is total over
its alphabet. Missing transitions point to a single sink state, which is
the only non-final state with a self-loop on every symbol.

**Consequences.**

- Stage 3 (minimization) does not need a "completion" pre-pass.
- The runtime tokenizer has a single termination condition: "we're in the
  sink" — no `Option<State>` indirection in the inner loop.
- The lex table size grows by one row, which is negligible.

**Alternatives considered.**

- Partial DFAs with `Option<State>` for missing transitions. Saves one row
  but slows down the inner loop and complicates every consumer.

---

## ADR-006 — JSON as the default lex-table format

**Context.** The lex table needs a stable on-disk representation for
`build` → `run` interop and for grading.

**Decision.** Default to JSON via `serde_json`. Offer TOML as an opt-in
(`--format toml`). Schema is documented in
[output-format.md](../reference/output-format.md) and versioned with a
`version` field.

**Consequences.**

- Tables are diffable in PRs (one transition per line after pretty-print).
- The schema can evolve with explicit version bumps.
- TOML stays available for graders or tooling that prefers it; no
  downstream code is committed to JSON in particular.

**Alternatives considered.**

- Bincode / postcard. Faster, opaque, harder to grade. Rejected because
  the table is small and human-readability is worth more than the few
  microseconds.
- A custom textual format. Avoidable accidental complexity.

---

## ADR-007 — Synchronous, single-threaded runtime

**Context.** The pipeline is CPU-bound and small.

**Decision.** No `tokio`, no `rayon`, no parallelism. Every stage is a
synchronous function; the CLI calls them in sequence.

**Consequences.**

- Profiling stays straightforward.
- No async runtime in the dependency tree.
- If a definition file ever grows large enough to matter, parallelism will
  be a per-stage opt-in (one minimization per OS thread is the obvious
  candidate). The shape of the pipeline does not change.

---

## ADR-008 — Pin Rust to `1.94.0` in CI

**Context.** Floating MSRV makes builds non-reproducible and makes CI
failures hard to diagnose.

**Decision.** Pin every CI runner and the recommended local toolchain to
`1.94.0` via `dtolnay/rust-toolchain@1.94.0`. Bump the pin in a
dedicated PR with a clear test plan whenever an upgrade is needed.

**Consequences.**

- CI is reproducible; "works on my machine" stops being a thing.
- Dependabot updates that require a newer toolchain are flagged early
  (the build fails) instead of silently relying on whatever was installed
  on the runner.

---

## How to add an ADR

1. Append a new section under the next `ADR-NNN` number. Do not renumber.
2. Keep it short — context, decision, consequences. Alternatives only when
   they shaped the choice.
3. If a new decision supersedes an old one, leave the old entry in place
   and write `Superseded by ADR-NNN.` at its top.
