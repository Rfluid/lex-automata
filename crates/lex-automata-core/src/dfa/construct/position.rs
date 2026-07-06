use crate::RepeatKind;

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
