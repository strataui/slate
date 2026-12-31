//! Complete Recursive Menu Registry (`MenuRegistry`).
//!
//! Defines EVERY top-level menu (`File`, `Edit`, `Selection`, `View`, `Go`, `Run`, `Terminal`, `Help`),
//! ALL 16 2nd- and 3rd-level cascading submenus, the Activity Bar `Manage` Gear menu (`Themes ▶`),
//! and all 3 contextual right-click menus (`Editor`, `Editor Tab` with `Split & Move ▶`, `Explorer`).

mod context;
mod top_file_edit;
mod top_go;
mod top_run_terminal_help;
mod top_view;
#[cfg(test)]
mod tests;

use serde_json::Value;

use crate::keybindings::KeybindingService;

/// Snapshot of workbench & active-editor state used to dynamically compute checkmarks,
/// disabled rows, labels (`Switch to Ctrl+Click` vs `Switch to Alt+Click`), and recent lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEvalContext {
    pub has_active_editor: bool,
    pub has_selection: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub dirty_file_count: usize,
    pub auto_save: bool,
    pub column_selection: bool,
    pub multi_cursor_ctrl_click: bool,
    pub word_wrap: bool,
    pub minimap: bool,
    pub breadcrumbs: bool,
    pub sticky_scroll: bool,
    pub render_control_chars: bool,
    pub render_whitespace: String,
    pub menu_bar_visible: bool,
    pub primary_sidebar_visible: bool,
    pub primary_sidebar_right: bool,
    pub secondary_sidebar_visible: bool,
    pub status_bar_visible: bool,
    pub panel_visible: bool,
    pub activity_bar_position: String,
    pub panel_position: String,
    pub panel_alignment: String,
    pub tab_bar_mode: String,
    pub editor_actions_position: String,
    pub full_screen: bool,
    pub zen_mode: bool,
    pub centered_layout: bool,
    pub is_debugging: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub has_closed_editors: bool,
    pub group_count: usize,
    pub recent_files: Vec<String>,
    pub recent_folders: Vec<String>,
    pub workspace_name: String,
    pub active_profile: String,
    pub profiles: Vec<String>,
}

impl Default for MenuEvalContext {
    fn default() -> Self {
        Self {
            has_active_editor: false,
            has_selection: false,
            can_undo: false,
            can_redo: false,
            dirty_file_count: 0,
            auto_save: false,
            column_selection: false,
            multi_cursor_ctrl_click: false,
            word_wrap: false,
            minimap: true,
            breadcrumbs: true,
            sticky_scroll: true,
            render_control_chars: false,
            render_whitespace: "selection".to_string(),
            menu_bar_visible: true,
            primary_sidebar_visible: true,
            primary_sidebar_right: false,
            secondary_sidebar_visible: false,
            status_bar_visible: true,
            panel_visible: true,
            activity_bar_position: "default".to_string(),
            panel_position: "bottom".to_string(),
            panel_alignment: "center".to_string(),
            tab_bar_mode: "multiple".to_string(),
            editor_actions_position: "tabBar".to_string(),
            full_screen: false,
            zen_mode: false,
            centered_layout: false,
            is_debugging: false,
            can_go_back: false,
            can_go_forward: false,
            has_closed_editors: false,
            group_count: 1,
            recent_files: Vec::new(),
            recent_folders: Vec::new(),
            workspace_name: "workspace".to_string(),
            active_profile: "Default".to_string(),
            profiles: vec!["Default".to_string()],
        }
    }
}

/// Single entry inside a menu or cascading submenu.
#[derive(Debug, Clone)]
pub enum MenuEntry {
    Action {
        id: String,
        label: String,
        command: String,
        args: Value,
        shortcut: Option<String>,
        checked: bool,
        disabled: bool,
    },
    Submenu {
        id: String,
        label: String,
        items: Vec<MenuEntry>,
    },
    Separator,
}

impl MenuEntry {
    pub(super) fn act(
        label: &str,
        command: &str,
        shortcut: Option<String>,
        checked: bool,
        disabled: bool,
    ) -> Self {
        Self::Action {
            id: command.to_string(),
            label: label.to_string(),
            command: command.to_string(),
            args: Value::Null,
            shortcut,
            checked,
            disabled,
        }
    }

    pub(super) fn act_args(
        id: &str,
        label: &str,
        command: &str,
        args: Value,
        shortcut: Option<String>,
        checked: bool,
        disabled: bool,
    ) -> Self {
        Self::Action {
            id: id.to_string(),
            label: label.to_string(),
            command: command.to_string(),
            args,
            shortcut,
            checked,
            disabled,
        }
    }

    pub(super) fn sub(id: &str, label: &str, items: Vec<MenuEntry>) -> Self {
        Self::Submenu {
            id: id.to_string(),
            label: label.to_string(),
            items,
        }
    }
}

/// Central standard menu registry.
pub struct MenuRegistry;

impl MenuRegistry {
    /// Ordered list of the 8 top-level menus in the custom CSD Title Bar.
    pub const fn top_bar_menus() -> &'static [&'static str] {
        &[
            "File",
            "Edit",
            "Selection",
            "View",
            "Go",
            "Run",
            "Terminal",
            "Help",
        ]
    }

    pub(super) fn sc(kb: &KeybindingService, cmd: &str, fallback: Option<&str>) -> Option<String> {
        kb.shortcut_for_command(cmd)
            .or_else(|| fallback.map(str::to_string))
    }

    /// Builds a top-level dropdown menu by name (`File`, `Edit`, `Selection`, `View`, `Go`, `Run`, `Terminal`, `Help`).
    pub fn build_top_menu(
        menu_name: &str,
        ctx: &MenuEvalContext,
        kb: &KeybindingService,
    ) -> Vec<MenuEntry> {
        match menu_name {
            "File" => Self::build_file_menu(ctx, kb),
            "Edit" => Self::build_edit_menu(ctx, kb),
            "Selection" => Self::build_selection_menu(ctx, kb),
            "View" => Self::build_view_menu(ctx, kb),
            "Go" => Self::build_go_menu(ctx, kb),
            "Run" => Self::build_run_menu(ctx, kb),
            "Terminal" => Self::build_terminal_menu(ctx, kb),
            "Help" => Self::build_help_menu(ctx, kb),
            _ => Vec::new(),
        }
    }

    /// Shared `Themes ▶` submenu used under `File > Preferences > Themes` and `Manage Gear > Themes`.
    pub fn build_themes_submenu(kb: &KeybindingService) -> MenuEntry {
        MenuEntry::sub(
            "themes",
            "Themes",
            vec![
                MenuEntry::act(
                    "Color Theme",
                    "workbench.action.selectTheme",
                    Self::sc(kb, "workbench.action.selectTheme", Some("Ctrl+K Ctrl+T")),
                    false,
                    false,
                ),
                MenuEntry::act(
                    "File Icon Theme",
                    "workbench.action.selectIconTheme",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Product Icon Theme",
                    "workbench.action.selectProductIconTheme",
                    None,
                    false,
                    false,
                ),
            ],
        )
    }

}
