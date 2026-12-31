//! Floating Overlays:
//! - Command Palette / Quick Open / Theme, Icon, Language, Snippets, Indentation, Encoding, EOL & Branch Pickers
//! - Customize Layout... Quick Pick Popover
//! - Enhanced Command Center Dropdown
//! - Floating Right-Click Context Menus (`Editor`, `Editor Tab`, `Explorer`)
//! - Notifications Toast Drawer & Floating Debug Toolbar.

mod command_palette;
mod modals;
mod palette_rows;
mod popovers;

use strata_dom::NodeBlueprint;

use crate::menus::MenuRegistry;
use crate::state::{ContextMenuKind, WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;
use crate::ui::menu_popup::render_menu_popup;
use crate::ui::preferences_ui;

use self::command_palette::render_command_palette;
use self::modals::{
    render_about_modal, render_process_explorer_modal, render_report_issue_modal,
};
use self::popovers::{
    render_command_center_dropdown, render_customize_layout_popover, render_debug_toolbar,
    render_notifications_drawer,
};

pub fn render_overlays(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> Vec<NodeBlueprint> {
    let mut nodes = Vec::new();

    if wb.debug_toolbar_visible {
        nodes.push(render_debug_toolbar(handle, theme));
    }

    if wb.command_center_open {
        nodes.push(render_command_center_dropdown(handle, wb, theme));
    }

    if wb.customize_layout_open {
        nodes.push(render_customize_layout_popover(handle, wb, theme));
    }

    if let Some(ctx_menu) = &wb.context_menu {
        let eval_ctx = wb.menu_eval_context();
        let (popup_id, entries) = match &ctx_menu.kind {
            ContextMenuKind::Editor => (
                "context-editor",
                MenuRegistry::build_editor_context_menu(&eval_ctx, &wb.keybindings),
            ),
            ContextMenuKind::Tab { group_idx, tab_idx } => (
                "context-tab",
                MenuRegistry::build_tab_context_menu(*group_idx, *tab_idx, &wb.keybindings),
            ),
            ContextMenuKind::Explorer { rel_path, is_dir } => (
                "context-explorer",
                MenuRegistry::build_explorer_context_menu(rel_path, *is_dir, &wb.keybindings),
            ),
        };
        let x = ctx_menu.x.clamp(8.0, 1100.0);
        let y = ctx_menu.y.clamp(38.0, 560.0);
        nodes.push(render_menu_popup(
            handle,
            wb,
            theme,
            &entries,
            0,
            popup_id,
            &format!("left: {x:.0}px; top: {y:.0}px;"),
            false,
        ));
    }

    if let Some(modal) = preferences_ui::render_floating_modal(handle, wb, theme) {
        nodes.push(modal);
    }

    if wb.settings_sync_open {
        nodes.push(preferences_ui::render_settings_sync_modal(handle, theme));
    }

    if wb.process_explorer_open {
        nodes.push(render_process_explorer_modal(handle, wb, theme));
    }

    if wb.about_modal_open {
        nodes.push(render_about_modal(handle, wb, theme));
    }

    if wb.report_issue_open {
        nodes.push(render_report_issue_modal(handle, wb, theme));
    }

    if wb.palette.open {
        nodes.push(render_command_palette(handle, wb, theme));
    }

    if wb.notifications_open {
        nodes.push(render_notifications_drawer(handle, wb, theme));
    }

    nodes
}
