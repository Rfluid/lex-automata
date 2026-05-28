//! Aho's followpos preparation — position-indexing the regex AST.
//!
//! Aho's construction (Dragon Book §3.9.5) builds a DFA directly from a
//! regular expression by reasoning about *positions*: each character
//! occurrence in the regex gets a unique 1-based integer, and four
//! functions (`nullable`, `firstpos`, `lastpos`, `followpos`) are defined
//! over those positions. The pipeline is:
//!
//! 1. **Augment** the regex with a synthetic end-marker `#` on the right.
//! 2. **Number** every leaf left-to-right with a unique 1-based position.
//! 3. Compute `nullable` / `firstpos` / `lastpos` bottom-up.
//! 4. Compute `followpos` from the tree structure.
//! 5. Build the DFA by subset construction over position sets.
//!
//! This file owns all five steps. [`annotate`] walks a parsed [`Node`] and
//! produces a position-annotated mirror [`PosNode`] plus a flat position
//! table [`Vec<char>`]; [`compute_props`] derives `nullable`, `firstpos`,
//! and `lastpos` for every subtree in one bottom-up pass;
//! [`compute_followpos`] derives the `followpos` table; and
//! [`dfa_from_regex`] ties the previous steps together with subset
//! construction over position sets to yield a [`Dfa`].

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::dfa::construct::position::{PosNode, Position};
use crate::{Dfa, Node, RepeatKind};

/// Augment a parsed regex with the synthetic end-marker `#` and number
/// every leaf left-to-right.
///
/// Returns the position-annotated tree (wrapped as `Concat(tree, #)`) and a
/// position table mapping `position - 1` to the source character; positions
/// are 1-based, so the character at position `p` is `positions[p - 1]`.
///
/// # Algorithm
///
/// Recursive descent over the AST in left-to-right order, threading a
/// mutable [`Vec<char>`] whose length doubles as the "next free position"
/// counter. Every [`Node::Literal`] pushes its character and emits a
/// [`PosNode::Literal`] carrying the new position. [`Node::Epsilon`]
/// consumes no position (ε matches the empty string — there's no character
/// to point at). Internal nodes (`Concat`, `Alternation`, `Repeat`) recurse
/// without consuming positions of their own. After the walk, `#` is
/// appended to the position table and wrapped over the tree as
/// `Concat(tree, EndMarker(#))`.
///
/// # Example
///
/// Annotating the Dragon Book §3.9.5 fixture `(a|b)*abb` produces:
///
/// ```text
/// position table: ['a', 'b', 'a', 'b', 'b', '#']
///                   1    2    3    4    5    6
/// ```
///
/// The tree mirrors the parser's right-folded concatenation with literals
/// replaced by their numbered [`Position`]s, and an outermost
/// `Concat(.., EndMarker(6:#))` wrapper.
pub(crate) fn annotate(node: &Node) -> (PosNode, Vec<char>) {
    let mut positions: Vec<char> = Vec::new();
    let annotated = walk(node, &mut positions);

    positions.push('#');
    let end = Position {
        char: '#',
        position: positions.len(),
    };

    let augmented = PosNode::Concat(Box::new(annotated), Box::new(PosNode::EndMarker(end)));
    (augmented, positions)
}

fn walk(node: &Node, positions: &mut Vec<char>) -> PosNode {
    match node {
        Node::Epsilon => PosNode::Epsilon,
        Node::Concat(n1, n2) => {
            let p1 = walk(n1, positions);
            let p2 = walk(n2, positions);
            PosNode::Concat(Box::new(p1), Box::new(p2))
        }
        Node::Repeat(repeat_kind, n1) => {
            let p1 = walk(n1, positions);
            PosNode::Repeat(*repeat_kind, Box::new(p1))
        }
        Node::Alternation(n1, n2) => {
            let p1 = walk(n1, positions);
            let p2 = walk(n2, positions);
            PosNode::Alternation(Box::new(p1), Box::new(p2))
        }
        Node::Literal(char) => {
            positions.push(*char);
            PosNode::Literal(Position {
                char: *char,
                position: positions.len(),
            })
        }
    }
}

/// Bottom-up properties of a [`PosNode`]: `nullable`, `firstpos`, `lastpos`.
///
/// Computed by [`compute_props`] in a single recursive walk. The three
/// values travel together because [`compute_props`]'s rules for `Concat`
/// consult the `nullable` flag of subtrees to decide whether to union the
/// `firstpos`/`lastpos` of the other child — so it's natural (and more
/// efficient) to return all three at once.
///
/// - `nullable`: can the subtree match the empty string?
/// - `firstpos`: positions that could be the **first** character of any
///   string the subtree matches.
/// - `lastpos`: positions that could be the **last** character of any
///   string the subtree matches.
///
/// Position sets use [`BTreeSet`] (not `HashSet`) so debug output and test
/// failures are deterministic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NodeProps {
    pub(crate) nullable: bool,
    pub(crate) firstpos: BTreeSet<usize>,
    pub(crate) lastpos: BTreeSet<usize>,
}

/// Compute [`NodeProps`] for every subtree of the position-annotated regex
/// in one bottom-up recursive pass.
///
/// # Rules
///
/// | Variant                  | nullable                       | firstpos                                                                 | lastpos                                                                 |
/// | ------------------------ | ------------------------------ | ------------------------------------------------------------------------ | ----------------------------------------------------------------------- |
/// | `Epsilon`                | `true`                         | `{}`                                                                     | `{}`                                                                    |
/// | `Literal(p)`             | `false`                        | `{p}`                                                                    | `{p}`                                                                   |
/// | `EndMarker(p)`           | `false`                        | `{p}`                                                                    | `{p}`                                                                   |
/// | `Concat(c1, c2)`         | `nullable(c1) ∧ nullable(c2)`  | `firstpos(c1) ∪ firstpos(c2)` if `nullable(c1)` else `firstpos(c1)`      | `lastpos(c1) ∪ lastpos(c2)` if `nullable(c2)` else `lastpos(c2)`        |
/// | `Alternation(c1, c2)`    | `nullable(c1) ∨ nullable(c2)`  | `firstpos(c1) ∪ firstpos(c2)`                                            | `lastpos(c1) ∪ lastpos(c2)`                                             |
/// | `Repeat(*, c1)`          | `true`                         | `firstpos(c1)`                                                           | `lastpos(c1)`                                                           |
/// | `Repeat(+, c1)`          | `nullable(c1)`                 | `firstpos(c1)`                                                           | `lastpos(c1)`                                                           |
/// | `Repeat(?, c1)`          | `true`                         | `firstpos(c1)`                                                           | `lastpos(c1)`                                                           |
///
/// # Example
///
/// For the Dragon Book §3.9.5 fixture `(a|b)*abb#` (positions 1..=6 with
/// `#` at position 6), the root's properties are:
///
/// ```text
/// nullable: false
/// firstpos: {1, 2, 3}
/// lastpos:  {6}
/// ```
///
/// `firstpos(root) = {1, 2, 3}` becomes the DFA's start state in step 5;
/// any DFA state containing the `#` position (here, 6) is accepting.
pub(crate) fn compute_props(node: &PosNode) -> NodeProps {
    match node {
        PosNode::Epsilon => NodeProps {
            nullable: true,
            firstpos: BTreeSet::new(),
            lastpos: BTreeSet::new(),
        },
        PosNode::Literal(p) | PosNode::EndMarker(p) => NodeProps {
            nullable: false,
            firstpos: BTreeSet::from([p.position]),
            lastpos: BTreeSet::from([p.position]),
        },
        PosNode::Concat(c1, c2) => {
            let p1 = compute_props(c1);
            let p2 = compute_props(c2);
            let firstpos = if p1.nullable {
                &p1.firstpos | &p2.firstpos
            } else {
                p1.firstpos.clone()
            };
            let lastpos = if p2.nullable {
                &p1.lastpos | &p2.lastpos
            } else {
                p2.lastpos.clone()
            };
            NodeProps {
                nullable: p1.nullable && p2.nullable,
                firstpos,
                lastpos,
            }
        }
        PosNode::Alternation(c1, c2) => {
            let p1 = compute_props(c1);
            let p2 = compute_props(c2);
            NodeProps {
                nullable: p1.nullable || p2.nullable,
                firstpos: &p1.firstpos | &p2.firstpos,
                lastpos: &p1.lastpos | &p2.lastpos,
            }
        }
        PosNode::Repeat(kind, c1) => {
            let p1 = compute_props(c1);
            let nullable = match kind {
                RepeatKind::ZeroOrMore | RepeatKind::Optional => true,
                RepeatKind::OneOrMore => p1.nullable,
            };
            NodeProps {
                nullable,
                firstpos: p1.firstpos,
                lastpos: p1.lastpos,
            }
        }
    }
}

/// Compute the `followpos` table for the position-annotated regex.
///
/// `followpos(p)` is the set of positions that can come **immediately
/// after** position `p` somewhere in a string matched by the regex. It is
/// the bridge from the bottom-up properties ([`NodeProps`]) to the DFA's
/// transition function: a DFA state `S` on input character `c` transitions
/// to `⋃ { followpos(p) | p ∈ S and position p carries c }`.
///
/// The returned [`BTreeMap`] contains an entry for **every** position that
/// appears in the tree (value may be the empty set), so callers can iterate
/// the table without worrying about missing keys.
///
/// # Rules
///
/// Only two node kinds add entries to `followpos`:
///
/// 1. **`Concat(c1, c2)`**: for every `p ∈ lastpos(c1)`, union
///    `firstpos(c2)` into `followpos(p)`. (After the last character of
///    `c1`, the next character must come from `c2`.)
/// 2. **`Repeat(*, c1)`** or **`Repeat(+, c1)`**: for every
///    `p ∈ lastpos(c1)`, union `firstpos(c1)` into `followpos(p)`. (After
///    the last character of one repetition, the first character of the
///    next iteration could follow.)
///
/// `Repeat(?, c1)` adds **no** entries — `?` is zero or one occurrence;
/// there is never a "next iteration" to follow.
///
/// # Example
///
/// For the augmented Dragon Book fixture `(a|b)*abb#`:
///
/// ```text
/// followpos(1) = {1, 2, 3}
/// followpos(2) = {1, 2, 3}
/// followpos(3) = {4}
/// followpos(4) = {5}
/// followpos(5) = {6}
/// followpos(6) = {}
/// ```
pub(crate) fn compute_followpos(node: &PosNode) -> BTreeMap<usize, BTreeSet<usize>> {
    let mut followpos = BTreeMap::new();
    init_positions(node, &mut followpos);
    fill_followpos(node, &mut followpos);
    followpos
}

fn init_positions(node: &PosNode, followpos: &mut BTreeMap<usize, BTreeSet<usize>>) {
    match node {
        PosNode::Literal(p) | PosNode::EndMarker(p) => {
            followpos.entry(p.position).or_default();
        }
        PosNode::Epsilon => {}
        PosNode::Concat(c1, c2) | PosNode::Alternation(c1, c2) => {
            init_positions(c1, followpos);
            init_positions(c2, followpos);
        }
        PosNode::Repeat(_, c1) => init_positions(c1, followpos),
    }
}

fn fill_followpos(node: &PosNode, followpos: &mut BTreeMap<usize, BTreeSet<usize>>) {
    match node {
        PosNode::Concat(c1, c2) => {
            fill_followpos(c1, followpos);
            fill_followpos(c2, followpos);
            let last_c1 = compute_props(c1).lastpos;
            let first_c2 = compute_props(c2).firstpos;
            for p in &last_c1 {
                followpos.entry(*p).or_default().extend(&first_c2);
            }
        }
        PosNode::Repeat(kind, c1) => {
            fill_followpos(c1, followpos);
            if matches!(kind, RepeatKind::ZeroOrMore | RepeatKind::OneOrMore) {
                let props = compute_props(c1);
                for p in &props.lastpos {
                    followpos.entry(*p).or_default().extend(&props.firstpos);
                }
            }
        }
        PosNode::Alternation(c1, c2) => {
            fill_followpos(c1, followpos);
            fill_followpos(c2, followpos);
        }
        PosNode::Epsilon | PosNode::Literal(_) | PosNode::EndMarker(_) => {}
    }
}

/// Build a [`Dfa`] directly from a parsed regex via Aho's followpos
/// construction.
///
/// This is the public entry point of the module — the one function users of
/// the crate call. It ties the previous four steps together with **subset
/// construction over position sets**:
///
/// 1. Augment and number the regex with [`annotate`].
/// 2. Precompute `firstpos` of the root and the [`compute_followpos`]
///    table.
/// 3. Seed the DFA with a single state equal to `firstpos(root)`.
/// 4. For every state in a worklist, group its positions by character
///    (consulting the position table) and union `followpos(p)` across each
///    group — the result is the target state for that character. Newly
///    discovered position sets become new DFA states.
/// 5. Accepting states are those containing the end-marker position.
///
/// The DFA returned is **deterministic but not minimal**. Minimization is
/// the responsibility of `dfa::construct::minimize` (phase 3 of the
/// roadmap).
///
/// # Example
///
/// ```
/// use lex_automata_core::{Node, dfa_from_regex};
///
/// let dfa = dfa_from_regex(&Node::Literal('a'));
/// let next = dfa.transition(dfa.start(), 'a').unwrap();
/// assert!(dfa.is_accepting(next));
/// // No transition on 'b' — falls through to the implicit sink.
/// assert!(dfa.transition(dfa.start(), 'b').is_none());
/// ```
pub fn dfa_from_regex(regex: &Node) -> Dfa {
    let (annotated, positions) = annotate(regex);
    let followpos = compute_followpos(&annotated);
    let root = compute_props(&annotated);
    let end_position = positions.len();

    // State 0 is firstpos(root); subsequent states are discovered as we
    // explore transitions out of each state in the worklist. `state_index`
    // dedupes position-set states.
    let initial = root.firstpos;
    let mut state_index: BTreeMap<BTreeSet<usize>, usize> = BTreeMap::new();
    state_index.insert(initial.clone(), 0);
    let mut states: Vec<BTreeSet<usize>> = vec![initial];
    let mut transitions: HashMap<(usize, char), usize> = HashMap::new();
    let mut worklist: Vec<usize> = vec![0];

    while let Some(state_id) = worklist.pop() {
        // Group positions by the character they carry. End-marker positions
        // don't drive transitions.
        let mut by_char: BTreeMap<char, BTreeSet<usize>> = BTreeMap::new();
        for &p in &states[state_id] {
            let ch = positions[p - 1];
            if ch == '#' {
                continue;
            }
            by_char.entry(ch).or_default().insert(p);
        }

        // For each character, union followpos of every position firing on
        // it; the result is the target state.
        for (ch, positions_for_ch) in by_char {
            let mut target: BTreeSet<usize> = BTreeSet::new();
            for p in positions_for_ch {
                if let Some(fp) = followpos.get(&p) {
                    target.extend(fp);
                }
            }
            if target.is_empty() {
                continue;
            }
            let target_id = match state_index.get(&target) {
                Some(&id) => id,
                None => {
                    let id = states.len();
                    state_index.insert(target.clone(), id);
                    states.push(target);
                    worklist.push(id);
                    id
                }
            };
            transitions.insert((state_id, ch), target_id);
        }
    }

    let accepting: BTreeSet<usize> = (0..states.len())
        .filter(|i| states[*i].contains(&end_position))
        .collect();

    Dfa::new(states.len(), 0, accepting, transitions)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(c: char) -> Node {
        Node::Literal(c)
    }
    fn concat(a: Node, b: Node) -> Node {
        Node::Concat(Box::new(a), Box::new(b))
    }
    fn alt(a: Node, b: Node) -> Node {
        Node::Alternation(Box::new(a), Box::new(b))
    }
    fn star(n: Node) -> Node {
        Node::Repeat(RepeatKind::ZeroOrMore, Box::new(n))
    }

    fn pos(c: char, p: usize) -> Position {
        Position {
            char: c,
            position: p,
        }
    }
    fn plit(c: char, p: usize) -> PosNode {
        PosNode::Literal(pos(c, p))
    }
    fn pconcat(a: PosNode, b: PosNode) -> PosNode {
        PosNode::Concat(Box::new(a), Box::new(b))
    }
    fn palt(a: PosNode, b: PosNode) -> PosNode {
        PosNode::Alternation(Box::new(a), Box::new(b))
    }
    fn pstar(n: PosNode) -> PosNode {
        PosNode::Repeat(RepeatKind::ZeroOrMore, Box::new(n))
    }
    fn pplus(n: PosNode) -> PosNode {
        PosNode::Repeat(RepeatKind::OneOrMore, Box::new(n))
    }
    fn popt(n: PosNode) -> PosNode {
        PosNode::Repeat(RepeatKind::Optional, Box::new(n))
    }
    fn pend(p: usize) -> PosNode {
        PosNode::EndMarker(pos('#', p))
    }

    fn props(nullable: bool, first: &[usize], last: &[usize]) -> NodeProps {
        NodeProps {
            nullable,
            firstpos: first.iter().copied().collect(),
            lastpos: last.iter().copied().collect(),
        }
    }

    #[test]
    fn annotates_epsilon_only_regex() {
        let (tree, positions) = annotate(&Node::Epsilon);
        assert_eq!(positions, vec!['#']);
        assert_eq!(tree, pconcat(PosNode::Epsilon, pend(1)));
    }

    #[test]
    fn annotates_single_literal() {
        let (tree, positions) = annotate(&lit('a'));
        assert_eq!(positions, vec!['a', '#']);
        assert_eq!(tree, pconcat(plit('a', 1), pend(2)));
    }

    #[test]
    fn annotates_concat_left_to_right() {
        // ab → positions 1='a', 2='b', 3='#'
        let (tree, positions) = annotate(&concat(lit('a'), lit('b')));
        assert_eq!(positions, vec!['a', 'b', '#']);
        assert_eq!(tree, pconcat(pconcat(plit('a', 1), plit('b', 2)), pend(3)),);
    }

    #[test]
    fn annotates_alternation_left_before_right() {
        // a|b → positions 1='a', 2='b', 3='#'
        let (tree, positions) = annotate(&alt(lit('a'), lit('b')));
        assert_eq!(positions, vec!['a', 'b', '#']);
        assert_eq!(tree, pconcat(palt(plit('a', 1), plit('b', 2)), pend(3)));
    }

    #[test]
    fn annotates_kleene_star() {
        // a* → positions 1='a', 2='#'
        let (tree, positions) = annotate(&star(lit('a')));
        assert_eq!(positions, vec!['a', '#']);
        assert_eq!(tree, pconcat(pstar(plit('a', 1)), pend(2)));
    }

    #[test]
    fn annotates_repeated_char_gets_distinct_positions() {
        // aa → both 'a' but at positions 1 and 2.
        let (_, positions) = annotate(&concat(lit('a'), lit('a')));
        assert_eq!(positions, vec!['a', 'a', '#']);
    }

    #[test]
    fn annotates_dragon_book_fixture() {
        // (a|b)*abb → positions:
        //   1='a'  (inside (a|b)*)
        //   2='b'  (inside (a|b)*)
        //   3='a'  (the standalone a)
        //   4='b'
        //   5='b'
        //   6='#'
        let ast = concat(
            star(alt(lit('a'), lit('b'))),
            concat(lit('a'), concat(lit('b'), lit('b'))),
        );
        let (tree, positions) = annotate(&ast);
        assert_eq!(positions, vec!['a', 'b', 'a', 'b', 'b', '#']);

        let expected = pconcat(
            pconcat(
                pstar(palt(plit('a', 1), plit('b', 2))),
                pconcat(plit('a', 3), pconcat(plit('b', 4), plit('b', 5))),
            ),
            pend(6),
        );
        assert_eq!(tree, expected);
    }

    #[test]
    fn end_marker_position_equals_table_length() {
        // For any input, the end-marker's position should match the table's
        // length, since `#` is always pushed last.
        let ast = star(alt(lit('a'), lit('b')));
        let (tree, positions) = annotate(&ast);
        let PosNode::Concat(_, end) = tree else {
            panic!("expected outermost Concat from augmentation");
        };
        let PosNode::EndMarker(p) = *end else {
            panic!("expected EndMarker on the right of the augmented Concat");
        };
        assert_eq!(p.position, positions.len());
        assert_eq!(p.char, '#');
    }

    #[test]
    fn epsilon_consumes_no_position() {
        // Concat(Epsilon, 'a') → only 'a' and '#' get positions.
        let (_, positions) = annotate(&concat(Node::Epsilon, lit('a')));
        assert_eq!(positions, vec!['a', '#']);
    }

    // ----------------------------------------------------------------
    // compute_props
    // ----------------------------------------------------------------

    #[test]
    fn props_of_epsilon_is_nullable_with_empty_sets() {
        assert_eq!(compute_props(&PosNode::Epsilon), props(true, &[], &[]));
    }

    #[test]
    fn props_of_literal_is_singleton_position_set() {
        assert_eq!(compute_props(&plit('a', 1)), props(false, &[1], &[1]));
    }

    #[test]
    fn props_of_end_marker_is_singleton_position_set() {
        assert_eq!(compute_props(&pend(6)), props(false, &[6], &[6]));
    }

    #[test]
    fn props_of_concat_both_non_nullable() {
        // ab → nullable=false, firstpos={1}, lastpos={2}
        let tree = pconcat(plit('a', 1), plit('b', 2));
        assert_eq!(compute_props(&tree), props(false, &[1], &[2]));
    }

    #[test]
    fn props_of_concat_when_left_is_nullable_unions_firstpos() {
        // (a*)b → left is nullable, so firstpos pulls in {2}.
        let tree = pconcat(pstar(plit('a', 1)), plit('b', 2));
        assert_eq!(compute_props(&tree), props(false, &[1, 2], &[2]));
    }

    #[test]
    fn props_of_concat_when_right_is_nullable_unions_lastpos() {
        // a(b*) → right is nullable, so lastpos pulls in {1}.
        let tree = pconcat(plit('a', 1), pstar(plit('b', 2)));
        assert_eq!(compute_props(&tree), props(false, &[1], &[1, 2]));
    }

    #[test]
    fn props_of_concat_when_both_nullable_is_nullable_and_unions_both() {
        // (a*)(b*) → nullable on both sides, firstpos and lastpos both union.
        let tree = pconcat(pstar(plit('a', 1)), pstar(plit('b', 2)));
        assert_eq!(compute_props(&tree), props(true, &[1, 2], &[1, 2]));
    }

    #[test]
    fn props_of_alternation_unions_firstpos_and_lastpos() {
        // a|b → nullable=false, both sets are {1,2}.
        let tree = palt(plit('a', 1), plit('b', 2));
        assert_eq!(compute_props(&tree), props(false, &[1, 2], &[1, 2]));
    }

    #[test]
    fn props_of_alternation_is_nullable_if_any_branch_is() {
        // a|ε → nullable=true; firstpos and lastpos come only from `a`
        // (Epsilon contributes empty sets).
        let tree = palt(plit('a', 1), PosNode::Epsilon);
        assert_eq!(compute_props(&tree), props(true, &[1], &[1]));
    }

    #[test]
    fn props_of_kleene_star_is_always_nullable() {
        let tree = pstar(plit('a', 1));
        assert_eq!(compute_props(&tree), props(true, &[1], &[1]));
    }

    #[test]
    fn props_of_optional_is_always_nullable() {
        let tree = popt(plit('a', 1));
        assert_eq!(compute_props(&tree), props(true, &[1], &[1]));
    }

    #[test]
    fn props_of_plus_inherits_nullability_from_body() {
        // a+ → body 'a' is not nullable, so a+ is not nullable.
        assert_eq!(
            compute_props(&pplus(plit('a', 1))),
            props(false, &[1], &[1])
        );
        // (a*)+ → body a* IS nullable, so the plus is also nullable.
        assert_eq!(
            compute_props(&pplus(pstar(plit('a', 1)))),
            props(true, &[1], &[1]),
        );
    }

    #[test]
    fn props_of_dragon_book_root_matches_book_table() {
        // The augmented (a|b)*abb# root, per Dragon Book §3.9.5:
        //   nullable=false, firstpos={1,2,3}, lastpos={6}.
        let ast = concat(
            star(alt(lit('a'), lit('b'))),
            concat(lit('a'), concat(lit('b'), lit('b'))),
        );
        let (tree, _) = annotate(&ast);
        assert_eq!(compute_props(&tree), props(false, &[1, 2, 3], &[6]));
    }

    #[test]
    fn props_of_dragon_book_subtrees_match_book_table() {
        // Spot-check three internal subtrees of (a|b)*abb# against the
        // Dragon Book table for nullable/firstpos/lastpos.

        // (a|b)*  →  nullable, first={1,2}, last={1,2}
        let star_ab = pstar(palt(plit('a', 1), plit('b', 2)));
        assert_eq!(compute_props(&star_ab), props(true, &[1, 2], &[1, 2]));

        // abb (positions 3,4,5)  →  not nullable, first={3}, last={5}
        let abb = pconcat(plit('a', 3), pconcat(plit('b', 4), plit('b', 5)));
        assert_eq!(compute_props(&abb), props(false, &[3], &[5]));

        // (a|b)*abb  →  left nullable, so first = {1,2} ∪ {3} = {1,2,3};
        // right not nullable, so last = lastpos(abb) = {5}.
        let body = pconcat(star_ab, abb);
        assert_eq!(compute_props(&body), props(false, &[1, 2, 3], &[5]));
    }

    // ----------------------------------------------------------------
    // compute_followpos
    // ----------------------------------------------------------------

    fn fp(entries: &[(usize, &[usize])]) -> BTreeMap<usize, BTreeSet<usize>> {
        entries
            .iter()
            .map(|(p, set)| (*p, set.iter().copied().collect()))
            .collect()
    }

    #[test]
    fn followpos_of_epsilon_only_regex_only_has_end_marker_entry() {
        // annotate(Epsilon) = Concat(Epsilon, EndMarker(1)). The Concat rule
        // tries to propagate firstpos(#) onto lastpos(Epsilon), but
        // lastpos(Epsilon) is empty — so followpos(#) stays empty.
        let (tree, _) = annotate(&Node::Epsilon);
        assert_eq!(compute_followpos(&tree), fp(&[(1, &[])]));
    }

    #[test]
    fn followpos_of_single_literal_propagates_end_marker() {
        // annotate('a') = Concat(Literal(1:a), EndMarker(2:#)). The Concat
        // rule unions firstpos(#) = {2} into followpos(p) for each
        // p ∈ lastpos(Literal(1:a)) = {1}.
        let (tree, _) = annotate(&lit('a'));
        assert_eq!(compute_followpos(&tree), fp(&[(1, &[2]), (2, &[])]));
    }

    #[test]
    fn followpos_concat_rule_links_left_lastpos_to_right_firstpos() {
        // Just the Concat(a, b) subtree, no augmentation, no end-marker.
        // Rule 1: for p ∈ lastpos(a) = {1}, followpos(p) ∪= firstpos(b) = {2}.
        let tree = pconcat(plit('a', 1), plit('b', 2));
        assert_eq!(compute_followpos(&tree), fp(&[(1, &[2]), (2, &[])]));
    }

    #[test]
    fn followpos_star_rule_loops_lastpos_to_firstpos() {
        // (a|b)*  on its own. Rule 2 (Star): for p ∈ lastpos((a|b)) = {1,2},
        // followpos(p) ∪= firstpos((a|b)) = {1,2}.
        let tree = pstar(palt(plit('a', 1), plit('b', 2)));
        assert_eq!(compute_followpos(&tree), fp(&[(1, &[1, 2]), (2, &[1, 2])]));
    }

    #[test]
    fn followpos_plus_rule_behaves_like_star_for_followpos_purposes() {
        // a+ : Rule 2 fires for Plus the same way it does for Star.
        let tree = pplus(plit('a', 1));
        assert_eq!(compute_followpos(&tree), fp(&[(1, &[1])]));
    }

    #[test]
    fn followpos_optional_adds_no_entries() {
        // a? : Rule 2 does NOT fire for Optional. followpos(1) stays empty.
        let tree = popt(plit('a', 1));
        assert_eq!(compute_followpos(&tree), fp(&[(1, &[])]));
    }

    #[test]
    fn followpos_alternation_adds_no_entries_on_its_own() {
        // a|b alone: no Concat, no Repeat, so no rule fires. Both positions
        // appear with empty followpos sets.
        let tree = palt(plit('a', 1), plit('b', 2));
        assert_eq!(compute_followpos(&tree), fp(&[(1, &[]), (2, &[])]));
    }

    #[test]
    fn followpos_matches_dragon_book_table() {
        // The canonical (a|b)*abb# table from Dragon Book §3.9.5:
        //   followpos(1) = {1, 2, 3}
        //   followpos(2) = {1, 2, 3}
        //   followpos(3) = {4}
        //   followpos(4) = {5}
        //   followpos(5) = {6}
        //   followpos(6) = {}
        let ast = concat(
            star(alt(lit('a'), lit('b'))),
            concat(lit('a'), concat(lit('b'), lit('b'))),
        );
        let (tree, _) = annotate(&ast);
        assert_eq!(
            compute_followpos(&tree),
            fp(&[
                (1, &[1, 2, 3]),
                (2, &[1, 2, 3]),
                (3, &[4]),
                (4, &[5]),
                (5, &[6]),
                (6, &[]),
            ]),
        );
    }

    #[test]
    fn followpos_table_has_entry_for_every_position_in_tree() {
        // Even positions inside a pure Alternation (where no rule fires)
        // must appear as keys with empty value sets.
        let tree = palt(plit('a', 1), pconcat(plit('b', 2), plit('c', 3)));
        let table = compute_followpos(&tree);
        assert!(table.contains_key(&1));
        assert!(table.contains_key(&2));
        assert!(table.contains_key(&3));
    }

    // ----------------------------------------------------------------
    // dfa_from_regex
    // ----------------------------------------------------------------

    #[test]
    fn dfa_for_single_literal_has_two_states() {
        // 'a' → start=0, accept=1, transition (0, 'a') -> 1.
        let dfa = dfa_from_regex(&lit('a'));
        assert_eq!(dfa.state_count(), 2);
        assert_eq!(dfa.start(), 0);
        assert_eq!(dfa.accepting(), &BTreeSet::from([1]));
        assert_eq!(dfa.transition(0, 'a'), Some(1));
        assert_eq!(dfa.transition(1, 'a'), None);
    }

    #[test]
    fn dfa_for_epsilon_only_regex_is_accepting_start_state() {
        // Just ε: the only state is firstpos(Concat(ε, #)). Since ε is
        // nullable, firstpos pulls in {1} (the # position). That single
        // state contains 1, so it's accepting. No transitions.
        let dfa = dfa_from_regex(&Node::Epsilon);
        assert_eq!(dfa.state_count(), 1);
        assert!(dfa.is_accepting(dfa.start()));
        assert!(dfa.transitions().is_empty());
    }

    #[test]
    fn dfa_for_kleene_star_has_self_loop() {
        // a* → one state, accepting, with a self-loop on 'a'.
        let dfa = dfa_from_regex(&star(lit('a')));
        assert_eq!(dfa.state_count(), 1);
        assert!(dfa.is_accepting(0));
        assert_eq!(dfa.transition(0, 'a'), Some(0));
    }

    #[test]
    fn dfa_for_dragon_book_fixture_matches_canonical_table() {
        // (a|b)*abb — the Dragon Book §3.9.5 worked example.
        // After Aho's construction, the canonical DFA has 4 states:
        //   A = {1,2,3}, B = {1,2,3,4}, C = {1,2,3,5}, D = {1,2,3,6}
        // numbered 0..3 in discovery order. D contains the # position
        // (= 6) and is accepting.
        let ast = concat(
            star(alt(lit('a'), lit('b'))),
            concat(lit('a'), concat(lit('b'), lit('b'))),
        );
        let dfa = dfa_from_regex(&ast);
        assert_eq!(dfa.state_count(), 4);
        assert_eq!(dfa.start(), 0);
        assert_eq!(dfa.accepting(), &BTreeSet::from([3]));
        assert_eq!(dfa.transition(0, 'a'), Some(1));
        assert_eq!(dfa.transition(0, 'b'), Some(0));
        assert_eq!(dfa.transition(1, 'a'), Some(1));
        assert_eq!(dfa.transition(1, 'b'), Some(2));
        assert_eq!(dfa.transition(2, 'a'), Some(1));
        assert_eq!(dfa.transition(2, 'b'), Some(3));
        assert_eq!(dfa.transition(3, 'a'), Some(1));
        assert_eq!(dfa.transition(3, 'b'), Some(0));
    }

    #[test]
    fn dfa_for_alternation_of_literals() {
        // a | b → start=0, accept on either 'a' or 'b' → state 1.
        let dfa = dfa_from_regex(&alt(lit('a'), lit('b')));
        assert_eq!(dfa.start(), 0);
        // 'a' and 'b' from the start state share the same followpos = {#}.
        let target_a = dfa.transition(0, 'a').unwrap();
        let target_b = dfa.transition(0, 'b').unwrap();
        assert_eq!(target_a, target_b);
        assert!(dfa.is_accepting(target_a));
    }

    #[test]
    fn dfa_concat_of_two_literals_walks_three_states() {
        // ab → 0 -'a'-> 1 -'b'-> 2 (accept).
        let dfa = dfa_from_regex(&concat(lit('a'), lit('b')));
        assert_eq!(dfa.state_count(), 3);
        assert_eq!(dfa.transition(0, 'a'), Some(1));
        assert_eq!(dfa.transition(1, 'b'), Some(2));
        assert!(dfa.is_accepting(2));
        // Mismatches dead-end into the implicit sink.
        assert_eq!(dfa.transition(0, 'b'), None);
        assert_eq!(dfa.transition(1, 'a'), None);
    }

    #[test]
    fn dfa_for_optional_accepts_empty_and_single_char() {
        // a? → one state (start, accept) plus a path to a second accept on 'a'.
        // Start state contains positions {1, #-position}, so it's accepting.
        // Transition on 'a' goes to {#-position}, also accepting.
        let dfa = dfa_from_regex(&Node::Repeat(RepeatKind::Optional, Box::new(lit('a'))));
        assert!(dfa.is_accepting(dfa.start()));
        let next = dfa.transition(dfa.start(), 'a').unwrap();
        assert!(dfa.is_accepting(next));
    }

    #[test]
    fn dfa_for_plus_requires_at_least_one_character() {
        // a+ → start is NOT accepting; first 'a' lands in an accepting
        // state with a self-loop on 'a'.
        let dfa = dfa_from_regex(&Node::Repeat(RepeatKind::OneOrMore, Box::new(lit('a'))));
        assert!(!dfa.is_accepting(dfa.start()));
        let next = dfa.transition(dfa.start(), 'a').unwrap();
        assert!(dfa.is_accepting(next));
        assert_eq!(dfa.transition(next, 'a'), Some(next));
    }
}
