//! Unified standard on-disk Extension Catalog & Dynamic Loader.
//!
//! Scans `extensions/languages/*/package.json` (plus `~/.slate/extensions/*` and any
//! runtime hot-installed `.slx` extension directory) and registers every language's:
//! - `language-configuration.json` -> [`strata_editor::LanguageConfig`]
//! - `syntaxes/<lang>.tmLanguage.json` -> [`TmSyntaxProvider`]
//! - `snippets/<lang>.json` -> [`SnippetDefinition`]
//! - `intellisense.json` -> [`GrammarCompletionProvider`], [`GrammarHoverProvider`], [`GrammarSymbolProvider`]
//! - `contributes.lsp` -> [`LspExtensionConfig`] for automatic `plugins/lsp` server launching!

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Deserialize;
use strata_editor::{
    HexColorProvider, LanguageConfig, LanguageId, LanguageRegistry, PlainTextSyntaxProvider,
};

use crate::intellisense::{
    GrammarCompletionProvider, GrammarFormattingProvider, GrammarHoverProvider,
    GrammarSymbolProvider, IntelliSensePack,
};
use crate::lang_config::parse_language_configuration;
use crate::snippets::{parse_snippets_json, SnippetDefinition};
use crate::textmate::{CompiledTmGrammar, TmSyntaxProvider};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageManifest {
    pub name: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub publisher: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub contributes: PackageContributes,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageContributes {
    #[serde(default)]
    pub languages: Vec<LanguageContribution>,
    #[serde(default)]
    pub grammars: Vec<GrammarContribution>,
    #[serde(default)]
    pub snippets: Vec<SnippetContribution>,
    #[serde(default)]
    pub lsp: Option<LspContribution>,
    #[serde(default)]
    pub lsp_servers: Vec<LspContribution>,
    #[serde(default)]
    pub intellisense: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageContribution {
    pub id: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub filenames: Vec<String>,
    #[serde(default)]
    pub configuration: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrammarContribution {
    pub language: String,
    pub scope_name: String,
    pub path: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnippetContribution {
    pub language: String,
    pub path: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LspContribution {
    pub language: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub root_markers: Vec<String>,
}

/// Loaded language pack ready to register into [`LanguageRegistry`] and [`plugins/lsp`].
#[derive(Clone)]
pub struct LoadedLanguagePack {
    pub extension_name: String,
    pub source_dir: PathBuf,
    pub config: LanguageConfig,
    pub indent_folding: bool,
    pub grammar: Option<Arc<CompiledTmGrammar>>,
    pub snippets: Arc<Vec<SnippetDefinition>>,
    pub intellisense: Arc<IntelliSensePack>,
    pub lsp: Option<LspContribution>,
}

/// Discovered catalog of all on-disk standard language packs.
#[derive(Default, Clone)]
pub struct ExtensionCatalog {
    pub languages: Vec<LoadedLanguagePack>,
    pub load_errors: Vec<String>,
}

impl ExtensionCatalog {
    /// Returns standard search directories for Slate's on-disk `extensions/languages/` packs:
    /// `SLATE_EXTENSIONS_DIR`, executable ancestors, repo compile-time `extensions/languages`,
    /// current working directory, and `~/.slate/extensions`.
    pub fn default_language_dirs() -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        let mut push_unique = |p: PathBuf| {
            if p.is_dir() && !dirs.contains(&p) {
                dirs.push(p);
            }
        };

        if let Ok(env_dir) = std::env::var("SLATE_EXTENSIONS_DIR") {
            let base = PathBuf::from(env_dir);
            push_unique(base.join("languages"));
            push_unique(base);
        }

        if let Ok(exe) = std::env::current_exe() {
            for ancestor in exe.ancestors().skip(1).take(5) {
                push_unique(ancestor.join("extensions").join("languages"));
            }
        }

        if let Ok(cwd) = std::env::current_dir() {
            push_unique(cwd.join("extensions").join("languages"));
        }

        // Compile-time Slate workspace root fallback (works from any cwd during cargo test/run).
        let compile_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("extensions")
            .join("languages");
        push_unique(compile_root);

        if let Ok(home) = std::env::var("HOME") {
            let user_ext = PathBuf::from(home).join(".slate").join("extensions");
            push_unique(user_ext.join("languages"));
            push_unique(user_ext);
        }

        dirs
    }

    /// Scans default extension directories and builds a complete [`ExtensionCatalog`].
    pub fn discover_default() -> Self {
        let dirs = Self::default_language_dirs();
        Self::discover_from_dirs(&dirs)
    }

    /// Scans all provided directories for `package.json` language packs.
    pub fn discover_from_dirs(dirs: &[PathBuf]) -> Self {
        let mut catalog = Self::default();
        let mut seen_lang_ids: HashMap<String, usize> = HashMap::new();

        // Base layer: every built-in language embedded in the binary.
        for pack in Self::load_embedded() {
            let id = pack.config.id.as_str().to_string();
            seen_lang_ids.insert(id, catalog.languages.len());
            catalog.languages.push(pack);
        }

        for dir in dirs {
            let Ok(entries) = std::fs::read_dir(dir) else {
                continue;
            };
            let mut subdirs: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            subdirs.sort();

            for ext_dir in subdirs {
                let pkg_path = ext_dir.join("package.json");
                if !pkg_path.is_file() {
                    continue;
                }
                match Self::load_extension_dir(&ext_dir) {
                    Ok(packs) => {
                        for pack in packs {
                            let id = pack.config.id.as_str().to_string();
                            if let Some(&idx) = seen_lang_ids.get(&id) {
                                // Later directory (e.g. ~/.slate/extensions) overrides built-in pack!
                                catalog.languages[idx] = pack;
                            } else {
                                seen_lang_ids.insert(id, catalog.languages.len());
                                catalog.languages.push(pack);
                            }
                        }
                    }
                    Err(err) => {
                        catalog
                            .load_errors
                            .push(format!("{}: {err}", ext_dir.display()));
                    }
                }
            }
        }

        catalog
    }

    /// Loads one standard language extension folder containing `package.json`.
    pub fn load_extension_dir(ext_dir: &Path) -> Result<Vec<LoadedLanguagePack>, String> {
        let read = |rel: &str| -> Result<String, String> {
            std::fs::read_to_string(ext_dir.join(rel)).map_err(|e| e.to_string())
        };
        Self::load_extension_with(ext_dir, &read)
    }

    /// Loads every language pack embedded into the Slate binary (zero on-disk dependencies).
    pub fn load_embedded() -> Vec<LoadedLanguagePack> {
        let mut by_pack: std::collections::BTreeMap<&str, HashMap<String, &'static [u8]>> =
            std::collections::BTreeMap::new();
        for (pack, rel, bytes) in crate::embedded::EMBEDDED_FILES {
            by_pack
                .entry(pack)
                .or_default()
                .insert((*rel).to_string(), bytes);
        }
        let mut out = Vec::new();
        for (pack, files) in by_pack {
            let read = |rel: &str| -> Result<String, String> {
                let key = rel.trim_start_matches("./");
                files
                    .get(key)
                    .map(|b| String::from_utf8_lossy(b).into_owned())
                    .ok_or_else(|| format!("embedded file not found: {key}"))
            };
            let dir = PathBuf::from(format!("<embedded>/{pack}"));
            if let Ok(packs) = Self::load_extension_with(&dir, &read) {
                out.extend(packs);
            }
        }
        out
    }

    fn load_extension_with(
        ext_dir: &Path,
        read: &dyn Fn(&str) -> Result<String, String>,
    ) -> Result<Vec<LoadedLanguagePack>, String> {
        let pkg_raw = read("package.json")
            .map_err(|e| format!("Failed reading package.json: {e}"))?;
        let manifest: PackageManifest = serde_json::from_str(&pkg_raw)
            .map_err(|e| format!("Invalid package.json: {e}"))?;

        if manifest.contributes.languages.is_empty() {
            return Ok(Vec::new());
        }

        // Load shared IntelliSense pack (if declared)
        let shared_intellisense = if let Some(is_rel) = &manifest.contributes.intellisense {
            match read(is_rel) {
                Ok(raw) => Arc::new(IntelliSensePack::from_json(&raw)?),
                Err(_) => Arc::new(IntelliSensePack::default()),
            }
        } else {
            Arc::new(IntelliSensePack::default())
        };

        // Compile grammars keyed by language id
        let mut grammars_by_lang: HashMap<String, Arc<CompiledTmGrammar>> = HashMap::new();
        for g in &manifest.contributes.grammars {
            let raw = read(&g.path)
                .map_err(|e| format!("Failed reading grammar {}: {e}", g.path))?;
            let compiled = Arc::new(CompiledTmGrammar::from_json(&raw)?);
            grammars_by_lang.insert(g.language.to_ascii_lowercase(), compiled);
        }

        // Load snippets keyed by language id
        let mut snippets_by_lang: HashMap<String, Vec<SnippetDefinition>> = HashMap::new();
        for s in &manifest.contributes.snippets {
            if let Ok(raw) = read(&s.path) {
                if let Ok(parsed) = parse_snippets_json(&raw) {
                    snippets_by_lang
                        .entry(s.language.to_ascii_lowercase())
                        .or_default()
                        .extend(parsed);
                }
            }
        }

        // Collect LSP contributions
        let mut lsp_by_lang: HashMap<String, LspContribution> = HashMap::new();
        if let Some(lsp) = &manifest.contributes.lsp {
            lsp_by_lang.insert(lsp.language.to_ascii_lowercase(), lsp.clone());
        }
        for lsp in &manifest.contributes.lsp_servers {
            lsp_by_lang.insert(lsp.language.to_ascii_lowercase(), lsp.clone());
        }

        let mut packs = Vec::with_capacity(manifest.contributes.languages.len());
        for lang in &manifest.contributes.languages {
            let id_lower = lang.id.to_ascii_lowercase();
            let display_name = lang
                .aliases
                .first()
                .cloned()
                .unwrap_or_else(|| lang.id.clone());

            let (config, indent_folding) = if let Some(cfg_rel) = &lang.configuration {
                let raw = read(cfg_rel)
                    .map_err(|e| format!("Failed reading {}: {e}", cfg_rel))?;
                parse_language_configuration(
                    &raw,
                    &id_lower,
                    &display_name,
                    lang.extensions.clone(),
                    lang.filenames.clone(),
                )?
            } else {
                let mut cfg = LanguageConfig::plaintext();
                cfg.id = LanguageId::new(&id_lower);
                cfg.display_name = display_name;
                cfg.extensions = lang
                    .extensions
                    .iter()
                    .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
                    .collect();
                cfg.filenames = lang.filenames.clone();
                (cfg, false)
            };

            let grammar = grammars_by_lang
                .get(&id_lower)
                .cloned()
                .or_else(|| grammars_by_lang.values().next().cloned());
            let snippets = Arc::new(
                snippets_by_lang
                    .get(&id_lower)
                    .cloned()
                    .or_else(|| snippets_by_lang.values().next().cloned())
                    .unwrap_or_default(),
            );
            let lsp = lsp_by_lang
                .get(&id_lower)
                .cloned()
                .or_else(|| manifest.contributes.lsp.clone());

            packs.push(LoadedLanguagePack {
                extension_name: manifest.name.clone(),
                source_dir: ext_dir.to_path_buf(),
                config,
                indent_folding,
                grammar,
                snippets,
                intellisense: Arc::clone(&shared_intellisense),
                lsp,
            });
        }

        Ok(packs)
    }

    /// Registers every discovered language pack into `strata_editor::LanguageRegistry`
    /// (syntax factory, language config, completions + snippets, hover docs, outline symbols,
    /// formatting, and inline hex color swatches).
    pub fn register_into_registry(&self, registry: &LanguageRegistry) {
        registry.register_color_provider(Arc::new(HexColorProvider));
        for pack in &self.languages {
            let lang_id = pack.config.id.clone();
            let grammar_opt = pack.grammar.clone();
            let indent_folding = pack.indent_folding;
            let lid_factory = lang_id.clone();

            registry.register_language(
                pack.config.clone(),
                Arc::new(move || {
                    if let Some(ref grammar) = grammar_opt {
                        Box::new(TmSyntaxProvider::new(
                            lid_factory.clone(),
                            Arc::clone(grammar),
                            indent_folding,
                        ))
                    } else {
                        Box::new(PlainTextSyntaxProvider::new())
                    }
                }),
            );

            registry.register_completion_provider(Arc::new(GrammarCompletionProvider::new(
                lang_id.clone(),
                Arc::clone(&pack.intellisense),
                Arc::clone(&pack.snippets),
            )));

            registry.register_hover_provider(Arc::new(GrammarHoverProvider {
                language_id: lang_id.clone(),
                pack: Arc::clone(&pack.intellisense),
            }));

            if !pack.intellisense.outline_patterns.is_empty() {
                registry.register_symbol_provider(Arc::new(GrammarSymbolProvider::from_pack(
                    lang_id.clone(),
                    &pack.intellisense,
                )));
            }

            registry.register_formatting_provider(Arc::new(GrammarFormattingProvider {
                language_id: lang_id,
            }));
        }
    }

    /// Returns all unique LSP server launch specifications declared across loaded language packs.
    pub fn lsp_contributions(&self) -> Vec<LspContribution> {
        let mut seen = HashMap::new();
        let mut out = Vec::new();
        for pack in &self.languages {
            if let Some(lsp) = &pack.lsp {
                let key = pack.config.id.as_str().to_string();
                if seen.insert(key.clone(), true).is_none() {
                    let mut entry = lsp.clone();
                    entry.language = key;
                    out.push(entry);
                }
            }
        }
        out
    }

    /// Returns all snippets loaded for a specific language ID (for `Configure Snippets` UI).
    pub fn snippets_for(&self, language_id: &str) -> Vec<SnippetDefinition> {
        self.languages
            .iter()
            .find(|p| p.config.id.as_str().eq_ignore_ascii_case(language_id))
            .map(|p| (*p.snippets).clone())
            .unwrap_or_default()
    }

    /// Dynamically hot-loads a standalone `.tmLanguage.json` grammar into `registry` at runtime.
    pub fn register_standalone_tm_grammar(
        registry: &LanguageRegistry,
        config: LanguageConfig,
        tm_json: &str,
        indent_folding: bool,
    ) -> Result<(), String> {
        let compiled = Arc::new(CompiledTmGrammar::from_json(tm_json)?);
        let lang_id = config.id.clone();
        registry.register_language(
            config,
            Arc::new(move || {
                Box::new(TmSyntaxProvider::new(
                    lang_id.clone(),
                    Arc::clone(&compiled),
                    indent_folding,
                ))
            }),
        );
        Ok(())
    }
}
