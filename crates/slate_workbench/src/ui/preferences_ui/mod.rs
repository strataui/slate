//! Complete 1:1 Preferences UI:
//! - Modern Floating Modal Windows (with `Open JSON`, `Open in Editor Tab`, `Maximize`, `Close`)
//! - 1-Click Docked Editor Tab Mode sharing identical interactive widgets
//! - **Settings Editor**: Search + live count + Filter Funnel (`@modified`, `@ext:`, `@feature:`, `@lang:`, `@id:`),
//!   `User` / `Workspace` tabs, 2-column Hierarchical TOC with live counts, native controls, blue modified left bar + reset, JSON view
//! - **Keyboard Shortcuts Editor**: `<kbd>` tactile keycap chips, `Record Keys`, `Sort by Precedence`, inline rebinding
//! - **Profiles Editor**: Split `New Profile | ▾`, active profile checkmark, Contents checklist, Folders & Workspaces
//! - **Settings Sync Modal**: `Backup and Sync Settings` checklist + Turn On action.

mod keybindings;
mod profiles;
mod setting_controls;
mod settings;
mod sync_modal;

pub use self::keybindings::render_keybindings_panel;
pub use self::profiles::render_profiles_panel;
pub use self::settings::render_settings_panel;
pub use self::sync_modal::render_settings_sync_modal;

use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};

use crate::state::{FloatingModalKind, WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;

/// Renders the active Floating Preferences Modal Window (`Settings`, `Keyboard Shortcuts`, or `Profiles`).
pub fn render_floating_modal(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> Option<NodeBlueprint> {
    let modal = wb.floating_modal.as_ref()?;
    let bg = theme.color("editor.background", "#1f1f1f");
    let header_bg = theme.color("titleBar.activeBackground", "#181818");
    let border = theme.color("menu.border", "#454545");
    let fg = theme.color("editor.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");

    let (title, modal_kind_attr, maximized, is_json_capable, body) = match modal {
        FloatingModalKind::Settings {
            search,
            scope_workspace,
            json_mode,
            category_filter,
            filter_menu_open,
            maximized,
        } => (
            if *json_mode {
                "Settings (JSON)"
            } else {
                "Settings"
            },
            "settings",
            *maximized,
            true,
            render_settings_panel(
                handle,
                wb,
                theme,
                None,
                search,
                *scope_workspace,
                *json_mode,
                category_filter.as_deref(),
                *filter_menu_open,
            ),
        ),
        FloatingModalKind::Keybindings {
            search,
            editing_command,
            draft_chord,
            record_keys,
            sort_by_precedence,
            maximized,
        } => (
            "Keyboard Shortcuts",
            "keybindings",
            *maximized,
            false,
            render_keybindings_panel(
                handle,
                wb,
                theme,
                None,
                search,
                editing_command.as_deref(),
                draft_chord,
                *record_keys,
                *sort_by_precedence,
            ),
        ),
        FloatingModalKind::Profiles {
            selected_profile,
            new_profile_name,
            maximized,
        } => (
            "Profiles",
            "profiles",
            *maximized,
            false,
            render_profiles_panel(handle, wb, theme, None, selected_profile, new_profile_name),
        ),
    };

    let h_bg = handle.clone();
    let h_json = handle.clone();
    let h_dock = handle.clone();
    let h_max = handle.clone();
    let h_close = handle.clone();

    let mut action_btns = Vec::new();
    if is_json_capable {
        action_btns.push(NodeBlueprint::element(
            Tag::Button,
            vec!["w-7 h-7 rounded flex items-center justify-center border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer".to_string()],
            vec![
                Attribute::property("data-modal-action", "toggle-json"),
                Attribute::property("title", "Open Settings (JSON)"),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    h_json.with_mut(|st| {
                        if let Some(FloatingModalKind::Settings { ref mut json_mode, .. }) =
                            st.floating_modal
                        {
                            *json_mode = !*json_mode;
                        }
                    });
                }),
            ],
            vec![render_codicon(Codicon::OpenJson, 15.0, Some(fg))],
        ));
    }

    action_btns.push(NodeBlueprint::element(
        Tag::Button,
        vec!["w-7 h-7 rounded flex items-center justify-center border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer".to_string()],
        vec![
            Attribute::property("data-modal-action", "dock-tab"),
            Attribute::property("title", "Open in Editor Tab"),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_dock.with_mut(|st| match st.floating_modal.clone() {
                    Some(FloatingModalKind::Settings { json_mode, .. }) => {
                        st.open_settings_tab(json_mode);
                    }
                    Some(FloatingModalKind::Keybindings { .. }) => {
                        st.open_keybindings_tab();
                    }
                    Some(FloatingModalKind::Profiles { .. }) => {
                        st.open_profiles_tab();
                    }
                    None => {}
                });
            }),
        ],
        vec![render_codicon(Codicon::DockToTab, 15.0, Some(fg))],
    ));

    action_btns.push(NodeBlueprint::element(
        Tag::Button,
        vec!["w-7 h-7 rounded flex items-center justify-center border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer".to_string()],
        vec![
            Attribute::property("data-modal-action", "maximize"),
            Attribute::property("title", if maximized { "Restore" } else { "Maximize" }),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_max.with_mut(|st| match &mut st.floating_modal {
                    Some(FloatingModalKind::Settings { maximized, .. })
                    | Some(FloatingModalKind::Keybindings { maximized, .. })
                    | Some(FloatingModalKind::Profiles { maximized, .. }) => {
                        *maximized = !*maximized;
                    }
                    None => {}
                });
            }),
        ],
        vec![render_codicon(
            if maximized {
                Codicon::ChromeRestore
            } else {
                Codicon::ChromeMaximize
            },
            13.0,
            Some(fg),
        )],
    ));

    action_btns.push(NodeBlueprint::element(
        Tag::Button,
        vec!["w-7 h-7 rounded flex items-center justify-center border-0 bg-transparent hover:bg-[#e81123] hover:text-white cursor-pointer".to_string()],
        vec![
            Attribute::property("data-modal-action", "close"),
            Attribute::property("title", "Close (Esc)"),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_close.with_mut(|st| st.floating_modal = None);
            }),
        ],
        vec![render_codicon(Codicon::Close, 14.0, Some(fg))],
    ));

    let modal_size = if maximized {
        "w-[94%] h-[90%]"
    } else {
        "w-[1060px] max-w-[92%] h-[680px] max-h-[86%]"
    };

    Some(NodeBlueprint::element(
        Tag::Div,
        vec!["absolute inset-0 flex items-center justify-center z-50".to_string()],
        vec![
            Attribute::property("data-floating-modal-backdrop", modal_kind_attr),
            Attribute::property("style", "background-color: rgba(0, 0, 0, 0.45);"),
            Attribute::event_listener(EventType::Click, move |_e: Event| {
                h_bg.with_mut(|st| st.floating_modal = None);
            }),
        ],
        vec![NodeBlueprint::element(
            Tag::Div,
            vec![format!(
                "{modal_size} rounded-[8px] border shadow-2xl flex flex-col overflow-hidden"
            )],
            vec![
                Attribute::property("data-floating-modal", modal_kind_attr),
                Attribute::property(
                    "style",
                    format!("background-color: {bg}; border-color: {border}; color: {fg};"),
                ),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                }),
            ],
            vec![
                // Floating modal title bar
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["h-[38px] px-4 border-b flex items-center justify-between shrink-0 select-none".to_string()],
                    vec![Attribute::property(
                        "style",
                        format!("background-color: {header_bg}; border-color: {border};"),
                    )],
                    vec![
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["flex items-center gap-2 text-[13px] font-semibold whitespace-nowrap shrink-0".to_string()],
                            Vec::new(),
                            vec![
                                render_codicon(Codicon::SettingsGear, 15.0, Some(muted)),
                                NodeBlueprint::element(
                                    Tag::Span,
                                    vec!["whitespace-nowrap".to_string()],
                                    Vec::new(),
                                    vec![NodeBlueprint::text(title)],
                                ),
                            ],
                        ),
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["flex items-center gap-1".to_string()],
                            Vec::new(),
                            action_btns,
                        ),
                    ],
                ),
                // Modal body
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()],
                    Vec::new(),
                    vec![body],
                ),
            ],
        )],
    ))
}

pub(super) trait TagExt {
    fn div_col() -> Tag {
        Tag::Div
    }
}
impl TagExt for Tag {}
