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
//! This file owns steps 1–3: [`annotate`] walks a parsed [`Node`] and
//! produces a position-annotated mirror [`PosNode`] plus a flat position
//! table [`Vec<char>`]; [`compute_props`] then derives `nullable`,
//! `firstpos`, and `lastpos` for every subtree in one bottom-up pass.

use std::collections::BTreeSet;

use crate::{Node, PosNode, Position, RepeatKind};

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
        assert_eq!(compute_props(&pplus(plit('a', 1))), props(false, &[1], &[1]));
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
}
