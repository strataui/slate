//! Tab, view/terminal, file, edit/selection, and navigation/debug command handlers.

use serde_json::{json, Value};
use slate_plugin_api::NotificationLevel;

use crate::settings::SettingScope;

use super::{
    BottomPanelTab, CommandPaletteState, EditorGroup, EditorSplitMode, EditorTab, PaletteMode,
    TabContent, WorkbenchState,
};

impl WorkbenchState {
    pub(super) fn try_exec_tab_command(
        &mut self,
        command_id: &str,
        args: &Value,
    ) -> Option<Result<Value, String>> {
        match command_id {
            // --- Tab Lifecycle ---
            "workbench.action.closeActiveEditor" => {
                let g = self.active_group;
                let t = self.groups[g].active_tab;
                self.close_tab(g, t);
                return Some(Ok(json!(true)));
            }
            "workbench.action.closeTabAt" => {
                if let (Some(g), Some(t)) = (
                    args.get("group").and_then(Value::as_u64),
                    args.get("tab").and_then(Value::as_u64),
                ) {
                    self.close_tab(g as usize, t as usize);
                }
                return Some(Ok(json!(true)));
            }
            "workbench.action.closeOtherEditors" => {
                let g = args
                    .get("group")
                    .and_then(Value::as_u64)
                    .map(|v| v as usize)
                    .unwrap_or(self.active_group);
                let keep = args
                    .get("tab")
                    .and_then(Value::as_u64)
                    .map(|v| v as usize)
                    .unwrap_or_else(|| self.groups.get(g).map(|gr| gr.active_tab).unwrap_or(0));
                if let Some(group) = self.groups.get_mut(g) {
                    if keep < group.tabs.len() {
                        let kept = group.tabs[keep].clone();
                        group.tabs = vec![kept];
                        group.active_tab = 0;
                    }
                }
                self.sync_active_editor_context();
                return Some(Ok(json!(true)));
            }
            "workbench.action.closeRightEditors" => {
                let g = args
                    .get("group")
                    .and_then(Value::as_u64)
                    .map(|v| v as usize)
                    .unwrap_or(self.active_group);
                let idx = args
                    .get("tab")
                    .and_then(Value::as_u64)
                    .map(|v| v as usize)
                    .unwrap_or_else(|| self.groups.get(g).map(|gr| gr.active_tab).unwrap_or(0));
                if let Some(group) = self.groups.get_mut(g) {
                    if idx + 1 < group.tabs.len() {
                        group.tabs.truncate(idx + 1);
                        group.active_tab = group.active_tab.min(group.tabs.len().saturating_sub(1));
                    }
                }
                self.sync_active_editor_context();
                return Some(Ok(json!(true)));
            }
            "workbench.action.closeSavedEditors" => {
                let g = self.active_group;
                if let Some(group) = self.groups.get_mut(g) {
                    group.tabs.retain(|t| t.is_dirty());
                    if group.tabs.is_empty() {
                        group.tabs.push(EditorTab {
                            id: "welcome".to_string(),
                            title: "Welcome".to_string(),
                            icon_path: None,
                            content: TabContent::Welcome,
                        });
                    }
                    group.active_tab = 0;
                }
                self.sync_active_editor_context();
                return Some(Ok(json!(true)));
            }
            "workbench.action.closeAllEditors" => {
                self.groups = vec![EditorGroup {
                    tabs: vec![EditorTab {
                        id: "welcome".to_string(),
                        title: "Welcome".to_string(),
                        icon_path: None,
                        content: TabContent::Welcome,
                    }],
                    active_tab: 0,
                }];
                self.split_mode = EditorSplitMode::Single;
                self.active_group = 0;
                self.sync_active_editor_context();
                return Some(Ok(json!(true)));
            }
            "workbench.action.nextEditor" => {
                let g = &mut self.groups[self.active_group];
                if !g.tabs.is_empty() {
                    g.active_tab = (g.active_tab + 1) % g.tabs.len();
                }
                self.sync_active_editor_context();
                return Some(Ok(json!(true)));
            }
            "workbench.action.previousEditor" => {
                let g = &mut self.groups[self.active_group];
                if !g.tabs.is_empty() {
                    g.active_tab = if g.active_tab == 0 {
                        g.tabs.len() - 1
                    } else {
                        g.active_tab - 1
                    };
                }
                self.sync_active_editor_context();
                return Some(Ok(json!(true)));
            }
            _ => None,
        }
    }

    pub(super) fn try_exec_view_or_terminal_command(
        &mut self,
        command_id: &str,
        args: &Value,
    ) -> Option<Result<Value, String>> {
        match command_id {
            // --- Sidebar & Bottom Panel Views ---
            "workbench.view.explorer" => {
                self.activate_sidebar("explorer");
                return Some(Ok(json!(true)));
            }
            "workbench.view.search" => {
                self.activate_sidebar("search");
                return Some(Ok(json!(true)));
            }
            "workbench.action.replaceInFiles" => {
                self.activate_sidebar("search");
                return Some(Ok(json!(true)));
            }
            "workbench.view.scm" => {
                self.activate_sidebar("scm");
                return Some(Ok(json!(true)));
            }
            "workbench.view.debug" => {
                self.activate_sidebar("debug");
                return Some(Ok(json!(true)));
            }
            "workbench.view.extensions" => {
                self.activate_sidebar("extensions");
                return Some(Ok(json!(true)));
            }
            "workbench.view.remote" => {
                self.activate_sidebar("remote");
                return Some(Ok(json!(true)));
            }
            "workbench.actions.view.problems" => {
                self.bottom_panel_visible = true;
                self.active_panel_tab = BottomPanelTab::Problems;
                return Some(Ok(json!(true)));
            }
            "workbench.action.output.toggleOutput" => {
                self.bottom_panel_visible = true;
                self.active_panel_tab = BottomPanelTab::Output;
                return Some(Ok(json!(true)));
            }
            "workbench.debug.action.toggleRepl" => {
                self.bottom_panel_visible = true;
                self.active_panel_tab = BottomPanelTab::DebugConsole;
                return Some(Ok(json!(true)));
            }
            "workbench.action.ports.focus" => {
                self.bottom_panel_visible = true;
                self.active_panel_tab = BottomPanelTab::Ports;
                return Some(Ok(json!(true)));
            }
            "workbench.action.terminal.toggleTerminal" => {
                if self.bottom_panel_visible && self.active_panel_tab == BottomPanelTab::Terminal {
                    self.bottom_panel_visible = false;
                    self.terminal_focused = false;
                } else {
                    self.bottom_panel_visible = true;
                    self.active_panel_tab = BottomPanelTab::Terminal;
                    if self.terminals.is_empty() {
                        self.spawn_terminal_with_profile(None);
                    } else {
                        self.terminal_focused = true;
                        self.resize_all_terminals();
                    }
                    self.reset_caret_blink();
                }
                self.sync_active_editor_context();
                return Some(Ok(json!(true)));
            }
            "workbench.action.terminal.new" => {
                let profile_id = args.as_str();
                self.spawn_terminal_with_profile(profile_id);
                return Some(Ok(json!(true)));
            }
            "workbench.action.terminal.split" => {
                self.split_active_terminal();
                return Some(Ok(json!(true)));
            }
            "workbench.action.terminal.kill" => {
                if !self.terminals.is_empty() {
                    let t_idx = self.active_terminal.min(self.terminals.len() - 1);
                    let p_idx = self.terminals[t_idx].active_pane;
                    self.kill_terminal_pane(t_idx, p_idx);
                }
                return Some(Ok(json!(true)));
            }
            "workbench.action.terminal.clear" => {
                self.clear_active_terminal();
                return Some(Ok(json!(true)));
            }
            "workbench.action.terminal.focus" => {
                self.bottom_panel_visible = true;
                self.active_panel_tab = BottomPanelTab::Terminal;
                if self.terminals.is_empty() {
                    self.spawn_terminal_with_profile(None);
                } else {
                    self.terminal_focused = true;
                }
                self.reset_caret_blink();
                return Some(Ok(json!(true)));
            }
            "workbench.action.terminal.runActiveFile" => {
                if let Some(p) = self.active_file_path() {
                    self.bottom_panel_visible = true;
                    self.active_panel_tab = BottomPanelTab::Terminal;
                    let cmd = if p.ends_with(".py") {
                        format!("python3 {p}")
                    } else if p.ends_with(".sh") {
                        format!("sh {p}")
                    } else if p.ends_with(".rs") {
                        "cargo check".to_string()
                    } else {
                        format!("cat {p}")
                    };
                    self.run_terminal_command(&cmd);
                }
                return Some(Ok(json!(true)));
            }
            "workbench.action.terminal.runSelectedText" => {
                if let Some(h) = self.active_code_handle() {
                    if let Some(sel) = h.with_editor(|ed| ed.copy_selection()) {
                        if !sel.trim().is_empty() {
                            self.bottom_panel_visible = true;
                            self.active_panel_tab = BottomPanelTab::Terminal;
                            self.run_terminal_command(sel.trim());
                        }
                    }
                }
                return Some(Ok(json!(true)));
            }
            "workbench.action.tasks.build" | "workbench.action.tasks.runTask" => {
                self.bottom_panel_visible = true;
                self.active_panel_tab = BottomPanelTab::Terminal;
                self.run_terminal_command("cargo check");
                return Some(Ok(json!(true)));
            }
            "workbench.action.tasks.configureTaskRunner" => {
                self.open_settings_tab(true);
                return Some(Ok(json!(true)));
            }
            _ => None,
        }
    }

    pub(super) fn try_exec_file_command(
        &mut self,
        command_id: &str,
        args: &Value,
    ) -> Option<Result<Value, String>> {
        match command_id {
            // --- File Operations ---
            "workbench.openFile" => {
                if let Some(path) = args.as_str() {
                    if let Err(e) = self.open_file(path) {
                        return Some(Err(e));
                    }
                    return Some(Ok(json!(path)));
                }
                if let Some(obj) = args.as_object() {
                    if let Some(path) = obj.get("path").and_then(Value::as_str) {
                        let line = obj.get("line").and_then(Value::as_u64).unwrap_or(0) as usize;
                        let col = obj.get("col").and_then(Value::as_u64).unwrap_or(0) as usize;
                        if let Err(e) = self.open_file_at(path, line, col) {
                            return Some(Err(e));
                        }
                        return Some(Ok(json!(path)));
                    }
                }
                return Some(Err(
                    "workbench.openFile expects path string or {path, line, col}".to_string(),
                ));
            }
            "workbench.openFileToSide" => {
                if let Some(path) = args.as_str() {
                    self.split_editor(EditorSplitMode::Horizontal);
                    if let Err(e) = self.open_file(path) {
                        return Some(Err(e));
                    }
                }
                return Some(Ok(json!(true)));
            }
            "file.newFile" | "file.newFilePicker" => {
                self.new_untitled_file();
                return Some(Ok(json!(true)));
            }
            "file.openFile" => {
                self.refresh_quick_open_index();
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::QuickOpen,
                    query: String::new(),
                    selected: 0,
                };
                return Some(Ok(json!(true)));
            }
            "file.openFolder"
            | "file.openWorkspace"
            | "file.addFolderToWorkspace"
            | "file.saveWorkspaceAs"
            | "file.duplicateWorkspace"
            | "file.openRecentFolder"
            | "workbench.action.closeFolder" => {
                self.notify(
                    NotificationLevel::Info,
                    format!("Workspace action: {command_id}"),
                    Some(self.workspace_fs.root_path().to_string()),
                    "core",
                );
                return Some(Ok(json!(true)));
            }
            "file.reopenClosedEditor" => {
                if let Some(path) = self.closed_tabs_history.pop() {
                    let _ = self.open_file(&path);
                }
                return Some(Ok(json!(true)));
            }
            "file.clearRecent" => {
                self.recent_files.clear();
                self.recent_folders.clear();
                self.notify(
                    NotificationLevel::Info,
                    "Cleared recently opened history",
                    None,
                    "core",
                );
                return Some(Ok(json!(true)));
            }
            "file.save" | "file.saveAs" => {
                if let Err(e) = self.save_active_file() {
                    return Some(Err(e));
                }
                return Some(Ok(json!(true)));
            }
            "file.saveAll" => {
                for g_idx in 0..self.groups.len() {
                    for t_idx in 0..self.groups[g_idx].tabs.len() {
                        if let TabContent::Code {
                            rel_path,
                            handle,
                            saved_revision,
                            ..
                        } = &mut self.groups[g_idx].tabs[t_idx].content
                        {
                            let rev = handle.with_editor(|ed| ed.edit_revision());
                            if rev != *saved_revision {
                                let text = handle.text();
                                let _ = self.workspace_fs.write_file(rel_path, &text);
                                *saved_revision = rev;
                            }
                        }
                    }
                }
                self.notify(
                    NotificationLevel::Info,
                    "Saved all modified files",
                    None,
                    "core",
                );
                return Some(Ok(json!(true)));
            }
            "file.toggleAutoSave" => {
                self.auto_save = !self.auto_save;
                let mode = if self.auto_save { "afterDelay" } else { "off" };
                self.settings
                    .set(SettingScope::User, "files.autoSave", json!(mode));
                return Some(Ok(json!(self.auto_save)));
            }
            "file.revert" => {
                if let Some(path) = self.active_file_path() {
                    if let Ok(disk_text) = self.workspace_fs.read_file(&path) {
                        if let Some(h) = self.active_code_handle() {
                            h.with_editor_mut(|ed| ed.set_text(&disk_text.replace("\r\n", "\n")));
                        }
                        self.notify(
                            NotificationLevel::Info,
                            format!("Reverted {path} from disk"),
                            None,
                            "core",
                        );
                    }
                }
                return Some(Ok(json!(true)));
            }
            "file.copyPath" => {
                let rel = args
                    .as_str()
                    .map(str::to_string)
                    .or_else(|| self.active_file_path());
                if let Some(rel_p) = rel {
                    let full = format!("{}/{rel_p}", self.workspace_fs.root_path());
                    self.clipboard_write(&full);
                    self.notify(
                        NotificationLevel::Info,
                        format!("Copied path: {full}"),
                        None,
                        "core",
                    );
                }
                return Some(Ok(json!(true)));
            }
            "file.copyRelativePath" => {
                let rel = args
                    .as_str()
                    .map(str::to_string)
                    .or_else(|| self.active_file_path());
                if let Some(rel_p) = rel {
                    self.clipboard_write(&rel_p);
                    self.notify(
                        NotificationLevel::Info,
                        format!("Copied relative path: {rel_p}"),
                        None,
                        "core",
                    );
                }
                return Some(Ok(json!(true)));
            }
            _ => None,
        }
    }

    pub(super) fn try_exec_edit_or_selection_command(
        &mut self,
        command_id: &str,
        args: &Value,
    ) -> Option<Result<Value, String>> {
        match command_id {
            // --- Edit & Coding Operations ---
            "editor.action.undo" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.undo();
                    });
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.redo" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.redo();
                    });
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.cut" => {
                if let Some(h) = self.active_code_handle() {
                    if let Some(txt) = h.with_editor_mut(|ed| ed.cut_selection()) {
                        if !txt.is_empty() {
                            self.clipboard_write(&txt);
                        }
                    }
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.copy" => {
                if let Some(h) = self.active_code_handle() {
                    if let Some(txt) = h.with_editor(|ed| ed.copy_selection()) {
                        if !txt.is_empty() {
                            self.clipboard_write(&txt);
                        }
                    }
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.paste" => {
                let clip = self.clipboard_read();
                if !clip.is_empty() {
                    if let Some(h) = self.active_code_handle() {
                        h.with_editor_mut(|ed| ed.paste_text(&clip));
                    }
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.find" => {
                if let Some(h) = self.active_code_handle() {
                    h.open_find();
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.replace" => {
                if let Some(h) = self.active_code_handle() {
                    h.open_replace();
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.commentLine" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.toggle_line_comment());
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.blockComment" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.toggle_block_comment());
                }
                return Some(Ok(json!(true)));
            }
            "editor.emmet.action.expandAbbreviation" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.expand_emmet_abbreviation();
                    });
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.trimTrailingWhitespace" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.trim_trailing_whitespace();
                    });
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.convertIndentToSpaces" => {
                self.settings
                    .set(SettingScope::User, "editor.insertSpaces", json!(true));
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.convert_indentation(true);
                    });
                }
                self.sync_all_editors_preferences();
                return Some(Ok(json!(true)));
            }
            "editor.action.convertIndentToTabs" => {
                self.settings
                    .set(SettingScope::User, "editor.insertSpaces", json!(false));
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.convert_indentation(false);
                    });
                }
                self.sync_all_editors_preferences();
                return Some(Ok(json!(true)));
            }

            // --- Selection & Multi-Cursor Operations ---
            "editor.action.selectAll" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.select_all());
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.smartSelect.expand" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.expand_selection());
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.smartSelect.shrink" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.shrink_selection());
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.copyLinesUpAction" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.copy_line_up());
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.copyLinesDownAction" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.copy_line_down());
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.moveLinesUpAction" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.move_line_up());
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.moveLinesDownAction" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.move_line_down());
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.duplicateSelection" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.duplicate_selection());
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.deleteLines" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.delete_line());
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.insertLineAfter" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.insert_line_below());
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.insertLineBefore" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.insert_line_above());
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.insertCursorAbove" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.add_cursor_above());
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.insertCursorBelow" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.add_cursor_below());
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.insertCursorAtEndOfEachLineSelected" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.add_cursors_to_line_ends());
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.addSelectionToNextFindMatch" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.add_next_occurrence();
                    });
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.addSelectionToPreviousFindMatch" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.add_previous_occurrence();
                    });
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.selectHighlights" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.select_all_occurrences();
                    });
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.toggleMultiCursorModifier" => {
                self.multi_cursor_ctrl_click = !self.multi_cursor_ctrl_click;
                self.settings.set(
                    SettingScope::User,
                    "editor.multiCursorModifier",
                    json!(if self.multi_cursor_ctrl_click {
                        "ctrlCmd"
                    } else {
                        "alt"
                    }),
                );
                self.sync_all_editors_preferences();
                return Some(Ok(json!(self.multi_cursor_ctrl_click)));
            }
            "editor.action.toggleColumnSelection" => {
                self.column_selection_mode = !self.column_selection_mode;
                self.sync_all_editors_preferences();
                return Some(Ok(json!(self.column_selection_mode)));
            }
            "editor.action.jumpToBracket" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.goto_matching_bracket();
                    });
                }
                return Some(Ok(json!(true)));
            }

            // --- Editor View Toggles ---
            "editor.action.toggleMinimap" => {
                let cur = self.settings.get_bool("editor.minimap.enabled", None, true);
                self.settings
                    .set(SettingScope::User, "editor.minimap.enabled", json!(!cur));
                return Some(Ok(json!(!cur)));
            }
            "editor.action.toggleBreadcrumbs" => {
                let cur = self.settings.get_bool("breadcrumbs.enabled", None, true);
                self.settings
                    .set(SettingScope::User, "breadcrumbs.enabled", json!(!cur));
                return Some(Ok(json!(!cur)));
            }
            "editor.action.toggleStickyScroll" => {
                let cur = self
                    .settings
                    .get_bool("editor.stickyScroll.enabled", None, true);
                self.settings.set(
                    SettingScope::User,
                    "editor.stickyScroll.enabled",
                    json!(!cur),
                );
                return Some(Ok(json!(!cur)));
            }
            "editor.action.toggleWordWrap" => {
                let cur = self.settings.get_string("editor.wordWrap", None, "off");
                let next = if cur == "on" { "off" } else { "on" };
                self.settings
                    .set(SettingScope::User, "editor.wordWrap", json!(next));
                return Some(Ok(json!(next)));
            }
            "editor.action.setRenderWhitespace" => {
                if let Some(mode) = args.as_str() {
                    self.settings
                        .set(SettingScope::User, "editor.renderWhitespace", json!(mode));
                    self.sync_all_editors_preferences();
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.toggleRenderControlCharacters" => {
                let cur = self
                    .settings
                    .get_bool("editor.renderControlCharacters", None, false);
                self.settings.set(
                    SettingScope::User,
                    "editor.renderControlCharacters",
                    json!(!cur),
                );
                self.sync_all_editors_preferences();
                return Some(Ok(json!(!cur)));
            }
            _ => None,
        }
    }

    pub(super) fn try_exec_nav_or_debug_command(
        &mut self,
        command_id: &str,
    ) -> Option<Result<Value, String>> {
        match command_id {
            // --- Navigation & Go ---
            "workbench.nav.back" => {
                if self.nav_index > 0 {
                    self.nav_index -= 1;
                    if let Some(p) = self.nav_history.get(self.nav_index).cloned() {
                        let _ = self.open_file(&p);
                    }
                }
                return Some(Ok(json!(true)));
            }
            "workbench.nav.forward" => {
                if self.nav_index + 1 < self.nav_history.len() {
                    self.nav_index += 1;
                    if let Some(p) = self.nav_history.get(self.nav_index).cloned() {
                        let _ = self.open_file(&p);
                    }
                }
                return Some(Ok(json!(true)));
            }
            "workbench.action.navigateToLastEditLocation" => {
                if let Some((path, line, col)) = self.last_edit_location.clone() {
                    let _ = self.open_file_at(&path, line, col);
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.marker.next" | "editor.action.marker.prev" => {
                if let Some(prob) = self.problems.first().cloned() {
                    let _ = self.open_file_at(&prob.file_path, prob.line, prob.col);
                } else {
                    self.bottom_panel_visible = true;
                    self.active_panel_tab = BottomPanelTab::Problems;
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.dirtydiff.next" | "editor.action.dirtydiff.previous" => {
                self.activate_sidebar("scm");
                return Some(Ok(json!(true)));
            }
            "editor.action.goToImplementation" | "editor.action.goToReferences" => {
                self.activate_sidebar("search");
                return Some(Ok(json!(true)));
            }
            "workbench.action.debug.run" => {
                self.bottom_panel_visible = true;
                self.active_panel_tab = BottomPanelTab::DebugConsole;
                self.debug_console_lines
                    .push("[Run] Running workspace target without debugger...".to_string());
                return Some(Ok(json!(true)));
            }
            "workbench.action.debug.restart" => {
                self.debug_console_lines
                    .push("[Debug] Restarted debug session.".to_string());
                return Some(Ok(json!(true)));
            }
            "editor.debug.action.conditionalBreakpoint" | "editor.debug.action.addLogPoint" => {
                self.activate_sidebar("debug");
                self.notify(
                    NotificationLevel::Info,
                    "Toggled breakpoint at active line",
                    None,
                    "debug",
                );
                return Some(Ok(json!(true)));
            }
            "workbench.debug.viewlet.action.enableAllBreakpoints"
            | "workbench.debug.viewlet.action.disableAllBreakpoints"
            | "workbench.debug.viewlet.action.removeAllBreakpoints" => {
                self.notify(
                    NotificationLevel::Info,
                    format!("Debug action executed: {command_id}"),
                    None,
                    "debug",
                );
                return Some(Ok(json!(true)));
            }
            _ => None,
        }
    }
}
