//! Unified VS Code-Compatible TextMate Grammar, Language Configuration, Snippets,
//! IntelliSense, and Auto-LSP Engine (`slate-grammar`).
//!
//! Enables Slate to support 30+ built-in languages (and hundreds of dropped-in third-party
//! VS Code `.tmLanguage.json` / `language-configuration.json` packs) with zero Rust recompilation.

pub mod intellisense;
pub mod lang_config;
pub mod loader;
pub mod scope_map;
pub mod snippets;
pub mod textmate;

pub use intellisense::{
    find_workspace_definitions, GrammarCompletionProvider, GrammarFormattingProvider,
    GrammarHoverProvider, GrammarSymbolProvider, IntelliSenseCompletionSpec, IntelliSenseHoverSpec,
    IntelliSensePack, IntelliSenseSignatureSpec, OutlinePatternSpec, WorkspaceSymbolHit,
};
pub use lang_config::{parse_language_configuration, strip_jsonc_comments};
pub use loader::{
    ExtensionCatalog, GrammarContribution, LanguageContribution, LoadedLanguagePack,
    LspContribution, PackageContributes, PackageManifest, SnippetContribution,
};
pub use scope_map::scope_to_token_type;
pub use snippets::{expand_snippet_body, parse_snippets_json, SnippetDefinition};
pub use textmate::{CompiledTmGrammar, TmCapture, TmGrammar, TmRule, TmSyntaxProvider};
