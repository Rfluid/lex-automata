#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatKind {
    ZeroOrMore, // *
    OneOrMore,  // +
    Optional,   // ?
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Epsilon,       // epsilon
    Literal(char), // Literal
    Concat(Box<Node>, Box<Node>),
    Alternation(Box<Node>, Box<Node>),
    Repeat(RepeatKind, Box<Node>),
}
