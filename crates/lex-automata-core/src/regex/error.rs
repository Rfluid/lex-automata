use crate::regex::tokenizer::error::TokenError;

pub enum RegexError {
    TokenError(TokenError),
}
