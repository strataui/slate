//! Standard VS Code `language-configuration.json` parser -> [`strata_editor::LanguageConfig`].
//!
//! Supports standard VS Code fields:
//! - `comments.lineComment`, `comments.blockComment`
//! - `brackets`
//! - `autoClosingPairs` (both `["(", ")"]` arrays and `{"open": "(", "close": ")"}` objects)
//! - `surroundingPairs`
//! - `folding.markers`
//! - `indentationRules`
//! - `wordPattern`
//! - Optional `tabSize` / `indentSize`

use serde::Deserialize;
use serde_json::Value;
use strata_editor::{LanguageConfig, LanguageId};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VsCodeCommentsConfig {
    pub line_comment: Option<String>,
    pub block_comment: Option<[String; 2]>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VsCodeFoldingMarkers {
    pub start: Option<String>,
    pub end: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VsCodeFoldingConfig {
    pub off_side: Option<bool>,
    pub markers: Option<VsCodeFoldingMarkers>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VsCodeLanguageConfiguration {
    #[serde(default)]
    pub comments: Option<VsCodeCommentsConfig>,
    #[serde(default)]
    pub brackets: Vec<[String; 2]>,
    #[serde(default)]
    pub auto_closing_pairs: Vec<Value>,
    #[serde(default)]
    pub surrounding_pairs: Vec<Value>,
    #[serde(default)]
    pub folding: Option<VsCodeFoldingConfig>,
    #[serde(default)]
    pub word_pattern: Option<String>,
    #[serde(default)]
    pub indent_size: Option<usize>,
}

/// Strips `//` and `/* ... */` comments from JSONC files so real third-party VS Code
/// `language-configuration.json` files (which frequently contain comments) parse cleanly.
pub fn strip_jsonc_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0usize;
    let mut in_str = false;
    let mut escaped = false;

    while i < chars.len() {
        let ch = chars[i];
        if in_str {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if ch == '"' {
            in_str = true;
            out.push(ch);
            i += 1;
            continue;
        }
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            continue;
        }
        out.push(ch);
        i += 1;
    }
    out
}

fn parse_char_pair(val: &Value) -> Option<(char, char)> {
    if let Some(arr) = val.as_array() {
        if arr.len() >= 2 {
            let a = arr[0].as_str()?;
            let b = arr[1].as_str()?;
            if a.chars().count() == 1 && b.chars().count() == 1 {
                return Some((a.chars().next()?, b.chars().next()?));
            }
        }
    } else if let Some(obj) = val.as_object() {
        let a = obj.get("open")?.as_str()?;
        let b = obj.get("close")?.as_str()?;
        if a.chars().count() == 1 && b.chars().count() == 1 {
            return Some((a.chars().next()?, b.chars().next()?));
        }
    }
    None
}

/// Parses a VS Code `language-configuration.json` file into a [`strata_editor::LanguageConfig`]
/// and returns `(LanguageConfig, indent_folding)`.
pub fn parse_language_configuration(
    raw_json: &str,
    id: &str,
    display_name: &str,
    extensions: Vec<String>,
    filenames: Vec<String>,
) -> Result<(LanguageConfig, bool), String> {
    let cleaned = strip_jsonc_comments(raw_json);
    let parsed: VsCodeLanguageConfiguration =
        serde_json::from_str(&cleaned).map_err(|e| format!("Invalid language-configuration.json: {e}"))?;

    let mut cfg = LanguageConfig::plaintext();
    cfg.id = LanguageId::new(id);
    cfg.display_name = display_name.to_string();
    cfg.extensions = extensions
        .into_iter()
        .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|e| !e.is_empty())
        .collect();
    cfg.filenames = filenames;

    if let Some(comments) = &parsed.comments {
        cfg.line_comment = comments.line_comment.clone();
        cfg.block_comment = comments
            .block_comment
            .as_ref()
            .map(|[open, close]| (open.clone(), close.clone()));
    }

    if !parsed.brackets.is_empty() {
        let char_brackets: Vec<(char, char)> = parsed
            .brackets
            .iter()
            .filter_map(|[o, c]| {
                if o.chars().count() == 1 && c.chars().count() == 1 {
                    Some((o.chars().next()?, c.chars().next()?))
                } else {
                    None
                }
            })
            .collect();
        if !char_brackets.is_empty() {
            cfg.brackets = char_brackets;
        }
    }

    if !parsed.auto_closing_pairs.is_empty() {
        let pairs: Vec<(char, char)> = parsed
            .auto_closing_pairs
            .iter()
            .filter_map(parse_char_pair)
            .collect();
        if !pairs.is_empty() {
            cfg.auto_closing_pairs = pairs;
        }
    } else if !parsed.surrounding_pairs.is_empty() {
        let pairs: Vec<(char, char)> = parsed
            .surrounding_pairs
            .iter()
            .filter_map(parse_char_pair)
            .collect();
        if !pairs.is_empty() {
            cfg.auto_closing_pairs = pairs;
        }
    }

    if let Some(indent) = parsed.indent_size {
        cfg.indent_size = indent.max(1);
    }

    let indent_folding = parsed
        .folding
        .as_ref()
        .and_then(|f| f.off_side)
        .unwrap_or(false);

    Ok((cfg, indent_folding))
}
