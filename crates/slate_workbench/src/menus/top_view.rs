//! Top-bar `View` menu and its nested Appearance / Editor Layout submenus.

use serde_json::json;

use crate::keybindings::KeybindingService;

use super::{MenuEntry, MenuEvalContext, MenuRegistry};

impl MenuRegistry {
    pub(super) fn build_view_menu(ctx: &MenuEvalContext, kb: &KeybindingService) -> Vec<MenuEntry> {
        let appearance_sub = Self::view_appearance_submenu(ctx, kb);
        let editor_layout_sub = Self::view_editor_layout_submenu(ctx, kb);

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

    fn view_activity_bar_pos_submenu(ctx: &MenuEvalContext) -> MenuEntry {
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
        activity_pos_sub
    }

    fn view_panel_pos_submenu(ctx: &MenuEvalContext) -> MenuEntry {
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
        panel_pos_sub
    }

    fn view_align_panel_submenu(ctx: &MenuEvalContext) -> MenuEntry {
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
        align_panel_sub
    }

    fn view_tab_bar_submenu(ctx: &MenuEvalContext) -> MenuEntry {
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
        tab_bar_sub
    }

    fn view_editor_actions_submenu(ctx: &MenuEvalContext) -> MenuEntry {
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
        editor_actions_sub
    }

    fn view_render_whitespace_submenu(ctx: &MenuEvalContext) -> MenuEntry {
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
        render_ws_sub
    }

    fn view_appearance_submenu(ctx: &MenuEvalContext, kb: &KeybindingService) -> MenuEntry {
        let activity_pos_sub = Self::view_activity_bar_pos_submenu(ctx);
        let panel_pos_sub = Self::view_panel_pos_submenu(ctx);
        let align_panel_sub = Self::view_align_panel_submenu(ctx);
        let tab_bar_sub = Self::view_tab_bar_submenu(ctx);
        let editor_actions_sub = Self::view_editor_actions_submenu(ctx);
        let render_ws_sub = Self::view_render_whitespace_submenu(ctx);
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
        appearance_sub
    }

    fn view_editor_layout_submenu(ctx: &MenuEvalContext, kb: &KeybindingService) -> MenuEntry {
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
        editor_layout_sub
    }
}
