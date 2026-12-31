//! Central command dispatcher and window, palette, preferences, help, and layout commands.

use serde_json::{json, Value};
use slate_icons::FileIconTheme;
use slate_plugin_api::NotificationLevel;

use crate::settings::SettingScope;

use super::{
    CommandPaletteState, EditorGroup, EditorSplitMode, EditorTab, FloatingModalKind, PaletteMode,
    TabContent, WorkbenchState,
};

impl WorkbenchState {
    /// Central command dispatcher for EVERY menu item, button, Command Palette action,
    /// keybinding shortcut, context menu item, and plugin callback in Slate!
    pub fn execute_command(&mut self, command_id: &str, args: Value) -> Result<Value, String> {
        self.dismiss_menus();

        // 1. Check registered workbench-level action hooks (from internal plugins needing WorkbenchState).
        let hooks = self.action_hooks.clone();
        for hook in hooks {
            if let Some(res) = hook(self, command_id, args.clone()) {
                self.sync_active_editor_context();
                self.refresh_plugin_feeds();
                return res;
            }
        }

        // 2. Built-in workbench & editor commands.
        if let Some(res) = self.try_exec_window_command(command_id) {
            return res;
        }
        if let Some(res) = self.try_exec_palette_command(command_id, &args) {
            return res;
        }
        if let Some(res) = self.try_exec_preferences_or_help_command(command_id, &args) {
            return res;
        }
        if let Some(res) = self.try_exec_layout_command(command_id, &args) {
            return res;
        }
        if let Some(res) = self.try_exec_tab_command(command_id, &args) {
            return res;
        }
        if let Some(res) = self.try_exec_view_or_terminal_command(command_id, &args) {
            return res;
        }
        if let Some(res) = self.try_exec_file_command(command_id, &args) {
            return res;
        }
        if let Some(res) = self.try_exec_edit_or_selection_command(command_id, &args) {
            return res;
        }
        if let Some(res) = self.try_exec_nav_or_debug_command(command_id) {
            return res;
        }

        // 3. Delegate to CommandService (registered by plugins / dynamic WASM modules).
        let res = self.commands.execute(command_id, args, &self.context_keys);
        self.refresh_plugin_feeds();
        res
    }

    fn try_exec_window_command(
        &mut self,
        command_id: &str,
    ) -> Option<Result<Value, String>> {
        match command_id {
            // --- CSD Native Window Controls & Zoom ---
            "window.minimize" => {
                #[cfg(target_os = "linux")]
                strata_platform::gtk_minimize();
                return Some(Ok(json!(true)));
            }
            "window.toggleMaximize" => {
                #[cfg(target_os = "linux")]
                {
                    let new_max = strata_platform::gtk_toggle_maximize();
                    self.window_maximized = new_max;
                }
                #[cfg(not(target_os = "linux"))]
                {
                    self.window_maximized = !self.window_maximized;
                }
                return Some(Ok(json!(self.window_maximized)));
            }
            "window.close" | "workbench.action.quit" => {
                #[cfg(target_os = "linux")]
                strata_platform::gtk_close();
                return Some(Ok(json!(true)));
            }
            "window.newWindow" => {
                self.notify(
                    NotificationLevel::Info,
                    "Opened new Slate workspace window request",
                    None,
                    "core",
                );
                return Some(Ok(json!(true)));
            }
            "window.zoomIn" => {
                self.zoom_level = (self.zoom_level + 1).min(5);
                let cur = self.settings.get_f64("editor.fontSize", None, 13.0);
                self.settings.set(
                    SettingScope::User,
                    "editor.fontSize",
                    json!((cur + 1.0).min(28.0)),
                );
                return Some(Ok(json!(self.zoom_level)));
            }
            "window.zoomOut" => {
                self.zoom_level = (self.zoom_level - 1).max(-4);
                let cur = self.settings.get_f64("editor.fontSize", None, 13.0);
                self.settings.set(
                    SettingScope::User,
                    "editor.fontSize",
                    json!((cur - 1.0).max(9.0)),
                );
                return Some(Ok(json!(self.zoom_level)));
            }
            "window.resetZoom" => {
                self.zoom_level = 0;
                self.settings
                    .set(SettingScope::User, "editor.fontSize", json!(13.0));
                return Some(Ok(json!(0)));
            }
            _ => None,
        }
    }

    fn try_exec_palette_command(
        &mut self,
        command_id: &str,
        args: &Value,
    ) -> Option<Result<Value, String>> {
        match command_id {
            // --- Command Palette & Pickers ---
            "workbench.action.showCommands" | "workbench.action.openView" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::Commands,
                    query: String::new(),
                    selected: 0,
                };
                return Some(Ok(json!(true)));
            }
            "workbench.action.quickOpen" | "workbench.action.openRecent" => {
                self.refresh_quick_open_index();
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::QuickOpen,
                    query: String::new(),
                    selected: 0,
                };
                return Some(Ok(json!(true)));
            }
            "workbench.action.gotoLine" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::GoToLine,
                    query: String::new(),
                    selected: 0,
                };
                return Some(Ok(json!(true)));
            }
            "workbench.action.gotoSymbol" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::GoToSymbol,
                    query: String::new(),
                    selected: 0,
                };
                return Some(Ok(json!(true)));
            }
            "workbench.action.gotoSymbolWorkspace" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::GoToSymbolWorkspace,
                    query: String::new(),
                    selected: 0,
                };
                return Some(Ok(json!(true)));
            }
            "workbench.action.selectTheme" => {
                if let Some(theme_name) = args.as_str() {
                    self.select_theme(theme_name);
                } else {
                    self.palette = CommandPaletteState {
                        open: true,
                        mode: PaletteMode::ThemePicker,
                        query: String::new(),
                        selected: 0,
                    };
                }
                return Some(Ok(json!(true)));
            }
            "workbench.action.selectIconTheme" => {
                if let Some(id) = args.as_str() {
                    self.icon_theme = FileIconTheme::from_id(id);
                    self.settings
                        .set(SettingScope::User, "workbench.iconTheme", json!(id));
                } else {
                    self.palette = CommandPaletteState {
                        open: true,
                        mode: PaletteMode::IconThemePicker,
                        query: String::new(),
                        selected: 0,
                    };
                }
                return Some(Ok(json!(true)));
            }
            "workbench.action.selectProductIconTheme" => {
                if let Some(name) = args.as_str() {
                    self.product_icon_theme = name.to_string();
                    self.settings.set(
                        SettingScope::User,
                        "workbench.productIconTheme",
                        json!(name),
                    );
                } else {
                    self.palette = CommandPaletteState {
                        open: true,
                        mode: PaletteMode::ProductIconThemePicker,
                        query: String::new(),
                        selected: 0,
                    };
                }
                return Some(Ok(json!(true)));
            }
            "workbench.action.openSnippets" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::SnippetsPicker,
                    query: String::new(),
                    selected: 0,
                };
                return Some(Ok(json!(true)));
            }
            "editor.action.selectLanguage" => {
                if let Some(lang_id) = args.as_str() {
                    self.set_active_editor_language(lang_id);
                } else {
                    self.palette = CommandPaletteState {
                        open: true,
                        mode: PaletteMode::LanguagePicker,
                        query: String::new(),
                        selected: 0,
                    };
                }
                return Some(Ok(json!(true)));
            }
            "editor.action.changeIndentation" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::IndentationPicker,
                    query: String::new(),
                    selected: 0,
                };
                return Some(Ok(json!(true)));
            }
            "editor.action.changeEncoding" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::EncodingPicker,
                    query: String::new(),
                    selected: 0,
                };
                return Some(Ok(json!(true)));
            }
            "editor.action.changeEol" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::EolPicker,
                    query: String::new(),
                    selected: 0,
                };
                return Some(Ok(json!(true)));
            }
            "git.checkoutPicker" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::BranchPicker,
                    query: String::new(),
                    selected: 0,
                };
                return Some(Ok(json!(true)));
            }
            _ => None,
        }
    }

    fn try_exec_preferences_or_help_command(
        &mut self,
        command_id: &str,
        args: &Value,
    ) -> Option<Result<Value, String>> {
        match command_id {
            // --- Preferences Modals & Docked Tabs ---
            "workbench.action.openSettings" => {
                if args.as_str() == Some("tab") {
                    self.open_settings_tab(false);
                } else {
                    self.floating_modal = Some(FloatingModalKind::Settings {
                        search: String::new(),
                        scope_workspace: false,
                        json_mode: false,
                        category_filter: None,
                        filter_menu_open: false,
                        maximized: false,
                    });
                }
                return Some(Ok(json!(true)));
            }
            "workbench.action.openSettingsJson" => {
                self.open_settings_tab(true);
                return Some(Ok(json!(true)));
            }
            "workbench.action.openKeybindings" => {
                if args.as_str() == Some("tab") {
                    self.open_keybindings_tab();
                } else {
                    self.floating_modal = Some(FloatingModalKind::Keybindings {
                        search: String::new(),
                        editing_command: None,
                        draft_chord: String::new(),
                        record_keys: false,
                        sort_by_precedence: false,
                        maximized: false,
                    });
                }
                return Some(Ok(json!(true)));
            }
            "workbench.action.openProfiles" => {
                if args.as_str() == Some("tab") {
                    self.open_profiles_tab();
                } else {
                    self.floating_modal = Some(FloatingModalKind::Profiles {
                        selected_profile: self.active_profile.clone(),
                        new_profile_name: String::new(),
                        maximized: false,
                    });
                }
                return Some(Ok(json!(true)));
            }
            "workbench.action.switchProfile" => {
                if let Some(name) = args.as_str() {
                    if !self.profiles.iter().any(|p| p == name) {
                        self.profiles.push(name.to_string());
                    }
                    self.active_profile = name.to_string();
                    self.notify(
                        NotificationLevel::Info,
                        format!("Switched to profile '{name}'"),
                        None,
                        "core",
                    );
                }
                return Some(Ok(json!(true)));
            }
            "workbench.action.settingsSync" => {
                self.settings_sync_open = !self.settings_sync_open;
                return Some(Ok(json!(self.settings_sync_open)));
            }

            // --- Help Modals & Views ---
            "workbench.action.openWelcome" => {
                let group = &mut self.groups[self.active_group];
                if let Some(pos) = group
                    .tabs
                    .iter()
                    .position(|t| matches!(t.content, TabContent::Welcome))
                {
                    group.active_tab = pos;
                } else {
                    group.tabs.push(EditorTab {
                        id: "welcome".to_string(),
                        title: "Welcome".to_string(),
                        icon_path: None,
                        content: TabContent::Welcome,
                    });
                    group.active_tab = group.tabs.len() - 1;
                }
                return Some(Ok(json!(true)));
            }
            "workbench.action.openPlayground" | "workbench.action.showInteractivePlayground" => {
                self.open_playground_tab();
                return Some(Ok(json!(true)));
            }
            "workbench.action.openProcessExplorer" => {
                self.process_explorer_open = true;
                return Some(Ok(json!(true)));
            }
            "workbench.action.showAboutDialog" => {
                self.about_modal_open = true;
                return Some(Ok(json!(true)));
            }
            "workbench.action.openReportIssue" => {
                self.report_issue_open = true;
                return Some(Ok(json!(true)));
            }
            "workbench.action.showReleaseNotes" => {
                self.notify(
                    NotificationLevel::Info,
                    "Slate v0.1.0 — TextMate 31-Language Engine, Multi-Cursor & WASM Extensions",
                    None,
                    "core",
                );
                return Some(Ok(json!(true)));
            }
            "workbench.action.checkUpdates" => {
                self.notify(
                    NotificationLevel::Info,
                    "Slate v0.1.0 is up to date.",
                    None,
                    "core",
                );
                return Some(Ok(json!(true)));
            }
            _ => None,
        }
    }

    fn try_exec_layout_command(
        &mut self,
        command_id: &str,
        args: &Value,
    ) -> Option<Result<Value, String>> {
        match command_id {
            // --- Layout, Appearance & Editor Groups ---
            "workbench.action.customizeLayout" => {
                self.customize_layout_open = !self.customize_layout_open;
                return Some(Ok(json!(self.customize_layout_open)));
            }
            "workbench.action.resetLayout" => {
                self.reset_layout();
                return Some(Ok(json!(true)));
            }
            "workbench.action.toggleFullScreen" => {
                self.full_screen = !self.full_screen;
                #[cfg(target_os = "linux")]
                {
                    let new_max = strata_platform::gtk_toggle_maximize();
                    self.window_maximized = new_max;
                }
                return Some(Ok(json!(self.full_screen)));
            }
            "workbench.action.toggleZenMode" => {
                self.zen_mode = !self.zen_mode;
                if self.zen_mode {
                    self.primary_sidebar_visible = false;
                    self.secondary_sidebar_visible = false;
                    self.bottom_panel_visible = false;
                    self.status_bar_visible = false;
                    self.centered_layout = true;
                } else {
                    self.primary_sidebar_visible = true;
                    self.status_bar_visible = true;
                    self.centered_layout = false;
                }
                self.sync_active_editor_context();
                return Some(Ok(json!(self.zen_mode)));
            }
            "workbench.action.toggleCenteredLayout" => {
                self.centered_layout = !self.centered_layout;
                return Some(Ok(json!(self.centered_layout)));
            }
            "workbench.action.toggleMenuBar" => {
                self.menu_bar_visible = !self.menu_bar_visible;
                return Some(Ok(json!(self.menu_bar_visible)));
            }
            "workbench.action.toggleStatusbarVisibility" => {
                self.status_bar_visible = !self.status_bar_visible;
                return Some(Ok(json!(self.status_bar_visible)));
            }
            "workbench.action.toggleSidebarVisibility" => {
                self.primary_sidebar_visible = !self.primary_sidebar_visible;
                self.sync_active_editor_context();
                return Some(Ok(json!(self.primary_sidebar_visible)));
            }
            "workbench.action.toggleSidebarPosition" => {
                self.primary_sidebar_right = !self.primary_sidebar_right;
                return Some(Ok(json!(self.primary_sidebar_right)));
            }
            "workbench.action.toggleAuxiliaryBar" => {
                self.secondary_sidebar_visible = !self.secondary_sidebar_visible;
                return Some(Ok(json!(self.secondary_sidebar_visible)));
            }
            "workbench.action.togglePanel" => {
                self.bottom_panel_visible = !self.bottom_panel_visible;
                self.sync_active_editor_context();
                return Some(Ok(json!(self.bottom_panel_visible)));
            }
            "workbench.action.setActivityBarPosition" => {
                if let Some(pos) = args.as_str() {
                    self.activity_bar_position = pos.to_string();
                }
                return Some(Ok(json!(self.activity_bar_position)));
            }
            "workbench.action.setPanelPosition" => {
                if let Some(pos) = args.as_str() {
                    self.panel_position = pos.to_string();
                }
                return Some(Ok(json!(self.panel_position)));
            }
            "workbench.action.setPanelAlignment" => {
                if let Some(align) = args.as_str() {
                    self.panel_alignment = align.to_string();
                }
                return Some(Ok(json!(self.panel_alignment)));
            }
            "workbench.action.setTabBarMode" => {
                if let Some(mode) = args.as_str() {
                    self.tab_bar_mode = mode.to_string();
                }
                return Some(Ok(json!(self.tab_bar_mode)));
            }
            "workbench.action.setEditorActionsPosition" => {
                if let Some(pos) = args.as_str() {
                    self.editor_actions_position = pos.to_string();
                }
                return Some(Ok(json!(self.editor_actions_position)));
            }
            "workbench.action.splitEditorRight" | "workbench.action.splitEditorLeft" => {
                self.split_editor(EditorSplitMode::Horizontal);
                return Some(Ok(json!(true)));
            }
            "workbench.action.splitEditorDown" | "workbench.action.splitEditorUp" => {
                self.split_editor(EditorSplitMode::Vertical);
                return Some(Ok(json!(true)));
            }
            "workbench.action.editorLayoutSingle" => {
                self.groups.truncate(1);
                self.split_mode = EditorSplitMode::Single;
                self.active_group = 0;
                self.sync_group_ratios();
                return Some(Ok(json!(true)));
            }
            "workbench.action.editorLayoutTwoColumns" => {
                self.split_editor(EditorSplitMode::Horizontal);
                return Some(Ok(json!(true)));
            }
            "workbench.action.editorLayoutThreeColumns" => {
                self.split_mode = EditorSplitMode::Horizontal;
                while self.groups.len() < 3 {
                    let tab = self.groups[0].active().cloned().unwrap_or(EditorTab {
                        id: format!("welcome-{}", self.groups.len() + 1),
                        title: "Welcome".to_string(),
                        icon_path: None,
                        content: TabContent::Welcome,
                    });
                    self.groups.push(EditorGroup {
                        tabs: vec![tab],
                        active_tab: 0,
                    });
                }
                self.sync_group_ratios();
                return Some(Ok(json!(true)));
            }
            "workbench.action.editorLayoutTwoRows"
            | "workbench.action.editorLayoutThreeRows"
            | "workbench.action.editorLayoutGrid2x2" => {
                self.split_editor(EditorSplitMode::Vertical);
                return Some(Ok(json!(true)));
            }
            "workbench.action.flipEditorLayout" => {
                self.split_mode = match self.split_mode {
                    EditorSplitMode::Horizontal => EditorSplitMode::Vertical,
                    EditorSplitMode::Vertical => EditorSplitMode::Horizontal,
                    EditorSplitMode::Single => EditorSplitMode::Single,
                };
                return Some(Ok(json!(true)));
            }
            "workbench.action.focusGroup" => {
                if let Some(idx) = args.as_u64() {
                    let target = idx as usize;
                    if target < self.groups.len() {
                        self.active_group = target;
                        self.sync_active_editor_context();
                    }
                }
                return Some(Ok(json!(self.active_group)));
            }
            "workbench.action.focusNextGroup" => {
                if !self.groups.is_empty() {
                    self.active_group = (self.active_group + 1) % self.groups.len();
                    self.sync_active_editor_context();
                }
                return Some(Ok(json!(self.active_group)));
            }
            "workbench.action.focusPrevGroup" => {
                if !self.groups.is_empty() {
                    self.active_group = if self.active_group == 0 {
                        self.groups.len() - 1
                    } else {
                        self.active_group - 1
                    };
                    self.sync_active_editor_context();
                }
                return Some(Ok(json!(self.active_group)));
            }
            _ => None,
        }
    }
}
