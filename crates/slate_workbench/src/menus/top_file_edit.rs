//! Top-bar `File`, `Edit`, and `Selection` menus.

use serde_json::json;

use crate::keybindings::KeybindingService;

use super::{MenuEntry, MenuEvalContext, MenuRegistry};

impl MenuRegistry {
    pub(super) fn build_file_menu(ctx: &MenuEvalContext, kb: &KeybindingService) -> Vec<MenuEntry> {
        let profile_items = Self::file_profile_items(ctx);
        let recent_items = Self::file_recent_items(ctx, kb);
        let share_items = Self::file_share_items(ctx);
        let preferences_items = Self::file_preferences_items(kb);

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

    fn file_profile_items(ctx: &MenuEvalContext) -> Vec<MenuEntry> {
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
        profile_items
    }

    fn file_recent_items(ctx: &MenuEvalContext, kb: &KeybindingService) -> Vec<MenuEntry> {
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
        recent_items
    }

    fn file_share_items(ctx: &MenuEvalContext) -> Vec<MenuEntry> {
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
        share_items
    }

    fn file_preferences_items(kb: &KeybindingService) -> Vec<MenuEntry> {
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
        preferences_items
    }

    pub(super) fn build_edit_menu(ctx: &MenuEvalContext, kb: &KeybindingService) -> Vec<MenuEntry> {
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

    pub(super) fn build_selection_menu(ctx: &MenuEvalContext, kb: &KeybindingService) -> Vec<MenuEntry> {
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
}
