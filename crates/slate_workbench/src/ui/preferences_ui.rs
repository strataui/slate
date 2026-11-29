//! Complete 1:1 VS Code Preferences UI:
//! - Modern Floating Modal Windows (with `Open JSON`, `Open in Editor Tab`, `Maximize`, `Close`)
//! - 1-Click Docked Editor Tab Mode sharing identical interactive widgets
//! - **Settings Editor**: Search + live count + Filter Funnel (`@modified`, `@ext:`, `@feature:`, `@lang:`, `@id:`),
//!   `User` / `Workspace` tabs, 2-column Hierarchical TOC with live counts, native controls, blue modified left bar + reset, JSON view
//! - **Keyboard Shortcuts Editor**: `<kbd>` tactile keycap chips, `Record Keys`, `Sort by Precedence`, inline rebinding
//! - **Profiles Editor**: Split `New Profile | ▾`, active profile checkmark, Contents checklist, Folders & Workspaces
//! - **Settings Sync Modal**: `Backup and Sync Settings` checklist + Turn On action.

use serde_json::{json, Value};
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};
use slate_plugin_api::NotificationLevel;

use crate::keybindings::{KeybindingLayer, KeybindingRule};
use crate::settings::{SettingScope, SettingSchema, SettingType, SettingsService};
use crate::state::{FloatingModalKind, TabContent, WorkbenchHandle, WorkbenchState};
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

/// Renders the complete interactive Settings Editor (shared between Floating Modal and Docked Tab).
#[allow(clippy::too_many_arguments)]
pub fn render_settings_panel(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
    tab_group_idx: Option<usize>,
    search: &str,
    scope_workspace: bool,
    json_mode: bool,
    category_filter: Option<&str>,
    filter_menu_open: bool,
) -> NodeBlueprint {
    let fg = theme.color("editor.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");
    let border = theme.color("tab.border", "#2b2b2b");
    let input_bg = theme.color("input.background", "#313131");
    let input_border = theme.color("input.border", "#3c3c3c");
    let menu_bg = theme.color("menu.background", "#1f1f1f");
    let menu_border = theme.color("menu.border", "#454545");
    let accent = theme.color("focusBorder", "#0078d4");
    let scope = if scope_workspace {
        SettingScope::Workspace
    } else {
        SettingScope::User
    };

    let matched_all = wb.settings.search_schemas(search);
    let active_cat = category_filter.unwrap_or("Commonly Used");

    let filtered: Vec<&SettingSchema> = matched_all
        .iter()
        .filter(|s| {
            if !search.trim().is_empty() && category_filter.is_none() {
                return true;
            }
            if active_cat == "Commonly Used" {
                SettingsService::COMMONLY_USED_KEYS.contains(&s.key.as_str())
            } else {
                s.category == active_cat || s.category.starts_with(&format!("{active_cat}/"))
            }
        })
        .collect();

    // Search input + Filter Funnel dropdown + User/Workspace tabs
    let h_search = handle.clone();
    let h_funnel = handle.clone();
    let h_user = handle.clone();
    let h_ws = handle.clone();
    let h_json = handle.clone();

    let mut funnel_kids = vec![NodeBlueprint::element(
        Tag::Button,
        vec!["h-[28px] px-2.5 rounded border flex items-center gap-1 text-[12px] cursor-pointer whitespace-nowrap shrink-0".to_string()],
        vec![
            Attribute::property("data-settings-filter-btn", "true"),
            Attribute::property("title", "Filter Settings (@modified, @ext:, @feature:, @lang:, @id:)"),
            Attribute::property(
                "style",
                format!("background-color: {input_bg}; border-color: {input_border}; color: {fg};"),
            ),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_funnel.with_mut(|st| {
                    if let Some(FloatingModalKind::Settings {
                        ref mut filter_menu_open,
                        ..
                    }) = st.floating_modal
                    {
                        *filter_menu_open = !*filter_menu_open;
                    }
                });
            }),
        ],
        vec![
            render_codicon(Codicon::Filter, 14.0, Some(fg)),
            NodeBlueprint::element(
                Tag::Span,
                vec!["whitespace-nowrap".to_string()],
                Vec::new(),
                vec![NodeBlueprint::text("Filter")],
            ),
        ],
    )];

    if filter_menu_open {
        let presets: &[(&str, &str)] = &[
            ("Modified", "@modified"),
            ("Extension Settings", "@ext:core"),
            ("Feature: Terminal", "@feature:terminal"),
            ("Feature: Debug", "@feature:debug"),
            ("Feature: Explorer", "@feature:explorer"),
            ("Language Specific (Rust)", "@lang:rust"),
            ("Setting ID (editor.fontSize)", "@id:editor.fontSize"),
        ];
        let mut f_rows = Vec::new();
        for &(label, tok) in presets {
            let h = handle.clone();
            let tok_s = tok.to_string();
            f_rows.push(NodeBlueprint::element(
                Tag::Button,
                vec!["mx-1 px-2 h-[24px] rounded-[4px] flex items-center justify-between text-[12px] border-0 bg-transparent cursor-pointer hover:bg-[#04395e] hover:text-white".to_string()],
                vec![
                    Attribute::property("data-settings-filter-opt", tok),
                    Attribute::property("style", format!("color: {fg};")),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        let q = tok_s.clone();
                        h.with_mut(|st| {
                            if let Some(FloatingModalKind::Settings {
                                ref mut search,
                                ref mut category_filter,
                                ref mut filter_menu_open,
                                ..
                            }) = st.floating_modal
                            {
                                *search = q;
                                *category_filter = None;
                                *filter_menu_open = false;
                            }
                        });
                    }),
                ],
                vec![
                    NodeBlueprint::text(label),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["text-[11px] font-mono ml-4".to_string()],
                        vec![Attribute::property("style", format!("color: {muted};"))],
                        vec![NodeBlueprint::text(tok)],
                    ),
                ],
            ));
        }
        funnel_kids.push(NodeBlueprint::element(
            Tag::Div,
            vec!["absolute right-0 top-[32px] w-[270px] py-1 rounded-[5px] border shadow-2xl z-[60] flex flex-col".to_string()],
            vec![
                Attribute::property("data-settings-filter-menu", "true"),
                Attribute::property(
                    "style",
                    format!("background-color: {menu_bg}; border-color: {menu_border};"),
                ),
                Attribute::event_listener(EventType::Click, move |e: Event| e.stop_propagation()),
            ],
            f_rows,
        ));
    }

    let header = NodeBlueprint::element(
        Tag::Div,
        vec!["px-5 pt-3 pb-2 border-b flex flex-col gap-2.5 shrink-0".to_string()],
        vec![Attribute::property("style", format!("border-color: {border};"))],
        vec![
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center gap-2".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Input,
                        vec!["flex-1 h-[28px] px-2.5 rounded border text-[13px] outline-none".to_string()],
                        vec![
                            Attribute::property("id", "settings-search-input"),
                            Attribute::property("type", "text"),
                            Attribute::property("placeholder", "Search settings (e.g. @modified, @feature:terminal, fontSize)"),
                            Attribute::property("value", search.to_string()),
                            Attribute::property(
                                "style",
                                format!("background-color: {input_bg}; color: {fg}; border-color: {input_border};"),
                            ),
                            Attribute::value_listener(EventType::Input, move |val: String| {
                                h_search.with_mut(|st| {
                                    if let Some(g_idx) = tab_group_idx {
                                        if let Some(tab) = st.groups.get_mut(g_idx).and_then(|g| g.active_mut()) {
                                            if let TabContent::Settings { ref mut search, ref mut category_filter, .. } = tab.content {
                                                *search = val;
                                                *category_filter = None;
                                            }
                                        }
                                    } else if let Some(FloatingModalKind::Settings { ref mut search, ref mut category_filter, .. }) = st.floating_modal {
                                        *search = val;
                                        *category_filter = None;
                                    }
                                });
                            }),
                        ],
                        Vec::new(),
                    ),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["text-[11px] px-2 py-1 rounded whitespace-nowrap shrink-0".to_string()],
                        vec![
                            Attribute::property("data-settings-count", matched_all.len().to_string()),
                            Attribute::property("style", format!("color: {muted}; background-color: {input_bg};")),
                        ],
                        vec![NodeBlueprint::text(format!("{} Settings Found", matched_all.len()))],
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["relative shrink-0".to_string()],
                        Vec::new(),
                        funnel_kids,
                    ),
                ],
            ),
            // Scope strip: User | Workspace + JSON toggle (when docked tab)
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center justify-between".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex items-center gap-4".to_string()],
                        Vec::new(),
                        vec![
                            NodeBlueprint::element(
                                Tag::Button,
                                vec!["pb-1 text-[12px] font-semibold border-0 border-b-2 bg-transparent cursor-pointer".to_string()],
                                vec![
                                    Attribute::property("data-settings-scope", "user"),
                                    Attribute::property(
                                        "style",
                                        format!(
                                            "color: {}; border-color: {};",
                                            if !scope_workspace { "#ffffff" } else { muted },
                                            if !scope_workspace { accent } else { "transparent" }
                                        ),
                                    ),
                                    Attribute::event_listener(EventType::Click, move |e: Event| {
                                        e.stop_propagation();
                                        h_user.with_mut(|st| {
                                            if let Some(g_idx) = tab_group_idx {
                                                if let Some(tab) = st.groups.get_mut(g_idx).and_then(|g| g.active_mut()) {
                                                    if let TabContent::Settings { ref mut scope_workspace, .. } = tab.content {
                                                        *scope_workspace = false;
                                                    }
                                                }
                                            } else if let Some(FloatingModalKind::Settings { ref mut scope_workspace, .. }) = st.floating_modal {
                                                *scope_workspace = false;
                                            }
                                        });
                                    }),
                                ],
                                vec![NodeBlueprint::text("User")],
                            ),
                            NodeBlueprint::element(
                                Tag::Button,
                                vec!["pb-1 text-[12px] font-semibold border-0 border-b-2 bg-transparent cursor-pointer".to_string()],
                                vec![
                                    Attribute::property("data-settings-scope", "workspace"),
                                    Attribute::property(
                                        "style",
                                        format!(
                                            "color: {}; border-color: {};",
                                            if scope_workspace { "#ffffff" } else { muted },
                                            if scope_workspace { accent } else { "transparent" }
                                        ),
                                    ),
                                    Attribute::event_listener(EventType::Click, move |e: Event| {
                                        e.stop_propagation();
                                        h_ws.with_mut(|st| {
                                            if let Some(g_idx) = tab_group_idx {
                                                if let Some(tab) = st.groups.get_mut(g_idx).and_then(|g| g.active_mut()) {
                                                    if let TabContent::Settings { ref mut scope_workspace, .. } = tab.content {
                                                        *scope_workspace = true;
                                                    }
                                                }
                                            } else if let Some(FloatingModalKind::Settings { ref mut scope_workspace, .. }) = st.floating_modal {
                                                *scope_workspace = true;
                                            }
                                        });
                                    }),
                                ],
                                vec![NodeBlueprint::text("Workspace")],
                            ),
                        ],
                    ),
                    NodeBlueprint::element(
                        Tag::Button,
                        vec!["px-2 py-0.5 rounded text-[11px] flex items-center gap-1 border bg-transparent cursor-pointer hover:bg-[#2a2d2e] whitespace-nowrap shrink-0".to_string()],
                        vec![
                            Attribute::property("data-settings-json-toggle", "true"),
                            Attribute::property("style", format!("border-color: {input_border}; color: {fg};")),
                            Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                h_json.with_mut(|st| {
                                    if let Some(g_idx) = tab_group_idx {
                                        if let Some(tab) = st.groups.get_mut(g_idx).and_then(|g| g.active_mut()) {
                                            if let TabContent::Settings { ref mut json_mode, .. } = tab.content {
                                                *json_mode = !*json_mode;
                                            }
                                        }
                                    } else if let Some(FloatingModalKind::Settings { ref mut json_mode, .. }) = st.floating_modal {
                                        *json_mode = !*json_mode;
                                    }
                                });
                            }),
                        ],
                        vec![
                            render_codicon(Codicon::OpenJson, 12.0, Some(fg)),
                            NodeBlueprint::text(if json_mode { "Open UI" } else { "Open JSON" }),
                        ],
                    ),
                ],
            ),
        ],
    );

    if json_mode {
        let raw_json = wb
            .settings
            .export_json(scope_workspace)
            .unwrap_or_else(|_| "{}".to_string());
        let json_lines: Vec<NodeBlueprint> = raw_json
            .lines()
            .enumerate()
            .map(|(idx, ln)| {
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex items-center font-mono text-[12px] leading-[20px]".to_string()],
                    Vec::new(),
                    vec![
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["w-9 pr-3 text-right select-none shrink-0".to_string()],
                            vec![Attribute::property("style", format!("color: {muted};"))],
                            vec![NodeBlueprint::text((idx + 1).to_string())],
                        ),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["whitespace-pre select-text".to_string()],
                            vec![Attribute::property("style", format!("color: {fg};"))],
                            vec![NodeBlueprint::text(ln.to_string())],
                        ),
                    ],
                )
            })
            .collect();
        return NodeBlueprint::element(
            Tag::Div,
            vec!["flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()],
            vec![Attribute::property("data-settings-json-view", "true")],
            vec![
                header,
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex-1 p-4 overflow-auto flex flex-col".to_string()],
                    Vec::new(),
                    json_lines,
                ),
            ],
        );
    }

    // Left 215px Hierarchical TOC with live counts
    let mut toc_rows = Vec::new();
    for (root_cat, children) in SettingsService::toc_tree() {
        let root_count = if root_cat == "Commonly Used" {
            matched_all
                .iter()
                .filter(|s| SettingsService::COMMONLY_USED_KEYS.contains(&s.key.as_str()))
                .count()
        } else {
            matched_all
                .iter()
                .filter(|s| s.category == root_cat || s.category.starts_with(&format!("{root_cat}/")))
                .count()
        };
        let is_selected = active_cat == root_cat && (search.trim().is_empty() || category_filter.is_some());
        let h_cat = handle.clone();
        let cat_s = root_cat.to_string();
        toc_rows.push(NodeBlueprint::element(
            Tag::Button,
            vec!["w-full px-3 h-[24px] flex items-center justify-between text-left text-[12px] border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e]".to_string()],
            vec![
                Attribute::property("data-settings-toc", root_cat),
                Attribute::property(
                    "style",
                    format!(
                        "color: {}; font-weight: {}; background-color: {};",
                        if is_selected { "#ffffff" } else { fg },
                        if is_selected { "600" } else { "400" },
                        if is_selected { "#04395e" } else { "transparent" }
                    ),
                ),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    let c = cat_s.clone();
                    h_cat.with_mut(|st| {
                        if let Some(g_idx) = tab_group_idx {
                            if let Some(tab) = st.groups.get_mut(g_idx).and_then(|g| g.active_mut()) {
                                if let TabContent::Settings { ref mut category_filter, .. } = tab.content {
                                    *category_filter = Some(c);
                                }
                            }
                        } else if let Some(FloatingModalKind::Settings { ref mut category_filter, .. }) = st.floating_modal {
                            *category_filter = Some(c);
                        }
                    });
                }),
            ],
            vec![
                NodeBlueprint::text(root_cat),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["text-[10px]".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(root_count.to_string())],
                ),
            ],
        ));

        for sub in children {
            let sub_label = sub.split('/').next_back().unwrap_or(sub);
            let sub_count = matched_all.iter().filter(|s| s.category == sub).count();
            let sub_sel = active_cat == sub;
            let h_sub = handle.clone();
            let sub_s = sub.to_string();
            toc_rows.push(NodeBlueprint::element(
                Tag::Button,
                vec!["w-full pl-6 pr-3 h-[22px] flex items-center justify-between text-left text-[12px] border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e]".to_string()],
                vec![
                    Attribute::property("data-settings-toc", sub),
                    Attribute::property(
                        "style",
                        format!(
                            "color: {}; background-color: {};",
                            if sub_sel { "#ffffff" } else { muted },
                            if sub_sel { "#04395e" } else { "transparent" }
                        ),
                    ),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        let c = sub_s.clone();
                        h_sub.with_mut(|st| {
                            if let Some(g_idx) = tab_group_idx {
                                if let Some(tab) = st.groups.get_mut(g_idx).and_then(|g| g.active_mut()) {
                                    if let TabContent::Settings { ref mut category_filter, .. } = tab.content {
                                        *category_filter = Some(c);
                                    }
                                }
                            } else if let Some(FloatingModalKind::Settings { ref mut category_filter, .. }) = st.floating_modal {
                                *category_filter = Some(c);
                            }
                        });
                    }),
                ],
                vec![
                    NodeBlueprint::text(sub_label),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["text-[10px]".to_string()],
                        vec![Attribute::property("style", format!("color: {muted};"))],
                        vec![NodeBlueprint::text(sub_count.to_string())],
                    ),
                ],
            ));
        }
    }

    // Right Scrollable Settings Cards
    let mut cards = Vec::new();
    for schema in filtered {
        let cur_val = wb
            .settings
            .get(&schema.key, None)
            .unwrap_or_else(|| schema.default_value.clone());
        let is_mod = wb.settings.is_modified(&scope, &schema.key);
        let key_prefix = schema.key.split('.').next().unwrap_or("");
        let scope_c = scope.clone();

        let control = match &schema.setting_type {
            SettingType::Boolean => {
                let checked = cur_val.as_bool().unwrap_or(false);
                let h = handle.clone();
                let k = schema.key.clone();
                let sc = scope_c.clone();
                NodeBlueprint::element(
                    Tag::Button,
                    vec!["flex items-center gap-2 border-0 bg-transparent cursor-pointer p-0 text-left".to_string()],
                    vec![
                        Attribute::property("data-setting-control", schema.key.clone()),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            let next = !checked;
                            let kk = k.clone();
                            let s = sc.clone();
                            h.with_mut(|st| apply_setting_value(st, s, &kk, json!(next)));
                        }),
                    ],
                    vec![
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["w-4 h-4 rounded-[3px] border flex items-center justify-center shrink-0".to_string()],
                            vec![Attribute::property(
                                "style",
                                format!(
                                    "background-color: {}; border-color: {};",
                                    if checked { accent } else { input_bg },
                                    if checked { accent } else { input_border }
                                ),
                            )],
                            if checked {
                                vec![render_codicon(Codicon::Check, 11.0, Some("#ffffff"))]
                            } else {
                                Vec::new()
                            },
                        ),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["text-[12px]".to_string()],
                            vec![Attribute::property("style", format!("color: {fg};"))],
                            vec![NodeBlueprint::text(schema.description.clone())],
                        ),
                    ],
                )
            }
            SettingType::Enum(variants) => {
                let active_v = cur_val.as_str().unwrap_or("");
                let mut pills = Vec::new();
                for opt in variants {
                    let is_act = opt == active_v;
                    let h = handle.clone();
                    let k = schema.key.clone();
                    let sc = scope_c.clone();
                    let v = opt.clone();
                    pills.push(NodeBlueprint::element(
                        Tag::Button,
                        vec!["px-2.5 h-[24px] rounded border text-[12px] cursor-pointer".to_string()],
                        vec![
                            Attribute::property("data-setting-opt", format!("{}={}", schema.key, opt)),
                            Attribute::property(
                                "style",
                                format!(
                                    "background-color: {}; border-color: {}; color: {};",
                                    if is_act { "#04395e" } else { input_bg },
                                    if is_act { accent } else { input_border },
                                    if is_act { "#ffffff" } else { fg }
                                ),
                            ),
                            Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                let kk = k.clone();
                                let vv = v.clone();
                                let s = sc.clone();
                                h.with_mut(|st| apply_setting_value(st, s, &kk, json!(vv)));
                            }),
                        ],
                        vec![NodeBlueprint::text(opt.clone())],
                    ));
                }
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex flex-wrap items-center gap-1.5 mt-1".to_string()],
                    Vec::new(),
                    pills,
                )
            }
            SettingType::Integer { min, max } => {
                let n = cur_val.as_i64().unwrap_or(0);
                let lo = min.unwrap_or(i64::MIN);
                let hi = max.unwrap_or(i64::MAX);
                let h_dec = handle.clone();
                let h_inc = handle.clone();
                let k1 = schema.key.clone();
                let k2 = schema.key.clone();
                let s1 = scope_c.clone();
                let s2 = scope_c.clone();
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex items-center gap-1.5 mt-1".to_string()],
                    Vec::new(),
                    vec![
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["w-6 h-6 rounded border text-[12px] cursor-pointer".to_string()],
                            vec![
                                Attribute::property("style", format!("background-color: {input_bg}; border-color: {input_border}; color: {fg};")),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    let next = (n - 1).max(lo);
                                    h_dec.with_mut(|st| apply_setting_value(st, s1.clone(), &k1, json!(next)));
                                }),
                            ],
                            vec![NodeBlueprint::text("-")],
                        ),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["px-3 h-6 rounded border font-mono text-[12px] flex items-center".to_string()],
                            vec![
                                Attribute::property("data-setting-val", schema.key.clone()),
                                Attribute::property("style", format!("background-color: {input_bg}; border-color: {input_border}; color: {fg};")),
                            ],
                            vec![NodeBlueprint::text(n.to_string())],
                        ),
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["w-6 h-6 rounded border text-[12px] cursor-pointer".to_string()],
                            vec![
                                Attribute::property("style", format!("background-color: {input_bg}; border-color: {input_border}; color: {fg};")),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    let next = (n + 1).min(hi);
                                    h_inc.with_mut(|st| apply_setting_value(st, s2.clone(), &k2, json!(next)));
                                }),
                            ],
                            vec![NodeBlueprint::text("+")],
                        ),
                    ],
                )
            }
            _ => {
                let s_val = cur_val.as_str().unwrap_or("").to_string();
                let h = handle.clone();
                let k = schema.key.clone();
                let sc = scope_c.clone();
                NodeBlueprint::element(
                    Tag::Input,
                    vec!["w-[360px] max-w-full h-[26px] px-2 mt-1 rounded border text-[12px] outline-none".to_string()],
                    vec![
                        Attribute::property("type", "text"),
                        Attribute::property("value", s_val),
                        Attribute::property("style", format!("background-color: {input_bg}; border-color: {input_border}; color: {fg};")),
                        Attribute::value_listener(EventType::Input, move |val: String| {
                            h.with_mut(|st| apply_setting_value(st, sc.clone(), &k, json!(val)));
                        }),
                    ],
                    Vec::new(),
                )
            }
        };

        let mut header_row = vec![
            NodeBlueprint::element(
                Tag::Span,
                vec!["text-[12px]".to_string()],
                vec![Attribute::property("style", format!("color: {muted};"))],
                vec![NodeBlueprint::text(format!("{key_prefix}: "))],
            ),
            NodeBlueprint::element(
                Tag::Span,
                vec!["text-[13px] font-semibold".to_string()],
                vec![Attribute::property("style", "color: #ffffff;")],
                vec![NodeBlueprint::text(schema.title.clone())],
            ),
            NodeBlueprint::element(
                Tag::Span,
                vec!["ml-2 text-[11px] font-mono".to_string()],
                vec![Attribute::property("style", format!("color: {muted};"))],
                vec![NodeBlueprint::text(schema.key.clone())],
            ),
        ];

        if is_mod {
            let h_reset = handle.clone();
            let k_reset = schema.key.clone();
            let s_reset = scope.clone();
            header_row.push(NodeBlueprint::element(
                Tag::Button,
                vec!["ml-auto px-2 h-5 rounded text-[11px] border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer".to_string()],
                vec![
                    Attribute::property("data-setting-reset", schema.key.clone()),
                    Attribute::property("title", "Reset Setting to Default"),
                    Attribute::property("style", format!("color: {accent};")),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_reset.with_mut(|st| {
                            st.settings.reset_setting(s_reset.clone(), &k_reset);
                            st.sync_all_editors_preferences();
                        });
                    }),
                ],
                vec![NodeBlueprint::text("↺ Reset")],
            ));
        }

        let mut card_kids = vec![NodeBlueprint::element(
            Tag::Div,
            vec!["flex items-center flex-wrap gap-0.5".to_string()],
            Vec::new(),
            header_row,
        )];
        if !matches!(schema.setting_type, SettingType::Boolean) {
            card_kids.push(NodeBlueprint::element(
                Tag::Div,
                vec!["text-[12px] mt-0.5".to_string()],
                vec![Attribute::property("style", format!("color: {muted};"))],
                vec![NodeBlueprint::text(schema.description.clone())],
            ));
        }
        card_kids.push(control);

        cards.push(NodeBlueprint::element(
            Tag::Div,
            vec!["px-4 py-3 border-l-2 flex flex-col gap-1".to_string()],
            vec![
                Attribute::property("data-setting-card", schema.key.clone()),
                Attribute::property("data-modified", if is_mod { "true" } else { "false" }),
                Attribute::property(
                    "style",
                    format!(
                        "border-color: {};",
                        if is_mod { accent } else { "transparent" }
                    ),
                ),
            ],
            card_kids,
        ));
    }

    if cards.is_empty() {
        cards.push(NodeBlueprint::element(
            Tag::Div,
            vec!["p-6 text-[13px]".to_string()],
            vec![Attribute::property("style", format!("color: {muted};"))],
            vec![NodeBlueprint::text("No settings match your current search filter.")],
        ));
    }

    NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()],
        vec![Attribute::property("data-settings-editor", "true")],
        vec![
            header,
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-0 min-h-0 flex flex-row overflow-hidden".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["w-[215px] h-full border-r py-2 overflow-y-auto shrink-0 flex flex-col".to_string()],
                        vec![Attribute::property("style", format!("border-color: {border};"))],
                        toc_rows,
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex-1 h-full overflow-y-auto px-4 py-2 flex flex-col gap-1".to_string()],
                        Vec::new(),
                        cards,
                    ),
                ],
            ),
        ],
    )
}

fn apply_setting_value(st: &mut WorkbenchState, scope: SettingScope, key: &str, val: Value) {
    st.settings.set(scope, key, val.clone());
    match key {
        "workbench.colorTheme" => {
            if let Some(name) = val.as_str() {
                st.select_theme(name);
            }
        }
        "workbench.iconTheme" => {
            if let Some(id) = val.as_str() {
                st.icon_theme = slate_icons::FileIconTheme::from_id(id);
            }
        }
        "workbench.sideBar.location" => {
            st.primary_sidebar_right = val.as_str() == Some("right");
        }
        "workbench.activityBar.location" => {
            if let Some(pos) = val.as_str() {
                st.activity_bar_position = pos.to_string();
            }
        }
        "files.autoSave" => {
            st.auto_save = val.as_str() != Some("off");
        }
        "editor.multiCursorModifier" => {
            st.multi_cursor_ctrl_click = val.as_str() == Some("ctrlCmd");
            st.sync_all_editors_preferences();
        }
        _ => {
            st.sync_all_editors_preferences();
        }
    }
}

/// Renders tactile `<kbd>` keycap chips for a formatted chord like `"Ctrl+K Ctrl+S"`.
fn render_kbd_chord(chord: &str, fg: &str) -> NodeBlueprint {
    let mut chips = Vec::new();
    for (s_idx, stroke) in chord.split_whitespace().enumerate() {
        if s_idx > 0 {
            chips.push(NodeBlueprint::element(
                Tag::Span,
                vec!["mx-1 text-[11px] opacity-50".to_string()],
                Vec::new(),
                vec![NodeBlueprint::text(" ")],
            ));
        }
        for (p_idx, part) in stroke.split('+').enumerate() {
            if p_idx > 0 {
                chips.push(NodeBlueprint::element(
                    Tag::Span,
                    vec!["mx-0.5 text-[11px] opacity-60".to_string()],
                    Vec::new(),
                    vec![NodeBlueprint::text("+")],
                ));
            }
            chips.push(NodeBlueprint::element(
                Tag::Span,
                vec!["px-1.5 py-[1px] rounded-[3px] border text-[11px] font-mono leading-tight".to_string()],
                vec![Attribute::property(
                    "style",
                    format!(
                        "background-color: #2d2d2d; border-color: #4a4a4a; color: {fg};"
                    ),
                )],
                vec![NodeBlueprint::text(part.to_string())],
            ));
        }
    }
    NodeBlueprint::element(
        Tag::Div,
        vec!["flex items-center flex-wrap".to_string()],
        Vec::new(),
        chips,
    )
}

/// Renders the complete interactive Keyboard Shortcuts Editor (`<kbd>` chips, Record Keys, Sort by Precedence).
#[allow(clippy::too_many_arguments)]
pub fn render_keybindings_panel(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
    tab_group_idx: Option<usize>,
    search: &str,
    editing_command: Option<&str>,
    draft_chord: &str,
    record_keys: bool,
    sort_by_precedence: bool,
) -> NodeBlueprint {
    let fg = theme.color("editor.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");
    let border = theme.color("tab.border", "#2b2b2b");
    let input_bg = theme.color("input.background", "#313131");
    let input_border = theme.color("input.border", "#3c3c3c");
    let accent = theme.color("focusBorder", "#0078d4");

    let mut rules = wb.keybindings.resolved_rules();
    if sort_by_precedence {
        rules.sort_by(|a, b| b.layer.cmp(&a.layer).then_with(|| a.command.cmp(&b.command)));
    } else {
        rules.sort_by(|a, b| a.command.cmp(&b.command));
    }

    let q_clean = search.trim().trim_matches('"').to_ascii_lowercase();
    let filtered: Vec<KeybindingRule> = rules
        .into_iter()
        .filter(|r| {
            if q_clean.is_empty() {
                return true;
            }
            r.command.to_ascii_lowercase().contains(&q_clean)
                || r.key.to_ascii_lowercase().contains(&q_clean)
                || r.when
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .contains(&q_clean)
        })
        .take(80)
        .collect();

    let h_search = handle.clone();
    let h_rec = handle.clone();
    let h_sort = handle.clone();

    let toolbar = NodeBlueprint::element(
        Tag::Div,
        vec!["px-5 py-3 border-b flex items-center gap-2 shrink-0".to_string()],
        vec![Attribute::property("style", format!("border-color: {border};"))],
        vec![
            NodeBlueprint::element(
                Tag::Input,
                vec!["flex-1 h-[28px] px-2.5 rounded border text-[13px] outline-none".to_string()],
                vec![
                    Attribute::property("id", "keybindings-search-input"),
                    Attribute::property("type", "text"),
                    Attribute::property(
                        "placeholder",
                        if record_keys {
                            "Recording keys... Press any shortcut combo!"
                        } else {
                            "Type to search in keybindings"
                        },
                    ),
                    Attribute::property("value", search.to_string()),
                    Attribute::property(
                        "style",
                        format!(
                            "background-color: {input_bg}; color: {fg}; border-color: {};",
                            if record_keys { accent } else { input_border }
                        ),
                    ),
                    Attribute::value_listener(EventType::Input, move |val: String| {
                        h_search.with_mut(|st| {
                            if let Some(g_idx) = tab_group_idx {
                                if let Some(tab) = st.groups.get_mut(g_idx).and_then(|g| g.active_mut()) {
                                    if let TabContent::Keybindings { ref mut search, .. } = tab.content {
                                        *search = val;
                                    }
                                }
                            } else if let Some(FloatingModalKind::Keybindings { ref mut search, .. }) = st.floating_modal {
                                *search = val;
                            }
                        });
                    }),
                ],
                Vec::new(),
            ),
            NodeBlueprint::element(
                Tag::Button,
                vec!["h-[28px] px-2.5 rounded border flex items-center gap-1.5 text-[12px] cursor-pointer whitespace-nowrap shrink-0".to_string()],
                vec![
                    Attribute::property("data-kb-record", if record_keys { "true" } else { "false" }),
                    Attribute::property("title", "Record Keys"),
                    Attribute::property(
                        "style",
                        format!(
                            "background-color: {}; border-color: {}; color: {};",
                            if record_keys { "#04395e" } else { input_bg },
                            if record_keys { accent } else { input_border },
                            if record_keys { "#ffffff" } else { fg }
                        ),
                    ),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_rec.with_mut(|st| {
                            if let Some(FloatingModalKind::Keybindings { ref mut record_keys, .. }) = st.floating_modal {
                                *record_keys = !*record_keys;
                            }
                        });
                    }),
                ],
                vec![
                    render_codicon(Codicon::RecordKeys, 14.0, Some(if record_keys { "#ffffff" } else { fg })),
                    NodeBlueprint::text("Record Keys"),
                ],
            ),
            NodeBlueprint::element(
                Tag::Button,
                vec!["h-[28px] px-2.5 rounded border flex items-center gap-1.5 text-[12px] cursor-pointer whitespace-nowrap shrink-0".to_string()],
                vec![
                    Attribute::property("data-kb-sort", if sort_by_precedence { "true" } else { "false" }),
                    Attribute::property("title", "Sort by Precedence"),
                    Attribute::property(
                        "style",
                        format!(
                            "background-color: {}; border-color: {}; color: {};",
                            if sort_by_precedence { "#04395e" } else { input_bg },
                            if sort_by_precedence { accent } else { input_border },
                            if sort_by_precedence { "#ffffff" } else { fg }
                        ),
                    ),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_sort.with_mut(|st| {
                            if let Some(FloatingModalKind::Keybindings { ref mut sort_by_precedence, .. }) = st.floating_modal {
                                *sort_by_precedence = !*sort_by_precedence;
                            }
                        });
                    }),
                ],
                vec![
                    render_codicon(Codicon::SortPrecedence, 14.0, Some(if sort_by_precedence { "#ffffff" } else { fg })),
                    NodeBlueprint::text("Precedence"),
                ],
            ),
        ],
    );

    let mut table_rows = vec![NodeBlueprint::element(
        Tag::Div,
        vec!["px-5 py-1.5 border-b grid grid-cols-12 text-[11px] font-semibold uppercase tracking-wide shrink-0".to_string()],
        vec![Attribute::property("style", format!("border-color: {border}; color: {muted};"))],
        vec![
            NodeBlueprint::element(Tag::Span, vec!["col-span-5".to_string()], Vec::new(), vec![NodeBlueprint::text("Command")]),
            NodeBlueprint::element(Tag::Span, vec!["col-span-3".to_string()], Vec::new(), vec![NodeBlueprint::text("Keybinding")]),
            NodeBlueprint::element(Tag::Span, vec!["col-span-2".to_string()], Vec::new(), vec![NodeBlueprint::text("When")]),
            NodeBlueprint::element(Tag::Span, vec!["col-span-2".to_string()], Vec::new(), vec![NodeBlueprint::text("Source")]),
        ],
    )];

    for (idx, r) in filtered.iter().enumerate() {
        let is_editing = editing_command == Some(r.command.as_str());
        let row_bg = if idx % 2 == 1 { "rgba(255,255,255,0.02)" } else { "transparent" };
        let cmd_title = wb
            .commands
            .search(&r.command)
            .into_iter()
            .find(|c| c.id == r.command)
            .map(|c| c.display_label())
            .unwrap_or_else(|| r.command.clone());

        let key_cell = if is_editing {
            let h_in = handle.clone();
            let h_save = handle.clone();
            let cmd_save = r.command.clone();
            let draft_c = draft_chord.to_string();
            NodeBlueprint::element(
                Tag::Div,
                vec!["col-span-3 flex items-center gap-1".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Input,
                        vec!["w-[120px] h-[22px] px-1.5 rounded border text-[11px] font-mono outline-none".to_string()],
                        vec![
                            Attribute::property("type", "text"),
                            Attribute::property("value", draft_c.clone()),
                            Attribute::property("style", format!("background-color: {input_bg}; border-color: {accent}; color: {fg};")),
                            Attribute::value_listener(EventType::Input, move |val: String| {
                                h_in.with_mut(|st| {
                                    if let Some(FloatingModalKind::Keybindings { ref mut draft_chord, .. }) = st.floating_modal {
                                        *draft_chord = val;
                                    }
                                });
                            }),
                        ],
                        Vec::new(),
                    ),
                    NodeBlueprint::element(
                        Tag::Button,
                        vec!["px-1.5 h-[22px] rounded text-[11px] border-0 cursor-pointer".to_string()],
                        vec![
                            Attribute::property("style", format!("background-color: {accent}; color: #ffffff;")),
                            Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                let c = cmd_save.clone();
                                let d = draft_c.clone();
                                h_save.with_mut(|st| {
                                    if !d.trim().is_empty() {
                                        st.keybindings.register_rule(KeybindingRule::new(
                                            d,
                                            c,
                                            None,
                                            KeybindingLayer::User,
                                            "user",
                                        ));
                                    }
                                    if let Some(FloatingModalKind::Keybindings { ref mut editing_command, .. }) = st.floating_modal {
                                        *editing_command = None;
                                    }
                                });
                            }),
                        ],
                        vec![NodeBlueprint::text("Save")],
                    ),
                ],
            )
        } else {
            let h_edit = handle.clone();
            let cmd_e = r.command.clone();
            let key_e = r.key.clone();
            NodeBlueprint::element(
                Tag::Div,
                vec!["col-span-3 flex items-center gap-2 cursor-pointer".to_string()],
                vec![
                    Attribute::property("title", "Click to rebind shortcut"),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        let c = cmd_e.clone();
                        let k = key_e.clone();
                        h_edit.with_mut(|st| {
                            if let Some(FloatingModalKind::Keybindings {
                                ref mut editing_command,
                                ref mut draft_chord,
                                ..
                            }) = st.floating_modal
                            {
                                *editing_command = Some(c);
                                *draft_chord = k;
                            }
                        });
                    }),
                ],
                vec![render_kbd_chord(&r.key, fg)],
            )
        };

        table_rows.push(NodeBlueprint::element(
            Tag::Div,
            vec!["px-5 py-1.5 border-b grid grid-cols-12 items-center text-[12px] hover:bg-[#2a2d2e]".to_string()],
            vec![
                Attribute::property("data-kb-row", r.command.clone()),
                Attribute::property("style", format!("border-color: {border}; background-color: {row_bg};")),
            ],
            vec![
                NodeBlueprint::element(
                    Tag::div_col(),
                    vec!["col-span-5 flex flex-col min-w-0 pr-2".to_string()],
                    Vec::new(),
                    vec![
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["truncate".to_string()],
                            vec![Attribute::property("style", format!("color: {fg};"))],
                            vec![NodeBlueprint::text(cmd_title)],
                        ),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["text-[10px] font-mono truncate".to_string()],
                            vec![Attribute::property("style", format!("color: {muted};"))],
                            vec![NodeBlueprint::text(r.command.clone())],
                        ),
                    ],
                ),
                key_cell,
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["col-span-2 text-[11px] font-mono truncate pr-2".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(r.when.clone().unwrap_or_else(|| "—".to_string()))],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["col-span-2 text-[11px]".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(match r.layer {
                        KeybindingLayer::User => "User",
                        KeybindingLayer::Plugin => "Extension",
                        KeybindingLayer::Default => "Default",
                    })],
                ),
            ],
        ));
    }

    NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()],
        vec![Attribute::property("data-keybindings-editor", "true")],
        vec![
            toolbar,
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-0 min-h-0 overflow-y-auto flex flex-col".to_string()],
                Vec::new(),
                table_rows,
            ),
        ],
    )
}

/// Renders the Profiles Editor (`New Profile | ▾`, active profile checkmark, Contents, Folders & Workspaces).
pub fn render_profiles_panel(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
    tab_group_idx: Option<usize>,
    selected_profile: &str,
    new_profile_name: &str,
) -> NodeBlueprint {
    let fg = theme.color("editor.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");
    let border = theme.color("tab.border", "#2b2b2b");
    let input_bg = theme.color("input.background", "#313131");
    let input_border = theme.color("input.border", "#3c3c3c");
    let btn_bg = theme.color("button.background", "#0078d4");

    let h_in = handle.clone();
    let h_create = handle.clone();
    let draft = new_profile_name.to_string();

    let mut profile_rows = Vec::new();
    for p in &wb.profiles {
        let is_active = p == &wb.active_profile;
        let is_sel = p == selected_profile;
        let h_sel = handle.clone();
        let p_c = p.clone();
        profile_rows.push(NodeBlueprint::element(
            Tag::Button,
            vec!["w-full px-3 h-[30px] rounded-[4px] flex items-center justify-between text-left text-[12px] border-0 cursor-pointer".to_string()],
            vec![
                Attribute::property("data-profile-item", p.clone()),
                Attribute::property(
                    "style",
                    format!(
                        "background-color: {}; color: {};",
                        if is_sel { "#04395e" } else { "transparent" },
                        if is_sel { "#ffffff" } else { fg }
                    ),
                ),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    let name = p_c.clone();
                    h_sel.with_mut(|st| {
                        st.active_profile = name.clone();
                        if let Some(g_idx) = tab_group_idx {
                            if let Some(tab) = st.groups.get_mut(g_idx).and_then(|g| g.active_mut()) {
                                if let TabContent::Profiles { ref mut selected_profile, .. } = tab.content {
                                    *selected_profile = name;
                                }
                            }
                        } else if let Some(FloatingModalKind::Profiles { ref mut selected_profile, .. }) = st.floating_modal {
                            *selected_profile = name;
                        }
                    });
                }),
            ],
            vec![
                NodeBlueprint::text(p.clone()),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["text-[11px]".to_string()],
                    vec![Attribute::property("style", "color: #73c991;")],
                    vec![NodeBlueprint::text(if is_active { "✓ Active" } else { "" })],
                ),
            ],
        ));
    }

    let contents = [
        ("Settings", "settings.json"),
        ("Keyboard Shortcuts", "keybindings.json"),
        ("User Snippets", "snippets/*.json"),
        ("Tasks", "tasks.json"),
        ("Extensions", "31 language packs + installed .slx"),
        ("UI State", "Sidebar, Panel & Layout preferences"),
    ];
    let content_rows: Vec<NodeBlueprint> = contents
        .iter()
        .map(|&(name, desc)| {
            NodeBlueprint::element(
                Tag::Div,
                vec!["px-3 py-2 border-b flex items-center justify-between text-[12px]".to_string()],
                vec![Attribute::property("style", format!("border-color: {border};"))],
                vec![
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex items-center gap-2 whitespace-nowrap shrink-0".to_string()],
                        Vec::new(),
                        vec![
                            render_codicon(Codicon::PassFilled, 14.0, Some("#3794ff")),
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["whitespace-nowrap".to_string()],
                                Vec::new(),
                                vec![NodeBlueprint::text(name)],
                            ),
                        ],
                    ),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["text-[11px] font-mono whitespace-nowrap".to_string()],
                        vec![Attribute::property("style", format!("color: {muted};"))],
                        vec![NodeBlueprint::text(desc)],
                    ),
                ],
            )
        })
        .collect();

    NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 h-0 min-h-0 flex flex-row overflow-hidden".to_string()],
        vec![Attribute::property("data-profiles-editor", "true")],
        vec![
            // Left sidebar: New Profile + Profile List
            NodeBlueprint::element(
                Tag::Div,
                vec!["w-[250px] h-full border-r p-3 flex flex-col gap-2 shrink-0".to_string()],
                vec![Attribute::property("style", format!("border-color: {border};"))],
                vec![
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex items-center gap-1".to_string()],
                        Vec::new(),
                        vec![
                            NodeBlueprint::element(
                                Tag::Input,
                                vec!["flex-1 h-[28px] px-2 rounded border text-[12px] outline-none".to_string()],
                                vec![
                                    Attribute::property("type", "text"),
                                    Attribute::property("placeholder", "New profile name..."),
                                    Attribute::property("value", new_profile_name.to_string()),
                                    Attribute::property("style", format!("background-color: {input_bg}; border-color: {input_border}; color: {fg};")),
                                    Attribute::value_listener(EventType::Input, move |val: String| {
                                        h_in.with_mut(|st| {
                                            if let Some(FloatingModalKind::Profiles { ref mut new_profile_name, .. }) = st.floating_modal {
                                                *new_profile_name = val;
                                            }
                                        });
                                    }),
                                ],
                                Vec::new(),
                            ),
                            NodeBlueprint::element(
                                Tag::Button,
                                vec!["h-[28px] px-2.5 rounded text-[12px] font-medium border-0 cursor-pointer whitespace-nowrap shrink-0".to_string()],
                                vec![
                                    Attribute::property("data-profile-create", "true"),
                                    Attribute::property("style", format!("background-color: {btn_bg}; color: #ffffff;")),
                                    Attribute::event_listener(EventType::Click, move |e: Event| {
                                        e.stop_propagation();
                                        let name = if draft.trim().is_empty() {
                                            "Rust Systems".to_string()
                                        } else {
                                            draft.trim().to_string()
                                        };
                                        h_create.with_mut(|st| {
                                            if !st.profiles.iter().any(|p| p == &name) {
                                                st.profiles.push(name.clone());
                                            }
                                            st.active_profile = name.clone();
                                            if let Some(FloatingModalKind::Profiles {
                                                ref mut selected_profile,
                                                ref mut new_profile_name,
                                                ..
                                            }) = st.floating_modal
                                            {
                                                *selected_profile = name;
                                                new_profile_name.clear();
                                            }
                                        });
                                    }),
                                ],
                                vec![NodeBlueprint::text("New Profile ▾")],
                            ),
                        ],
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex flex-col gap-0.5 mt-1".to_string()],
                        Vec::new(),
                        profile_rows,
                    ),
                ],
            ),
            // Right Detail Panel: Contents + Folders & Workspaces
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-full p-5 overflow-y-auto flex flex-col gap-4".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex items-center justify-between border-b pb-2".to_string()],
                        vec![Attribute::property("style", format!("border-color: {border};"))],
                        vec![
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["text-[18px] font-semibold".to_string()],
                                Vec::new(),
                                vec![NodeBlueprint::text(selected_profile.to_string())],
                            ),
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["text-[11px] px-2 py-0.5 rounded".to_string()],
                                vec![Attribute::property("style", "background-color: #04395e; color: #ffffff;")],
                                vec![NodeBlueprint::text(if selected_profile == wb.active_profile {
                                    "Active Profile"
                                } else {
                                    "Profile"
                                })],
                            ),
                        ],
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex flex-col border rounded overflow-hidden".to_string()],
                        vec![Attribute::property("style", format!("border-color: {border};"))],
                        vec![
                            NodeBlueprint::element(
                                Tag::Div,
                                vec!["px-3 py-1.5 text-[11px] font-semibold uppercase tracking-wider border-b".to_string()],
                                vec![Attribute::property("style", format!("border-color: {border}; color: {muted};"))],
                                vec![NodeBlueprint::text("Contents")],
                            ),
                            NodeBlueprint::element(
                                Tag::Div,
                                vec!["flex flex-col".to_string()],
                                Vec::new(),
                                content_rows,
                            ),
                        ],
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex flex-col border rounded overflow-hidden".to_string()],
                        vec![Attribute::property("style", format!("border-color: {border};"))],
                        vec![
                            NodeBlueprint::element(
                                Tag::Div,
                                vec!["px-3 py-1.5 text-[11px] font-semibold uppercase tracking-wider border-b".to_string()],
                                vec![Attribute::property("style", format!("border-color: {border}; color: {muted};"))],
                                vec![NodeBlueprint::text("Folders & Workspaces")],
                            ),
                            NodeBlueprint::element(
                                Tag::Div,
                                vec!["px-3 py-2 text-[12px] font-mono".to_string()],
                                vec![Attribute::property("style", format!("color: {fg};"))],
                                vec![NodeBlueprint::text(wb.workspace_fs.root_path().to_string())],
                            ),
                        ],
                    ),
                ],
            ),
        ],
    )
}

/// Renders the `Backup and Sync Settings` checklist modal.
pub fn render_settings_sync_modal(
    handle: &WorkbenchHandle,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("menu.background", "#1f1f1f");
    let border = theme.color("menu.border", "#454545");
    let fg = theme.color("menu.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");
    let btn_bg = theme.color("button.background", "#0078d4");

    let h_bg = handle.clone();
    let h_enable = handle.clone();
    let h_cancel = handle.clone();

    let items = [
        "Settings",
        "Keyboard Shortcuts",
        "User Snippets",
        "User Tasks",
        "Extensions",
        "UI State",
    ];
    let rows: Vec<NodeBlueprint> = items
        .iter()
        .map(|&name| {
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center gap-2 py-1 text-[12px]".to_string()],
                Vec::new(),
                vec![
                    render_codicon(Codicon::PassFilled, 14.0, Some("#3794ff")),
                    NodeBlueprint::text(name),
                ],
            )
        })
        .collect();

    NodeBlueprint::element(
        Tag::Div,
        vec!["absolute inset-0 flex items-center justify-center z-50".to_string()],
        vec![
            Attribute::property("style", "background-color: rgba(0, 0, 0, 0.45);"),
            Attribute::event_listener(EventType::Click, move |_e: Event| {
                h_bg.with_mut(|st| st.settings_sync_open = false);
            }),
        ],
        vec![NodeBlueprint::element(
            Tag::Div,
            vec!["w-[420px] rounded-[8px] border shadow-2xl p-5 flex flex-col gap-3".to_string()],
            vec![
                Attribute::property("data-settings-sync-modal", "true"),
                Attribute::property(
                    "style",
                    format!("background-color: {bg}; border-color: {border}; color: {fg};"),
                ),
                Attribute::event_listener(EventType::Click, move |e: Event| e.stop_propagation()),
            ],
            vec![
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex items-center gap-2 text-[14px] font-semibold".to_string()],
                    Vec::new(),
                    vec![
                        render_codicon(Codicon::CloudSync, 16.0, Some("#3794ff")),
                        NodeBlueprint::text("Backup and Sync Settings"),
                    ],
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["text-[12px]".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(
                        "Choose the configuration items to include in local/profile settings backup:",
                    )],
                ),
                NodeBlueprint::element(Tag::Div, vec!["flex flex-col pl-1".to_string()], Vec::new(), rows),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex items-center justify-end gap-2 pt-2".to_string()],
                    Vec::new(),
                    vec![
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["px-3 h-[28px] rounded border text-[12px] bg-transparent cursor-pointer".to_string()],
                            vec![
                                Attribute::property("style", format!("border-color: {border}; color: {fg};")),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    h_cancel.with_mut(|st| st.settings_sync_open = false);
                                }),
                            ],
                            vec![NodeBlueprint::text("Cancel")],
                        ),
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["px-3 h-[28px] rounded border-0 text-[12px] font-semibold cursor-pointer".to_string()],
                            vec![
                                Attribute::property("style", format!("background-color: {btn_bg}; color: #ffffff;")),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    h_enable.with_mut(|st| {
                                        st.settings_sync_open = false;
                                        st.notify(
                                            NotificationLevel::Info,
                                            "Settings Backup & Sync enabled for active profile",
                                            None,
                                            "sync",
                                        );
                                    });
                                }),
                            ],
                            vec![NodeBlueprint::text("Turn On")],
                        ),
                    ],
                ),
            ],
        )],
    )
}

trait TagExt {
    fn div_col() -> Tag {
        Tag::Div
    }
}
impl TagExt for Tag {}
