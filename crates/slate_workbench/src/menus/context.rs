//! Activity Bar gear menu and contextual right-click menus.

use serde_json::json;

use crate::keybindings::KeybindingService;

use super::{MenuEntry, MenuEvalContext, MenuRegistry};

impl MenuRegistry {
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
