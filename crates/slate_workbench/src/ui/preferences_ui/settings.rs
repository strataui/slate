//! Settings Editor panel, header toolbar, filter funnel menu, JSON view, and TOC tree.

use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};

use crate::settings::{SettingSchema, SettingScope, SettingsService};
use crate::state::{FloatingModalKind, TabContent, WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;

use super::setting_controls::{render_settings_cards, SettingsCardColors};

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

    let header = render_settings_header(
        handle,
        tab_group_idx,
        search,
        matched_all.len(),
        scope_workspace,
        json_mode,
        filter_menu_open,
        fg,
        muted,
        border,
        input_bg,
        input_border,
        menu_bg,
        menu_border,
        accent,
    );

    if json_mode {
        return render_settings_json_view(wb, scope_workspace, header, fg, muted);
    }

    let toc_rows = render_settings_toc(
        handle,
        tab_group_idx,
        &matched_all,
        active_cat,
        search,
        category_filter,
        fg,
        muted,
    );

    let card_colors = SettingsCardColors {
        fg,
        muted,
        input_bg,
        input_border,
        accent,
    };
    let cards = render_settings_cards(handle, wb, &scope, filtered, &card_colors);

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

#[allow(clippy::too_many_arguments)]
fn render_filter_menu(
    handle: &WorkbenchHandle,
    fg: &str,
    muted: &str,
    menu_bg: &str,
    menu_border: &str,
) -> NodeBlueprint {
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
    NodeBlueprint::element(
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
    )
}

#[allow(clippy::too_many_arguments)]
fn render_settings_header(
    handle: &WorkbenchHandle,
    tab_group_idx: Option<usize>,
    search: &str,
    matched_count: usize,
    scope_workspace: bool,
    json_mode: bool,
    filter_menu_open: bool,
    fg: &str,
    muted: &str,
    border: &str,
    input_bg: &str,
    input_border: &str,
    menu_bg: &str,
    menu_border: &str,
    accent: &str,
) -> NodeBlueprint {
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
        funnel_kids.push(render_filter_menu(handle, fg, muted, menu_bg, menu_border));
    }

    NodeBlueprint::element(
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
                            Attribute::property("data-settings-count", matched_count.to_string()),
                            Attribute::property("style", format!("color: {muted}; background-color: {input_bg};")),
                        ],
                        vec![NodeBlueprint::text(format!("{matched_count} Settings Found"))],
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
    )
}

fn render_settings_json_view(
    wb: &WorkbenchState,
    scope_workspace: bool,
    header: NodeBlueprint,
    fg: &str,
    muted: &str,
) -> NodeBlueprint {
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
    NodeBlueprint::element(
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
    )
}

#[allow(clippy::too_many_arguments)]
fn render_settings_toc(
    handle: &WorkbenchHandle,
    tab_group_idx: Option<usize>,
    matched_all: &[SettingSchema],
    active_cat: &str,
    search: &str,
    category_filter: Option<&str>,
    fg: &str,
    muted: &str,
) -> Vec<NodeBlueprint> {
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
    toc_rows
}
