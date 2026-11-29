//! Decoupled Modular Language Plugins (`strata.languages.*`).
//!
//! Each programming language is completely separated from the raw **Slate** (`strata-editor`)
//! core and plugs in via [`LanguageRegistry`]:
//! - Syntax highlighting (`SyntaxProvider`)
//! - Folding & structural diagnostics (e.g., live JSON syntax errors)
//! - Local IntelliSense completions (`CompletionProvider`) & Hover docs (`HoverProvider`)
//! - Formatting (`FormattingProvider`, e.g. JSON pretty-printer)
//! - External LSP server binding specs (`rust-analyzer`, `gopls`, `typescript-language-server`, `pyright`).

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::{json, Value};
use strata_editor::{
    CompletionItem, CompletionItemKind, CompletionPopupState, CompletionProvider, FoldRange,
    FormattingProvider, HoverInfo, HoverPopupState, HoverProvider, LanguageConfig, LanguageId,
    LineBuffer, Position, SyntaxDiagnostic, SyntaxProvider, SyntaxToken, TokenType,
};
use slate_plugin_api::{
    Capability, ContributedCommand, PluginContributes, PluginManifest, StudioPlugin,
};
use slate_workbench::{WorkbenchActionHook, WorkbenchState};

/// Language server launch specification associated with a language plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspServerSpec {
    pub language_id: String,
    pub program: String,
    pub args: Vec<String>,
}

/// Reusable, table-driven high-speed language syntax provider with structural folding
/// and optional JSON diagnostic validation.
#[derive(Clone)]
pub struct ModularSyntaxProvider {
    id: LanguageId,
    keywords: HashSet<&'static str>,
    control: HashSet<&'static str>,
    types: HashSet<&'static str>,
    booleans: HashSet<&'static str>,
    line_comment: Option<&'static str>,
    validate_json: bool,
    indent_folding: bool,
}

impl ModularSyntaxProvider {
    fn new(
        id: &str,
        keywords: &[&'static str],
        control: &[&'static str],
        types: &[&'static str],
        booleans: &[&'static str],
        line_comment: Option<&'static str>,
    ) -> Self {
        Self {
            id: LanguageId::new(id),
            keywords: keywords.iter().copied().collect(),
            control: control.iter().copied().collect(),
            types: types.iter().copied().collect(),
            booleans: booleans.iter().copied().collect(),
            line_comment,
            validate_json: id == "json",
            indent_folding: id == "python" || id == "yaml",
        }
    }
}

impl SyntaxProvider for ModularSyntaxProvider {
    fn language_id(&self) -> LanguageId {
        self.id.clone()
    }

    fn clone_box(&self) -> Box<dyn SyntaxProvider> {
        Box::new(self.clone())
    }

    fn parse_full(&mut self, _buffer: &LineBuffer) {}

    fn tokenize_line(&self, _line_idx: usize, line_text: &str) -> Vec<SyntaxToken> {
        let mut tokens = Vec::new();
        let len = line_text.len();
        let mut i = 0usize;

        // Markdown headings
        if self.id.as_str() == "markdown" && line_text.trim_start().starts_with('#') {
            return vec![SyntaxToken {
                token_type: TokenType::Heading,
                start_col: 0,
                end_col: len,
                text: line_text.to_string(),
            }];
        }

        // TOML `[section]` headers
        if self.id.as_str() == "toml" && line_text.trim_start().starts_with('[') {
            return vec![SyntaxToken {
                token_type: TokenType::Namespace,
                start_col: 0,
                end_col: len,
                text: line_text.to_string(),
            }];
        }

        while i < len {
            let ch = line_text[i..].chars().next().unwrap();
            if ch.is_whitespace() {
                i += ch.len_utf8();
                continue;
            }

            if let Some(lc) = self.line_comment {
                if line_text[i..].starts_with(lc) {
                    let is_doc = line_text[i..].starts_with("///") || line_text[i..].starts_with("//!");
                    tokens.push(SyntaxToken {
                        token_type: if is_doc {
                            TokenType::DocComment
                        } else {
                            TokenType::Comment
                        },
                        start_col: i,
                        end_col: len,
                        text: line_text[i..len].to_string(),
                    });
                    break;
                }
            }

            if ch == '"' || ch == '\'' || ch == '`' {
                let start = i;
                let q = ch;
                i += ch.len_utf8();
                while i < len {
                    let c = line_text[i..].chars().next().unwrap();
                    i += c.len_utf8();
                    if c == '\\' && i < len {
                        let nc = line_text[i..].chars().next().unwrap();
                        i += nc.len_utf8();
                    } else if c == q {
                        break;
                    }
                }
                let after = line_text[i..].trim_start();
                let tt = if self.id.as_str() == "json" && after.starts_with(':') {
                    TokenType::Property
                } else {
                    TokenType::String
                };
                tokens.push(SyntaxToken {
                    token_type: tt,
                    start_col: start,
                    end_col: i,
                    text: line_text[start..i].to_string(),
                });
                continue;
            }

            if ch == '#' && self.id.as_str() == "rust" && line_text[i..].starts_with("#[") {
                let start = i;
                while i < len {
                    let c = line_text[i..].chars().next().unwrap();
                    i += c.len_utf8();
                    if c == ']' {
                        break;
                    }
                }
                tokens.push(SyntaxToken {
                    token_type: TokenType::Attribute,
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
                    if c.is_ascii_alphanumeric() || matches!(c, '.' | '_') {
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
                let rest = &line_text[i..];
                let tt = if self.id.as_str() == "rust" && rest.starts_with('!') {
                    i += 1;
                    TokenType::Macro
                } else if self.control.contains(word) {
                    TokenType::ControlFlow
                } else if self.keywords.contains(word) {
                    TokenType::Keyword
                } else if self.booleans.contains(word) {
                    TokenType::Boolean
                } else if self.types.contains(word)
                    || word.chars().next().is_some_and(|c| c.is_uppercase())
                {
                    TokenType::Type
                } else if rest.trim_start().starts_with('(') {
                    TokenType::Function
                } else if rest.trim_start().starts_with(':') && !rest.trim_start().starts_with("::") {
                    TokenType::Property
                } else {
                    TokenType::Identifier
                };
                tokens.push(SyntaxToken {
                    token_type: tt,
                    start_col: start,
                    end_col: i,
                    text: line_text[start..i].to_string(),
                });
                continue;
            }

            let start = i;
            i += ch.len_utf8();
            let tt = if matches!(ch, '+' | '-' | '*' | '/' | '=' | '!' | '<' | '>' | '&' | '|' | ':' | '?') {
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
        if self.indent_folding {
            for i in 0..buffer.line_count() {
                let line = buffer.line(i).unwrap_or("");
                let trimmed = line.trim_end();
                if trimmed.ends_with(':') && !trimmed.trim_start().starts_with('#') {
                    let base_indent = line.chars().take_while(|c| *c == ' ').count();
                    let mut end = i;
                    for j in (i + 1)..buffer.line_count() {
                        let next = buffer.line(j).unwrap_or("");
                        if next.trim().is_empty() {
                            continue;
                        }
                        let ind = next.chars().take_while(|c| *c == ' ').count();
                        if ind > base_indent {
                            end = j;
                        } else {
                            break;
                        }
                    }
                    if end > i {
                        ranges.push(FoldRange {
                            start_line: i,
                            end_line: end,
                            collapsed: false,
                        });
                    }
                }
            }
            return ranges;
        }

        let mut stack = Vec::new();
        for idx in 0..buffer.line_count() {
            let line = buffer.line(idx).unwrap_or("");
            for ch in line.chars() {
                if ch == '{' || ch == '[' {
                    stack.push(idx);
                } else if ch == '}' || ch == ']' {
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

    fn syntax_diagnostics(&self, buffer: &LineBuffer) -> Vec<SyntaxDiagnostic> {
        if !self.validate_json {
            return Vec::new();
        }
        let text = buffer.to_string();
        if text.trim().is_empty() {
            return Vec::new();
        }
        match serde_json::from_str::<Value>(&text) {
            Ok(_) => Vec::new(),
            Err(err) => {
                let line = err.line().saturating_sub(1);
                let col = err.column().saturating_sub(1);
                vec![SyntaxDiagnostic {
                    start: Position::new(line, col),
                    end: Position::new(line, col + 1),
                    message: format!("JSON syntax error: {err}"),
                    is_warning: false,
                }]
            }
        }
    }
}

/// Local language-aware IntelliSense completion provider (snippets, keywords, + buffer identifiers).
struct LocalCompletionProvider {
    lang: String,
    entries: Vec<(String, String, CompletionItemKind, &'static str)>,
}

impl CompletionProvider for LocalCompletionProvider {
    fn language_id(&self) -> LanguageId {
        LanguageId::new(&self.lang)
    }

    fn provide_completions(&self, text: &str, pos: Position) -> Vec<CompletionItem> {
        let lines: Vec<&str> = text.lines().collect();
        let line = lines.get(pos.line).copied().unwrap_or("");
        let chars: Vec<char> = line.chars().collect();
        let mut start = pos.col.min(chars.len());
        while start > 0 && (chars[start - 1].is_alphanumeric() || chars[start - 1] == '_') {
            start -= 1;
        }
        let prefix: String = chars[start..pos.col.min(chars.len())].iter().collect();
        let prefix_l = prefix.to_ascii_lowercase();

        let mut items = Vec::new();
        let mut seen = HashSet::new();
        for (idx, (label, insert_text, kind, detail)) in self.entries.iter().enumerate() {
            if prefix_l.is_empty() || label.to_ascii_lowercase().starts_with(&prefix_l) {
                seen.insert(label.clone());
                items.push(CompletionItem {
                    label: label.clone(),
                    insert_text: insert_text.clone(),
                    kind: *kind,
                    detail: Some(format!("{} ({})", detail, self.lang)),
                    documentation: None,
                    sort_priority: idx as u32,
                });
            }
        }

        // Also index unique identifiers from the open buffer for instant word completion!
        for l in lines.iter().take(800) {
            for word in l.split(|c: char| !c.is_alphanumeric() && c != '_') {
                if word.len() >= 3
                    && word != prefix
                    && (prefix_l.is_empty()
                        || word.to_ascii_lowercase().starts_with(&prefix_l))
                    && seen.insert(word.to_string())
                {
                    items.push(CompletionItem {
                        label: word.to_string(),
                        insert_text: word.to_string(),
                        kind: CompletionItemKind::Variable,
                        detail: Some("local symbol".to_string()),
                        documentation: None,
                        sort_priority: 500,
                    });
                    if items.len() >= 30 {
                        return items;
                    }
                }
            }
        }
        items
    }
}

/// Local language-aware Hover documentation provider.
struct LocalHoverProvider {
    lang: String,
}

impl HoverProvider for LocalHoverProvider {
    fn language_id(&self) -> LanguageId {
        LanguageId::new(&self.lang)
    }

    fn provide_hover(&self, text: &str, pos: Position) -> Option<HoverInfo> {
        let line = text.lines().nth(pos.line)?;
        let chars: Vec<char> = line.chars().collect();
        let idx = pos.col.min(chars.len().saturating_sub(1));
        if chars.is_empty() || !(chars[idx].is_alphanumeric() || chars[idx] == '_') {
            return None;
        }
        let mut start = idx;
        while start > 0 && (chars[start - 1].is_alphanumeric() || chars[start - 1] == '_') {
            start -= 1;
        }
        let mut end = idx;
        while end < chars.len() && (chars[end].is_alphanumeric() || chars[end] == '_') {
            end += 1;
        }
        let word: String = chars[start..end].iter().collect();
        let doc = match (self.lang.as_str(), word.as_str()) {
            ("rust", "Arc") => "std::sync::Arc<T> — Thread-safe reference-counting pointer.",
            ("rust", "Result") => "core::result::Result<T, E> — Fallible value or error.",
            ("rust", "Option") => "core::option::Option<T> — Optional value (`Some(T)` or `None`).",
            ("rust", "Vec") => "alloc::vec::Vec<T> — Contiguous growable array type.",
            ("rust", "String") => "alloc::string::String — UTF-8 encoded, growable string.",
            ("go", "func") => "Declares a Go function or method receiver.",
            ("go", "goroutine") | ("go", "go") => "Spawns a lightweight concurrent goroutine.",
            _ => "Symbol in active document (connect LSP server for full type inference).",
        };
        Some(HoverInfo {
            title: format!("{} ({})", word, self.lang),
            markdown: doc.to_string(),
            range: Some((Position::new(pos.line, start), Position::new(pos.line, end))),
        })
    }
}

/// Built-in JSON Formatter plugin provider.
struct JsonFormatterProvider;

impl FormattingProvider for JsonFormatterProvider {
    fn language_id(&self) -> LanguageId {
        LanguageId::new("json")
    }

    fn format_document(&self, text: &str, _tab_size: usize) -> Option<String> {
        let val = serde_json::from_str::<Value>(text).ok()?;
        let pretty = serde_json::to_string_pretty(&val).ok()?;
        Some(format!("{pretty}\n"))
    }
}

/// Returns built-in external LSP server launch specifications per language ID.
pub fn builtin_lsp_specs() -> Vec<LspServerSpec> {
    vec![
        LspServerSpec {
            language_id: "rust".into(),
            program: "rust-analyzer".into(),
            args: Vec::new(),
        },
        LspServerSpec {
            language_id: "go".into(),
            program: "gopls".into(),
            args: vec!["serve".into()],
        },
        LspServerSpec {
            language_id: "typescript".into(),
            program: "typescript-language-server".into(),
            args: vec!["--stdio".into()],
        },
        LspServerSpec {
            language_id: "python".into(),
            program: "pyright-langserver".into(),
            args: vec!["--stdio".into()],
        },
    ]
}

/// Language Pack Meta-Plugin registering all separated built-in language providers into Slate's
/// `LanguageRegistry` plus IntelliSense/Hover/Format editor actions.
pub struct BuiltinLanguagesPlugin;

impl BuiltinLanguagesPlugin {
    pub fn register_all(wb: &mut WorkbenchState) -> Arc<Self> {
        let reg = &wb.languages;

        // 1. Rust Language Plugin
        let rust_prov = ModularSyntaxProvider::new(
            "rust",
            &[
                "fn", "let", "mut", "pub", "struct", "enum", "trait", "impl", "use", "mod",
                "const", "static", "type", "where", "as", "in", "ref", "move", "async", "unsafe",
                "extern", "crate", "super", "self", "Self", "dyn",
            ],
            &[
                "if", "else", "match", "for", "while", "loop", "break", "continue", "return",
                "await",
            ],
            &[
                "usize", "isize", "u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64", "f32",
                "f64", "bool", "char", "str", "String", "Vec", "Option", "Result", "Box", "Arc",
                "Rc", "HashMap", "BTreeMap", "HashSet",
            ],
            &["true", "false"],
            Some("//"),
        );
        reg.register_language(
            LanguageConfig {
                id: LanguageId::new("rust"),
                display_name: "Rust".into(),
                extensions: vec!["rs".into()],
                filenames: Vec::new(),
                line_comment: Some("//".into()),
                block_comment: Some(("/*".into(), "*/".into())),
                brackets: vec![('(', ')'), ('[', ']'), ('{', '}'), ('<', '>')],
                auto_closing_pairs: vec![('(', ')'), ('[', ']'), ('{', '}'), ('"', '"')],
                indent_size: 4,
            },
            Arc::new(move || Box::new(rust_prov.clone())),
        );
        reg.register_completion_provider(Arc::new(LocalCompletionProvider {
            lang: "rust".into(),
            entries: vec![
                ("fn".into(), "fn name() {\n    \n}".into(), CompletionItemKind::Snippet, "function"),
                ("pub struct".into(), "pub struct Name {\n    \n}".into(), CompletionItemKind::Struct, "struct"),
                ("println!".into(), "println!(\"{}\", );".into(), CompletionItemKind::Function, "macro"),
                ("Result".into(), "Result<T, String>".into(), CompletionItemKind::Enum, "std::result::Result"),
                ("Option".into(), "Option<T>".into(), CompletionItemKind::Enum, "std::option::Option"),
                ("Arc::new".into(), "Arc::new()".into(), CompletionItemKind::Function, "std::sync::Arc"),
            ],
        }));
        reg.register_hover_provider(Arc::new(LocalHoverProvider {
            lang: "rust".into(),
        }));

        // 2. Go Language Plugin
        let go_prov = ModularSyntaxProvider::new(
            "go",
            &[
                "package", "import", "func", "var", "const", "type", "struct", "interface", "map",
                "chan", "go", "defer",
            ],
            &["if", "else", "for", "range", "switch", "case", "default", "select", "return", "break", "continue"],
            &["string", "int", "int64", "uint64", "float64", "bool", "byte", "rune", "error", "any", "context"],
            &["true", "false", "nil"],
            Some("//"),
        );
        reg.register_language(
            LanguageConfig {
                id: LanguageId::new("go"),
                display_name: "Go".into(),
                extensions: vec!["go".into()],
                filenames: vec!["go.mod".into()],
                line_comment: Some("//".into()),
                block_comment: Some(("/*".into(), "*/".into())),
                brackets: vec![('(', ')'), ('[', ']'), ('{', '}')],
                auto_closing_pairs: vec![('(', ')'), ('[', ']'), ('{', '}'), ('"', '"')],
                indent_size: 4,
            },
            Arc::new(move || Box::new(go_prov.clone())),
        );
        reg.register_hover_provider(Arc::new(LocalHoverProvider {
            lang: "go".into(),
        }));

        // 3. TypeScript / JavaScript
        let ts_prov = ModularSyntaxProvider::new(
            "typescript",
            &[
                "function", "const", "let", "var", "class", "interface", "type", "enum", "export",
                "import", "from", "async", "new", "extends", "implements", "public", "private",
            ],
            &["if", "else", "for", "while", "switch", "case", "return", "await", "try", "catch", "throw"],
            &["string", "number", "boolean", "void", "any", "unknown", "Promise", "Record", "Array"],
            &["true", "false", "null", "undefined"],
            Some("//"),
        );
        reg.register_language(
            LanguageConfig {
                id: LanguageId::new("typescript"),
                display_name: "TypeScript".into(),
                extensions: vec!["ts".into(), "tsx".into(), "js".into(), "jsx".into()],
                filenames: Vec::new(),
                line_comment: Some("//".into()),
                block_comment: Some(("/*".into(), "*/".into())),
                brackets: vec![('(', ')'), ('[', ']'), ('{', '}')],
                auto_closing_pairs: vec![('(', ')'), ('[', ']'), ('{', '}'), ('"', '"'), ('\'', '\'')],
                indent_size: 2,
            },
            Arc::new(move || Box::new(ts_prov.clone())),
        );

        // 4. Python
        let py_prov = ModularSyntaxProvider::new(
            "python",
            &["def", "class", "import", "from", "as", "with", "lambda", "async", "global", "nonlocal", "pass"],
            &["if", "elif", "else", "for", "while", "return", "yield", "await", "try", "except", "finally", "raise"],
            &["int", "str", "float", "bool", "list", "dict", "set", "tuple", "None", "Path"],
            &["True", "False", "None"],
            Some("#"),
        );
        reg.register_language(
            LanguageConfig {
                id: LanguageId::new("python"),
                display_name: "Python".into(),
                extensions: vec!["py".into()],
                filenames: Vec::new(),
                line_comment: Some("#".into()),
                block_comment: None,
                brackets: vec![('(', ')'), ('[', ']'), ('{', '}')],
                auto_closing_pairs: vec![('(', ')'), ('[', ']'), ('{', '}'), ('"', '"'), ('\'', '\'')],
                indent_size: 4,
            },
            Arc::new(move || Box::new(py_prov.clone())),
        );

        // 5. JSON (with live structural diagnostics + FormattingProvider!)
        let json_prov = ModularSyntaxProvider::new("json", &[], &[], &[], &["true", "false", "null"], None);
        reg.register_language(
            LanguageConfig {
                id: LanguageId::new("json"),
                display_name: "JSON".into(),
                extensions: vec!["json".into()],
                filenames: Vec::new(),
                line_comment: None,
                block_comment: None,
                brackets: vec![('[', ']'), ('{', '}')],
                auto_closing_pairs: vec![('[', ']'), ('{', '}'), ('"', '"')],
                indent_size: 2,
            },
            Arc::new(move || Box::new(json_prov.clone())),
        );
        reg.register_formatting_provider(Arc::new(JsonFormatterProvider));

        // 6. TOML, YAML, Markdown, Shell, CSS, XML, Dockerfile
        for (id, display, exts, filenames, comment) in [
            ("toml", "TOML", vec!["toml"], vec!["Cargo.toml", "Cargo.lock"], Some("#")),
            ("yaml", "YAML", vec!["yaml", "yml"], vec![], Some("#")),
            ("markdown", "Markdown", vec!["md"], vec!["README.md"], None),
            ("shell", "Shell Script", vec!["sh", "bash"], vec![], Some("#")),
            ("css", "CSS", vec!["css", "scss"], vec![], Some("//")),
            ("xml", "XML / HTML", vec!["xml", "html", "svg"], vec![], None),
            ("dockerfile", "Dockerfile", vec!["dockerfile"], vec!["Dockerfile"], Some("#")),
        ] {
            let prov = ModularSyntaxProvider::new(
                id,
                &["FROM", "RUN", "COPY", "WORKDIR", "CMD", "EXPOSE", "ENV", "echo", "export", "if", "then", "fi"],
                &[],
                &[],
                &["true", "false"],
                comment,
            );
            reg.register_language(
                LanguageConfig {
                    id: LanguageId::new(id),
                    display_name: display.into(),
                    extensions: exts.into_iter().map(str::to_string).collect(),
                    filenames: filenames.into_iter().map(str::to_string).collect(),
                    line_comment: comment.map(str::to_string),
                    block_comment: None,
                    brackets: vec![('(', ')'), ('[', ']'), ('{', '}')],
                    auto_closing_pairs: vec![('(', ')'), ('[', ']'), ('{', '}'), ('"', '"')],
                    indent_size: 2,
                },
                Arc::new(move || Box::new(prov.clone())),
            );
        }

        // Overlay ALL on-disk VS Code-format language extensions (`extensions/languages/*/package.json`
        // + `~/.slate/extensions/*`) via `slate_grammar::ExtensionCatalog` so 31+ languages
        // (and any user-dropped `.tmLanguage.json` pack) register automatically with TextMate
        // highlighting, `language-configuration.json`, snippets, IntelliSense, outline symbols,
        // formatting, and auto-LSP configs!
        let catalog = slate_grammar::ExtensionCatalog::discover_default();
        catalog.register_into_registry(reg);

        let plugin = Arc::new(Self);
        wb.register_plugin(plugin.clone());
        wb.action_hooks.push(plugin.action_hook());
        plugin
    }

    /// Returns all LSP server launch specs discovered from `extensions/languages/*/package.json`.
    pub fn catalog_lsp_specs() -> Vec<LspServerSpec> {
        let catalog = slate_grammar::ExtensionCatalog::discover_default();
        let mut specs: Vec<LspServerSpec> = catalog
            .lsp_contributions()
            .into_iter()
            .map(|c| LspServerSpec {
                language_id: c.language,
                program: c.command,
                args: c.args,
            })
            .collect();
        if specs.is_empty() {
            specs = Self::default_lsp_specs();
        }
        specs
    }

    /// Fallback built-in LSP server launch specs when running without on-disk extension packs.
    pub fn default_lsp_specs() -> Vec<LspServerSpec> {
        vec![
            LspServerSpec {
                language_id: "rust".into(),
                program: "rust-analyzer".into(),
                args: vec![],
            },
            LspServerSpec {
                language_id: "go".into(),
                program: "gopls".into(),
                args: vec![],
            },
            LspServerSpec {
                language_id: "typescript".into(),
                program: "typescript-language-server".into(),
                args: vec!["--stdio".into()],
            },
            LspServerSpec {
                language_id: "python".into(),
                program: "pyright-langserver".into(),
                args: vec!["--stdio".into()],
            },
            LspServerSpec {
                language_id: "c".into(),
                program: "clangd".into(),
                args: vec![],
            },
            LspServerSpec {
                language_id: "cpp".into(),
                program: "clangd".into(),
                args: vec![],
            },
        ]
    }

    pub fn action_hook(self: &Arc<Self>) -> WorkbenchActionHook {
        Arc::new(move |wb: &mut WorkbenchState, cmd: &str, _args: Value| -> Option<Result<Value, String>> {
            match cmd {
                "editor.action.triggerSuggest" => {
                    let handle = wb.active_code_handle()?;
                    let lang_id = handle.language_id();
                    let (pos, items) = handle.with_editor(|ed| {
                        let p = ed.cursors().primary().focus;
                        let text = ed.buffer().to_string();
                        let list = wb.languages.provide_completions(&lang_id, &text, p);
                        (p, list)
                    });
                    let count = items.len();
                    handle.with_decorations_mut(|d| {
                        d.completion = CompletionPopupState::open(pos.line, pos.col, items);
                    });
                    Some(Ok(json!({ "completions": count })))
                }
                "editor.action.showHover" => {
                    let handle = wb.active_code_handle()?;
                    let lang_id = handle.language_id();
                    let (pos, hover) = handle.with_editor(|ed| {
                        let p = ed.cursors().primary().focus;
                        let text = ed.buffer().to_string();
                        let info = wb.languages.provide_hover(&lang_id, &text, p);
                        (p, info)
                    });
                    if let Some(info) = hover {
                        handle.with_decorations_mut(|d| {
                            d.hover = HoverPopupState::show(pos.line, pos.col, info);
                        });
                        Some(Ok(json!(true)))
                    } else {
                        Some(Ok(json!(false)))
                    }
                }
                "editor.action.formatDocument" => {
                    let handle = wb.active_code_handle()?;
                    let lang_id = handle.language_id();
                    let tab_size = wb.settings.get_i64("editor.tabSize", Some(lang_id.as_str()), 4) as usize;
                    let formatted = handle.with_editor(|ed| {
                        let text = ed.buffer().to_string();
                        wb.languages.format_document(&lang_id, &text, tab_size)
                    });
                    if let Some(new_text) = formatted {
                        handle.with_editor_mut(|ed| {
                            let last_line = ed.buffer().line_count().saturating_sub(1);
                            let last_col = ed.buffer().line_len(last_line);
                            ed.replace_ranges_atomic(vec![(
                                Position::ZERO,
                                Position::new(last_line, last_col),
                                new_text,
                            )]);
                        });
                        return Some(Ok(json!(true)));
                    }
                    Some(Ok(json!(false)))
                }
                _ => None,
            }
        })
    }
}

impl StudioPlugin for BuiltinLanguagesPlugin {
    fn manifest(&self) -> PluginManifest {
        let mut m = PluginManifest::builtin(
            "strata.languages",
            "Slate Language & IntelliSense Pack (31+ Languages)",
            "Unified VS Code-format TextMate grammars, language-configuration.json, snippets, IntelliSense, outline symbols, and auto-LSP specs across 31+ languages.",
        );
        m.capabilities = vec![
            Capability::LanguageProvider,
            Capability::EditorDecorations,
            Capability::Commands,
        ];
        m.contributes = PluginContributes {
            commands: vec![
                ContributedCommand {
                    id: "editor.action.triggerSuggest".into(),
                    title: "Trigger IntelliSense Suggest".into(),
                    category: Some("Editor".into()),
                    icon: None,
                    when: Some("editorTextFocus".into()),
                },
                ContributedCommand {
                    id: "editor.action.showHover".into(),
                    title: "Show Hover Documentation".into(),
                    category: Some("Editor".into()),
                    icon: None,
                    when: Some("editorTextFocus".into()),
                },
            ],
            ..PluginContributes::default()
        };
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_modular_languages_and_intelligence() {
        let tmp = std::env::temp_dir().join("strata_slate_plugin_languages_test");
        let _ = std::fs::create_dir_all(&tmp);
        let mut wb = WorkbenchState::new(&tmp);

        // Before plugin registration, raw Slate only knows plaintext.
        assert_eq!(wb.languages.detect_language("main.rs"), LanguageId::plaintext());

        let _plugin = BuiltinLanguagesPlugin::register_all(&mut wb);
        assert_eq!(wb.languages.detect_language("src/main.rs").as_str(), "rust");
        assert_eq!(wb.languages.detect_language("cmd/server.go").as_str(), "go");
        assert_eq!(wb.languages.detect_language("Cargo.toml").as_str(), "toml");
        assert_eq!(wb.languages.detect_language("Dockerfile").as_str(), "dockerfile");

        // Rust completions + hover
        let rs_code = "fn compute_metrics(val: Arc<String>) -> Result<usize, String> {\n    let local_var = 1;\n    loc\n}\n";
        let comps = wb.languages.provide_completions(
            &LanguageId::new("rust"),
            rs_code,
            Position::new(2, 7),
        );
        assert!(comps.iter().any(|c| c.label == "local_var"));

        let hover = wb
            .languages
            .provide_hover(&LanguageId::new("rust"), rs_code, Position::new(0, 25))
            .expect("Arc hover");
        assert!(hover.markdown.contains("Arc"));

        // JSON syntax validation + formatter
        let json_syntax = wb.languages.create_syntax_provider(&LanguageId::new("json"));
        let bad_buf = LineBuffer::from_str("{ \"a\": 1, }");
        assert!(!json_syntax.syntax_diagnostics(&bad_buf).is_empty());
        let formatted = wb
            .languages
            .format_document(&LanguageId::new("json"), "{\"b\":2,\"a\":1}", 2)
            .expect("json formatted");
        assert!(formatted.contains('\n'));
    }
}
