//! Context Keys & Boolean `when`-Clause Expression Evaluator.
//!
//! Powers conditional keybindings, menus, view visibility, and command preconditions
//! with VS Code-compatible boolean expressions:
//! - Logical operators: `&&`, `||`, `!`, parentheses `(...)`
//! - Comparisons: `==`, `!=`, `in`
//! - Literals: `'string'`, `"string"`, `true`, `false`, numbers, or bare context keys.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};

/// Typed value stored in [`ContextKeyService`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ContextValue {
    Bool(bool),
    String(String),
    Number(f64),
    StringList(Vec<String>),
}

impl ContextValue {
    pub fn is_truthy(&self) -> bool {
        match self {
            Self::Bool(b) => *b,
            Self::String(s) => !s.is_empty(),
            Self::Number(n) => *n != 0.0 && !n.is_nan(),
            Self::StringList(v) => !v.is_empty(),
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// Thread-safe store of active workbench context keys (e.g. `editorTextFocus`,
/// `editorLangId`, `sidebarVisible`, `inDebugMode`, `remoteName`).
#[derive(Debug, Clone, Default)]
pub struct ContextKeyService {
    values: Arc<RwLock<HashMap<String, ContextValue>>>,
}

impl ContextKeyService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&self, key: impl Into<String>, value: ContextValue) {
        if let Ok(mut map) = self.values.write() {
            map.insert(key.into(), value);
        }
    }

    pub fn set_bool(&self, key: impl Into<String>, value: bool) {
        self.set(key, ContextValue::Bool(value));
    }

    pub fn set_string(&self, key: impl Into<String>, value: impl Into<String>) {
        self.set(key, ContextValue::String(value.into()));
    }

    pub fn remove(&self, key: &str) {
        if let Ok(mut map) = self.values.write() {
            map.remove(key);
        }
    }

    pub fn get(&self, key: &str) -> Option<ContextValue> {
        self.values.read().ok()?.get(key).cloned()
    }

    pub fn snapshot(&self) -> HashMap<String, ContextValue> {
        self.values
            .read()
            .map(|m| m.clone())
            .unwrap_or_default()
    }

    /// Evaluates a VS Code-style `when` expression string against current context keys.
    /// Empty or whitespace-only expressions evaluate to `true`.
    pub fn evaluate(&self, expr: &str) -> bool {
        let trimmed = expr.trim();
        if trimmed.is_empty() {
            return true;
        }
        let Ok(parsed) = WhenExpr::parse(trimmed) else {
            return false;
        };
        let snap = self.snapshot();
        parsed.eval(&snap)
    }
}

/// Parsed AST for a `when` boolean expression.
#[derive(Debug, Clone, PartialEq)]
pub enum WhenExpr {
    Or(Box<WhenExpr>, Box<WhenExpr>),
    And(Box<WhenExpr>, Box<WhenExpr>),
    Not(Box<WhenExpr>),
    Eq(String, WhenLiteral),
    Neq(String, WhenLiteral),
    In(String, String),
    Key(String),
    BoolLit(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub enum WhenLiteral {
    String(String),
    Bool(bool),
    Number(f64),
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    And,
    Or,
    Not,
    Eq,
    Neq,
    In,
    LParen,
    RParen,
    Str(String),
    Ident(String),
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '&' && i + 1 < chars.len() && chars[i + 1] == '&' {
            tokens.push(Token::And);
            i += 2;
            continue;
        }
        if c == '|' && i + 1 < chars.len() && chars[i + 1] == '|' {
            tokens.push(Token::Or);
            i += 2;
            continue;
        }
        if c == '=' && i + 1 < chars.len() && chars[i + 1] == '=' {
            tokens.push(Token::Eq);
            i += 2;
            continue;
        }
        if c == '!' && i + 1 < chars.len() && chars[i + 1] == '=' {
            tokens.push(Token::Neq);
            i += 2;
            continue;
        }
        if c == '!' {
            tokens.push(Token::Not);
            i += 1;
            continue;
        }
        if c == '(' {
            tokens.push(Token::LParen);
            i += 1;
            continue;
        }
        if c == ')' {
            tokens.push(Token::RParen);
            i += 1;
            continue;
        }
        if c == '\'' || c == '"' {
            let quote = c;
            i += 1;
            let mut buf = String::new();
            let mut closed = false;
            while i < chars.len() {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    buf.push(chars[i + 1]);
                    i += 2;
                } else if chars[i] == quote {
                    i += 1;
                    closed = true;
                    break;
                } else {
                    buf.push(chars[i]);
                    i += 1;
                }
            }
            if !closed {
                return Err("Unterminated string literal in when-expression".to_string());
            }
            tokens.push(Token::Str(buf));
            continue;
        }
        if c.is_alphanumeric() || matches!(c, '_' | '.' | '-' | ':' | '/') {
            let start = i;
            while i < chars.len()
                && (chars[i].is_alphanumeric()
                    || matches!(chars[i], '_' | '.' | '-' | ':' | '/'))
            {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            if ident == "in" {
                tokens.push(Token::In);
            } else {
                tokens.push(Token::Ident(ident));
            }
            continue;
        }
        return Err(format!("Unexpected character '{c}' in when-expression"));
    }
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        if self.pos < self.tokens.len() {
            let tok = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(tok)
        } else {
            None
        }
    }

    fn parse_or(&mut self) -> Result<WhenExpr, String> {
        let mut lhs = self.parse_and()?;
        while matches!(self.peek(), Some(Token::Or)) {
            self.next();
            let rhs = self.parse_and()?;
            lhs = WhenExpr::Or(Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> Result<WhenExpr, String> {
        let mut lhs = self.parse_unary()?;
        while matches!(self.peek(), Some(Token::And)) {
            self.next();
            let rhs = self.parse_unary()?;
            lhs = WhenExpr::And(Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<WhenExpr, String> {
        if matches!(self.peek(), Some(Token::Not)) {
            self.next();
            let inner = self.parse_unary()?;
            return Ok(WhenExpr::Not(Box::new(inner)));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<WhenExpr, String> {
        match self.next() {
            Some(Token::LParen) => {
                let inner = self.parse_or()?;
                if !matches!(self.next(), Some(Token::RParen)) {
                    return Err("Missing closing ')' in when-expression".to_string());
                }
                Ok(inner)
            }
            Some(Token::Ident(ident)) => {
                match self.peek() {
                    Some(Token::Eq) => {
                        self.next();
                        let lit = self.parse_literal()?;
                        Ok(WhenExpr::Eq(ident, lit))
                    }
                    Some(Token::Neq) => {
                        self.next();
                        let lit = self.parse_literal()?;
                        Ok(WhenExpr::Neq(ident, lit))
                    }
                    Some(Token::In) => {
                        self.next();
                        match self.next() {
                            Some(Token::Ident(list_key)) => Ok(WhenExpr::In(ident, list_key)),
                            _ => Err("Expected context list key after 'in'".to_string()),
                        }
                    }
                    _ => match ident.as_str() {
                        "true" => Ok(WhenExpr::BoolLit(true)),
                        "false" => Ok(WhenExpr::BoolLit(false)),
                        _ => Ok(WhenExpr::Key(ident)),
                    },
                }
            }
            other => Err(format!("Unexpected token {other:?} in when-expression")),
        }
    }

    fn parse_literal(&mut self) -> Result<WhenLiteral, String> {
        match self.next() {
            Some(Token::Str(s)) => Ok(WhenLiteral::String(s)),
            Some(Token::Ident(ident)) => match ident.as_str() {
                "true" => Ok(WhenLiteral::Bool(true)),
                "false" => Ok(WhenLiteral::Bool(false)),
                _ => {
                    if let Ok(n) = ident.parse::<f64>() {
                        Ok(WhenLiteral::Number(n))
                    } else {
                        Ok(WhenLiteral::String(ident))
                    }
                }
            },
            other => Err(format!("Expected literal value, got {other:?}")),
        }
    }
}

impl WhenExpr {
    pub fn parse(input: &str) -> Result<Self, String> {
        let tokens = tokenize(input)?;
        if tokens.is_empty() {
            return Ok(Self::BoolLit(true));
        }
        let mut parser = Parser { tokens, pos: 0 };
        let expr = parser.parse_or()?;
        if parser.pos < parser.tokens.len() {
            return Err("Trailing unexpected tokens in when-expression".to_string());
        }
        Ok(expr)
    }

    pub fn eval(&self, ctx: &HashMap<String, ContextValue>) -> bool {
        match self {
            Self::Or(a, b) => a.eval(ctx) || b.eval(ctx),
            Self::And(a, b) => a.eval(ctx) && b.eval(ctx),
            Self::Not(a) => !a.eval(ctx),
            Self::BoolLit(b) => *b,
            Self::Key(k) => ctx.get(k).is_some_and(ContextValue::is_truthy),
            Self::Eq(k, lit) => matches_literal(ctx.get(k), lit),
            Self::Neq(k, lit) => !matches_literal(ctx.get(k), lit),
            Self::In(item_key, list_key) => {
                let needle = match ctx.get(item_key) {
                    Some(ContextValue::String(s)) => s.as_str(),
                    None => item_key.as_str(),
                    _ => return false,
                };
                match ctx.get(list_key) {
                    Some(ContextValue::StringList(list)) => list.iter().any(|s| s == needle),
                    _ => false,
                }
            }
        }
    }
}

fn matches_literal(val: Option<&ContextValue>, lit: &WhenLiteral) -> bool {
    match (val, lit) {
        (Some(ContextValue::String(a)), WhenLiteral::String(b)) => a == b,
        (Some(ContextValue::Bool(a)), WhenLiteral::Bool(b)) => a == b,
        (Some(ContextValue::Number(a)), WhenLiteral::Number(b)) => (a - b).abs() < f64::EPSILON,
        (Some(ContextValue::String(a)), WhenLiteral::Bool(b)) => {
            (*b && a == "true") || (!*b && a == "false")
        }
        (None, WhenLiteral::Bool(false)) => true,
        (None, WhenLiteral::String(b)) => b.is_empty(),
        _ => false,
    }
}
