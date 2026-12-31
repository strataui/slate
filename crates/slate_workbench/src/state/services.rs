//! Plugin lifecycle, diagnostics feeds, output/notifications, workspace I/O, and preferences.

use std::sync::Arc;

use strata_editor::CodeEditorHandle;
use slate_plugin_api::{
    NotificationLevel, NotificationToast, ProblemEntry, ProblemSeverity, StudioPlugin,
};

use crate::commands::CommandDescriptor;
use crate::menus::MenuEvalContext;
use crate::workspace_fs::WorkspaceFs;

use super::{TabContent, WorkbenchState};

impl WorkbenchState {
    /// Registers an internal or dynamic plugin, mounting its Activity Bar containers,
    /// sidebar views, commands, and keybindings cleanly.
    pub fn register_plugin(&mut self, plugin: Arc<dyn StudioPlugin>) {
        let manifest = plugin.manifest();
        let plugin_id = manifest.id.clone();

        for container in &manifest.contributes.activity_containers {
            self.activity_containers.retain(|c| c.id != container.id);
            self.activity_containers.push(container.clone());
        }
        self.activity_containers.sort_by_key(|c| c.order);

        for view in &manifest.contributes.views {
            self.views.retain(|v| v.id != view.id);
            if view.default_collapsed {
                self.collapsed_views.insert(view.id.clone());
            }
            self.views.push(view.clone());
        }
        self.views.sort_by_key(|v| v.order);

        for cmd in &manifest.contributes.commands {
            let mut desc = CommandDescriptor::new(&cmd.id, &cmd.title).with_source(&plugin_id);
            if let Some(cat) = &cmd.category {
                desc = desc.with_category(cat);
            }
            if let Some(ic) = &cmd.icon {
                desc = desc.with_icon(ic);
            }
            if let Some(w) = &cmd.when {
                desc = desc.with_when(w);
            }
            let p_clone = Arc::clone(&plugin);
            let cmd_id = cmd.id.clone();
            self.commands.register(
                desc,
                Arc::new(move |args| p_clone.execute_command(&cmd_id, args)),
            );
        }

        for kb in &manifest.contributes.keybindings {
            self.keybindings.register_rule(
                crate::keybindings::KeybindingRule::new(
                    &kb.key,
                    &kb.command,
                    kb.when.as_deref(),
                    crate::keybindings::KeybindingLayer::Plugin,
                    &plugin_id,
                ),
            );
        }

        if let Err(err) = plugin.on_activate() {
            self.log_output("Plugin Host", &format!("[ERR] {plugin_id}: {err}"));
        } else {
            self.log_output(
                "Plugin Host",
                &format!("Activated plugin {} v{}", manifest.id, manifest.version),
            );
        }

        self.plugins.insert(plugin_id, plugin);
        self.refresh_plugin_feeds();
    }

    /// Unregisters a plugin and cleans up every contributed container, view, command, and keybinding.
    pub fn unregister_plugin(&mut self, plugin_id: &str) {
        if let Some(plugin) = self.plugins.remove(plugin_id) {
            plugin.on_deactivate();
            let manifest = plugin.manifest();
            for c in &manifest.contributes.activity_containers {
                self.activity_containers.retain(|x| x.id != c.id);
            }
            for v in &manifest.contributes.views {
                self.views.retain(|x| x.id != v.id);
            }
            self.commands.unregister_by_source(plugin_id);
            self.keybindings.unregister_by_source(plugin_id);
            self.settings.unregister_schemas_by_source(plugin_id);
            self.log_output("Plugin Host", &format!("Unloaded plugin {plugin_id}"));
            self.refresh_plugin_feeds();
        }
    }

    /// Pulls live problems & status bar items from all active plugins.
    pub fn refresh_plugin_feeds(&mut self) {
        let mut items = Vec::new();
        let mut probs = Vec::new();
        for plugin in self.plugins.values() {
            items.extend(plugin.status_bar_items());
            probs.extend(plugin.problems());
        }
        // Also collect syntax/LSP diagnostics from currently open code editor tabs.
        let plugin_probs = std::mem::take(&mut probs);
        for g in &self.groups {
            for tab in &g.tabs {
                if let TabContent::Code {
                    rel_path, handle, ..
                } = &tab.content
                {
                    handle.with_editor(|ed| {
                        for d in ed.diagnostics().iter() {
                            probs.push(ProblemEntry {
                                file_path: rel_path.clone(),
                                line: d.start.line,
                                col: d.start.col,
                                severity: match d.severity {
                                    strata_editor::DiagnosticSeverity::Error => {
                                        ProblemSeverity::Error
                                    }
                                    strata_editor::DiagnosticSeverity::Warning => {
                                        ProblemSeverity::Warning
                                    }
                                    strata_editor::DiagnosticSeverity::Info => {
                                        ProblemSeverity::Info
                                    }
                                    strata_editor::DiagnosticSeverity::Hint => {
                                        ProblemSeverity::Hint
                                    }
                                },
                                message: d.message.clone(),
                                source: d.source.clone().unwrap_or_else(|| "syntax".to_string()),
                                code: None,
                            });
                        }
                    });
                }
            }
        }
        // Merge plugin-reported problems, skipping ones an open editor tab already reports.
        let mut merged = probs;
        for pp in plugin_probs {
            let dup = merged.iter().any(|t| {
                t.line == pp.line
                    && t.col == pp.col
                    && t.message == pp.message
                    && (pp.file_path.ends_with(&t.file_path) || t.file_path.ends_with(&pp.file_path))
            });
            if !dup {
                merged.push(pp);
            }
        }
        self.status_items = items;
        self.problems = merged;
    }

    /// Appends a timestamped log line to an Output channel.
    pub fn log_output(&mut self, channel: &str, message: &str) {
        let lines = self
            .output_channels
            .entry(channel.to_string())
            .or_default();
        lines.push(message.to_string());
        if lines.len() > 500 {
            lines.drain(..100);
        }
    }

    /// Pushes a user-visible notification toast into the bell drawer.
    pub fn notify(&mut self, level: NotificationLevel, title: impl Into<String>, detail: Option<String>, source: &str) {
        let id = self.next_notification_id;
        self.next_notification_id += 1;
        let title_s = title.into();
        self.status_message = Some(title_s.clone());
        self.notifications.insert(
            0,
            NotificationToast {
                id,
                level,
                title: title_s,
                detail,
                source: source.to_string(),
            },
        );
        if self.notifications.len() > 30 {
            self.notifications.truncate(30);
        }
    }

    /// Scans the active workspace (bounded depth/count) to populate `Ctrl+P` Quick Open.
    pub fn refresh_quick_open_index(&mut self) {
        let mut files = Vec::new();
        self.collect_files_recursive("", 0, &mut files);
        self.quick_open_files = files;
    }

    fn collect_files_recursive(&self, rel_dir: &str, depth: usize, out: &mut Vec<String>) {
        if depth > 5 || out.len() >= 400 {
            return;
        }
        let Ok(entries) = self.workspace_fs.list_dir(rel_dir) else {
            return;
        };
        for entry in entries {
            if matches!(
                entry.name.as_str(),
                ".git" | "target" | "node_modules" | ".venv" | "dist"
            ) {
                continue;
            }
            if entry.kind == crate::workspace_fs::FsEntryKind::Directory {
                self.collect_files_recursive(&entry.rel_path, depth + 1, out);
            } else {
                out.push(entry.rel_path);
                if out.len() >= 400 {
                    break;
                }
            }
        }
    }

    /// Swaps the active `WorkspaceFs` (e.g. when attaching to or detaching from a Docker container).
    pub fn set_workspace_fs(&mut self, fs: Arc<dyn WorkspaceFs>, remote_label: Option<String>) {
        let label = fs.display_label();
        self.workspace_fs = fs;
        self.remote_authority_label = remote_label.clone();
        self.window_title = match &remote_label {
            Some(rem) => format!("{label} [{rem}] — Slate"),
            None => format!("{label} — Slate"),
        };
        if let Some(rem) = &remote_label {
            self.context_keys.set_string("remoteName", rem.clone());
        } else {
            self.context_keys.remove("remoteName");
        }
        self.refresh_quick_open_index();
        self.log_output(
            "Slate",
            &format!("Switched workspace backend to {}", self.workspace_fs.root_path()),
        );
    }

    /// Synchronizes editor-level preferences (auto-closing pairs, whitespace, control chars,
    /// column selection, multi-cursor modifier, tab size, insert spaces) onto a `CodeEditorHandle`.
    pub fn sync_editor_preferences(&self, handle: &CodeEditorHandle) {
        let ws = match self
            .settings
            .get_string("editor.renderWhitespace", None, "selection")
            .as_str()
        {
            "none" => strata_editor::RenderWhitespace::None,
            "boundary" => strata_editor::RenderWhitespace::Boundary,
            "trailing" => strata_editor::RenderWhitespace::Trailing,
            "all" => strata_editor::RenderWhitespace::All,
            _ => strata_editor::RenderWhitespace::Selection,
        };
        let render_ctrl = self
            .settings
            .get_bool("editor.renderControlCharacters", None, false);
        let tab_size = self.settings.get_i64("editor.tabSize", None, 4).clamp(1, 16) as usize;
        let insert_spaces = self.settings.get_bool("editor.insertSpaces", None, true);
        let auto_close = self
            .settings
            .get_string("editor.autoClosingBrackets", None, "languageDefined")
            != "never";
        let col_sel = self.column_selection_mode;
        let mc_mod = if self.multi_cursor_ctrl_click {
            strata_editor::MultiCursorModifier::CtrlCmd
        } else {
            strata_editor::MultiCursorModifier::Alt
        };

        handle.with_editor_mut(|ed| {
            ed.set_auto_closing_pairs(auto_close);
            ed.set_render_whitespace(ws);
            ed.set_render_control_chars(render_ctrl);
            ed.set_tab_size(tab_size);
            ed.set_insert_spaces(insert_spaces);
            ed.set_column_selection_mode(col_sel);
            ed.set_multi_cursor_modifier(mc_mod);
        });
    }

    /// Re-applies current editor preferences across all open code tabs.
    pub fn sync_all_editors_preferences(&self) {
        for g in &self.groups {
            for t in &g.tabs {
                match &t.content {
                    TabContent::Code { handle, .. } | TabContent::Playground { handle } => {
                        self.sync_editor_preferences(handle);
                    }
                    _ => {}
                }
            }
        }
    }

    /// Saves all dirty code tabs silently when `auto_save` is enabled. Returns `true` if any file was saved.
    pub fn auto_save_dirty_buffers(&mut self) -> bool {
        if !self.auto_save {
            return false;
        }
        let mut saved_any = false;
        for g_idx in 0..self.groups.len() {
            for t_idx in 0..self.groups[g_idx].tabs.len() {
                if let TabContent::Code {
                    rel_path,
                    handle,
                    saved_revision,
                    ..
                } = &mut self.groups[g_idx].tabs[t_idx].content
                {
                    if rel_path.starts_with("Untitled-") {
                        continue;
                    }
                    let rev = handle.with_editor(|ed| ed.edit_revision());
                    if rev != *saved_revision {
                        let text = handle.text();
                        if self.workspace_fs.write_file(rel_path, &text).is_ok() {
                            *saved_revision = rev;
                            saved_any = true;
                        }
                    }
                }
            }
        }
        saved_any
    }

    /// Reads text from the native system clipboard (with in-memory fallback).
    pub fn clipboard_read(&self) -> String {
        #[cfg(target_os = "linux")]
        if let Some(txt) = strata_platform::gtk_get_clipboard_text() {
            return txt;
        }
        self.clipboard_fallback.clone()
    }

    /// Writes text to the native system clipboard (and updates in-memory fallback).
    pub fn clipboard_write(&mut self, text: &str) {
        self.clipboard_fallback = text.to_string();
        #[cfg(target_os = "linux")]
        strata_platform::gtk_set_clipboard_text(text);
    }

    /// Builds a live [`MenuEvalContext`] snapshot for rendering dynamic checkmarks & disabled states.
    pub fn menu_eval_context(&self) -> MenuEvalContext {
        let active_ed = self.active_code_handle();
        let (has_selection, can_undo, can_redo) = active_ed
            .as_ref()
            .map(|h| {
                h.with_editor(|ed| {
                    (
                        ed.selected_char_count() > 0,
                        ed.can_undo(),
                        ed.can_redo(),
                    )
                })
            })
            .unwrap_or((false, false, false));

        let dirty_file_count = self
            .groups
            .iter()
            .flat_map(|g| g.tabs.iter())
            .filter(|t| t.is_dirty())
            .count();

        MenuEvalContext {
            has_active_editor: active_ed.is_some(),
            has_selection,
            can_undo,
            can_redo,
            dirty_file_count,
            auto_save: self.auto_save,
            column_selection: self.column_selection_mode,
            multi_cursor_ctrl_click: self.multi_cursor_ctrl_click,
            word_wrap: self.settings.get_string("editor.wordWrap", None, "off") == "on",
            minimap: self.settings.get_bool("editor.minimap.enabled", None, true),
            breadcrumbs: self.settings.get_bool("breadcrumbs.enabled", None, true),
            sticky_scroll: self
                .settings
                .get_bool("editor.stickyScroll.enabled", None, true),
            render_control_chars: self
                .settings
                .get_bool("editor.renderControlCharacters", None, false),
            render_whitespace: self
                .settings
                .get_string("editor.renderWhitespace", None, "selection"),
            menu_bar_visible: self.menu_bar_visible,
            primary_sidebar_visible: self.primary_sidebar_visible,
            primary_sidebar_right: self.primary_sidebar_right,
            secondary_sidebar_visible: self.secondary_sidebar_visible,
            status_bar_visible: self.status_bar_visible,
            panel_visible: self.bottom_panel_visible,
            activity_bar_position: self.activity_bar_position.clone(),
            panel_position: self.panel_position.clone(),
            panel_alignment: self.panel_alignment.clone(),
            tab_bar_mode: self.tab_bar_mode.clone(),
            editor_actions_position: self.editor_actions_position.clone(),
            full_screen: self.full_screen,
            zen_mode: self.zen_mode,
            centered_layout: self.centered_layout,
            is_debugging: self.is_debugging,
            can_go_back: self.nav_index > 0,
            can_go_forward: self.nav_index + 1 < self.nav_history.len(),
            has_closed_editors: !self.closed_tabs_history.is_empty(),
            group_count: self.groups.len(),
            recent_files: self.recent_files.clone(),
            recent_folders: self.recent_folders.clone(),
            workspace_name: self.workspace_fs.display_label(),
            active_profile: self.active_profile.clone(),
            profiles: self.profiles.clone(),
        }
    }

    /// Closes all transient dropdowns and context menus.
    pub fn dismiss_menus(&mut self) {
        self.open_menu = None;
        self.active_submenu_path.clear();
        self.gear_menu_open = false;
        self.context_menu = None;
        self.customize_layout_open = false;
        self.command_center_open = false;
        self.terminal_profile_menu_open = false;
    }
}
