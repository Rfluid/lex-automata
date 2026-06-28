# 09 — Bottom-up parsing

Page [08](08-context-free-grammars.md) defined grammars and derivations.
This page answers the operational question: **given a grammar and a string,
how do we decide if the string is in the language — and recover its parse
tree?** There are two broad strategies; we build the bottom-up one because
it is what SLR (the assignment's target) belongs to.

## Top-down vs. bottom-up, in one breath

- **Top-down** parsing starts at the root `S` and tries to *grow* the tree
  down to the input, predicting which production to use (LL parsers,
  recursive descent). It cannot handle left recursion and needs the grammar
  massaged.
- **Bottom-up** parsing starts at the *leaves* (the input tokens) and
  *reduces* them upward until it reaches `S`. It handles left recursion
  naturally and covers a strictly larger class of grammars. LR, SLR, LALR,
  and canonical-LR are all bottom-up.

The assignment wants **SLR** (Simple LR), so the rest of this page develops
the bottom-up vocabulary it rests on.

## Cheat sheet

| Term            | Meaning                                                                                       |
| --------------- | --------------------------------------------------------------------------------------------- |
| Reduction       | Replacing a production *body* `β` in the current string with its *head* `A` (the reverse of a derivation step). |
| Handle          | The specific body occurrence that is correct to reduce next, given a rightmost derivation.    |
| Shift-reduce    | The parsing scheme: *shift* input onto a stack, or *reduce* the stack top by a production.     |
| Viable prefix   | A prefix of the stack that can still lead to a successful parse (never goes past a handle).    |
| Item (LR(0))    | A production with a dot marking how much has been seen: `A → α • β`.                           |
| ACTION / GOTO   | The two halves of the parse table: what to do on a terminal; where to go on a non-terminal.   |

## Reductions are derivations, run backward

A derivation rewrites a *head* into a *body* (`A → β`, so `A` becomes `β`).
Bottom-up parsing does the reverse: it finds an occurrence of a body `β` in
the current string and rewrites it back to the head `A`. That is a
**reduction**.

If we always reduce in the order that inverts a **rightmost** derivation, we
trace that derivation backward. Take `id * id` with the expression grammar:

```
rightmost derivation:           reductions (reverse):
E ⇒ T                            id * id
  ⇒ T * F                        F  * id      (F → id)
  ⇒ T * id                       T  * id      (T → F)
  ⇒ F * id                       T  * F       (F → id)
  ⇒ id * id                      T            (T → T * F)
                                 E            (E → T)
```

Read the right column bottom-up: `id*id → F*id → T*id → T*F → T → E`. We have
reconstructed the parse by reductions. The whole job of the parser is to
**decide, at each step, what to reduce and when** — versus reading more
input first.

## The handle: *what* to reduce

At each step there may be several bodies sitting in the string, but only one
reduction keeps us on a rightmost derivation. That correct one is the
**handle**. Formally, if `S ⇒*ᵣₘ αAw ⇒ᵣₘ αβw`, then `β` (at that position) is
a handle of `αβw`. The `w` to its right is all terminals.

Picking the handle by hand is easy; doing it mechanically, fast, and without
backtracking is the entire difficulty — and the reason we build an
automaton. **Handle pruning** (repeatedly locate the handle, reduce it) is
bottom-up parsing; the LR table is the machine that locates handles in `O(1)`
per step.

## Shift-reduce parsing with a stack

The mechanism: a **stack** holds grammar symbols already seen; the **input**
holds tokens not yet consumed, ending in the marker `$`. At each step the
parser does one of four things:

- **shift** — push the next input terminal onto the stack;
- **reduce** — the stack top matches a body `β`; pop `β`, push the head `A`;
- **accept** — the stack is the start symbol and input is `$`;
- **error** — no legal move; the input is not in the language.

A handle always appears **on top of the stack** when it is time to reduce —
never buried inside it. That is the property that makes a stack the right
data structure: we only ever look at the top.

### A trace (informal, by handle-spotting)

Parsing `id * id` (input ends with `$`):

```
Stack        Input        Action
$            id * id $    shift
$ id         * id $       reduce F → id
$ F          * id $       reduce T → F
$ T          * id $       shift
$ T *        id $         shift
$ T * id     $            reduce F → id
$ T * F      $            reduce T → T * F
$ T          $            reduce E → T
$ E          $            accept
```

The open question every row faces: *shift, or reduce?* And if reduce, *by
which production?* A table answers both in `O(1)`. Building that table is
pages [10](10-slr-parsing.md) and the algorithm pages.

## Viable prefixes and LR(0) items: *when* to reduce

The set of stack contents that can still lead to a valid parse are the
**viable prefixes**: prefixes of right-sentential forms that do not extend
past the right end of a handle. The remarkable theorem behind LR parsing:

> **The set of viable prefixes of a grammar is a regular language.**

A regular language is recognised by a DFA — and we already know (pages
04–06) how to build and run DFAs. So we build a DFA whose states track "how
far into some production(s) we might be." Its building block is the
**LR(0) item**: a production with a dot.

```
F → • ( E )      we have seen nothing of this F yet; expect ( next
F → ( • E )      we have seen the (; expect an E
F → ( E • )      we have seen ( E; expect the )
F → ( E ) •      complete — this is a handle; reduce by F → ( E )
```

A **dot at the far right** (`A → α •`) means "the body `α` is fully on the
stack — reduce." A dot before a terminal says "shift that terminal." A dot
before a non-terminal says "we might be starting any production for that
non-terminal" — which is what **closure** captures (page
[10](10-slr-parsing.md)).

Each DFA state is a *set of items* (the productions we could be in the middle
of). Walking the DFA over the stack's symbols tells us which items are live,
and therefore whether the top of the stack is a complete handle.

## The two tables: ACTION and GOTO

Driving that item-DFA with one terminal of lookahead gives the **LR parsing
table**, in two halves:

- **ACTION[state, terminal]** — for the current state and next input
  terminal: `shift s` (push the terminal, go to state `s`), `reduce A → β`,
  `accept`, or `error`.
- **GOTO[state, non-terminal]** — after a reduction pushes a non-terminal
  `A`, which state to move to.

The parser keeps a stack of **states** (not just symbols): the current state
is always the top of stack, so the next ACTION lookup is immediate. The
driver itself is tiny and grammar-independent — see
[algorithms/lr-parsing.md](algorithms/lr-parsing.md). All the grammar's
intelligence is compiled into the table.

## What makes it *SLR*

There are several ways to fill the `reduce` entries — that is the *only*
thing that distinguishes LR(0), SLR(1), LALR(1), and canonical LR(1):

- **LR(0)**: reduce by `A → β` in *every* column of a state that contains the
  complete item `A → β •`. Crude; conflicts often.
- **SLR(1)** — *Simple LR*, our target: only reduce by `A → β` on terminals
  in **FOLLOW(A)** (page [10](10-slr-parsing.md)). One token of lookahead,
  filtered through Follow sets. Far fewer conflicts, still a small table.
- **LALR(1) / canonical LR(1)**: carry lookahead *inside* the items; more
  power, bigger tables. Out of scope here.

SLR is the sweet spot the assignment names: the LR(0) automaton for
structure, plus FOLLOW sets to decide *when* a reduction is legal.

## Up next

[10-slr-parsing.md](10-slr-parsing.md) puts it together: First/Follow, the
closure and GOTO operations, the canonical collection of LR(0) item sets, and
the SLR table-construction algorithm — worked end to end on the expression
grammar.
