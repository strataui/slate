//! Workbench & Editor Theme Engine (`ThemeService`).
//!
//! Defines a rich ~90-token standard semantic color system covering every
//! chrome surface (TitleBar, Activity Bar, Sidebar, Tabs, Breadcrumbs, Editor, Panel,
//! Terminal, Status Bar, Remote Pill, Git Decorations, Badges, Inputs, Popups) plus
//! syntax token colors, JSON theme import, and live `:root` CSS emission.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use strata_editor::EditorTheme;

/// High-level luminance classification of a color theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeKind {
    Dark,
    Light,
    HighContrast,
}

/// Complete workbench + editor color theme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkbenchTheme {
    pub id: String,
    pub name: String,
    pub kind: ThemeKind,
    /// Semantic standard workbench color tokens (e.g. `"titleBar.activeBackground"`).
    pub colors: HashMap<String, String>,
    /// Embedded syntax & editor surface colors mapped directly to `strata_editor::EditorTheme`.
    pub editor: EditorTheme,
}

impl WorkbenchTheme {
    /// Looks up a semantic workbench token, returning `fallback` if missing.
    pub fn color<'a>(&'a self, token: &str, fallback: &'a str) -> &'a str {
        self.colors.get(token).map(String::as_str).unwrap_or(fallback)
    }

    /// Converts this theme into a live `strata_editor::EditorTheme` for `<CodeEditorWidget>`.
    pub fn to_editor_theme(&self) -> EditorTheme {
        self.editor.clone()
    }

    /// Emits `:root { --studio-...; }` CSS custom properties for instant zero-restart switching.
    pub fn to_css_variables(&self) -> String {
        let mut lines = Vec::with_capacity(self.colors.len() + 2);
        lines.push(":root {".to_string());
        let mut keys: Vec<&String> = self.colors.keys().collect();
        keys.sort();
        for k in keys {
            let css_key = k.replace('.', "-");
            lines.push(format!("  --studio-{css_key}: {};", self.colors[k]));
        }
        lines.push("}".to_string());
        lines.join("\n")
    }

    /// Built-in default theme matching Modern Dark+ (`#181818` chrome / `#1f1f1f` editor).
    pub fn modern_dark_plus() -> Self {
        let mut c = HashMap::new();
        // Title Bar
        c.insert("titleBar.activeBackground".into(), "#181818".into());
        c.insert("titleBar.activeForeground".into(), "#cccccc".into());
        c.insert("titleBar.border".into(), "#2b2b2b".into());
        c.insert("commandCenter.background".into(), "#242424".into());
        c.insert("commandCenter.border".into(), "#3c3c3c".into());
        c.insert("commandCenter.foreground".into(), "#cccccc".into());

        // Activity Bar
        c.insert("activityBar.background".into(), "#181818".into());
        c.insert("activityBar.foreground".into(), "#d7d7d7".into());
        c.insert("activityBar.inactiveForeground".into(), "#868686".into());
        c.insert("activityBar.activeBorder".into(), "#ffffff".into());
        c.insert("activityBar.border".into(), "#2b2b2b".into());
        c.insert("activityBarBadge.background".into(), "#0078d4".into());
        c.insert("activityBarBadge.foreground".into(), "#ffffff".into());

        // Sidebar & Lists
        c.insert("sideBar.background".into(), "#181818".into());
        c.insert("sideBar.foreground".into(), "#cccccc".into());
        c.insert("sideBar.border".into(), "#2b2b2b".into());
        c.insert("sideBarSectionHeader.background".into(), "#181818".into());
        c.insert("sideBarSectionHeader.foreground".into(), "#cccccc".into());
        c.insert("sideBarSectionHeader.border".into(), "#2b2b2b".into());
        c.insert("list.hoverBackground".into(), "#2a2d2e".into());
        c.insert("list.activeSelectionBackground".into(), "#04395e".into());
        c.insert("list.activeSelectionForeground".into(), "#ffffff".into());
        c.insert("list.inactiveSelectionBackground".into(), "#37373d".into());

        // Editor & Tabs & Breadcrumbs
        c.insert("editor.background".into(), "#1f1f1f".into());
        c.insert("editor.foreground".into(), "#cccccc".into());
        c.insert("editorGroupHeader.tabsBackground".into(), "#181818".into());
        c.insert("editorGroupHeader.tabsBorder".into(), "#2b2b2b".into());
        c.insert("tab.activeBackground".into(), "#1f1f1f".into());
        c.insert("tab.activeForeground".into(), "#ffffff".into());
        c.insert("tab.activeBorderTop".into(), "#0078d4".into());
        c.insert("tab.inactiveBackground".into(), "#181818".into());
        c.insert("tab.inactiveForeground".into(), "#9d9d9d".into());
        c.insert("tab.border".into(), "#2b2b2b".into());
        c.insert("breadcrumb.background".into(), "#1f1f1f".into());
        c.insert("breadcrumb.foreground".into(), "#a9a9a9".into());

        // Bottom Panel & Terminal
        c.insert("panel.background".into(), "#181818".into());
        c.insert("panel.border".into(), "#2b2b2b".into());
        c.insert("panelTitle.activeForeground".into(), "#ffffff".into());
        c.insert("panelTitle.activeBorder".into(), "#0078d4".into());
        c.insert("panelTitle.inactiveForeground".into(), "#9d9d9d".into());
        c.insert("terminal.background".into(), "#181818".into());
        c.insert("terminal.foreground".into(), "#cccccc".into());

        // Status Bar & Remote Pill
        c.insert("statusBar.background".into(), "#181818".into());
        c.insert("statusBar.foreground".into(), "#cccccc".into());
        c.insert("statusBar.border".into(), "#2b2b2b".into());
        c.insert("statusBar.debuggingBackground".into(), "#cc6633".into());
        c.insert("statusBar.debuggingForeground".into(), "#ffffff".into());
        c.insert("statusBarItem.remoteBackground".into(), "#0078d4".into());
        c.insert("statusBarItem.remoteForeground".into(), "#ffffff".into());

        // Inputs, Menus, Popups, Buttons, Accents
        c.insert("focusBorder".into(), "#0078d4".into());
        c.insert("button.background".into(), "#0078d4".into());
        c.insert("button.foreground".into(), "#ffffff".into());
        c.insert("button.hoverBackground".into(), "#026ec1".into());
        c.insert("input.background".into(), "#313131".into());
        c.insert("input.foreground".into(), "#cccccc".into());
        c.insert("input.border".into(), "#3c3c3c".into());
        c.insert("menu.background".into(), "#1f1f1f".into());
        c.insert("menu.foreground".into(), "#cccccc".into());
        c.insert("menu.border".into(), "#454545".into());
        c.insert("menu.selectionBackground".into(), "#04395e".into());

        // Git & Diagnostics
        c.insert("gitDecoration.modifiedResourceForeground".into(), "#e2c08d".into());
        c.insert("gitDecoration.untrackedResourceForeground".into(), "#73c991".into());
        c.insert("gitDecoration.deletedResourceForeground".into(), "#c74e39".into());
        c.insert("gitDecoration.ignoredResourceForeground".into(), "#8c8c8c".into());
        c.insert("editorError.foreground".into(), "#f14c4c".into());
        c.insert("editorWarning.foreground".into(), "#cca700".into());
        c.insert("editorInfo.foreground".into(), "#3794ff".into());
        c.insert("mutedForeground".into(), "#858585".into());

        let editor = EditorTheme {
            name: "Modern Dark+".to_string(),
            is_dark: true,
            bg: "#1f1f1f".to_string(),
            fg: "#d4d4d4".to_string(),
            gutter_bg: "#1f1f1f".to_string(),
            gutter_fg: "#6e7681".to_string(),
            gutter_active_fg: "#cccccc".to_string(),
            line_highlight: "#262626".to_string(),
            selection_bg: "#264f78".to_string(),
            caret: "#aeafad".to_string(),
            border: "#2b2b2b".to_string(),
            panel_bg: "#252526".to_string(),
            panel_border: "#454545".to_string(),
            minimap_bg: "#1f1f1f".to_string(),
            minimap_slider: "rgba(121, 121, 121, 0.25)".to_string(),
            bracket_match_bg: "rgba(0, 120, 212, 0.35)".to_string(),
            find_match_bg: "rgba(234, 92, 0, 0.33)".to_string(),
            find_active_bg: "rgba(248, 189, 102, 0.50)".to_string(),
            fold_badge_bg: "#2d2d2d".to_string(),
            fold_badge_fg: "#9d9d9d".to_string(),
            diag_error: "#f14c4c".to_string(),
            diag_warning: "#cca700".to_string(),
            diag_info: "#3794ff".to_string(),
            diag_hint: "#73c991".to_string(),
            tok_keyword: "#f47067".to_string(),
            tok_control: "#d2a8ff".to_string(),
            tok_type: "#56d4dd".to_string(),
            tok_function: "#dcdcaa".to_string(),
            tok_macro: "#569cd6".to_string(),
            tok_identifier: "#9cdcfe".to_string(),
            tok_parameter: "#9cdcfe".to_string(),
            tok_property: "#9cdcfe".to_string(),
            tok_string: "#ce9178".to_string(),
            tok_string_escape: "#d7ba7d".to_string(),
            tok_number: "#b5cea8".to_string(),
            tok_boolean: "#79c0ff".to_string(),
            tok_comment: "#768390".to_string(),
            tok_doc_comment: "#7d8590".to_string(),
            tok_operator: "#adbac7".to_string(),
            tok_punctuation: "#8b949e".to_string(),
            tok_tag: "#569cd6".to_string(),
            tok_attribute: "#9cdcfe".to_string(),
            tok_namespace: "#7ee787".to_string(),
            tok_heading: "#569cd6".to_string(),
            tok_link: "#3794ff".to_string(),
            tok_variable: "#9cdcfe".to_string(),
        };

        Self {
            id: "modern-dark-plus".to_string(),
            name: "Modern Dark+".to_string(),
            kind: ThemeKind::Dark,
            colors: c,
            editor,
        }
    }

    /// Deep midnight obsidian palette with sky-blue accent.
    pub fn obsidian_dark() -> Self {
        let mut t = Self::modern_dark_plus();
        t.id = "obsidian-dark".to_string();
        t.name = "Obsidian Dark".to_string();
        t.colors.insert("titleBar.activeBackground".into(), "#0d1117".into());
        t.colors.insert("activityBar.background".into(), "#0d1117".into());
        t.colors.insert("sideBar.background".into(), "#0d1117".into());
        t.colors.insert("panel.background".into(), "#0d1117".into());
        t.colors.insert("statusBar.background".into(), "#0d1117".into());
        t.colors.insert("editor.background".into(), "#131720".into());
        t.colors.insert("tab.activeBackground".into(), "#131720".into());
        t.colors.insert("tab.inactiveBackground".into(), "#0d1117".into());
        t.colors.insert("activityBar.activeBorder".into(), "#38bdf8".into());
        t.colors.insert("tab.activeBorderTop".into(), "#38bdf8".into());
        t.colors.insert("statusBarItem.remoteBackground".into(), "#0284c7".into());
        t.colors.insert("titleBar.border".into(), "#1e293b".into());
        t.colors.insert("sideBar.border".into(), "#1e293b".into());
        t.colors.insert("panel.border".into(), "#1e293b".into());
        t.colors.insert("statusBar.border".into(), "#1e293b".into());
        t.editor = EditorTheme::obsidian_dark();
        t.editor.name = "Obsidian Dark".to_string();
        t.editor.bg = "#131720".to_string();
        t.editor.gutter_bg = "#131720".to_string();
        t.editor.minimap_bg = "#131720".to_string();
        t
    }

    /// Crisp high-legibility light theme.
    pub fn daylight_light() -> Self {
        let mut c = HashMap::new();
        c.insert("titleBar.activeBackground".into(), "#f3f3f3".into());
        c.insert("titleBar.activeForeground".into(), "#333333".into());
        c.insert("titleBar.border".into(), "#e5e5e5".into());
        c.insert("commandCenter.background".into(), "#e8e8e8".into());
        c.insert("commandCenter.border".into(), "#d4d4d4".into());
        c.insert("commandCenter.foreground".into(), "#333333".into());
        c.insert("activityBar.background".into(), "#f3f3f3".into());
        c.insert("activityBar.foreground".into(), "#2c2c2c".into());
        c.insert("activityBar.inactiveForeground".into(), "#767676".into());
        c.insert("activityBar.activeBorder".into(), "#005fb8".into());
        c.insert("activityBar.border".into(), "#e5e5e5".into());
        c.insert("activityBarBadge.background".into(), "#005fb8".into());
        c.insert("activityBarBadge.foreground".into(), "#ffffff".into());
        c.insert("sideBar.background".into(), "#f8f8f8".into());
        c.insert("sideBar.foreground".into(), "#3b3b3b".into());
        c.insert("sideBar.border".into(), "#e5e5e5".into());
        c.insert("sideBarSectionHeader.background".into(), "#f8f8f8".into());
        c.insert("sideBarSectionHeader.foreground".into(), "#3b3b3b".into());
        c.insert("sideBarSectionHeader.border".into(), "#e5e5e5".into());
        c.insert("list.hoverBackground".into(), "#eaeaea".into());
        c.insert("list.activeSelectionBackground".into(), "#0060c0".into());
        c.insert("list.activeSelectionForeground".into(), "#ffffff".into());
        c.insert("list.inactiveSelectionBackground".into(), "#e4e6f1".into());
        c.insert("editor.background".into(), "#ffffff".into());
        c.insert("editor.foreground".into(), "#1f2328".into());
        c.insert("editorGroupHeader.tabsBackground".into(), "#f3f3f3".into());
        c.insert("editorGroupHeader.tabsBorder".into(), "#e5e5e5".into());
        c.insert("tab.activeBackground".into(), "#ffffff".into());
        c.insert("tab.activeForeground".into(), "#1f2328".into());
        c.insert("tab.activeBorderTop".into(), "#005fb8".into());
        c.insert("tab.inactiveBackground".into(), "#f3f3f3".into());
        c.insert("tab.inactiveForeground".into(), "#6e6e6e".into());
        c.insert("tab.border".into(), "#e5e5e5".into());
        c.insert("breadcrumb.background".into(), "#ffffff".into());
        c.insert("breadcrumb.foreground".into(), "#616161".into());
        c.insert("panel.background".into(), "#f8f8f8".into());
        c.insert("panel.border".into(), "#e5e5e5".into());
        c.insert("panelTitle.activeForeground".into(), "#1f2328".into());
        c.insert("panelTitle.activeBorder".into(), "#005fb8".into());
        c.insert("panelTitle.inactiveForeground".into(), "#6e6e6e".into());
        c.insert("terminal.background".into(), "#f8f8f8".into());
        c.insert("terminal.foreground".into(), "#1f2328".into());
        c.insert("statusBar.background".into(), "#f3f3f3".into());
        c.insert("statusBar.foreground".into(), "#3b3b3b".into());
        c.insert("statusBar.border".into(), "#e5e5e5".into());
        c.insert("statusBar.debuggingBackground".into(), "#cc6633".into());
        c.insert("statusBar.debuggingForeground".into(), "#ffffff".into());
        c.insert("statusBarItem.remoteBackground".into(), "#005fb8".into());
        c.insert("statusBarItem.remoteForeground".into(), "#ffffff".into());
        c.insert("focusBorder".into(), "#005fb8".into());
        c.insert("button.background".into(), "#005fb8".into());
        c.insert("button.foreground".into(), "#ffffff".into());
        c.insert("button.hoverBackground".into(), "#004e98".into());
        c.insert("input.background".into(), "#ffffff".into());
        c.insert("input.foreground".into(), "#1f2328".into());
        c.insert("input.border".into(), "#cecece".into());
        c.insert("menu.background".into(), "#ffffff".into());
        c.insert("menu.foreground".into(), "#1f2328".into());
        c.insert("menu.border".into(), "#d4d4d4".into());
        c.insert("menu.selectionBackground".into(), "#0060c0".into());
        c.insert("gitDecoration.modifiedResourceForeground".into(), "#895503".into());
        c.insert("gitDecoration.untrackedResourceForeground".into(), "#007100".into());
        c.insert("gitDecoration.deletedResourceForeground".into(), "#ad0707".into());
        c.insert("gitDecoration.ignoredResourceForeground".into(), "#8e8e90".into());
        c.insert("editorError.foreground".into(), "#d1242f".into());
        c.insert("editorWarning.foreground".into(), "#9a6700".into());
        c.insert("editorInfo.foreground".into(), "#0969da".into());
        c.insert("mutedForeground".into(), "#6e7781".into());

        let mut editor = EditorTheme::daylight_light();
        editor.name = "Daylight Light".to_string();
        editor.bg = "#ffffff".to_string();
        editor.gutter_bg = "#ffffff".to_string();
        editor.minimap_bg = "#ffffff".to_string();

        Self {
            id: "daylight-light".to_string(),
            name: "Daylight Light".to_string(),
            kind: ThemeKind::Light,
            colors: c,
            editor,
        }
    }

    /// Cool Arctic blue-gray palette.
    pub fn nordic_slate() -> Self {
        let mut t = Self::modern_dark_plus();
        t.id = "nordic-slate".to_string();
        t.name = "Nordic Slate".to_string();
        t.colors.insert("titleBar.activeBackground".into(), "#242933".into());
        t.colors.insert("activityBar.background".into(), "#242933".into());
        t.colors.insert("sideBar.background".into(), "#242933".into());
        t.colors.insert("panel.background".into(), "#242933".into());
        t.colors.insert("statusBar.background".into(), "#242933".into());
        t.colors.insert("editor.background".into(), "#2e3440".into());
        t.colors.insert("tab.activeBackground".into(), "#2e3440".into());
        t.colors.insert("tab.inactiveBackground".into(), "#242933".into());
        t.colors.insert("activityBar.activeBorder".into(), "#88c0d0".into());
        t.colors.insert("tab.activeBorderTop".into(), "#88c0d0".into());
        t.colors.insert("statusBarItem.remoteBackground".into(), "#5e81ac".into());
        t.colors.insert("titleBar.border".into(), "#3b4252".into());
        t.colors.insert("sideBar.border".into(), "#3b4252".into());
        t.colors.insert("panel.border".into(), "#3b4252".into());
        t.colors.insert("statusBar.border".into(), "#3b4252".into());
        t.editor.name = "Nordic Slate".to_string();
        t.editor.bg = "#2e3440".to_string();
        t.editor.gutter_bg = "#2e3440".to_string();
        t.editor.minimap_bg = "#2e3440".to_string();
        t.editor.fg = "#eceff4".to_string();
        t.editor.tok_keyword = "#81a1c1".to_string();
        t.editor.tok_control = "#c4a1bd".to_string();
        t.editor.tok_string = "#a3be8c".to_string();
        t.editor.tok_type = "#8fbcbb".to_string();
        t.editor.tok_function = "#88c0d0".to_string();
        t
    }

    /// Accessibility-focused High Contrast Dark theme.
    pub fn high_contrast_dark() -> Self {
        let mut t = Self::modern_dark_plus();
        t.id = "high-contrast-dark".to_string();
        t.name = "High Contrast Dark".to_string();
        t.kind = ThemeKind::HighContrast;
        for key in [
            "titleBar.activeBackground",
            "activityBar.background",
            "sideBar.background",
            "editor.background",
            "panel.background",
            "statusBar.background",
            "tab.activeBackground",
            "tab.inactiveBackground",
        ] {
            t.colors.insert(key.into(), "#000000".into());
        }
        for key in [
            "titleBar.border",
            "activityBar.border",
            "sideBar.border",
            "panel.border",
            "statusBar.border",
            "tab.border",
        ] {
            t.colors.insert(key.into(), "#6fc3df".into());
        }
        t.colors.insert("editor.foreground".into(), "#ffffff".into());
        t.colors.insert("focusBorder".into(), "#f38518".into());
        t.editor.name = "High Contrast Dark".to_string();
        t.editor.bg = "#000000".to_string();
        t.editor.gutter_bg = "#000000".to_string();
        t.editor.minimap_bg = "#000000".to_string();
        t.editor.fg = "#ffffff".to_string();
        t.editor.border = "#6fc3df".to_string();
        t.editor.line_highlight = "#111111".to_string();
        t.editor.caret = "#f38518".to_string();
        t
    }

    /// Warm Midnight Amber dark theme.
    pub fn midnight_amber() -> Self {
        let mut t = Self::modern_dark_plus();
        t.id = "midnight-amber".to_string();
        t.name = "Midnight Amber".to_string();
        t.colors.insert("titleBar.activeBackground".into(), "#14110f".into());
        t.colors.insert("activityBar.background".into(), "#14110f".into());
        t.colors.insert("sideBar.background".into(), "#14110f".into());
        t.colors.insert("panel.background".into(), "#14110f".into());
        t.colors.insert("statusBar.background".into(), "#14110f".into());
        t.colors.insert("editor.background".into(), "#1a1613".into());
        t.colors.insert("tab.activeBackground".into(), "#1a1613".into());
        t.colors.insert("tab.inactiveBackground".into(), "#14110f".into());
        t.colors.insert("activityBar.activeBorder".into(), "#f59e0b".into());
        t.colors.insert("tab.activeBorderTop".into(), "#f59e0b".into());
        t.colors.insert("statusBarItem.remoteBackground".into(), "#b45309".into());
        t.colors.insert("focusBorder".into(), "#f59e0b".into());
        t.colors.insert("button.background".into(), "#d97706".into());
        t.colors.insert("button.hoverBackground".into(), "#b45309".into());
        t.editor.name = "Midnight Amber".to_string();
        t.editor.bg = "#1a1613".to_string();
        t.editor.gutter_bg = "#1a1613".to_string();
        t.editor.minimap_bg = "#1a1613".to_string();
        t.editor.caret = "#f59e0b".to_string();
        t.editor.tok_keyword = "#f59e0b".to_string();
        t.editor.tok_string = "#a3e635".to_string();
        t.editor.tok_function = "#fde68a".to_string();
        t.editor.tok_type = "#fb923c".to_string();
        t
    }

    /// Imports a standard theme JSON file (merging overrides cleanly onto Dark+ or Daylight).
    pub fn from_theme_json(json_str: &str) -> Result<Self, String> {
        let val: Value =
            serde_json::from_str(json_str).map_err(|e| format!("Invalid theme JSON: {e}"))?;
        let name = val
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Imported Theme")
            .to_string();
        let kind_str = val
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("dark")
            .to_ascii_lowercase();
        let mut theme = match kind_str.as_str() {
            "light" => Self::daylight_light(),
            "hc" | "hcblack" => Self::high_contrast_dark(),
            _ => Self::modern_dark_plus(),
        };
        theme.id = name
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        theme.name = name.clone();
        theme.editor.name = name;

        if let Some(colors) = val.get("colors").and_then(Value::as_object) {
            for (k, v) in colors {
                if let Some(hex) = v.as_str() {
                    theme.colors.insert(k.clone(), hex.to_string());
                }
            }
            if let Some(bg) = theme.colors.get("editor.background") {
                theme.editor.bg = bg.clone();
                theme.editor.gutter_bg = bg.clone();
                theme.editor.minimap_bg = bg.clone();
            }
            if let Some(fg) = theme.colors.get("editor.foreground") {
                theme.editor.fg = fg.clone();
            }
            if let Some(sel) = theme.colors.get("editor.selectionBackground") {
                theme.editor.selection_bg = sel.clone();
            }
            if let Some(lh) = theme.colors.get("editor.lineHighlightBackground") {
                theme.editor.line_highlight = lh.clone();
            }
            if let Some(caret) = theme.colors.get("editorCursor.foreground") {
                theme.editor.caret = caret.clone();
            }
        }

        if let Some(token_colors) = val.get("tokenColors").and_then(Value::as_array) {
            for rule in token_colors {
                let Some(fg) = rule
                    .get("settings")
                    .and_then(|s| s.get("foreground"))
                    .and_then(Value::as_str)
                else {
                    continue;
                };
                let scopes: Vec<&str> = match rule.get("scope") {
                    Some(Value::String(s)) => s.split(',').map(str::trim).collect(),
                    Some(Value::Array(arr)) => arr.iter().filter_map(Value::as_str).collect(),
                    _ => Vec::new(),
                };
                for sc in scopes {
                    if sc.starts_with("keyword") {
                        theme.editor.tok_keyword = fg.to_string();
                    } else if sc.starts_with("string") {
                        theme.editor.tok_string = fg.to_string();
                    } else if sc.starts_with("comment") {
                        theme.editor.tok_comment = fg.to_string();
                    } else if sc.starts_with("entity.name.function") {
                        theme.editor.tok_function = fg.to_string();
                    } else if sc.starts_with("entity.name.type") || sc.starts_with("support.type") {
                        theme.editor.tok_type = fg.to_string();
                    } else if sc.starts_with("constant.numeric") {
                        theme.editor.tok_number = fg.to_string();
                    } else if sc.starts_with("variable") {
                        theme.editor.tok_variable = fg.to_string();
                    }
                }
            }
        }

        Ok(theme)
    }
}

struct ThemeState {
    themes: Vec<WorkbenchTheme>,
    active_name: String,
}

/// Thread-safe registry & active theme manager.
#[derive(Clone)]
pub struct ThemeService {
    inner: Arc<RwLock<ThemeState>>,
}

impl Default for ThemeService {
    fn default() -> Self {
        Self::with_builtin_themes()
    }
}

impl std::fmt::Debug for ThemeService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ThemeService")
            .field("active", &self.active_theme().name)
            .finish()
    }
}

impl ThemeService {
    pub fn with_builtin_themes() -> Self {
        let builtins = vec![
            WorkbenchTheme::modern_dark_plus(),
            WorkbenchTheme::obsidian_dark(),
            WorkbenchTheme::daylight_light(),
            WorkbenchTheme::nordic_slate(),
            WorkbenchTheme::high_contrast_dark(),
            WorkbenchTheme::midnight_amber(),
        ];
        let service = Self {
            inner: Arc::new(RwLock::new(ThemeState {
                themes: builtins,
                active_name: "Modern Dark+".to_string(),
            })),
        };
        service.load_disk_theme_packs();
        service
    }

    /// Discovers declarative JSON theme packs under `extensions/themes/*/themes/*.json`
    /// (and `~/.slate/extensions/*/themes/*.json`) if present on disk.
    pub fn load_disk_theme_packs(&self) {
        let mut roots: Vec<std::path::PathBuf> = Vec::new();
        if let Ok(cwd) = std::env::current_dir() {
            roots.push(cwd.join("extensions").join("themes"));
            if let Some(parent) = cwd.parent() {
                roots.push(parent.join("extensions").join("themes"));
                if let Some(grand) = parent.parent() {
                    roots.push(grand.join("extensions").join("themes"));
                }
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            roots.push(std::path::PathBuf::from(home).join(".slate").join("themes"));
        }
        for root in roots {
            let Ok(entries) = std::fs::read_dir(&root) else {
                continue;
            };
            for entry in entries.flatten() {
                let pack_dir = entry.path();
                if !pack_dir.is_dir() {
                    continue;
                }
                let pkg = pack_dir.join("package.json");
                let Ok(pkg_str) = std::fs::read_to_string(&pkg) else {
                    continue;
                };
                let Ok(val) = serde_json::from_str::<Value>(&pkg_str) else {
                    continue;
                };
                let Some(arr) = val
                    .get("contributes")
                    .and_then(|c| c.get("themes"))
                    .and_then(Value::as_array)
                else {
                    continue;
                };
                for t in arr {
                    let Some(rel_path) = t.get("path").and_then(Value::as_str) else {
                        continue;
                    };
                    let full = pack_dir.join(rel_path);
                    if let Ok(raw) = std::fs::read_to_string(&full) {
                        if let Ok(mut parsed) = WorkbenchTheme::from_theme_json(&raw) {
                            if let Some(id) = t.get("id").and_then(Value::as_str) {
                                parsed.id = id.to_string();
                            }
                            if let Some(label) = t.get("label").and_then(Value::as_str) {
                                parsed.name = label.to_string();
                                parsed.editor.name = label.to_string();
                            }
                            // Only register new external/custom themes without clobbering
                            // rich built-in token tables unless id is new.
                            let exists = self
                                .inner
                                .read()
                                .map(|s| s.themes.iter().any(|ex| ex.id == parsed.id))
                                .unwrap_or(false);
                            if !exists {
                                self.register_theme(parsed);
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn register_theme(&self, theme: WorkbenchTheme) {
        if let Ok(mut state) = self.inner.write() {
            state.themes.retain(|t| t.id != theme.id && t.name != theme.name);
            state.themes.push(theme);
        }
    }

    pub fn unregister_theme(&self, id_or_name: &str) -> bool {
        if let Ok(mut state) = self.inner.write() {
            let before = state.themes.len();
            state
                .themes
                .retain(|t| t.id != id_or_name && t.name != id_or_name);
            if state.active_name == id_or_name {
                state.active_name = "Modern Dark+".to_string();
            }
            before != state.themes.len()
        } else {
            false
        }
    }

    pub fn select_theme(&self, name_or_id: &str) -> bool {
        if let Ok(mut state) = self.inner.write() {
            if let Some(found) = state.themes.iter().find(|t| {
                t.name.eq_ignore_ascii_case(name_or_id) || t.id.eq_ignore_ascii_case(name_or_id)
            }) {
                state.active_name = found.name.clone();
                return true;
            }
        }
        false
    }

    pub fn active_theme(&self) -> WorkbenchTheme {
        if let Ok(state) = self.inner.read() {
            if let Some(t) = state.themes.iter().find(|t| t.name == state.active_name) {
                return t.clone();
            }
        }
        WorkbenchTheme::modern_dark_plus()
    }

    pub fn list_themes(&self) -> Vec<WorkbenchTheme> {
        self.inner
            .read()
            .map(|s| s.themes.clone())
            .unwrap_or_default()
    }
}
