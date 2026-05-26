//! Regex-source tokenizer (front-end of [Phase 1] of the roadmap).
//!
//! [Phase 1]: ../../../../../docs/project/roadmap.md#phase-1--regex-parser

pub mod error;
pub mod token;
pub mod tokenizer;

pub use error::TokenError;
pub use token::{Token, TokenKind};
pub use tokenizer::Tokenizer;
