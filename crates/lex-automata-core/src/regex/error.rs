use crate::regex::{parser::error::ParserError, tokenizer::error::TokenError};

pub enum RegexError {
    TokenError(TokenError),
    ParserError(ParserError),
}
