//! Editor tab creation, file loading/saving, diff/detail tabs, and tab closing.

use strata_editor::{CodeEditorHandle, ColorProvider, HexColorProvider, LanguageId, Position};
use slate_plugin_api::NotificationLevel;

use super::{
    DiffLine, EditorGroup, EditorSplitMode, EditorTab, ExtensionDetailViewData, TabContent,
    WorkbenchState,
};

impl WorkbenchState {
    /// Opens a workspace file in the active editor group using the raw `CodeEditorHandle`
    /// plus whatever decoupled [`LanguageRegistry`] syntax provider is registered for its language!
    pub fn open_file(&mut self, rel_path: &str) -> Result<(), String> {
        let normalized = rel_path.trim().trim_start_matches("./").to_string();
        let group_idx = self.active_group.min(self.groups.len().saturating_sub(1));

        // Reuse existing tab if already open in active group.
        if let Some(pos) = self.groups[group_idx]
            .tabs
            .iter()
            .position(|t| t.rel_path() == Some(normalized.as_str()))
        {
            self.groups[group_idx].active_tab = pos;
            self.sync_active_editor_context();
            return Ok(());
        }

        let content = self.workspace_fs.read_file(&normalized)?;
        self.open_loaded_file(normalized, content)
    }

    fn open_loaded_file(&mut self, key_path: String, content: String) -> Result<(), String> {
        let group_idx = self.active_group.min(self.groups.len().saturating_sub(1));
        if let Some(pos) = self.groups[group_idx]
            .tabs
            .iter()
            .position(|t| t.rel_path() == Some(key_path.as_str()))
        {
            self.groups[group_idx].active_tab = pos;
            self.sync_active_editor_context();
            return Ok(());
        }
        let eol = if content.contains("\r\n") {
            "CRLF".to_string()
        } else {
            "LF".to_string()
        };
        let normalized_text = content.replace("\r\n", "\n");

        let lang_id = self.languages.detect_language(&key_path);
        let lang_cfg = self.languages.config_for(&lang_id);
        let provider = self.languages.create_syntax_provider(&lang_id);

        let handle = CodeEditorHandle::with_provider(&normalized_text, lang_cfg, provider);
        let editor_theme = self.themes.active_theme().to_editor_theme();
        handle.set_theme(editor_theme);
        self.sync_editor_preferences(&handle);

        // Attach generic inline hex color swatches if enabled in settings.
        if self.settings.get_bool("editor.colorDecorators", None, true) {
            let color_provider = HexColorProvider;
            let swatches = handle.with_editor(|ed| {
                let mut found = Vec::new();
                for i in 0..ed.line_count() {
                    if let Some(line) = ed.buffer().line(i) {
                        found.extend(color_provider.provide_colors(i, line));
                    }
                }
                found
            });
            handle.with_decorations_mut(|d| d.set_color_swatches("hex-colors", swatches));
        }

        let saved_revision = handle.with_editor(|ed| ed.edit_revision());
        let title = std::path::Path::new(&key_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&key_path)
            .to_string();

        // Replace solitary Welcome tab cleanly when opening the first real file.
        let group = &mut self.groups[group_idx];
        if group.tabs.len() == 1 && matches!(group.tabs[0].content, TabContent::Welcome) {
            group.tabs.clear();
        }

        group.tabs.push(EditorTab {
            id: format!("file:{key_path}"),
            title,
            icon_path: Some(key_path.clone()),
            content: TabContent::Code {
                rel_path: key_path.clone(),
                handle,
                saved_revision,
                eol,
                encoding: "UTF-8".to_string(),
            },
        });
        group.active_tab = group.tabs.len() - 1;

        self.recent_files.retain(|p| p != &key_path);
        self.recent_files.insert(0, key_path.clone());
        if self.recent_files.len() > 20 {
            self.recent_files.truncate(20);
        }

        if self.nav_history.last().map(String::as_str) != Some(key_path.as_str()) {
            self.nav_history.push(key_path);
            self.nav_index = self.nav_history.len().saturating_sub(1);
        }

        self.sync_active_editor_context();
        self.refresh_plugin_feeds();
        Ok(())
    }

    /// Opens a file and jumps the primary cursor to 0-indexed `(line, col)`.
    pub fn open_file_at(&mut self, rel_path: &str, line: usize, col: usize) -> Result<(), String> {
        self.open_file(rel_path)?;
        self.jump_active_cursor(line, col);
        Ok(())
    }

    fn jump_active_cursor(&mut self, line: usize, col: usize) {
        if let Some(handle) = self.active_code_handle() {
            handle.with_editor_mut(|ed| {
                let clamped_line = line.min(ed.line_count().saturating_sub(1));
                let clamped_col = col.min(ed.buffer().line_len(clamped_line));
                ed.cursors_mut()
                    .set_single(Position::new(clamped_line, clamped_col));
                ed.ensure_cursor_visible();
            });
        }
    }

    /// Opens a file by filesystem path (workspace-relative if inside the workspace, or external
    /// read-only/source path such as standard library / dependency headers) and jumps to `(line, col)`.
    pub fn open_external_file_at(
        &mut self,
        abs_path: &std::path::Path,
        line: usize,
        col: usize,
    ) -> Result<(), String> {
        let root = std::path::Path::new(self.workspace_fs.root_path());
        if let Ok(rel) = abs_path.strip_prefix(root) {
            return self.open_file_at(&rel.to_string_lossy(), line, col);
        }
        let content = std::fs::read_to_string(abs_path)
            .map_err(|e| format!("Cannot open {}: {e}", abs_path.display()))?;
        self.open_loaded_file(abs_path.to_string_lossy().into_owned(), content)?;
        self.jump_active_cursor(line, col);
        Ok(())
    }

    /// Opens a Go-to-Definition [`strata_editor::SourceLocation`] (`file://...` URI).
    pub fn open_location(&mut self, loc: &strata_editor::SourceLocation) -> Result<(), String> {
        let raw = loc.uri.strip_prefix("file://").unwrap_or(&loc.uri);
        let decoded = decode_file_uri_path(raw);
        self.open_external_file_at(std::path::Path::new(&decoded), loc.line, loc.col)
    }

    /// Creates a new untitled code tab in the active group.
    pub fn new_untitled_file(&mut self) {
        let group_idx = self.active_group.min(self.groups.len().saturating_sub(1));
        let count = self.groups[group_idx].tabs.len() + 1;
        let title = format!("Untitled-{count}");
        let handle = CodeEditorHandle::new_raw("");
        handle.set_theme(self.themes.active_theme().to_editor_theme());
        self.sync_editor_preferences(&handle);
        let saved_revision = handle.with_editor(|ed| ed.edit_revision());
        let group = &mut self.groups[group_idx];
        group.tabs.push(EditorTab {
            id: format!("untitled:{count}"),
            title: title.clone(),
            icon_path: Some(title.clone()),
            content: TabContent::Code {
                rel_path: title,
                handle,
                saved_revision,
                eol: "LF".to_string(),
                encoding: "UTF-8".to_string(),
            },
        });
        group.active_tab = group.tabs.len() - 1;
        self.sync_active_editor_context();
    }

    /// Saves the currently active code editor tab to `workspace_fs`.
    pub fn save_active_file(&mut self) -> Result<(), String> {
        let group_idx = self.active_group.min(self.groups.len().saturating_sub(1));
        let Some(tab) = self.groups[group_idx].active_mut() else {
            return Ok(());
        };
        if let TabContent::Code {
            rel_path,
            handle,
            saved_revision,
            ..
        } = &mut tab.content
        {
            let text = handle.text();
            let rev = handle.with_editor(|ed| ed.edit_revision());
            self.workspace_fs.write_file(rel_path, &text)?;
            *saved_revision = rev;
            let saved_path = rel_path.clone();
            self.log_output("Slate", &format!("Saved {saved_path}"));
            self.notify(
                NotificationLevel::Info,
                format!("Saved {saved_path}"),
                None,
                "core",
            );
        }
        Ok(())
    }

    /// Opens or focuses the interactive Settings UI tab (docked in the editor area).
    pub fn open_settings_tab(&mut self, json_mode: bool) {
        self.floating_modal = None;
        let group = &mut self.groups[self.active_group];
        if let Some(pos) = group
            .tabs
            .iter()
            .position(|t| matches!(t.content, TabContent::Settings { .. }))
        {
            if let TabContent::Settings {
                json_mode: ref mut jm,
                ..
            } = group.tabs[pos].content
            {
                *jm = json_mode;
            }
            group.active_tab = pos;
            return;
        }
        group.tabs.push(EditorTab {
            id: "settings".to_string(),
            title: "Settings".to_string(),
            icon_path: Some("settings.json".to_string()),
            content: TabContent::Settings {
                search: String::new(),
                scope_workspace: false,
                json_mode,
                category_filter: None,
            },
        });
        group.active_tab = group.tabs.len() - 1;
    }

    /// Opens or focuses the interactive Keyboard Shortcuts editor tab.
    pub fn open_keybindings_tab(&mut self) {
        self.floating_modal = None;
        let group = &mut self.groups[self.active_group];
        if let Some(pos) = group
            .tabs
            .iter()
            .position(|t| matches!(t.content, TabContent::Keybindings { .. }))
        {
            group.active_tab = pos;
            return;
        }
        group.tabs.push(EditorTab {
            id: "keybindings".to_string(),
            title: "Keyboard Shortcuts".to_string(),
            icon_path: Some("keybindings.json".to_string()),
            content: TabContent::Keybindings {
                search: String::new(),
                editing_command: None,
                draft_chord: String::new(),
            },
        });
        group.active_tab = group.tabs.len() - 1;
    }

    /// Opens or focuses the Profiles editor tab.
    pub fn open_profiles_tab(&mut self) {
        self.floating_modal = None;
        let active_p = self.active_profile.clone();
        let group = &mut self.groups[self.active_group];
        if let Some(pos) = group
            .tabs
            .iter()
            .position(|t| matches!(t.content, TabContent::Profiles { .. }))
        {
            group.active_tab = pos;
            return;
        }
        group.tabs.push(EditorTab {
            id: "profiles".to_string(),
            title: "Profiles".to_string(),
            icon_path: None,
            content: TabContent::Profiles {
                selected_profile: active_p,
                new_profile_name: String::new(),
            },
        });
        group.active_tab = group.tabs.len() - 1;
    }

    /// Opens the Interactive Editor Playground tab with an embedded live `strata-editor` buffer!
    pub fn open_playground_tab(&mut self) {
        let group_idx = self.active_group.min(self.groups.len().saturating_sub(1));
        if let Some(pos) = self.groups[group_idx]
            .tabs
            .iter()
            .position(|t| matches!(t.content, TabContent::Playground { .. }))
        {
            self.groups[group_idx].active_tab = pos;
            self.sync_active_editor_context();
            return;
        }

        let sample = "// Welcome to the Slate Interactive Editor Playground!\n\
// Try these coding superpowers right here:\n\
//   1. Multi-cursor editing: Alt+Click on multiple lines, or select `metric` and press Ctrl+D\n\
//   2. Move / copy lines:    Alt+Up / Alt+Down, Ctrl+Shift+Alt+Down\n\
//   3. Line & block comment: Ctrl+/ (line) or Ctrl+Shift+A (block /* ... */)\n\
//   4. Smart brackets:       Type `(`, `[`, `{`, or `\"` around selected text\n\
//   5. Inline Find/Replace:  Ctrl+F or Ctrl+H (with Preserve Case AB)\n\n\
pub struct TelemetryFrame {\n\
    pub metric: f64,\n\
    pub accent_hex: &'static str,\n\
}\n\n\
pub fn process_metric(frame: &TelemetryFrame) -> f64 {\n\
    let metric = frame.metric * 2.0;\n\
    let _color = \"#0078d4\";\n\
    metric + 1.0\n\
}\n";
        let lang_id = LanguageId::new("rust");
        let cfg = self.languages.config_for(&lang_id);
        let prov = self.languages.create_syntax_provider(&lang_id);
        let handle = CodeEditorHandle::with_provider(sample, cfg, prov);
        handle.set_theme(self.themes.active_theme().to_editor_theme());
        self.sync_editor_preferences(&handle);

        let group = &mut self.groups[group_idx];
        group.tabs.push(EditorTab {
            id: "playground".to_string(),
            title: "Interactive Editor Playground".to_string(),
            icon_path: Some("playground.rs".to_string()),
            content: TabContent::Playground { handle },
        });
        group.active_tab = group.tabs.len() - 1;
        self.sync_active_editor_context();
    }

    /// Opens a side-by-side/inline Diff Viewer tab (used by `slate_plugin_git`).
    pub fn open_diff_tab(
        &mut self,
        title: String,
        rel_path: String,
        left_label: String,
        right_label: String,
        lines: Vec<DiffLine>,
    ) {
        let id = format!("diff:{rel_path}");
        let group = &mut self.groups[self.active_group];
        if let Some(pos) = group.tabs.iter().position(|t| t.id == id) {
            group.tabs[pos].content = TabContent::Diff {
                title,
                rel_path,
                left_label,
                right_label,
                lines,
                inline_mode: false,
            };
            group.active_tab = pos;
            return;
        }
        group.tabs.push(EditorTab {
            id,
            title: title.clone(),
            icon_path: Some(rel_path.clone()),
            content: TabContent::Diff {
                title,
                rel_path,
                left_label,
                right_label,
                lines,
                inline_mode: false,
            },
        });
        group.active_tab = group.tabs.len() - 1;
    }

    /// Opens an Extension Detail tab (used by `slate_plugin_marketplace`).
    pub fn open_extension_detail(&mut self, data: ExtensionDetailViewData) {
        let id = format!("ext:{}", data.id);
        let title = format!("Extension: {}", data.name);
        let group = &mut self.groups[self.active_group];
        if let Some(pos) = group.tabs.iter().position(|t| t.id == id) {
            group.tabs[pos].content = TabContent::ExtensionDetail(data);
            group.active_tab = pos;
            return;
        }
        group.tabs.push(EditorTab {
            id,
            title,
            icon_path: Some("extension.slx".to_string()),
            content: TabContent::ExtensionDetail(data),
        });
        group.active_tab = group.tabs.len() - 1;
    }

    /// Splits the active editor tab into a second side-by-side or stacked EditorGroup.
    pub fn split_editor(&mut self, mode: EditorSplitMode) {
        self.split_mode = mode;
        if self.groups.len() < 2 {
            let cloned_tab = self.groups[0].active().cloned().unwrap_or(EditorTab {
                id: "welcome-2".to_string(),
                title: "Welcome".to_string(),
                icon_path: None,
                content: TabContent::Welcome,
            });
            self.groups.push(EditorGroup {
                tabs: vec![cloned_tab],
                active_tab: 0,
            });
        }
        self.sync_group_ratios();
        self.active_group = 1;
    }

    /// Ensures `editor_group_ratios` matches `self.groups.len()` and sums to ~1.0.
    pub fn sync_group_ratios(&mut self) {
        let n = self.groups.len().max(1);
        if self.editor_group_ratios.len() != n {
            self.editor_group_ratios = vec![1.0 / n as f32; n];
        }
    }

    /// Closes a specific tab in `group_idx`, collapsing empty split groups automatically.
    pub fn close_tab(&mut self, group_idx: usize, tab_idx: usize) {
        if let Some(group) = self.groups.get_mut(group_idx) {
            if tab_idx < group.tabs.len() {
                let removed = group.tabs.remove(tab_idx);
                if let Some(path) = removed.rel_path() {
                    if !path.starts_with("Untitled-") {
                        self.closed_tabs_history.push(path.to_string());
                        if self.closed_tabs_history.len() > 20 {
                            self.closed_tabs_history.remove(0);
                        }
                    }
                }
                if group.active_tab >= group.tabs.len() && !group.tabs.is_empty() {
                    group.active_tab = group.tabs.len() - 1;
                }
            }
        }
        if self.groups.len() > 1 && self.groups[group_idx].tabs.is_empty() {
            self.groups.remove(group_idx);
            if self.groups.len() == 1 {
                self.split_mode = EditorSplitMode::Single;
            }
            self.active_group = self.active_group.min(self.groups.len().saturating_sub(1));
        } else if self.groups.len() == 1 && self.groups[0].tabs.is_empty() {
            self.groups[0].tabs.push(EditorTab {
                id: "welcome".to_string(),
                title: "Welcome".to_string(),
                icon_path: None,
                content: TabContent::Welcome,
            });
            self.groups[0].active_tab = 0;
        }
        self.sync_group_ratios();
        self.sync_active_editor_context();
    }
}

fn decode_file_uri_path(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(b) = u8::from_str_radix(hex, 16) {
                    out.push(b as char);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}
