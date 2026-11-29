//! Complete Recursive VS Code Menu Registry (`MenuRegistry`).
//!
//! Defines EVERY top-level menu (`File`, `Edit`, `Selection`, `View`, `Go`, `Run`, `Terminal`, `Help`),
//! ALL 16 2nd- and 3rd-level cascading submenus, the Activity Bar `Manage` Gear menu (`Themes ▶`),
//! and all 3 contextual right-click menus (`Editor`, `Editor Tab` with `Split & Move ▶`, `Explorer`).

use serde_json::{json, Value};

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
    fn act(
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

    fn act_args(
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

    fn sub(id: &str, label: &str, items: Vec<MenuEntry>) -> Self {
        Self::Submenu {
            id: id.to_string(),
            label: label.to_string(),
            items,
        }
    }
}

/// Central VS Code-equivalent menu registry.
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

    fn sc(kb: &KeybindingService, cmd: &str, fallback: Option<&str>) -> Option<String> {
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

    fn build_file_menu(ctx: &MenuEvalContext, kb: &KeybindingService) -> Vec<MenuEntry> {
        // Submenu 1: New Window with Profile
        let mut profile_items: Vec<MenuEntry> = ctx
            .profiles
            .iter()
            .map(|p| {
                MenuEntry::act_args(
                    &format!("profile:{p}"),
                    &format!("{p} Profile"),
                    "workbench.action.switchProfile",
                    json!(p),
                    None,
                    p == &ctx.active_profile,
                    false,
                )
            })
            .collect();
        profile_items.push(MenuEntry::Separator);
        profile_items.push(MenuEntry::act(
            "New Profile...",
            "workbench.action.openProfiles",
            None,
            false,
            false,
        ));

        // Submenu 2: Open Recent
        let mut recent_items = vec![
            MenuEntry::act(
                "Reopen Closed Editor",
                "file.reopenClosedEditor",
                Self::sc(kb, "file.reopenClosedEditor", Some("Ctrl+Shift+T")),
                false,
                !ctx.has_closed_editors,
            ),
            MenuEntry::Separator,
        ];
        if !ctx.recent_folders.is_empty() {
            for (idx, folder) in ctx.recent_folders.iter().take(4).enumerate() {
                recent_items.push(MenuEntry::act_args(
                    &format!("recent-folder-{idx}"),
                    folder,
                    "file.openRecentFolder",
                    json!(folder),
                    None,
                    false,
                    false,
                ));
            }
            recent_items.push(MenuEntry::Separator);
        }
        if ctx.recent_files.is_empty() {
            recent_items.push(MenuEntry::act(
                "(No Recent Files)",
                "noop.recent",
                None,
                false,
                true,
            ));
        } else {
            for (idx, file) in ctx.recent_files.iter().take(8).enumerate() {
                recent_items.push(MenuEntry::act_args(
                    &format!("recent-file-{idx}"),
                    file,
                    "workbench.openFile",
                    json!(file),
                    None,
                    false,
                    false,
                ));
            }
        }
        recent_items.push(MenuEntry::Separator);
        recent_items.push(MenuEntry::act(
            "More...",
            "workbench.action.quickOpen",
            Self::sc(kb, "workbench.action.openRecent", Some("Ctrl+R")),
            false,
            false,
        ));
        recent_items.push(MenuEntry::act(
            "Clear Recently Opened...",
            "file.clearRecent",
            None,
            false,
            ctx.recent_files.is_empty() && ctx.recent_folders.is_empty(),
        ));

        // Submenu 3: Share
        let share_items = vec![
            MenuEntry::act(
                "Copy File Path",
                "file.copyPath",
                None,
                false,
                !ctx.has_active_editor,
            ),
            MenuEntry::act(
                "Copy Relative Path",
                "file.copyRelativePath",
                None,
                false,
                !ctx.has_active_editor,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                &format!("Export Profile ({})...", ctx.active_profile),
                "workbench.action.openProfiles",
                None,
                false,
                false,
            ),
        ];

        // Submenu 4: Preferences (with 3rd-level Themes submenu)
        let preferences_items = vec![
            MenuEntry::act("Profiles", "workbench.action.openProfiles", None, false, false),
            MenuEntry::act(
                "Settings",
                "workbench.action.openSettings",
                Self::sc(kb, "workbench.action.openSettings", Some("Ctrl+,")),
                false,
                false,
            ),
            MenuEntry::act(
                "Extensions",
                "workbench.view.extensions",
                Self::sc(kb, "workbench.view.extensions", Some("Ctrl+Shift+X")),
                false,
                false,
            ),
            MenuEntry::act(
                "Keyboard Shortcuts",
                "workbench.action.openKeybindings",
                Self::sc(kb, "workbench.action.openKeybindings", Some("Ctrl+K Ctrl+S")),
                false,
                false,
            ),
            MenuEntry::act(
                "Configure Snippets",
                "workbench.action.openSnippets",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Tasks",
                "workbench.action.tasks.configureTaskRunner",
                None,
                false,
                false,
            ),
            Self::build_themes_submenu(kb),
            MenuEntry::Separator,
            MenuEntry::act(
                "Backup and Sync Settings...",
                "workbench.action.settingsSync",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Online Services Settings",
                "workbench.action.openSettings",
                None,
                false,
                false,
            ),
        ];

        vec![
            MenuEntry::act(
                "New Text File",
                "file.newFile",
                Self::sc(kb, "file.newFile", Some("Ctrl+N")),
                false,
                false,
            ),
            MenuEntry::act(
                "New File...",
                "file.newFilePicker",
                Some("Ctrl+Alt+Super+N".to_string()),
                false,
                false,
            ),
            MenuEntry::act(
                "New Window",
                "window.newWindow",
                Self::sc(kb, "window.newWindow", Some("Ctrl+Shift+N")),
                false,
                false,
            ),
            MenuEntry::sub("new-window-profile", "New Window with Profile", profile_items),
            MenuEntry::Separator,
            MenuEntry::act(
                "Open File...",
                "file.openFile",
                Self::sc(kb, "file.openFile", Some("Ctrl+O")),
                false,
                false,
            ),
            MenuEntry::act(
                "Open Folder...",
                "file.openFolder",
                Self::sc(kb, "file.openFolder", Some("Ctrl+K Ctrl+O")),
                false,
                false,
            ),
            MenuEntry::act(
                "Open Workspace from File...",
                "file.openWorkspace",
                None,
                false,
                false,
            ),
            MenuEntry::sub("open-recent", "Open Recent", recent_items),
            MenuEntry::Separator,
            MenuEntry::act(
                "Add Folder to Workspace...",
                "file.addFolderToWorkspace",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Save Workspace As...",
                "file.saveWorkspaceAs",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Duplicate Workspace",
                "file.duplicateWorkspace",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Save",
                "file.save",
                Self::sc(kb, "file.save", Some("Ctrl+S")),
                false,
                !ctx.has_active_editor,
            ),
            MenuEntry::act(
                "Save As...",
                "file.saveAs",
                Self::sc(kb, "file.saveAs", Some("Ctrl+Shift+S")),
                false,
                !ctx.has_active_editor,
            ),
            MenuEntry::act(
                "Save All",
                "file.saveAll",
                Self::sc(kb, "file.saveAll", Some("Ctrl+K S")),
                false,
                ctx.dirty_file_count == 0,
            ),
            MenuEntry::Separator,
            MenuEntry::sub("share", "Share", share_items),
            MenuEntry::Separator,
            MenuEntry::act(
                "Auto Save",
                "file.toggleAutoSave",
                None,
                ctx.auto_save,
                false,
            ),
            MenuEntry::sub("preferences", "Preferences", preferences_items),
            MenuEntry::Separator,
            MenuEntry::act(
                "Revert File",
                "file.revert",
                None,
                false,
                !ctx.has_active_editor,
            ),
            MenuEntry::act(
                "Close Editor",
                "workbench.action.closeActiveEditor",
                Self::sc(kb, "workbench.action.closeActiveEditor", Some("Ctrl+W")),
                false,
                false,
            ),
            MenuEntry::act(
                "Close Folder",
                "workbench.action.closeFolder",
                Self::sc(kb, "workbench.action.closeFolder", Some("Ctrl+K F")),
                false,
                false,
            ),
            MenuEntry::act(
                "Close Window",
                "window.close",
                Self::sc(kb, "window.close", Some("Alt+F4")),
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Exit",
                "window.close",
                Self::sc(kb, "workbench.action.quit", Some("Ctrl+Q")),
                false,
                false,
            ),
        ]
    }

    fn build_edit_menu(ctx: &MenuEvalContext, kb: &KeybindingService) -> Vec<MenuEntry> {
        let no_ed = !ctx.has_active_editor;
        vec![
            MenuEntry::act(
                "Undo",
                "editor.action.undo",
                Self::sc(kb, "editor.action.undo", Some("Ctrl+Z")),
                false,
                no_ed || !ctx.can_undo,
            ),
            MenuEntry::act(
                "Redo",
                "editor.action.redo",
                Self::sc(kb, "editor.action.redo", Some("Ctrl+Y")),
                false,
                no_ed || !ctx.can_redo,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Cut",
                "editor.action.cut",
                Self::sc(kb, "editor.action.cut", Some("Ctrl+X")),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Copy",
                "editor.action.copy",
                Self::sc(kb, "editor.action.copy", Some("Ctrl+C")),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Paste",
                "editor.action.paste",
                Self::sc(kb, "editor.action.paste", Some("Ctrl+V")),
                false,
                no_ed,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Find",
                "editor.action.find",
                Self::sc(kb, "editor.action.find", Some("Ctrl+F")),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Replace",
                "editor.action.replace",
                Self::sc(kb, "editor.action.replace", Some("Ctrl+H")),
                false,
                no_ed,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Find in Files",
                "workbench.view.search",
                Self::sc(kb, "workbench.view.search", Some("Ctrl+Shift+F")),
                false,
                false,
            ),
            MenuEntry::act(
                "Replace in Files",
                "workbench.action.replaceInFiles",
                Self::sc(kb, "workbench.action.replaceInFiles", Some("Ctrl+Shift+H")),
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Toggle Line Comment",
                "editor.action.commentLine",
                Self::sc(kb, "editor.action.commentLine", Some("Ctrl+/")),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Toggle Block Comment",
                "editor.action.blockComment",
                Self::sc(kb, "editor.action.blockComment", Some("Ctrl+Shift+A")),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Emmet: Expand Abbreviation",
                "editor.emmet.action.expandAbbreviation",
                Some("Tab".to_string()),
                false,
                no_ed,
            ),
        ]
    }

    fn build_selection_menu(ctx: &MenuEvalContext, kb: &KeybindingService) -> Vec<MenuEntry> {
        let no_ed = !ctx.has_active_editor;
        let mc_label = if ctx.multi_cursor_ctrl_click {
            "Switch to Alt+Click for Multi-Cursor"
        } else {
            "Switch to Ctrl+Click for Multi-Cursor"
        };
        vec![
            MenuEntry::act(
                "Select All",
                "editor.action.selectAll",
                Self::sc(kb, "editor.action.selectAll", Some("Ctrl+A")),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Expand Selection",
                "editor.action.smartSelect.expand",
                Self::sc(
                    kb,
                    "editor.action.smartSelect.expand",
                    Some("Shift+Alt+Right"),
                ),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Shrink Selection",
                "editor.action.smartSelect.shrink",
                Self::sc(
                    kb,
                    "editor.action.smartSelect.shrink",
                    Some("Shift+Alt+Left"),
                ),
                false,
                no_ed,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Copy Line Up",
                "editor.action.copyLinesUpAction",
                Self::sc(
                    kb,
                    "editor.action.copyLinesUpAction",
                    Some("Ctrl+Shift+Alt+Up"),
                ),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Copy Line Down",
                "editor.action.copyLinesDownAction",
                Self::sc(
                    kb,
                    "editor.action.copyLinesDownAction",
                    Some("Ctrl+Shift+Alt+Down"),
                ),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Move Line Up",
                "editor.action.moveLinesUpAction",
                Self::sc(kb, "editor.action.moveLinesUpAction", Some("Alt+Up")),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Move Line Down",
                "editor.action.moveLinesDownAction",
                Self::sc(kb, "editor.action.moveLinesDownAction", Some("Alt+Down")),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Duplicate Selection",
                "editor.action.duplicateSelection",
                None,
                false,
                no_ed,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Add Cursor Above",
                "editor.action.insertCursorAbove",
                Self::sc(
                    kb,
                    "editor.action.insertCursorAbove",
                    Some("Ctrl+Alt+Up"),
                ),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Add Cursor Below",
                "editor.action.insertCursorBelow",
                Self::sc(
                    kb,
                    "editor.action.insertCursorBelow",
                    Some("Ctrl+Alt+Down"),
                ),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Add Cursors to Line Ends",
                "editor.action.insertCursorAtEndOfEachLineSelected",
                Self::sc(
                    kb,
                    "editor.action.insertCursorAtEndOfEachLineSelected",
                    Some("Shift+Alt+I"),
                ),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Add Next Occurrence",
                "editor.action.addSelectionToNextFindMatch",
                Self::sc(
                    kb,
                    "editor.action.addSelectionToNextFindMatch",
                    Some("Ctrl+D"),
                ),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Add Previous Occurrence",
                "editor.action.addSelectionToPreviousFindMatch",
                None,
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Select All Occurrences",
                "editor.action.selectHighlights",
                Self::sc(
                    kb,
                    "editor.action.selectHighlights",
                    Some("Ctrl+Shift+L"),
                ),
                false,
                no_ed,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                mc_label,
                "editor.action.toggleMultiCursorModifier",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Column Selection Mode",
                "editor.action.toggleColumnSelection",
                None,
                ctx.column_selection,
                false,
            ),
        ]
    }

    fn build_view_menu(ctx: &MenuEvalContext, kb: &KeybindingService) -> Vec<MenuEntry> {
        let activity_pos_sub = MenuEntry::sub(
            "activity-bar-pos",
            "Activity Bar Position",
            vec![
                MenuEntry::act_args(
                    "ab-default",
                    "Default",
                    "workbench.action.setActivityBarPosition",
                    json!("default"),
                    None,
                    ctx.activity_bar_position == "default",
                    false,
                ),
                MenuEntry::act_args(
                    "ab-top",
                    "Top",
                    "workbench.action.setActivityBarPosition",
                    json!("top"),
                    None,
                    ctx.activity_bar_position == "top",
                    false,
                ),
                MenuEntry::act_args(
                    "ab-bottom",
                    "Bottom",
                    "workbench.action.setActivityBarPosition",
                    json!("bottom"),
                    None,
                    ctx.activity_bar_position == "bottom",
                    false,
                ),
                MenuEntry::act_args(
                    "ab-hidden",
                    "Hidden",
                    "workbench.action.setActivityBarPosition",
                    json!("hidden"),
                    None,
                    ctx.activity_bar_position == "hidden",
                    false,
                ),
            ],
        );

        let panel_pos_sub = MenuEntry::sub(
            "panel-pos",
            "Panel Position",
            vec![
                MenuEntry::act_args(
                    "pp-top",
                    "Top",
                    "workbench.action.setPanelPosition",
                    json!("top"),
                    None,
                    ctx.panel_position == "top",
                    false,
                ),
                MenuEntry::act_args(
                    "pp-left",
                    "Left",
                    "workbench.action.setPanelPosition",
                    json!("left"),
                    None,
                    ctx.panel_position == "left",
                    false,
                ),
                MenuEntry::act_args(
                    "pp-right",
                    "Right",
                    "workbench.action.setPanelPosition",
                    json!("right"),
                    None,
                    ctx.panel_position == "right",
                    false,
                ),
                MenuEntry::act_args(
                    "pp-bottom",
                    "Bottom",
                    "workbench.action.setPanelPosition",
                    json!("bottom"),
                    None,
                    ctx.panel_position == "bottom",
                    false,
                ),
            ],
        );

        let align_panel_sub = MenuEntry::sub(
            "align-panel",
            "Align Panel",
            vec![
                MenuEntry::act_args(
                    "ap-center",
                    "Center",
                    "workbench.action.setPanelAlignment",
                    json!("center"),
                    None,
                    ctx.panel_alignment == "center",
                    false,
                ),
                MenuEntry::act_args(
                    "ap-justify",
                    "Justify",
                    "workbench.action.setPanelAlignment",
                    json!("justify"),
                    None,
                    ctx.panel_alignment == "justify",
                    false,
                ),
                MenuEntry::act_args(
                    "ap-left",
                    "Left",
                    "workbench.action.setPanelAlignment",
                    json!("left"),
                    None,
                    ctx.panel_alignment == "left",
                    false,
                ),
                MenuEntry::act_args(
                    "ap-right",
                    "Right",
                    "workbench.action.setPanelAlignment",
                    json!("right"),
                    None,
                    ctx.panel_alignment == "right",
                    false,
                ),
            ],
        );

        let tab_bar_sub = MenuEntry::sub(
            "tab-bar-mode",
            "Tab Bar",
            vec![
                MenuEntry::act_args(
                    "tb-multiple",
                    "Multiple Tabs",
                    "workbench.action.setTabBarMode",
                    json!("multiple"),
                    None,
                    ctx.tab_bar_mode == "multiple",
                    false,
                ),
                MenuEntry::act_args(
                    "tb-single",
                    "Single Tab",
                    "workbench.action.setTabBarMode",
                    json!("single"),
                    None,
                    ctx.tab_bar_mode == "single",
                    false,
                ),
                MenuEntry::act_args(
                    "tb-hidden",
                    "Hidden",
                    "workbench.action.setTabBarMode",
                    json!("hidden"),
                    None,
                    ctx.tab_bar_mode == "hidden",
                    false,
                ),
            ],
        );

        let editor_actions_sub = MenuEntry::sub(
            "editor-actions-pos",
            "Editor Actions Position",
            vec![
                MenuEntry::act_args(
                    "ea-tabbar",
                    "Tab Bar",
                    "workbench.action.setEditorActionsPosition",
                    json!("tabBar"),
                    None,
                    ctx.editor_actions_position == "tabBar",
                    false,
                ),
                MenuEntry::act_args(
                    "ea-titlebar",
                    "Title Bar",
                    "workbench.action.setEditorActionsPosition",
                    json!("titleBar"),
                    None,
                    ctx.editor_actions_position == "titleBar",
                    false,
                ),
                MenuEntry::act_args(
                    "ea-hidden",
                    "Hidden",
                    "workbench.action.setEditorActionsPosition",
                    json!("hidden"),
                    None,
                    ctx.editor_actions_position == "hidden",
                    false,
                ),
            ],
        );

        let render_ws_sub = MenuEntry::sub(
            "render-whitespace",
            "Render Whitespace",
            vec![
                MenuEntry::act_args(
                    "ws-none",
                    "None",
                    "editor.action.setRenderWhitespace",
                    json!("none"),
                    None,
                    ctx.render_whitespace == "none",
                    false,
                ),
                MenuEntry::act_args(
                    "ws-boundary",
                    "Boundary",
                    "editor.action.setRenderWhitespace",
                    json!("boundary"),
                    None,
                    ctx.render_whitespace == "boundary",
                    false,
                ),
                MenuEntry::act_args(
                    "ws-selection",
                    "Selection",
                    "editor.action.setRenderWhitespace",
                    json!("selection"),
                    None,
                    ctx.render_whitespace == "selection",
                    false,
                ),
                MenuEntry::act_args(
                    "ws-trailing",
                    "Trailing",
                    "editor.action.setRenderWhitespace",
                    json!("trailing"),
                    None,
                    ctx.render_whitespace == "trailing",
                    false,
                ),
                MenuEntry::act_args(
                    "ws-all",
                    "All",
                    "editor.action.setRenderWhitespace",
                    json!("all"),
                    None,
                    ctx.render_whitespace == "all",
                    false,
                ),
            ],
        );

        let move_sidebar_label = if ctx.primary_sidebar_right {
            "Move Primary Side Bar Left"
        } else {
            "Move Primary Side Bar Right"
        };

        let appearance_sub = MenuEntry::sub(
            "appearance",
            "Appearance",
            vec![
                MenuEntry::act(
                    "Full Screen",
                    "workbench.action.toggleFullScreen",
                    Self::sc(kb, "workbench.action.toggleFullScreen", Some("F11")),
                    ctx.full_screen,
                    false,
                ),
                MenuEntry::act(
                    "Zen Mode",
                    "workbench.action.toggleZenMode",
                    Self::sc(kb, "workbench.action.toggleZenMode", Some("Ctrl+K Z")),
                    ctx.zen_mode,
                    false,
                ),
                MenuEntry::act(
                    "Centered Layout",
                    "workbench.action.toggleCenteredLayout",
                    None,
                    ctx.centered_layout,
                    false,
                ),
                MenuEntry::Separator,
                MenuEntry::act(
                    "Menu Bar",
                    "workbench.action.toggleMenuBar",
                    None,
                    ctx.menu_bar_visible,
                    false,
                ),
                MenuEntry::act(
                    "Primary Side Bar",
                    "workbench.action.toggleSidebarVisibility",
                    Self::sc(
                        kb,
                        "workbench.action.toggleSidebarVisibility",
                        Some("Ctrl+B"),
                    ),
                    ctx.primary_sidebar_visible,
                    false,
                ),
                MenuEntry::act(
                    "Secondary Side Bar",
                    "workbench.action.toggleAuxiliaryBar",
                    Self::sc(kb, "workbench.action.toggleAuxiliaryBar", Some("Ctrl+Alt+B")),
                    ctx.secondary_sidebar_visible,
                    false,
                ),
                MenuEntry::act(
                    "Status Bar",
                    "workbench.action.toggleStatusbarVisibility",
                    None,
                    ctx.status_bar_visible,
                    false,
                ),
                MenuEntry::act(
                    "Panel",
                    "workbench.action.togglePanel",
                    Self::sc(kb, "workbench.action.togglePanel", Some("Ctrl+J")),
                    ctx.panel_visible,
                    false,
                ),
                MenuEntry::Separator,
                MenuEntry::act(
                    move_sidebar_label,
                    "workbench.action.toggleSidebarPosition",
                    None,
                    false,
                    false,
                ),
                activity_pos_sub,
                panel_pos_sub,
                align_panel_sub,
                tab_bar_sub,
                editor_actions_sub,
                MenuEntry::Separator,
                MenuEntry::act(
                    "Minimap",
                    "editor.action.toggleMinimap",
                    None,
                    ctx.minimap,
                    false,
                ),
                MenuEntry::act(
                    "Breadcrumbs",
                    "editor.action.toggleBreadcrumbs",
                    None,
                    ctx.breadcrumbs,
                    false,
                ),
                MenuEntry::act(
                    "Sticky Scroll",
                    "editor.action.toggleStickyScroll",
                    None,
                    ctx.sticky_scroll,
                    false,
                ),
                render_ws_sub,
                MenuEntry::act(
                    "Render Control Characters",
                    "editor.action.toggleRenderControlCharacters",
                    None,
                    ctx.render_control_chars,
                    false,
                ),
                MenuEntry::Separator,
                MenuEntry::act(
                    "Zoom In",
                    "window.zoomIn",
                    Self::sc(kb, "window.zoomIn", Some("Ctrl+=")),
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Zoom Out",
                    "window.zoomOut",
                    Self::sc(kb, "window.zoomOut", Some("Ctrl+-")),
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Reset Zoom",
                    "window.resetZoom",
                    Self::sc(kb, "window.resetZoom", Some("Ctrl+NumPad0")),
                    false,
                    false,
                ),
            ],
        );

        let editor_layout_sub = MenuEntry::sub(
            "editor-layout",
            "Editor Layout",
            vec![
                MenuEntry::act("Split Up", "workbench.action.splitEditorUp", None, false, false),
                MenuEntry::act(
                    "Split Down",
                    "workbench.action.splitEditorDown",
                    Self::sc(kb, "workbench.action.splitEditorDown", Some("Ctrl+K Ctrl+\\")),
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Split Left",
                    "workbench.action.splitEditorLeft",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Split Right",
                    "workbench.action.splitEditorRight",
                    Self::sc(kb, "workbench.action.splitEditorRight", Some("Ctrl+\\")),
                    false,
                    false,
                ),
                MenuEntry::Separator,
                MenuEntry::act(
                    "Split in Group",
                    "workbench.action.splitEditorRight",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Move Editor into New Window",
                    "window.newWindow",
                    None,
                    false,
                    !ctx.has_active_editor,
                ),
                MenuEntry::act(
                    "Copy Editor into New Window",
                    "window.newWindow",
                    None,
                    false,
                    !ctx.has_active_editor,
                ),
                MenuEntry::Separator,
                MenuEntry::act(
                    "Single",
                    "workbench.action.editorLayoutSingle",
                    None,
                    ctx.group_count == 1,
                    false,
                ),
                MenuEntry::act(
                    "Two Columns",
                    "workbench.action.editorLayoutTwoColumns",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Three Columns",
                    "workbench.action.editorLayoutThreeColumns",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Two Rows",
                    "workbench.action.editorLayoutTwoRows",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Three Rows",
                    "workbench.action.editorLayoutThreeRows",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Grid (2x2)",
                    "workbench.action.editorLayoutGrid2x2",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Two Rows Right",
                    "workbench.action.editorLayoutTwoColumns",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Two Columns Bottom",
                    "workbench.action.editorLayoutTwoRows",
                    None,
                    false,
                    false,
                ),
                MenuEntry::Separator,
                MenuEntry::act(
                    "Flip Layout",
                    "workbench.action.flipEditorLayout",
                    Self::sc(kb, "workbench.action.flipEditorLayout", Some("Shift+Alt+0")),
                    false,
                    ctx.group_count < 2,
                ),
            ],
        );

        vec![
            MenuEntry::act(
                "Command Palette...",
                "workbench.action.showCommands",
                Self::sc(kb, "workbench.action.showCommands", Some("Ctrl+Shift+P")),
                false,
                false,
            ),
            MenuEntry::act(
                "Open View...",
                "workbench.action.openView",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            appearance_sub,
            editor_layout_sub,
            MenuEntry::Separator,
            MenuEntry::act(
                "Explorer",
                "workbench.view.explorer",
                Self::sc(kb, "workbench.view.explorer", Some("Ctrl+Shift+E")),
                false,
                false,
            ),
            MenuEntry::act(
                "Search",
                "workbench.view.search",
                Self::sc(kb, "workbench.view.search", Some("Ctrl+Shift+F")),
                false,
                false,
            ),
            MenuEntry::act(
                "Source Control",
                "workbench.view.scm",
                Self::sc(kb, "workbench.view.scm", Some("Ctrl+Shift+G")),
                false,
                false,
            ),
            MenuEntry::act(
                "Run",
                "workbench.view.debug",
                Self::sc(kb, "workbench.view.debug", Some("Ctrl+Shift+D")),
                false,
                false,
            ),
            MenuEntry::act(
                "Extensions",
                "workbench.view.extensions",
                Self::sc(kb, "workbench.view.extensions", Some("Ctrl+Shift+X")),
                false,
                false,
            ),
            MenuEntry::act(
                "Remote Explorer",
                "workbench.view.remote",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Problems",
                "workbench.actions.view.problems",
                Self::sc(kb, "workbench.actions.view.problems", Some("Ctrl+Shift+M")),
                false,
                false,
            ),
            MenuEntry::act(
                "Output",
                "workbench.action.output.toggleOutput",
                Self::sc(kb, "workbench.action.output.toggleOutput", Some("Ctrl+K Ctrl+H")),
                false,
                false,
            ),
            MenuEntry::act(
                "Debug Console",
                "workbench.debug.action.toggleRepl",
                Self::sc(kb, "workbench.debug.action.toggleRepl", Some("Ctrl+Shift+Y")),
                false,
                false,
            ),
            MenuEntry::act(
                "Terminal",
                "workbench.action.terminal.toggleTerminal",
                Self::sc(kb, "workbench.action.terminal.toggleTerminal", Some("Ctrl+`")),
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Word Wrap",
                "editor.action.toggleWordWrap",
                Self::sc(kb, "editor.action.toggleWordWrap", Some("Alt+Z")),
                ctx.word_wrap,
                false,
            ),
        ]
    }

    fn build_go_menu(ctx: &MenuEvalContext, kb: &KeybindingService) -> Vec<MenuEntry> {
        let no_ed = !ctx.has_active_editor;
        let switch_editor_sub = MenuEntry::sub(
            "switch-editor",
            "Switch Editor",
            vec![
                MenuEntry::act(
                    "Next Editor",
                    "workbench.action.nextEditor",
                    Self::sc(kb, "workbench.action.nextEditor", Some("Ctrl+PageDown")),
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Previous Editor",
                    "workbench.action.previousEditor",
                    Self::sc(kb, "workbench.action.previousEditor", Some("Ctrl+PageUp")),
                    false,
                    false,
                ),
                MenuEntry::Separator,
                MenuEntry::act(
                    "Next Used Editor",
                    "workbench.action.nextEditor",
                    Some("Ctrl+Tab".to_string()),
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Previous Used Editor",
                    "workbench.action.previousEditor",
                    Some("Ctrl+Shift+Tab".to_string()),
                    false,
                    false,
                ),
                MenuEntry::Separator,
                MenuEntry::act(
                    "Next Editor in Group",
                    "workbench.action.nextEditor",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Previous Editor in Group",
                    "workbench.action.previousEditor",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Next Used Editor in Group",
                    "workbench.action.nextEditor",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Previous Used Editor in Group",
                    "workbench.action.previousEditor",
                    None,
                    false,
                    false,
                ),
            ],
        );

        let switch_group_sub = MenuEntry::sub(
            "switch-group",
            "Switch Group",
            vec![
                MenuEntry::act_args(
                    "grp-1",
                    "Group 1",
                    "workbench.action.focusGroup",
                    json!(0),
                    Some("Ctrl+1".to_string()),
                    false,
                    false,
                ),
                MenuEntry::act_args(
                    "grp-2",
                    "Group 2",
                    "workbench.action.focusGroup",
                    json!(1),
                    Some("Ctrl+2".to_string()),
                    false,
                    ctx.group_count < 2,
                ),
                MenuEntry::act_args(
                    "grp-3",
                    "Group 3",
                    "workbench.action.focusGroup",
                    json!(2),
                    Some("Ctrl+3".to_string()),
                    false,
                    ctx.group_count < 3,
                ),
                MenuEntry::act_args(
                    "grp-4",
                    "Group 4",
                    "workbench.action.focusGroup",
                    json!(3),
                    Some("Ctrl+4".to_string()),
                    false,
                    ctx.group_count < 4,
                ),
                MenuEntry::act_args(
                    "grp-5",
                    "Group 5",
                    "workbench.action.focusGroup",
                    json!(4),
                    Some("Ctrl+5".to_string()),
                    false,
                    ctx.group_count < 5,
                ),
                MenuEntry::Separator,
                MenuEntry::act(
                    "Next Group",
                    "workbench.action.focusNextGroup",
                    None,
                    false,
                    ctx.group_count < 2,
                ),
                MenuEntry::act(
                    "Previous Group",
                    "workbench.action.focusPrevGroup",
                    None,
                    false,
                    ctx.group_count < 2,
                ),
                MenuEntry::Separator,
                MenuEntry::act(
                    "Group Left",
                    "workbench.action.focusPrevGroup",
                    None,
                    false,
                    ctx.group_count < 2,
                ),
                MenuEntry::act(
                    "Group Right",
                    "workbench.action.focusNextGroup",
                    None,
                    false,
                    ctx.group_count < 2,
                ),
                MenuEntry::act(
                    "Group Above",
                    "workbench.action.focusPrevGroup",
                    None,
                    false,
                    ctx.group_count < 2,
                ),
                MenuEntry::act(
                    "Group Below",
                    "workbench.action.focusNextGroup",
                    None,
                    false,
                    ctx.group_count < 2,
                ),
            ],
        );

        vec![
            MenuEntry::act(
                "Back",
                "workbench.nav.back",
                Self::sc(kb, "workbench.nav.back", Some("Ctrl+Alt+-")),
                false,
                !ctx.can_go_back,
            ),
            MenuEntry::act(
                "Forward",
                "workbench.nav.forward",
                Self::sc(kb, "workbench.nav.forward", Some("Ctrl+Shift+-")),
                false,
                !ctx.can_go_forward,
            ),
            MenuEntry::act(
                "Last Edit Location",
                "workbench.action.navigateToLastEditLocation",
                Self::sc(
                    kb,
                    "workbench.action.navigateToLastEditLocation",
                    Some("Ctrl+K Ctrl+Q"),
                ),
                false,
                false,
            ),
            MenuEntry::Separator,
            switch_editor_sub,
            switch_group_sub,
            MenuEntry::Separator,
            MenuEntry::act(
                "Go to File...",
                "workbench.action.quickOpen",
                Self::sc(kb, "workbench.action.quickOpen", Some("Ctrl+P")),
                false,
                false,
            ),
            MenuEntry::act(
                "Go to Symbol in Workspace...",
                "workbench.action.gotoSymbolWorkspace",
                Self::sc(kb, "workbench.action.gotoSymbolWorkspace", Some("Ctrl+T")),
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Go to Symbol in Editor...",
                "workbench.action.gotoSymbol",
                Self::sc(kb, "workbench.action.gotoSymbol", Some("Ctrl+Shift+O")),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Go to Definition",
                "editor.action.revealDefinition",
                Self::sc(kb, "editor.action.revealDefinition", Some("F12")),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Go to Declaration",
                "editor.action.revealDefinition",
                None,
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Go to Type Definition",
                "editor.action.revealDefinition",
                None,
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Go to Implementations",
                "editor.action.goToImplementation",
                Self::sc(kb, "editor.action.goToImplementation", Some("Ctrl+F12")),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Go to References",
                "editor.action.goToReferences",
                Self::sc(kb, "editor.action.goToReferences", Some("Shift+F12")),
                false,
                no_ed,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Go to Line/Column...",
                "workbench.action.gotoLine",
                Self::sc(kb, "workbench.action.gotoLine", Some("Ctrl+G")),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Go to Bracket",
                "editor.action.jumpToBracket",
                Self::sc(kb, "editor.action.jumpToBracket", Some("Ctrl+Shift+\\")),
                false,
                no_ed,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Next Problem",
                "editor.action.marker.next",
                Self::sc(kb, "editor.action.marker.next", Some("F8")),
                false,
                false,
            ),
            MenuEntry::act(
                "Previous Problem",
                "editor.action.marker.prev",
                Self::sc(kb, "editor.action.marker.prev", Some("Shift+F8")),
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Next Change",
                "editor.action.dirtydiff.next",
                Some("Alt+F3".to_string()),
                false,
                no_ed,
            ),
            MenuEntry::act(
                "Previous Change",
                "editor.action.dirtydiff.previous",
                Some("Shift+Alt+F3".to_string()),
                false,
                no_ed,
            ),
        ]
    }

    fn build_run_menu(ctx: &MenuEvalContext, kb: &KeybindingService) -> Vec<MenuEntry> {
        let new_bp_sub = MenuEntry::sub(
            "new-breakpoint",
            "New Breakpoint",
            vec![
                MenuEntry::act(
                    "Conditional Breakpoint...",
                    "editor.debug.action.conditionalBreakpoint",
                    None,
                    false,
                    !ctx.has_active_editor,
                ),
                MenuEntry::act(
                    "Edit Breakpoint",
                    "editor.debug.action.conditionalBreakpoint",
                    None,
                    false,
                    !ctx.has_active_editor,
                ),
                MenuEntry::act(
                    "Inline Breakpoint",
                    "editor.debug.action.toggleBreakpoint",
                    Some("Shift+F9".to_string()),
                    false,
                    !ctx.has_active_editor,
                ),
                MenuEntry::act(
                    "Function Breakpoint...",
                    "editor.debug.action.toggleBreakpoint",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Logpoint...",
                    "editor.debug.action.addLogPoint",
                    None,
                    false,
                    !ctx.has_active_editor,
                ),
                MenuEntry::act(
                    "Triggered Breakpoint...",
                    "editor.debug.action.conditionalBreakpoint",
                    None,
                    false,
                    !ctx.has_active_editor,
                ),
            ],
        );

        vec![
            MenuEntry::act(
                "Start Debugging",
                "workbench.action.debug.start",
                Self::sc(kb, "workbench.action.debug.start", Some("F5")),
                false,
                false,
            ),
            MenuEntry::act(
                "Run Without Debugging",
                "workbench.action.debug.run",
                Self::sc(kb, "workbench.action.debug.run", Some("Ctrl+F5")),
                false,
                false,
            ),
            MenuEntry::act(
                "Stop Debugging",
                "workbench.action.debug.stop",
                Self::sc(kb, "workbench.action.debug.stop", Some("Shift+F5")),
                false,
                !ctx.is_debugging,
            ),
            MenuEntry::act(
                "Restart Debugging",
                "workbench.action.debug.restart",
                Self::sc(kb, "workbench.action.debug.restart", Some("Ctrl+Shift+F5")),
                false,
                !ctx.is_debugging,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Open Configurations",
                "workbench.view.debug",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Add Configuration...",
                "workbench.view.debug",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Step Over",
                "workbench.action.debug.stepOver",
                Self::sc(kb, "workbench.action.debug.stepOver", Some("F10")),
                false,
                !ctx.is_debugging,
            ),
            MenuEntry::act(
                "Step Into",
                "workbench.action.debug.stepInto",
                Self::sc(kb, "workbench.action.debug.stepInto", Some("F11")),
                false,
                !ctx.is_debugging,
            ),
            MenuEntry::act(
                "Step Out",
                "workbench.action.debug.stepOut",
                Self::sc(kb, "workbench.action.debug.stepOut", Some("Shift+F11")),
                false,
                !ctx.is_debugging,
            ),
            MenuEntry::act(
                "Continue",
                "workbench.action.debug.continue",
                Self::sc(kb, "workbench.action.debug.continue", Some("F5")),
                false,
                !ctx.is_debugging,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Toggle Breakpoint",
                "editor.debug.action.toggleBreakpoint",
                Self::sc(kb, "editor.debug.action.toggleBreakpoint", Some("F9")),
                false,
                !ctx.has_active_editor,
            ),
            new_bp_sub,
            MenuEntry::Separator,
            MenuEntry::act(
                "Enable All Breakpoints",
                "workbench.debug.viewlet.action.enableAllBreakpoints",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Disable All Breakpoints",
                "workbench.debug.viewlet.action.disableAllBreakpoints",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Remove All Breakpoints",
                "workbench.debug.viewlet.action.removeAllBreakpoints",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Install Additional Debuggers...",
                "workbench.view.extensions",
                None,
                false,
                false,
            ),
        ]
    }

    fn build_terminal_menu(ctx: &MenuEvalContext, kb: &KeybindingService) -> Vec<MenuEntry> {
        vec![
            MenuEntry::act(
                "New Terminal",
                "workbench.action.terminal.new",
                Self::sc(kb, "workbench.action.terminal.new", Some("Ctrl+Shift+`")),
                false,
                false,
            ),
            MenuEntry::act(
                "Split Terminal",
                "workbench.action.terminal.split",
                Self::sc(kb, "workbench.action.terminal.split", Some("Ctrl+Shift+5")),
                false,
                false,
            ),
            MenuEntry::act(
                "New Terminal Window",
                "workbench.action.terminal.new",
                Some("Ctrl+Shift+Alt+`".to_string()),
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Run Task...",
                "workbench.action.tasks.runTask",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Run Build Task...",
                "workbench.action.tasks.build",
                Self::sc(kb, "workbench.action.tasks.build", Some("Ctrl+Shift+B")),
                false,
                false,
            ),
            MenuEntry::act(
                "Run Active File",
                "workbench.action.terminal.runActiveFile",
                None,
                false,
                !ctx.has_active_editor,
            ),
            MenuEntry::act(
                "Run Selected Text",
                "workbench.action.terminal.runSelectedText",
                None,
                false,
                !ctx.has_active_editor,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Show Running Tasks...",
                "workbench.action.tasks.runTask",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Restart Running Task...",
                "workbench.action.tasks.build",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Terminate Task...",
                "workbench.action.terminal.toggleTerminal",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Configure Tasks...",
                "workbench.action.tasks.configureTaskRunner",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Configure Default Build Task...",
                "workbench.action.tasks.configureTaskRunner",
                None,
                false,
                false,
            ),
        ]
    }

    fn build_help_menu(_ctx: &MenuEvalContext, kb: &KeybindingService) -> Vec<MenuEntry> {
        vec![
            MenuEntry::act("Welcome", "workbench.action.openWelcome", None, false, false),
            MenuEntry::act(
                "Show All Commands",
                "workbench.action.showCommands",
                Self::sc(kb, "workbench.action.showCommands", Some("Ctrl+Shift+P")),
                false,
                false,
            ),
            MenuEntry::act(
                "Documentation",
                "workbench.action.openWelcome",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Editor Playground",
                "workbench.action.openPlayground",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Open Walkthrough...",
                "workbench.action.openWelcome",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Show Release Notes",
                "workbench.action.showReleaseNotes",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Get Started with Accessibility Features",
                "workbench.action.openSettings",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Keyboard Shortcuts Reference",
                "workbench.action.openKeybindings",
                Self::sc(kb, "workbench.action.openKeybindings", Some("Ctrl+K Ctrl+R")),
                false,
                false,
            ),
            MenuEntry::act(
                "Video Tutorials",
                "workbench.action.openWelcome",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Tips and Tricks",
                "workbench.action.openPlayground",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Community & Discussions",
                "workbench.action.openWelcome",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Search Feature Requests",
                "workbench.action.openReportIssue",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Report Issue",
                "workbench.action.openReportIssue",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "View License",
                "workbench.action.showAboutDialog",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Privacy Statement",
                "workbench.action.showAboutDialog",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Toggle Developer Tools",
                "workbench.action.output.toggleOutput",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Open Process Explorer",
                "workbench.action.openProcessExplorer",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Check for Updates...",
                "workbench.action.checkUpdates",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "About",
                "workbench.action.showAboutDialog",
                None,
                false,
                false,
            ),
        ]
    }

    /// Context Menu #1: Activity Bar `Manage` Gear popup menu (including `Themes ▶`).
    pub fn build_gear_menu(ctx: &MenuEvalContext, kb: &KeybindingService) -> Vec<MenuEntry> {
        vec![
            MenuEntry::act(
                &format!("Profiles ({})", ctx.active_profile),
                "workbench.action.openProfiles",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Settings",
                "workbench.action.openSettings",
                Self::sc(kb, "workbench.action.openSettings", Some("Ctrl+,")),
                false,
                false,
            ),
            MenuEntry::act(
                "Extensions",
                "workbench.view.extensions",
                Self::sc(kb, "workbench.view.extensions", Some("Ctrl+Shift+X")),
                false,
                false,
            ),
            MenuEntry::act(
                "Keyboard Shortcuts",
                "workbench.action.openKeybindings",
                Self::sc(kb, "workbench.action.openKeybindings", Some("Ctrl+K Ctrl+S")),
                false,
                false,
            ),
            MenuEntry::act(
                "Snippets",
                "workbench.action.openSnippets",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Tasks",
                "workbench.action.tasks.configureTaskRunner",
                None,
                false,
                false,
            ),
            Self::build_themes_submenu(kb),
            MenuEntry::Separator,
            MenuEntry::act(
                "Backup and Sync Settings...",
                "workbench.action.settingsSync",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Command Palette...",
                "workbench.action.showCommands",
                Self::sc(kb, "workbench.action.showCommands", Some("Ctrl+Shift+P")),
                false,
                false,
            ),
            MenuEntry::act(
                "Check for Updates...",
                "workbench.action.checkUpdates",
                None,
                false,
                false,
            ),
        ]
    }

    /// Context Menu #2: Editor Right-Click Menu.
    pub fn build_editor_context_menu(
        _ctx: &MenuEvalContext,
        kb: &KeybindingService,
    ) -> Vec<MenuEntry> {
        let peek_sub = MenuEntry::sub(
            "peek",
            "Peek",
            vec![
                MenuEntry::act(
                    "Peek Definition",
                    "editor.action.revealDefinition",
                    Some("Alt+F12".to_string()),
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Peek References",
                    "editor.action.goToReferences",
                    Some("Shift+F12".to_string()),
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Peek Implementations",
                    "editor.action.goToImplementation",
                    None,
                    false,
                    false,
                ),
            ],
        );

        vec![
            MenuEntry::act(
                "Go to Definition",
                "editor.action.revealDefinition",
                Self::sc(kb, "editor.action.revealDefinition", Some("F12")),
                false,
                false,
            ),
            MenuEntry::act(
                "Go to References",
                "editor.action.goToReferences",
                Self::sc(kb, "editor.action.goToReferences", Some("Shift+F12")),
                false,
                false,
            ),
            MenuEntry::act(
                "Go to Implementations",
                "editor.action.goToImplementation",
                Self::sc(kb, "editor.action.goToImplementation", Some("Ctrl+F12")),
                false,
                false,
            ),
            peek_sub,
            MenuEntry::Separator,
            MenuEntry::act(
                "Change All Occurrences",
                "editor.action.selectHighlights",
                Self::sc(kb, "editor.action.selectHighlights", Some("Ctrl+F2")),
                false,
                false,
            ),
            MenuEntry::act(
                "Format Document",
                "editor.action.formatDocument",
                Self::sc(kb, "editor.action.formatDocument", Some("Alt+Shift+F")),
                false,
                false,
            ),
            MenuEntry::act(
                "Toggle Line Comment",
                "editor.action.commentLine",
                Self::sc(kb, "editor.action.commentLine", Some("Ctrl+/")),
                false,
                false,
            ),
            MenuEntry::act(
                "Toggle Block Comment",
                "editor.action.blockComment",
                Self::sc(kb, "editor.action.blockComment", Some("Ctrl+Shift+A")),
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Cut",
                "editor.action.cut",
                Self::sc(kb, "editor.action.cut", Some("Ctrl+X")),
                false,
                false,
            ),
            MenuEntry::act(
                "Copy",
                "editor.action.copy",
                Self::sc(kb, "editor.action.copy", Some("Ctrl+C")),
                false,
                false,
            ),
            MenuEntry::act(
                "Paste",
                "editor.action.paste",
                Self::sc(kb, "editor.action.paste", Some("Ctrl+V")),
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act(
                "Command Palette...",
                "workbench.action.showCommands",
                Self::sc(kb, "workbench.action.showCommands", Some("Ctrl+Shift+P")),
                false,
                false,
            ),
        ]
    }

    /// Context Menu #3: Editor Tab Right-Click Menu (with `Split & Move ▶`).
    pub fn build_tab_context_menu(
        group_idx: usize,
        tab_idx: usize,
        kb: &KeybindingService,
    ) -> Vec<MenuEntry> {
        let target = json!({ "group": group_idx, "tab": tab_idx });
        let split_move_sub = MenuEntry::sub(
            "split-move",
            "Split & Move",
            vec![
                MenuEntry::act(
                    "Split Up",
                    "workbench.action.splitEditorUp",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Split Down",
                    "workbench.action.splitEditorDown",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Split Left",
                    "workbench.action.splitEditorLeft",
                    None,
                    false,
                    false,
                ),
                MenuEntry::act(
                    "Split Right",
                    "workbench.action.splitEditorRight",
                    Self::sc(kb, "workbench.action.splitEditorRight", Some("Ctrl+\\")),
                    false,
                    false,
                ),
            ],
        );

        vec![
            MenuEntry::act_args(
                "tab-close",
                "Close",
                "workbench.action.closeTabAt",
                target.clone(),
                Self::sc(kb, "workbench.action.closeActiveEditor", Some("Ctrl+W")),
                false,
                false,
            ),
            MenuEntry::act_args(
                "tab-close-others",
                "Close Others",
                "workbench.action.closeOtherEditors",
                target.clone(),
                None,
                false,
                false,
            ),
            MenuEntry::act_args(
                "tab-close-right",
                "Close to the Right",
                "workbench.action.closeRightEditors",
                target.clone(),
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Close Saved",
                "workbench.action.closeSavedEditors",
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Close All",
                "workbench.action.closeAllEditors",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act("Copy Path", "file.copyPath", None, false, false),
            MenuEntry::act(
                "Copy Relative Path",
                "file.copyRelativePath",
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            split_move_sub,
        ]
    }

    /// Context Menu #4: Explorer File / Folder Right-Click Menu.
    pub fn build_explorer_context_menu(
        rel_path: &str,
        is_dir: bool,
        kb: &KeybindingService,
    ) -> Vec<MenuEntry> {
        let p = json!(rel_path);
        vec![
            MenuEntry::act_args(
                "exp-new-file",
                "New File...",
                "explorer.newFile",
                p.clone(),
                None,
                false,
                false,
            ),
            MenuEntry::act_args(
                "exp-new-folder",
                "New Folder...",
                "explorer.newFolder",
                p.clone(),
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act_args(
                "exp-open-side",
                "Open to the Side",
                "workbench.openFileToSide",
                p.clone(),
                None,
                false,
                is_dir,
            ),
            MenuEntry::act_args(
                "exp-open-term",
                "Open in Integrated Terminal",
                "workbench.action.terminal.new",
                p.clone(),
                None,
                false,
                false,
            ),
            MenuEntry::act(
                "Find in Folder...",
                "workbench.view.search",
                Self::sc(kb, "workbench.view.search", Some("Ctrl+Shift+F")),
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act_args(
                "exp-copy-path",
                "Copy Path",
                "file.copyPath",
                p.clone(),
                None,
                false,
                false,
            ),
            MenuEntry::act_args(
                "exp-copy-rel",
                "Copy Relative Path",
                "file.copyRelativePath",
                p.clone(),
                None,
                false,
                false,
            ),
            MenuEntry::Separator,
            MenuEntry::act_args(
                "exp-rename",
                "Rename...",
                "explorer.rename",
                p.clone(),
                Some("F2".to_string()),
                false,
                false,
            ),
            MenuEntry::act_args(
                "exp-delete",
                "Delete",
                "explorer.delete",
                p,
                Some("Delete".to_string()),
                false,
                false,
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count_submenus(entries: &[MenuEntry]) -> usize {
        entries
            .iter()
            .map(|e| match e {
                MenuEntry::Submenu { items, .. } => 1 + count_submenus(items),
                _ => 0,
            })
            .sum()
    }

    #[test]
    fn test_all_8_top_menus_16_submenus_and_4_context_menus() {
        let kb = KeybindingService::with_default_bindings();
        let ctx = MenuEvalContext {
            has_active_editor: true,
            can_undo: true,
            can_redo: false,
            dirty_file_count: 0,
            auto_save: true,
            word_wrap: true,
            minimap: true,
            multi_cursor_ctrl_click: false,
            ..MenuEvalContext::default()
        };

        let mut total_submenus = 0usize;
        for &name in MenuRegistry::top_bar_menus() {
            let items = MenuRegistry::build_top_menu(name, &ctx, &kb);
            assert!(!items.is_empty(), "Menu {name} should not be empty");
            total_submenus += count_submenus(&items);
        }
        // File: New Window with Profile, Open Recent, Share, Preferences, Themes (5)
        // View: Appearance + 6 nested (Activity Bar, Panel Pos, Align Panel, Tab Bar, Editor Actions, Render WS) + Editor Layout (8)
        // Go: Switch Editor, Switch Group (2)
        // Run: New Breakpoint (1)
        // Total = 16 cascading 2nd-/3rd-level submenus!
        assert_eq!(total_submenus, 16, "Expected all 16 cascading top-bar submenus");

        // Verify File dynamic states: Save All disabled when dirty_file_count == 0, Auto Save checked!
        let file = MenuRegistry::build_top_menu("File", &ctx, &kb);
        assert!(file.iter().any(|e| matches!(
            e,
            MenuEntry::Action { label, disabled: true, .. } if label == "Save All"
        )));
        assert!(file.iter().any(|e| matches!(
            e,
            MenuEntry::Action { label, checked: true, .. } if label == "Auto Save"
        )));

        // Verify Edit dynamic states: Undo enabled, Redo disabled!
        let edit = MenuRegistry::build_top_menu("Edit", &ctx, &kb);
        assert!(edit.iter().any(|e| matches!(
            e,
            MenuEntry::Action { label, disabled: false, .. } if label == "Undo"
        )));
        assert!(edit.iter().any(|e| matches!(
            e,
            MenuEntry::Action { label, disabled: true, .. } if label == "Redo"
        )));

        // Verify Selection dynamic multi-cursor toggle label!
        let sel = MenuRegistry::build_top_menu("Selection", &ctx, &kb);
        assert!(sel.iter().any(|e| matches!(
            e,
            MenuEntry::Action { label, .. } if label == "Switch to Ctrl+Click for Multi-Cursor"
        )));

        // Verify all 4 context/gear menus!
        let gear = MenuRegistry::build_gear_menu(&ctx, &kb);
        assert!(count_submenus(&gear) >= 1);
        let ed_ctx = MenuRegistry::build_editor_context_menu(&ctx, &kb);
        assert!(ed_ctx.len() >= 10);
        let tab_ctx = MenuRegistry::build_tab_context_menu(0, 0, &kb);
        assert!(count_submenus(&tab_ctx) >= 1);
        let exp_ctx = MenuRegistry::build_explorer_context_menu("src/main.rs", false, &kb);
        assert!(exp_ctx.len() >= 8);
    }
}
