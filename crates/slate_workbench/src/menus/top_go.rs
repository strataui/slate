//! Top-bar `Go` menu and its `Switch Editor` / `Switch Group` submenus.

use serde_json::json;

use crate::keybindings::KeybindingService;

use super::{MenuEntry, MenuEvalContext, MenuRegistry};

impl MenuRegistry {
    pub(super) fn build_go_menu(ctx: &MenuEvalContext, kb: &KeybindingService) -> Vec<MenuEntry> {
        let no_ed = !ctx.has_active_editor;
        let switch_editor_sub = Self::go_switch_editor_submenu(kb);
        let switch_group_sub = Self::go_switch_group_submenu(ctx);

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

    fn go_switch_editor_submenu(kb: &KeybindingService) -> MenuEntry {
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
        switch_editor_sub
    }

    fn go_switch_group_submenu(ctx: &MenuEvalContext) -> MenuEntry {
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
        switch_group_sub
    }
}
