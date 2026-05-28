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
//! This file owns steps 1–2: [`annotate`] walks a parsed [`Node`] and
//! produces a position-annotated mirror [`PosNode`] plus a flat position
//! table [`Vec<char>`].

use crate::{Node, RepeatKind};

/// A character occurrence in the regex paired with its 1-based position.
///
/// Positions are assigned left-to-right during [`annotate`], starting at 1.
/// The synthetic end-marker `#` always receives the highest position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Position {
    pub(crate) char: char,
    pub(crate) position: usize,
}

/// Position-annotated mirror of [`Node`].
///
/// Same shape as the parser's AST, but every leaf carries a [`Position`].
/// Built by [`annotate`], consumed by `nullable` / `firstpos` / `lastpos` /
/// `followpos` in the next step of Aho's construction.
///
/// The variants mirror [`Node`] one-to-one with one addition:
/// [`EndMarker`] — the synthetic `#` leaf appended on the right of the
/// augmented regex. A DFA state containing its position is an accepting
/// state.
///
/// [`EndMarker`]: PosNode::EndMarker
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PosNode {
    /// ε — matches the empty string. Carries no position.
    Epsilon,
    /// A single character occurrence at the given position.
    Literal(Position),
    /// Concatenation `n1 n2`.
    Concat(Box<PosNode>, Box<PosNode>),
    /// Alternation `n1 | n2`.
    Alternation(Box<PosNode>, Box<PosNode>),
    /// Repetition `n1*`, `n1+`, or `n1?`.
    Repeat(RepeatKind, Box<PosNode>),
    /// The synthetic end-marker `#`. Always the highest position in the
    /// augmented regex.
    EndMarker(Position),
}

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
    fn pend(p: usize) -> PosNode {
        PosNode::EndMarker(pos('#', p))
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
        assert_eq!(
            tree,
            pconcat(pconcat(plit('a', 1), plit('b', 2)), pend(3)),
        );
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
}
