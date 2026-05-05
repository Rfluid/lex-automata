// Regex-level tokenizer for regular expressions

use std::collections::HashMap;

struct TokenizerState {
    pub line: usize,
    pub column: usize,
}

type RegexToTokenMap = HashMap<String, String>;

pub struct Tokenizer {
    state: TokenizerState,
    input: String,
    regex_to_token: RegexToTokenMap,
}

impl Tokenizer {}
