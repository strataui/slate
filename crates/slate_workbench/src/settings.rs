//! Comprehensive 4-Tier Cascade Settings System (`SettingsService`).
//!
//! Resolves every setting key through:
//! `Default (schema)` → `User (settings.json)` → `Workspace (.slate/settings.json)` → `[Language]`.
//! Ships 50+ authentic schemas organized into exact hierarchical TOC categories
//! (`Commonly Used`, `Text Editor > Cursor/Find/Font/Formatting/Diff Editor/Minimap/Suggestions/Files`,
//! `Workbench > Appearance/Breadcrumbs/Editor Management/Settings Editor/Zen Mode`, `Window`,
//! `Features > Explorer/Search/Debug/Testing/Terminal`, `Application`, `Security`, `Extensions`),
//! with full `@modified`, `@ext:`, `@feature:`, `@lang:`, and `@id:` search filtering.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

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

fn s_bool(key: &str, category: &str, title: &str, desc: &str, default: bool) -> SettingSchema {
    SettingSchema {
        key: key.to_string(),
        category: category.to_string(),
        title: title.to_string(),
        description: desc.to_string(),
        setting_type: SettingType::Boolean,
        default_value: json!(default),
        source: "core".to_string(),
    }
}

fn s_int(
    key: &str,
    category: &str,
    title: &str,
    desc: &str,
    default: i64,
    min: i64,
    max: i64,
) -> SettingSchema {
    SettingSchema {
        key: key.to_string(),
        category: category.to_string(),
        title: title.to_string(),
        description: desc.to_string(),
        setting_type: SettingType::Integer {
            min: Some(min),
            max: Some(max),
        },
        default_value: json!(default),
        source: "core".to_string(),
    }
}

fn s_str(key: &str, category: &str, title: &str, desc: &str, default: &str) -> SettingSchema {
    SettingSchema {
        key: key.to_string(),
        category: category.to_string(),
        title: title.to_string(),
        description: desc.to_string(),
        setting_type: SettingType::String,
        default_value: json!(default),
        source: "core".to_string(),
    }
}

fn s_enum(
    key: &str,
    category: &str,
    title: &str,
    desc: &str,
    variants: &[&str],
    default: &str,
) -> SettingSchema {
    SettingSchema {
        key: key.to_string(),
        category: category.to_string(),
        title: title.to_string(),
        description: desc.to_string(),
        setting_type: SettingType::Enum(variants.iter().map(|v| (*v).to_string()).collect()),
        default_value: json!(default),
        source: "core".to_string(),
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

    /// Creates a [`SettingsService`] pre-populated with 52 authentic IDE schemas.
    pub fn with_core_schemas() -> Self {
        let svc = Self::new();
        let core_schemas = vec![
            // === Text Editor (General, Cursor, Find, Font, Formatting, Diff, Minimap, Suggestions, Files) ===
            s_int(
                "editor.tabSize",
                "Text Editor",
                "Tab Size",
                "The number of spaces a tab is equal to. Overrides when `editor.detectIndentation` is off.",
                4,
                1,
                16,
            ),
            s_bool(
                "editor.insertSpaces",
                "Text Editor",
                "Insert Spaces",
                "Insert spaces when pressing Tab.",
                true,
            ),
            s_enum(
                "editor.wordWrap",
                "Text Editor",
                "Word Wrap",
                "Controls how lines should wrap in the editor.",
                &["off", "on", "wordWrapColumn", "bounded"],
                "off",
            ),
            s_enum(
                "editor.renderWhitespace",
                "Text Editor",
                "Render Whitespace",
                "Controls how the editor should render whitespace characters.",
                &["none", "boundary", "selection", "trailing", "all"],
                "selection",
            ),
            s_bool(
                "editor.renderControlCharacters",
                "Text Editor",
                "Render Control Characters",
                "Controls whether the editor should render control characters.",
                false,
            ),
            s_enum(
                "editor.lineNumbers",
                "Text Editor",
                "Line Numbers",
                "Controls the display of line numbers.",
                &["on", "off", "relative", "interval"],
                "on",
            ),
            s_bool(
                "editor.stickyScroll.enabled",
                "Text Editor",
                "Sticky Scroll: Enabled",
                "Shows the nested current scopes during the scroll at the top of the editor.",
                true,
            ),
            s_bool(
                "editor.colorDecorators",
                "Text Editor",
                "Color Decorators",
                "Controls whether the editor should render inline color decorators and color pickers.",
                true,
            ),
            s_enum(
                "editor.autoClosingBrackets",
                "Text Editor",
                "Auto Closing Brackets",
                "Controls whether the editor should automatically close brackets after typing an opening bracket.",
                &["always", "languageDefined", "beforeWhitespace", "never"],
                "languageDefined",
            ),
            s_enum(
                "editor.multiCursorModifier",
                "Text Editor/Cursor",
                "Multi Cursor Modifier",
                "The modifier to be used to add multiple cursors with the mouse.",
                &["alt", "ctrlCmd"],
                "alt",
            ),
            s_enum(
                "editor.cursorStyle",
                "Text Editor/Cursor",
                "Cursor Style",
                "Controls the cursor style in the text editor.",
                &["line", "block", "underline", "line-thin", "block-outline", "underline-thin"],
                "line",
            ),
            s_enum(
                "editor.cursorBlinking",
                "Text Editor/Cursor",
                "Cursor Blinking",
                "Control the cursor animation style.",
                &["blink", "smooth", "phase", "expand", "solid"],
                "blink",
            ),
            s_int(
                "editor.cursorWidth",
                "Text Editor/Cursor",
                "Cursor Width",
                "Controls the width of the cursor when `editor.cursorStyle` is set to `line`.",
                2,
                1,
                8,
            ),
            s_bool(
                "editor.find.autoFindInSelection",
                "Text Editor/Find",
                "Find: Auto Find In Selection",
                "Controls whether the search operation is carried out on selected text automatically.",
                false,
            ),
            s_bool(
                "editor.find.loop",
                "Text Editor/Find",
                "Find: Loop",
                "Controls whether the search automatically restarts from the beginning when no further matches are found.",
                true,
            ),
            s_int(
                "editor.fontSize",
                "Text Editor/Font",
                "Font Size",
                "Controls the font size in pixels.",
                13,
                9,
                36,
            ),
            s_int(
                "editor.lineHeight",
                "Text Editor/Font",
                "Line Height",
                "Controls the line height in pixels for each code editor line.",
                21,
                14,
                48,
            ),
            s_str(
                "editor.fontFamily",
                "Text Editor/Font",
                "Font Family",
                "Controls the font family for code buffers.",
                "JetBrains Mono, Fira Code, monospace",
            ),
            s_bool(
                "editor.fontLigatures",
                "Text Editor/Font",
                "Font Ligatures",
                "Configures font ligatures or font features.",
                false,
            ),
            s_bool(
                "editor.formatOnSave",
                "Text Editor/Formatting",
                "Format On Save",
                "Format a file on save when a language formatter is available.",
                false,
            ),
            s_bool(
                "editor.formatOnPaste",
                "Text Editor/Formatting",
                "Format On Paste",
                "Controls whether the editor should automatically format pasted content.",
                false,
            ),
            s_bool(
                "diffEditor.renderSideBySide",
                "Text Editor/Diff Editor",
                "Diff Editor: Render Side By Side",
                "Controls whether the diff editor shows the diff side by side or inline.",
                true,
            ),
            s_bool(
                "diffEditor.ignoreTrimWhitespace",
                "Text Editor/Diff Editor",
                "Diff Editor: Ignore Trim Whitespace",
                "When enabled, the diff editor ignores changes in leading or trailing whitespace.",
                true,
            ),
            s_bool(
                "editor.minimap.enabled",
                "Text Editor/Minimap",
                "Minimap: Enabled",
                "Controls whether the Canvas2D minimap is shown.",
                true,
            ),
            s_enum(
                "editor.minimap.side",
                "Text Editor/Minimap",
                "Minimap: Side",
                "Controls the side where to render the minimap.",
                &["right", "left"],
                "right",
            ),
            s_int(
                "editor.minimap.maxColumn",
                "Text Editor/Minimap",
                "Minimap: Max Column",
                "Limit the width of the minimap to render at most a certain number of columns.",
                120,
                40,
                240,
            ),
            s_bool(
                "editor.quickSuggestions",
                "Text Editor/Suggestions",
                "Quick Suggestions",
                "Controls whether IntelliSense suggestions should automatically show up while typing.",
                true,
            ),
            s_bool(
                "editor.acceptSuggestionOnEnter",
                "Text Editor/Suggestions",
                "Accept Suggestion On Enter",
                "Controls whether suggestions should be accepted on Enter in addition to Tab.",
                true,
            ),
            s_enum(
                "files.autoSave",
                "Text Editor/Files",
                "Auto Save",
                "Controls auto save of editors that have unsaved changes.",
                &["off", "afterDelay", "onFocusChange", "onWindowChange"],
                "off",
            ),
            s_int(
                "files.autoSaveDelay",
                "Text Editor/Files",
                "Auto Save Delay",
                "Controls the delay in ms after which a dirty editor is saved automatically.",
                1000,
                100,
                10000,
            ),
            s_bool(
                "files.trimTrailingWhitespace",
                "Text Editor/Files",
                "Trim Trailing Whitespace",
                "When enabled, will trim trailing whitespace when saving a file.",
                false,
            ),
            s_enum(
                "files.eol",
                "Text Editor/Files",
                "Eol",
                "The default end of line character.",
                &["auto", "\\n", "\\r\\n"],
                "auto",
            ),
            // === Workbench ===
            s_enum(
                "workbench.colorTheme",
                "Workbench/Appearance",
                "Color Theme",
                "Specifies the color theme used across the workbench and editor.",
                &[
                    "Modern Dark+",
                    "Obsidian Dark",
                    "Daylight Light",
                    "Nordic Slate",
                    "High Contrast Dark",
                    "Midnight Amber",
                ],
                "Modern Dark+",
            ),
            s_enum(
                "workbench.iconTheme",
                "Workbench/Appearance",
                "File Icon Theme",
                "Built-in file icon theme displayed in the Explorer and editor tabs (seti: colorful language icons, minimal: monochrome file glyphs, none: hide file icons).",
                &["seti", "minimal", "none"],
                "seti",
            ),
            s_enum(
                "workbench.productIconTheme",
                "Workbench/Appearance",
                "Product Icon Theme",
                "Specifies the product icon theme used in workbench chrome.",
                &["Default", "Minimal Outline"],
                "Default",
            ),
            s_enum(
                "workbench.sideBar.location",
                "Workbench/Appearance",
                "Side Bar: Location",
                "Controls the location of the primary side bar and activity bar.",
                &["left", "right"],
                "left",
            ),
            s_enum(
                "workbench.activityBar.location",
                "Workbench/Appearance",
                "Activity Bar: Location",
                "Controls the location of the Activity Bar relative to the Primary Side Bar.",
                &["default", "top", "bottom", "hidden"],
                "default",
            ),
            s_bool(
                "breadcrumbs.enabled",
                "Workbench/Breadcrumbs",
                "Breadcrumbs: Enabled",
                "Enable/disable navigation breadcrumbs above the editor.",
                true,
            ),
            s_enum(
                "workbench.editor.showTabs",
                "Workbench/Editor Management",
                "Editor: Show Tabs",
                "Controls whether opened editors should show as tabs, a single tab, or be hidden.",
                &["multiple", "single", "none"],
                "multiple",
            ),
            s_bool(
                "workbench.editor.enablePreview",
                "Workbench/Editor Management",
                "Editor: Enable Preview",
                "Controls whether opened editors show as preview tabs.",
                true,
            ),
            s_enum(
                "workbench.settings.editor",
                "Workbench/Settings Editor",
                "Settings: Editor",
                "Determines which settings editor to use by default (`ui` or `json`).",
                &["ui", "json"],
                "ui",
            ),
            s_bool(
                "zenMode.centerLayout",
                "Workbench/Zen Mode",
                "Zen Mode: Center Layout",
                "Controls whether turning on Zen Mode also centers the editor layout.",
                true,
            ),
            // === Window ===
            s_enum(
                "window.titleBarStyle",
                "Window",
                "Title Bar Style",
                "Adjust the appearance of the window title bar.",
                &["custom", "native"],
                "custom",
            ),
            s_bool(
                "window.commandCenter",
                "Window",
                "Command Center",
                "Show command launcher together with the window title.",
                true,
            ),
            s_int(
                "window.zoomLevel",
                "Window",
                "Zoom Level",
                "Adjust the zoom level of the window.",
                0,
                -4,
                5,
            ),
            // === Features (Explorer, Search, Debug, Testing, Terminal, Source Control) ===
            s_bool(
                "explorer.compactFolders",
                "Features/Explorer",
                "Compact Folders",
                "Controls whether the explorer should render single-child folders in a compact form.",
                true,
            ),
            s_bool(
                "explorer.confirmDelete",
                "Features/Explorer",
                "Confirm Delete",
                "Controls whether the explorer should ask for confirmation when deleting a file.",
                true,
            ),
            s_bool(
                "search.useIgnoreFiles",
                "Features/Search",
                "Use Ignore Files",
                "Controls whether to use `.gitignore` and `.ignore` files when searching for files.",
                true,
            ),
            s_bool(
                "debug.inlineValues",
                "Features/Debug",
                "Inline Values",
                "Show variable values inline in editor while debugging.",
                true,
            ),
            s_bool(
                "testing.automaticallyOpenPeekView",
                "Features/Testing",
                "Automatically Open Peek View",
                "Configures when the test failure peek view is automatically opened.",
                true,
            ),
            s_int(
                "terminal.integrated.fontSize",
                "Features/Terminal",
                "Integrated: Font Size",
                "Controls the font size in pixels of the integrated terminal.",
                13,
                9,
                32,
            ),
            s_str(
                "terminal.integrated.defaultProfile",
                "Features/Terminal",
                "Integrated: Default Profile",
                "The default shell profile used when launching a new terminal.",
                "bash",
            ),
            s_bool(
                "git.enabled",
                "Features/Source Control",
                "Git: Enabled",
                "Whether Git Source Control integration and gutter decorations are enabled.",
                true,
            ),
            s_bool(
                "git.autofetch",
                "Features/Source Control",
                "Git: Autofetch",
                "Periodically fetch changes from your Git remotes.",
                false,
            ),
            // === Application, Security, Extensions ===
            s_enum(
                "update.mode",
                "Application",
                "Update: Mode",
                "Configure whether you receive automatic updates.",
                &["default", "manual", "none"],
                "default",
            ),
            s_bool(
                "security.workspace.trust.enabled",
                "Security",
                "Workspace Trust: Enabled",
                "Controls whether Workspace Trust is enabled for executing tasks and extensions.",
                true,
            ),
            s_str(
                "extensions.registryUrl",
                "Extensions",
                "Extension Registry URL",
                "Base HTTP URL of the Slate Extension Registry & Marketplace server.",
                "http://127.0.0.1:8080",
            ),
            s_bool(
                "extensions.autoUpdate",
                "Extensions",
                "Auto Update",
                "Controls the automatic update behavior of installed `.slx` extensions.",
                true,
            ),
        ];

        for schema in core_schemas {
            svc.register_schema(schema);
        }
        svc
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    fn bump_revision(&self) {
        self.revision.fetch_add(1, Ordering::Release);
    }

    pub fn register_schema(&self, schema: SettingSchema) {
        if let Ok(mut state) = self.inner.write() {
            state.schemas.insert(schema.key.clone(), schema);
            self.bump_revision();
        }
    }

    pub fn unregister_schemas_by_source(&self, source: &str) -> usize {
        if let Ok(mut state) = self.inner.write() {
            let before = state.schemas.len();
            state.schemas.retain(|_, s| s.source != source);
            let removed = before.saturating_sub(state.schemas.len());
            if removed > 0 {
                self.bump_revision();
            }
            removed
        } else {
            0
        }
    }

    /// Returns `true` if `key` currently has an explicit override at `scope` differing from default.
    pub fn is_modified(&self, scope: &SettingScope, key: &str) -> bool {
        let Ok(state) = self.inner.read() else {
            return false;
        };
        let default = state.schemas.get(key).map(|s| &s.default_value);
        let val = match scope {
            SettingScope::User => state.user_overrides.get(key),
            SettingScope::Workspace => state.workspace_overrides.get(key),
            SettingScope::Language(lang) => state
                .language_overrides
                .get(&lang.to_ascii_lowercase())
                .and_then(|m| m.get(key)),
        };
        match (val, default) {
            (Some(v), Some(d)) => v != d,
            (Some(_), None) => true,
            _ => false,
        }
    }

    /// Returns `true` if `key` has ANY user or workspace override differing from default.
    pub fn is_modified_anywhere(&self, key: &str) -> bool {
        self.is_modified(&SettingScope::User, key)
            || self.is_modified(&SettingScope::Workspace, key)
    }

    /// Returns the number of modified settings in `scope`.
    pub fn modified_count(&self, scope: &SettingScope) -> usize {
        let Ok(state) = self.inner.read() else {
            return 0;
        };
        state
            .schemas
            .keys()
            .filter(|k| self.is_modified(scope, k))
            .count()
    }

    /// Resolves `key` through the 4-tier cascade: Default → User → Workspace → `[Language]`.
    pub fn get(&self, key: &str, language_id: Option<&str>) -> Option<Value> {
        let state = self.inner.read().ok()?;
        if let Some(lang) = language_id {
            if let Some(lang_map) = state.language_overrides.get(&lang.to_ascii_lowercase()) {
                if let Some(v) = lang_map.get(key) {
                    return Some(v.clone());
                }
            }
        }
        if let Some(v) = state.workspace_overrides.get(key) {
            return Some(v.clone());
        }
        if let Some(v) = state.user_overrides.get(key) {
            return Some(v.clone());
        }
        state.schemas.get(key).map(|s| s.default_value.clone())
    }

    pub fn get_bool(&self, key: &str, language_id: Option<&str>, fallback: bool) -> bool {
        self.get(key, language_id)
            .and_then(|v| v.as_bool())
            .unwrap_or(fallback)
    }

    pub fn get_i64(&self, key: &str, language_id: Option<&str>, fallback: i64) -> i64 {
        self.get(key, language_id)
            .and_then(|v| v.as_i64())
            .unwrap_or(fallback)
    }

    pub fn get_f64(&self, key: &str, language_id: Option<&str>, fallback: f64) -> f64 {
        self.get(key, language_id)
            .and_then(|v| v.as_f64())
            .unwrap_or(fallback)
    }

    pub fn get_string(&self, key: &str, language_id: Option<&str>, fallback: &str) -> String {
        self.get(key, language_id)
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| fallback.to_string())
    }

    /// Sets an override value at the specified scope (`User`, `Workspace`, or `Language`).
    pub fn set(&self, scope: SettingScope, key: impl Into<String>, value: Value) {
        if let Ok(mut state) = self.inner.write() {
            let k = key.into();
            match scope {
                SettingScope::User => {
                    state.user_overrides.insert(k, value);
                }
                SettingScope::Workspace => {
                    state.workspace_overrides.insert(k, value);
                }
                SettingScope::Language(lang) => {
                    state
                        .language_overrides
                        .entry(lang.to_ascii_lowercase())
                        .or_default()
                        .insert(k, value);
                }
            }
            self.bump_revision();
        }
    }

    /// Removes an override at `scope`, falling back to lower-precedence tiers.
    pub fn reset(&self, scope: SettingScope, key: &str) {
        if let Ok(mut state) = self.inner.write() {
            match scope {
                SettingScope::User => {
                    state.user_overrides.remove(key);
                }
                SettingScope::Workspace => {
                    state.workspace_overrides.remove(key);
                }
                SettingScope::Language(lang) => {
                    if let Some(m) = state.language_overrides.get_mut(&lang.to_ascii_lowercase()) {
                        m.remove(key);
                    }
                }
            }
            self.bump_revision();
        }
    }

    /// Alias for `reset` clearing both User and Workspace overrides for a key if desired.
    pub fn reset_setting(&self, scope: SettingScope, key: &str) {
        self.reset(scope, key);
    }

    /// Lists all registered schemas filtered by query syntax:
    /// supports `@modified`, `@ext:<source>`, `@feature:<name>`, `@lang:<id>`, `@id:<key>`,
    /// plus free-text matching on key, title, category, and description.
    pub fn search_schemas(&self, query: &str) -> Vec<SettingSchema> {
        let Ok(state) = self.inner.read() else {
            return Vec::new();
        };

        let mut only_modified = false;
        let mut ext_filter: Option<String> = None;
        let mut feature_filter: Option<String> = None;
        let mut id_filter: Option<String> = None;
        let mut lang_filter = false;
        let mut text_terms: Vec<String> = Vec::new();

        for raw_tok in query.split_whitespace() {
            let low = raw_tok.to_ascii_lowercase();
            if low == "@modified" {
                only_modified = true;
            } else if let Some(rest) = low.strip_prefix("@ext:") {
                ext_filter = Some(rest.to_string());
            } else if let Some(rest) = low.strip_prefix("@feature:") {
                feature_filter = Some(rest.to_string());
            } else if let Some(rest) = low.strip_prefix("@id:") {
                id_filter = Some(rest.to_string());
            } else if low.starts_with("@lang:") {
                lang_filter = true;
            } else if !low.starts_with('@') {
                text_terms.push(low);
            }
        }

        state
            .schemas
            .values()
            .filter(|s| {
                if only_modified {
                    let mod_u = state
                        .user_overrides
                        .get(&s.key)
                        .map(|v| v != &s.default_value)
                        .unwrap_or(false);
                    let mod_w = state
                        .workspace_overrides
                        .get(&s.key)
                        .map(|v| v != &s.default_value)
                        .unwrap_or(false);
                    if !mod_u && !mod_w {
                        return false;
                    }
                }
                if let Some(ref ext) = ext_filter {
                    if !ext.is_empty() && !s.source.to_ascii_lowercase().contains(ext) {
                        return false;
                    }
                }
                if let Some(ref feat) = feature_filter {
                    if !feat.is_empty()
                        && !s.category.to_ascii_lowercase().contains(feat)
                        && !s.key.to_ascii_lowercase().starts_with(feat)
                    {
                        return false;
                    }
                }
                if let Some(ref id) = id_filter {
                    if !id.is_empty() && !s.key.to_ascii_lowercase().contains(id) {
                        return false;
                    }
                }
                if lang_filter
                    && !s.key.starts_with("editor.")
                    && !s.key.starts_with("files.")
                {
                    return false;
                }
                for term in &text_terms {
                    let matches = s.key.to_ascii_lowercase().contains(term)
                        || s.title.to_ascii_lowercase().contains(term)
                        || s.category.to_ascii_lowercase().contains(term)
                        || s.description.to_ascii_lowercase().contains(term);
                    if !matches {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect()
    }

    /// Parses standard `settings.json` (including `"[rust]": { ... }` language blocks)
    /// into either `User` or `Workspace` scope.
    pub fn load_json(&self, is_workspace: bool, json_str: &str) -> Result<usize, String> {
        let parsed: Value =
            serde_json::from_str(json_str).map_err(|e| format!("Invalid settings JSON: {e}"))?;
        let obj = parsed
            .as_object()
            .ok_or_else(|| "Settings JSON root must be an object".to_string())?;

        let mut count = 0usize;
        if let Ok(mut state) = self.inner.write() {
            let state_ref = &mut *state;
            let target = if is_workspace {
                &mut state_ref.workspace_overrides
            } else {
                &mut state_ref.user_overrides
            };
            target.clear();

            for (k, v) in obj {
                if k.starts_with('[') && k.ends_with(']') && k.len() > 2 {
                    if let Some(lang_obj) = v.as_object() {
                        let lang_id = k[1..k.len() - 1].to_ascii_lowercase();
                        let lang_map = state_ref
                            .language_overrides
                            .entry(lang_id)
                            .or_default();
                        for (lk, lv) in lang_obj {
                            lang_map.insert(lk.clone(), lv.clone());
                            count += 1;
                        }
                    }
                } else {
                    target.insert(k.clone(), v.clone());
                    count += 1;
                }
            }
            self.bump_revision();
        }
        Ok(count)
    }

    /// Exports User or Workspace overrides (plus `[lang]` blocks when exporting User) as pretty JSON.
    pub fn export_json(&self, is_workspace: bool) -> Result<String, String> {
        let state = self
            .inner
            .read()
            .map_err(|_| "Settings lock poisoned".to_string())?;
        let mut root = Map::new();
        let src = if is_workspace {
            &state.workspace_overrides
        } else {
            &state.user_overrides
        };
        for (k, v) in src {
            root.insert(k.clone(), v.clone());
        }
        if !is_workspace {
            for (lang, overrides) in &state.language_overrides {
                if !overrides.is_empty() {
                    let mut lm = Map::new();
                    for (k, v) in overrides {
                        lm.insert(k.clone(), v.clone());
                    }
                    root.insert(format!("[{lang}]"), Value::Object(lm));
                }
            }
        }
        serde_json::to_string_pretty(&Value::Object(root)).map_err(|e| e.to_string())
    }

    /// Atomically persists settings JSON to disk (`tmp` + rename).
    pub fn save_file(&self, is_workspace: bool, path: &Path) -> Result<(), String> {
        let json = self.export_json(is_workspace)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    /// Loads settings JSON from disk if the file exists.
    pub fn load_file(&self, is_workspace: bool, path: &Path) -> Result<usize, String> {
        if !path.exists() {
            return Ok(0);
        }
        let content = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        self.load_json(is_workspace, &content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_50_plus_schemas_and_standard_filter_tokens() {
        let svc = SettingsService::with_core_schemas();
        let all = svc.search_schemas("");
        assert!(all.len() >= 50, "Expected 50+ authentic schemas, got {}", all.len());

        // Initially 0 modified
        assert!(svc.search_schemas("@modified").is_empty());

        // Modify editor.fontSize and filter via @modified & @id: & @feature:
        svc.set(SettingScope::User, "editor.fontSize", json!(16));
        assert!(svc.is_modified(&SettingScope::User, "editor.fontSize"));
        let modded = svc.search_schemas("@modified");
        assert_eq!(modded.len(), 1);
        assert_eq!(modded[0].key, "editor.fontSize");

        let by_feat = svc.search_schemas("@feature:terminal");
        assert!(by_feat.iter().any(|s| s.key == "terminal.integrated.fontSize"));

        let by_id = svc.search_schemas("@id:editor.renderWhitespace");
        assert_eq!(by_id.len(), 1);

        let by_lang = svc.search_schemas("@lang:rust");
        assert!(by_lang.iter().all(|s| s.key.starts_with("editor.") || s.key.starts_with("files.")));

        svc.reset_setting(SettingScope::User, "editor.fontSize");
        assert!(!svc.is_modified(&SettingScope::User, "editor.fontSize"));
        assert_eq!(svc.get_i64("editor.fontSize", None, 0), 13);
    }
}
