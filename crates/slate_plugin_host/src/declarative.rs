//! Declarative JSON Language Grammar Provider (`DeclarativeSyntaxProvider`).
//!
//! Allows pure-declarative `.slx` extensions (zero WASM code required!) to contribute
//! full language syntax highlighting, line/block comments, folding, and auto-indentation
//! simply by packaging a `grammars/<lang>.json` definition.

use serde::{Deserialize, Serialize};
use strata_editor::{
    FoldRange, LanguageId, LineBuffer, SyntaxProvider, SyntaxToken, TokenType,
};

/// Declarative grammar JSON specification loaded from `.slx` `grammars/*.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeclarativeGrammar {
    pub language_id: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub control_keywords: Vec<String>,
    #[serde(default)]
    pub types: Vec<String>,
    #[serde(default)]
    pub booleans: Vec<String>,
    #[serde(default)]
    pub line_comment: Option<String>,
    #[serde(default)]
    pub string_quotes: Vec<char>,
}

/// Lightweight, fast pure-Rust [`SyntaxProvider`] driven by a [`DeclarativeGrammar`].
#[derive(Debug, Clone)]
pub struct DeclarativeSyntaxProvider {
    id: LanguageId,
    grammar: DeclarativeGrammar,
}

impl DeclarativeSyntaxProvider {
    pub fn new(grammar: DeclarativeGrammar) -> Self {
        Self {
            id: LanguageId::new(&grammar.language_id),
            grammar,
        }
    }

    pub fn from_json(json_str: &str) -> Result<Self, String> {
        let grammar: DeclarativeGrammar = serde_json::from_str(json_str)
            .map_err(|e| format!("Invalid declarative grammar JSON: {e}"))?;
        Ok(Self::new(grammar))
    }
}

impl SyntaxProvider for DeclarativeSyntaxProvider {
    fn language_id(&self) -> LanguageId {
        self.id.clone()
    }

    fn clone_box(&self) -> Box<dyn SyntaxProvider> {
        Box::new(self.clone())
    }

    fn parse_full(&mut self, _buffer: &LineBuffer) {}

    fn tokenize_line(&self, _line_idx: usize, line_text: &str) -> Vec<SyntaxToken> {
        let mut tokens = Vec::new();
        let bytes = line_text.as_bytes();
        let len = bytes.len();
        let mut i = 0usize;

        while i < len {
            let ch = line_text[i..].chars().next().unwrap();
            if ch.is_whitespace() {
                i += ch.len_utf8();
                continue;
            }

            if let Some(lc) = &self.grammar.line_comment {
                if !lc.is_empty() && line_text[i..].starts_with(lc.as_str()) {
                    tokens.push(SyntaxToken {
                        token_type: TokenType::Comment,
                        start_col: i,
                        end_col: len,
                        text: line_text[i..len].to_string(),
                    });
                    break;
                }
            }

            let quotes = if self.grammar.string_quotes.is_empty() {
                &['"', '\''][..]
            } else {
                self.grammar.string_quotes.as_slice()
            };
            if quotes.contains(&ch) {
                let start = i;
                let quote = ch;
                i += ch.len_utf8();
                while i < len {
                    let c = line_text[i..].chars().next().unwrap();
                    i += c.len_utf8();
                    if c == '\\' && i < len {
                        let next_c = line_text[i..].chars().next().unwrap();
                        i += next_c.len_utf8();
                    } else if c == quote {
                        break;
                    }
                }
                tokens.push(SyntaxToken {
                    token_type: TokenType::String,
                    start_col: start,
                    end_col: i,
                    text: line_text[start..i].to_string(),
                });
                continue;
            }

            if ch.is_ascii_digit() {
                let start = i;
                while i < len {
                    let c = line_text[i..].chars().next().unwrap();
                    if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
                        i += c.len_utf8();
                    } else {
                        break;
                    }
                }
                tokens.push(SyntaxToken {
                    token_type: TokenType::Number,
                    start_col: start,
                    end_col: i,
                    text: line_text[start..i].to_string(),
                });
                continue;
            }

            if ch.is_alphabetic() || ch == '_' {
                let start = i;
                while i < len {
                    let c = line_text[i..].chars().next().unwrap();
                    if c.is_alphanumeric() || c == '_' {
                        i += c.len_utf8();
                    } else {
                        break;
                    }
                }
                let word = &line_text[start..i];
                let next_is_paren = line_text[i..].trim_start().starts_with('(');
                let tt = if self.grammar.control_keywords.iter().any(|k| k == word) {
                    TokenType::ControlFlow
                } else if self.grammar.keywords.iter().any(|k| k == word) {
                    TokenType::Keyword
                } else if self.grammar.booleans.iter().any(|k| k == word) {
                    TokenType::Boolean
                } else if self.grammar.types.iter().any(|k| k == word)
                    || word.chars().next().is_some_and(|c| c.is_uppercase())
                {
                    TokenType::Type
                } else if next_is_paren {
                    TokenType::Function
                } else {
                    TokenType::Identifier
                };
                tokens.push(SyntaxToken {
                    token_type: tt,
                    start_col: start,
                    end_col: i,
                    text: word.to_string(),
                });
                continue;
            }

            let start = i;
            i += ch.len_utf8();
            let tt = if matches!(ch, '+' | '-' | '*' | '/' | '=' | '!' | '<' | '>' | '&' | '|' | ':') {
                TokenType::Operator
            } else {
                TokenType::Punctuation
            };
            tokens.push(SyntaxToken {
                token_type: tt,
                start_col: start,
                end_col: i,
                text: line_text[start..i].to_string(),
            });
        }

        tokens
    }

    fn fold_ranges(&self, buffer: &LineBuffer) -> Vec<FoldRange> {
        let mut ranges = Vec::new();
        let mut stack = Vec::new();
        for idx in 0..buffer.line_count() {
            let line = buffer.line(idx).unwrap_or("");
            for ch in line.chars() {
                if ch == '{' {
                    stack.push(idx);
                } else if ch == '}' {
                    if let Some(start) = stack.pop() {
                        if idx > start {
                            ranges.push(FoldRange {
                                start_line: start,
                                end_line: idx,
                                collapsed: false,
                            });
                        }
                    }
                }
            }
        }
        ranges
    }
}
