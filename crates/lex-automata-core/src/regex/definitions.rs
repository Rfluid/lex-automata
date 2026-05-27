use crate::regex::{RegexAst, RegexError};

pub struct Definition {
    pub name: String,
    pub regex: RegexAst,
}

pub fn parse_definitions(src: &str) -> Result<Vec<Definition>, RegexError> {
    todo!();
}
