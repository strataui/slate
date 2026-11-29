//! Declarative Multi-Language IntelliSense Engine (`intellisense.json` + `snippets/*.json`).
//!
//! Supplies instant offline IDE intelligence across all 31+ language extensions:
//! - Curated stdlib/keyword/API completions + snippet expansion + live buffer identifier harvesting
//! - Curated Hover docs + signature help + local declaration previews
//! - Regex-based Outline Symbol Extractors (populating Outline, Breadcrumbs, `Ctrl+Shift+O`, `Ctrl+T`)
//! - Workspace-wide Go-to-Definition indexer
//! - Built-in JSON pretty-printer & trailing-whitespace formatter

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use regex::Regex;
use serde::Deserialize;
use strata_editor::{
    CompletionItem, CompletionItemKind, CompletionProvider, DocumentSymbol,
    DocumentSymbolProvider, FormattingProvider, HoverInfo, HoverProvider, LanguageId, Position,
    SymbolKind,
};

use crate::snippets::{expand_snippet_body, SnippetDefinition};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntelliSenseCompletionSpec {
    pub label: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub insert_text: Option<String>,
    #[serde(default)]
    pub documentation: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntelliSenseHoverSpec {
    pub title: String,
    #[serde(default)]
    pub markdown: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntelliSenseSignatureSpec {
    pub label: String,
    #[serde(default)]
    pub parameters: Vec<String>,
    #[serde(default)]
    pub documentation: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlinePatternSpec {
    pub regex: String,
    pub kind: String,
    #[serde(default = "default_group_one")]
    pub name_group: usize,
    #[serde(default)]
    pub detail_group: Option<usize>,
}

fn default_group_one() -> usize {
    1
}

/// Declarative per-language IntelliSense pack loaded from `extensions/languages/<lang>/intellisense.json`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntelliSensePack {
    #[serde(default)]
    pub trigger_characters: Vec<String>,
    #[serde(default)]
    pub completions: Vec<IntelliSenseCompletionSpec>,
    #[serde(default)]
    pub hovers: HashMap<String, IntelliSenseHoverSpec>,
    #[serde(default)]
    pub signatures: HashMap<String, IntelliSenseSignatureSpec>,
    #[serde(default)]
    pub outline_patterns: Vec<OutlinePatternSpec>,
}

impl IntelliSensePack {
    pub fn from_json(raw: &str) -> Result<Self, String> {
        serde_json::from_str(raw).map_err(|e| format!("Invalid intellisense.json: {e}"))
    }
}

fn parse_completion_kind(kind: &str) -> CompletionItemKind {
    match kind.to_ascii_lowercase().as_str() {
        "keyword" => CompletionItemKind::Keyword,
        "function" | "fn" => CompletionItemKind::Function,
        "method" => CompletionItemKind::Method,
        "struct" | "class" => CompletionItemKind::Struct,
        "enum" => CompletionItemKind::Enum,
        "interface" | "trait" => CompletionItemKind::Interface,
        "module" | "namespace" => CompletionItemKind::Module,
        "variable" | "field" => CompletionItemKind::Variable,
        "property" => CompletionItemKind::Property,
        "constant" => CompletionItemKind::Constant,
        "snippet" => CompletionItemKind::Snippet,
        "type" | "typeparameter" => CompletionItemKind::TypeParameter,
        _ => CompletionItemKind::Text,
    }
}

fn parse_symbol_kind(kind: &str) -> SymbolKind {
    match kind.to_ascii_lowercase().as_str() {
        "module" | "namespace" => SymbolKind::Module,
        "struct" => SymbolKind::Struct,
        "class" => SymbolKind::Class,
        "enum" => SymbolKind::Enum,
        "interface" => SymbolKind::Interface,
        "trait" => SymbolKind::Trait,
        "impl" => SymbolKind::Impl,
        "function" | "fn" => SymbolKind::Function,
        "method" => SymbolKind::Method,
        "constant" | "const" => SymbolKind::Constant,
        "variable" | "var" => SymbolKind::Variable,
        "property" | "field" => SymbolKind::Property,
        _ => SymbolKind::Function,
    }
}

fn extract_prefix_before(text: &str, pos: Position) -> String {
    let Some(line) = text.lines().nth(pos.line) else {
        return String::new();
    };
    let chars: Vec<char> = line.chars().collect();
    let end = pos.col.min(chars.len());
    let mut start = end;
    while start > 0 && (chars[start - 1].is_alphanumeric() || chars[start - 1] == '_') {
        start -= 1;
    }
    chars[start..end].iter().collect()
}

/// Combined completion provider merging `intellisense.json` + `snippets/*.json` + live buffer identifiers.
pub struct GrammarCompletionProvider {
    pub language_id: LanguageId,
    pub triggers: Vec<char>,
    pub pack: Arc<IntelliSensePack>,
    pub snippets: Arc<Vec<SnippetDefinition>>,
}

impl GrammarCompletionProvider {
    pub fn new(
        language_id: LanguageId,
        pack: Arc<IntelliSensePack>,
        snippets: Arc<Vec<SnippetDefinition>>,
    ) -> Self {
        let mut triggers: Vec<char> = pack
            .trigger_characters
            .iter()
            .filter_map(|s| s.chars().next())
            .collect();
        if triggers.is_empty() {
            triggers = vec!['.', ':', '/'];
        }
        Self {
            language_id,
            triggers,
            pack,
            snippets,
        }
    }
}

impl CompletionProvider for GrammarCompletionProvider {
    fn language_id(&self) -> LanguageId {
        self.language_id.clone()
    }

    fn trigger_characters(&self) -> &[char] {
        &self.triggers
    }

    fn provide_completions(&self, text: &str, pos: Position) -> Vec<CompletionItem> {
        let prefix = extract_prefix_before(text, pos);
        let lower_prefix = prefix.to_ascii_lowercase();
        let mut items = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();

        // 1. Curated IntelliSense items from `intellisense.json`
        for spec in &self.pack.completions {
            if !lower_prefix.is_empty()
                && !spec.label.to_ascii_lowercase().starts_with(&lower_prefix)
            {
                continue;
            }
            if seen.insert(spec.label.clone()) {
                items.push(CompletionItem {
                    label: spec.label.clone(),
                    insert_text: spec
                        .insert_text
                        .clone()
                        .unwrap_or_else(|| spec.label.clone()),
                    kind: parse_completion_kind(&spec.kind),
                    detail: spec.detail.clone(),
                    documentation: spec.documentation.clone(),
                    sort_priority: 10,
                });
            }
        }

        // 2. Language snippets from `snippets/*.json`
        for snip in self.snippets.iter() {
            for pfx in &snip.prefixes {
                if !lower_prefix.is_empty() && !pfx.to_ascii_lowercase().starts_with(&lower_prefix)
                {
                    continue;
                }
                if seen.insert(pfx.clone()) {
                    items.push(CompletionItem {
                        label: pfx.clone(),
                        insert_text: expand_snippet_body(&snip.body),
                        kind: CompletionItemKind::Snippet,
                        detail: Some(snip.name.clone()),
                        documentation: Some(snip.description.clone()),
                        sort_priority: 15,
                    });
                }
            }
        }

        // 3. Live identifiers harvested from the current document
        let lang_label = self.language_id.as_str();
        for line in text.lines().take(1500) {
            let mut token = String::new();
            for ch in line.chars() {
                if ch.is_alphanumeric() || ch == '_' {
                    token.push(ch);
                } else {
                    if token.len() >= 2
                        && token != prefix
                        && (lower_prefix.is_empty()
                            || token.to_ascii_lowercase().starts_with(&lower_prefix))
                        && seen.insert(token.clone())
                    {
                        items.push(CompletionItem {
                            label: token.clone(),
                            insert_text: token.clone(),
                            kind: CompletionItemKind::Variable,
                            detail: Some(format!("local ({lang_label})")),
                            documentation: None,
                            sort_priority: 50,
                        });
                    }
                    token.clear();
                }
            }
            if token.len() >= 2
                && token != prefix
                && (lower_prefix.is_empty()
                    || token.to_ascii_lowercase().starts_with(&lower_prefix))
                && seen.insert(token.clone())
            {
                items.push(CompletionItem {
                    label: token.clone(),
                    insert_text: token.clone(),
                    kind: CompletionItemKind::Variable,
                    detail: Some(format!("local ({lang_label})")),
                    documentation: None,
                    sort_priority: 50,
                });
            }
        }

        items.sort_by(|a, b| a.sort_priority.cmp(&b.sort_priority).then(a.label.cmp(&b.label)));
        items.truncate(40);
        items
    }
}

/// Hover documentation provider backed by `intellisense.json` + signature help + local definitions.
pub struct GrammarHoverProvider {
    pub language_id: LanguageId,
    pub pack: Arc<IntelliSensePack>,
}

impl HoverProvider for GrammarHoverProvider {
    fn language_id(&self) -> LanguageId {
        self.language_id.clone()
    }

    fn provide_hover(&self, text: &str, pos: Position) -> Option<HoverInfo> {
        let line = text.lines().nth(pos.line)?;
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            return None;
        }
        let idx = pos.col.min(chars.len().saturating_sub(1));
        if !chars[idx].is_alphanumeric() && chars[idx] != '_' {
            return None;
        }
        let mut s = idx;
        while s > 0 && (chars[s - 1].is_alphanumeric() || chars[s - 1] == '_') {
            s -= 1;
        }
        let mut e = idx + 1;
        while e < chars.len() && (chars[e].is_alphanumeric() || chars[e] == '_') {
            e += 1;
        }
        let word: String = chars[s..e].iter().collect();
        let lang_str = self.language_id.as_str();

        if let Some(h) = self.pack.hovers.get(&word) {
            return Some(HoverInfo {
                title: h.title.clone(),
                markdown: h.markdown.clone(),
                range: Some((Position::new(pos.line, s), Position::new(pos.line, e))),
            });
        }
        if let Some(sig) = self.pack.signatures.get(&word) {
            return Some(HoverInfo {
                title: sig.label.clone(),
                markdown: sig
                    .documentation
                    .clone()
                    .unwrap_or_else(|| format!("Parameters: {}", sig.parameters.join(", "))),
                range: Some((Position::new(pos.line, s), Position::new(pos.line, e))),
            });
        }
        if let Some(comp) = self.pack.completions.iter().find(|c| c.label == word) {
            return Some(HoverInfo {
                title: comp
                    .detail
                    .clone()
                    .unwrap_or_else(|| format!("({lang_str}) {}", comp.label)),
                markdown: comp
                    .documentation
                    .clone()
                    .unwrap_or_else(|| format!("`{}` ({})", comp.label, comp.kind)),
                range: Some((Position::new(pos.line, s), Position::new(pos.line, e))),
            });
        }

        // Local declaration fallback: find first defining line in current document
        for (row, l) in text.lines().take(1500).enumerate() {
            let trimmed = l.trim();
            if (trimmed.contains(&format!("fn {word}"))
                || trimmed.contains(&format!("def {word}"))
                || trimmed.contains(&format!("func {word}"))
                || trimmed.contains(&format!("function {word}"))
                || trimmed.contains(&format!("struct {word}"))
                || trimmed.contains(&format!("class {word}"))
                || trimmed.contains(&format!("enum {word}"))
                || trimmed.contains(&format!("interface {word}"))
                || trimmed.contains(&format!("trait {word}")))
                && row != pos.line
            {
                return Some(HoverInfo {
                    title: format!("{word} (line {})", row + 1),
                    markdown: format!("```{lang_str}\n{trimmed}\n```"),
                    range: Some((Position::new(pos.line, s), Position::new(pos.line, e))),
                });
            }
        }
        None
    }
}

struct CompiledOutlinePattern {
    regex: Regex,
    kind: SymbolKind,
    name_group: usize,
    detail_group: Option<usize>,
}

/// Regex-driven multi-language document symbol provider for Outline, Breadcrumbs, `Ctrl+Shift+O`, `Ctrl+T`.
pub struct GrammarSymbolProvider {
    language_id: LanguageId,
    patterns: Vec<CompiledOutlinePattern>,
}

impl GrammarSymbolProvider {
    pub fn from_pack(language_id: LanguageId, pack: &IntelliSensePack) -> Self {
        let mut patterns = Vec::new();
        for spec in &pack.outline_patterns {
            if let Ok(regex) = Regex::new(&spec.regex) {
                patterns.push(CompiledOutlinePattern {
                    regex,
                    kind: parse_symbol_kind(&spec.kind),
                    name_group: spec.name_group,
                    detail_group: spec.detail_group,
                });
            }
        }
        Self {
            language_id,
            patterns,
        }
    }
}

impl DocumentSymbolProvider for GrammarSymbolProvider {
    fn language_id(&self) -> LanguageId {
        self.language_id.clone()
    }

    fn provide_symbols(&self, text: &str) -> Vec<DocumentSymbol> {
        let mut out = Vec::new();
        for (row, line) in text.lines().take(5000).enumerate() {
            for pat in &self.patterns {
                if let Some(caps) = pat.regex.captures(line) {
                    if let Some(m) = caps.get(pat.name_group) {
                        let name = m.as_str().trim().to_string();
                        if !name.is_empty() {
                            let detail = pat
                                .detail_group
                                .and_then(|g| caps.get(g))
                                .map(|d| d.as_str().trim().to_string());
                            let col = line[..m.start()].chars().count();
                            out.push(DocumentSymbol {
                                name,
                                detail,
                                kind: pat.kind,
                                start_line: row,
                                end_line: row,
                                selection_col: col,
                                children: Vec::new(),
                            });
                            break;
                        }
                    }
                }
            }
        }
        out
    }
}

/// Lightweight built-in formatter (pretty-prints JSON; trims trailing whitespace on other languages).
pub struct GrammarFormattingProvider {
    pub language_id: LanguageId,
}

impl FormattingProvider for GrammarFormattingProvider {
    fn language_id(&self) -> LanguageId {
        self.language_id.clone()
    }

    fn format_document(&self, text: &str, tab_size: usize) -> Option<String> {
        if self.language_id.as_str() == "json" {
            let val: serde_json::Value = serde_json::from_str(text).ok()?;
            let pretty = serde_json::to_string_pretty(&val).ok()?;
            return Some(format!("{pretty}\n"));
        }
        let _ = tab_size;
        let mut changed = false;
        let mut lines = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim_end_matches([' ', '\t']);
            if trimmed.len() != line.len() {
                changed = true;
            }
            lines.push(trimmed);
        }
        if !changed {
            return None;
        }
        let mut out = lines.join("\n");
        if text.ends_with('\n') {
            out.push('\n');
        }
        Some(out)
    }
}

/// Workspace-indexed symbol entry for `Go to Symbol in Workspace` (`Ctrl+T`) and `Go to Definition` (`F12`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceSymbolHit {
    pub name: String,
    pub kind: SymbolKind,
    pub path: String,
    pub line: usize,
    pub col: usize,
    pub preview: String,
}

/// Finds definition locations matching `symbol_name` across a list of `(path, content)` workspace files.
pub fn find_workspace_definitions(
    files: &[(String, String)],
    symbol_name: &str,
    providers: &HashMap<String, Arc<GrammarSymbolProvider>>,
    ext_to_lang: &HashMap<String, String>,
) -> Vec<WorkspaceSymbolHit> {
    let mut hits = Vec::new();
    for (path, content) in files {
        let ext = Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let Some(lang) = ext_to_lang.get(&ext) else {
            continue;
        };
        let Some(provider) = providers.get(lang) else {
            continue;
        };
        for sym in provider.provide_symbols(content) {
            if sym.name == symbol_name {
                hits.push(WorkspaceSymbolHit {
                    name: sym.name,
                    kind: sym.kind,
                    path: path.clone(),
                    line: sym.start_line,
                    col: sym.selection_col,
                    preview: content
                        .lines()
                        .nth(sym.start_line)
                        .unwrap_or("")
                        .trim()
                        .to_string(),
                });
            }
        }
    }
    hits
}
