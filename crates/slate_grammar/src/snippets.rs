//! Standard VS Code `snippets/<lang>.json` parser and tab-stop expander.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;

use crate::lang_config::strip_jsonc_comments;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnippetDefinition {
    pub name: String,
    pub prefixes: Vec<String>,
    pub body: String,
    pub description: String,
}

#[derive(Debug, Deserialize)]
struct RawSnippetEntry {
    prefix: Value,
    body: Value,
    #[serde(default)]
    description: Option<String>,
}

/// Parses a standard VS Code snippets JSON file into a list of [`SnippetDefinition`] entries.
pub fn parse_snippets_json(raw_json: &str) -> Result<Vec<SnippetDefinition>, String> {
    let cleaned = strip_jsonc_comments(raw_json);
    let map: HashMap<String, RawSnippetEntry> =
        serde_json::from_str(&cleaned).map_err(|e| format!("Invalid snippets json: {e}"))?;

    let mut out = Vec::with_capacity(map.len());
    for (name, entry) in map {
        let prefixes = match entry.prefix {
            Value::String(s) => vec![s],
            Value::Array(arr) => arr
                .into_iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect(),
            _ => Vec::new(),
        };
        if prefixes.is_empty() {
            continue;
        }
        let body = match entry.body {
            Value::String(s) => s,
            Value::Array(arr) => arr
                .into_iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect::<Vec<_>>()
                .join("\n"),
            _ => String::new(),
        };
        out.push(SnippetDefinition {
            description: entry.description.unwrap_or_else(|| name.clone()),
            name,
            prefixes,
            body,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// Expands VS Code snippet placeholders (`$0`, `$1`, `${1:default}`) into clean insertable text.
pub fn expand_snippet_body(body: &str) -> String {
    let chars: Vec<char> = body.chars().collect();
    let mut out = String::with_capacity(body.len());
    let mut i = 0usize;

    while i < chars.len() {
        if chars[i] == '$' && i + 1 < chars.len() {
            if chars[i + 1] == '{' {
                // `${1:placeholder}` or `${1}`
                if let Some(close_rel) = chars[i + 2..].iter().position(|&c| c == '}') {
                    let inner: String = chars[i + 2..i + 2 + close_rel].iter().collect();
                    if let Some((_, default_val)) = inner.split_once(':') {
                        out.push_str(default_val);
                    }
                    i = i + 2 + close_rel + 1;
                    continue;
                }
            } else if chars[i + 1].is_ascii_digit() {
                // `$0`, `$1`, `$12`
                i += 2;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}
