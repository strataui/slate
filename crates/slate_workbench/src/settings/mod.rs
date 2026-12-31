//! Comprehensive 4-Tier Cascade Settings System (`SettingsService`).
//!
//! Resolves every setting key through:
//! `Default (schema)` → `User (settings.json)` → `Workspace (.slate/settings.json)` → `[Language]`.
//! Ships 50+ authentic schemas organized into exact hierarchical TOC categories
//! (`Commonly Used`, `Text Editor > Cursor/Find/Font/Formatting/Diff Editor/Minimap/Suggestions/Files`,
//! `Workbench > Appearance/Breadcrumbs/Editor Management/Settings Editor/Zen Mode`, `Window`,
//! `Features > Explorer/Search/Debug/Testing/Terminal`, `Application`, `Security`, `Extensions`),
//! with full `@modified`, `@ext:`, `@feature:`, `@lang:`, and `@id:` search filtering.

mod schemas;
mod store;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Validation & UI widget type for a registered setting schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SettingType {
    Boolean,
    Integer { min: Option<i64>, max: Option<i64> },
    Float { min: Option<f64>, max: Option<f64> },
    String,
    Enum(Vec<String>),
    StringArray,
}

/// Declarative schema entry registered by the workbench or any plugin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettingSchema {
    pub key: String,
    /// Hierarchical category path using `/` (e.g. `"Text Editor/Font"`, `"Workbench/Appearance"`).
    pub category: String,
    pub title: String,
    pub description: String,
    pub setting_type: SettingType,
    pub default_value: Value,
    pub source: String,
}

/// Scope level for reading/writing setting overrides.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SettingScope {
    User,
    Workspace,
    Language(String),
}

#[derive(Default)]
struct SettingsState {
    schemas: BTreeMap<String, SettingSchema>,
    user_overrides: BTreeMap<String, Value>,
    workspace_overrides: BTreeMap<String, Value>,
    /// Keyed by language ID (e.g. `"rust"`, `"python"`).
    language_overrides: BTreeMap<String, BTreeMap<String, Value>>,
}

/// Thread-safe, reactive 4-tier settings store.
#[derive(Clone)]
pub struct SettingsService {
    inner: Arc<RwLock<SettingsState>>,
    revision: Arc<AtomicU64>,
}

impl Default for SettingsService {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for SettingsService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count = self.inner.read().map(|s| s.schemas.len()).unwrap_or(0);
        f.debug_struct("SettingsService")
            .field("schema_count", &count)
            .field("revision", &self.revision())
            .finish()
    }
}

impl SettingsService {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RwLock::new(SettingsState::default())),
            revision: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Commonly Used top-level setting keys shown when `Commonly Used` is selected.
    pub const COMMONLY_USED_KEYS: &'static [&'static str] = &[
        "files.autoSave",
        "editor.fontSize",
        "editor.fontFamily",
        "editor.tabSize",
        "editor.renderWhitespace",
        "editor.cursorStyle",
        "editor.insertSpaces",
        "editor.wordWrap",
        "workbench.colorTheme",
        "workbench.iconTheme",
    ];

    /// Canonical hierarchical TOC structure matching Settings Editor.
    pub fn toc_tree() -> Vec<(&'static str, Vec<&'static str>)> {
        vec![
            ("Commonly Used", vec![]),
            (
                "Text Editor",
                vec![
                    "Text Editor/Cursor",
                    "Text Editor/Find",
                    "Text Editor/Font",
                    "Text Editor/Formatting",
                    "Text Editor/Diff Editor",
                    "Text Editor/Minimap",
                    "Text Editor/Suggestions",
                    "Text Editor/Files",
                ],
            ),
            (
                "Workbench",
                vec![
                    "Workbench/Appearance",
                    "Workbench/Breadcrumbs",
                    "Workbench/Editor Management",
                    "Workbench/Settings Editor",
                    "Workbench/Zen Mode",
                ],
            ),
            ("Window", vec![]),
            (
                "Features",
                vec![
                    "Features/Explorer",
                    "Features/Search",
                    "Features/Debug",
                    "Features/Testing",
                    "Features/Terminal",
                    "Features/Source Control",
                ],
            ),
            ("Application", vec![]),
            ("Security", vec![]),
            ("Extensions", vec![]),
        ]
    }


    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }


    pub(super) fn bump_revision(&self) {
        self.revision.fetch_add(1, Ordering::Release);
    }
}
