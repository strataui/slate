//! Resizable Primary & Secondary Sidebars with Collapsible Accordion Views and
//! Generic Declarative `PluginViewNode` Renderer.

use serde_json::json;
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{
    extension_icon_palette, render_codicon, render_extension_icon, render_file_icon, Codicon,
};
use slate_plugin_api::PluginViewNode;

use crate::state::{LayoutDragItem, WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;
use crate::ui::bottom_panel::render_panel_tab_body;

fn count_extension_cards(node: &PluginViewNode) -> usize {
    match node {
        PluginViewNode::ExtensionCard { .. } => 1,
        PluginViewNode::Column { children, .. } | PluginViewNode::Row { children, .. } => {
            children.iter().map(count_extension_cards).sum()
        }
        _ => 0,
    }
}

pub fn render_primary_sidebar(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("sideBar.background", "#181818");
    let fg = theme.color("sideBar.foreground", "#cccccc");
    let border = theme.color("sideBar.border", "#2b2b2b");
    let header_bg = theme.color("sideBarSectionHeader.background", "#181818");
    let muted = theme.color("mutedForeground", "#858585");

    let active_container = wb
        .activity_containers
        .iter()
        .find(|c| c.id == wb.active_activity_id);
    let container_title = active_container
        .map(|c| c.title.to_ascii_uppercase())
        .unwrap_or_else(|| wb.active_activity_id.to_ascii_uppercase());

    let is_extensions = wb.active_activity_id == "extensions";
    let ext_search_results = if is_extensions {
        wb.render_plugin_view("extensions.search_results")
    } else {
        None
    };
    let ext_header = if is_extensions {
        wb.render_plugin_view("extensions.header")
    } else {
        None
    };
    let container_title = if is_extensions && ext_search_results.is_some() {
        "EXTENSIONS: MARKETPLACE".to_string()
    } else {
        container_title
    };

    // Header bar (`EXPLORER`, `SOURCE CONTROL`, etc.)
    let mut header_kids = vec![NodeBlueprint::text(container_title)];
    if is_extensions {
        let mut acts = Vec::new();
        for (icon, cmd, tip) in [
            (Codicon::Refresh, "marketplace.refresh", "Refresh"),
            (Codicon::Ellipsis, "marketplace.toggleFilters", "Views and More Actions..."),
        ] {
            let h_act = handle.clone();
            acts.push(NodeBlueprint::element(
                Tag::Button,
                vec!["w-[22px] h-[22px] rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#3c3c3c] shrink-0".to_string()],
                vec![
                    Attribute::property("title", tip),
                    Attribute::property("data-tree-action", cmd),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_act.exec(cmd, serde_json::Value::Null);
                    }),
                ],
                vec![render_codicon(icon, 14.0, Some(fg))],
            ));
        }
        header_kids.push(NodeBlueprint::element(
            Tag::Div,
            vec!["flex items-center shrink-0".to_string()],
            Vec::new(),
            acts,
        ));
    }
    let header = NodeBlueprint::element(
        Tag::Div,
        vec![
            "h-[35px] px-4 flex items-center justify-between text-[11px] font-semibold tracking-wider select-none shrink-0"
                .to_string(),
        ],
        vec![
            Attribute::property("data-sidebar-header", wb.active_activity_id.clone()),
            Attribute::property("style", format!("color: {fg};")),
        ],
        header_kids,
    );

    // Collapsible accordion views registered to this container
    let matching_views: Vec<_> = wb
        .views
        .iter()
        .filter(|v| v.container_id == wb.active_activity_id)
        .filter(|v| {
            v.when
                .as_deref()
                .map(|w| wb.context_keys.evaluate(w))
                .unwrap_or(true)
        })
        .collect();

    let mut sections = Vec::new();
    if let (true, Some(results_tree)) = (is_extensions, ext_search_results.as_ref()) {
        sections.push(NodeBlueprint::element(
            Tag::Div,
            vec!["flex-1 h-0 min-h-0 overflow-y-auto".to_string()],
            vec![Attribute::property(
                "data-sidebar-view-body",
                "extensions.search_results",
            )],
            vec![render_plugin_view_node(handle, wb, theme, results_tree)],
        ));
    }
    let matching_views: Vec<_> = if is_extensions && ext_search_results.is_some() {
        Vec::new()
    } else {
        matching_views
    };
    for (idx, view_desc) in matching_views.iter().enumerate() {
        let is_collapsed = wb.collapsed_views.contains(&view_desc.id);
        let rendered_tree = if is_extensions && !is_collapsed {
            wb.render_plugin_view(&view_desc.id)
        } else {
            None
        };
        let card_count = if is_extensions {
            if is_collapsed {
                wb.render_plugin_view(&view_desc.id).as_ref().map(count_extension_cards).unwrap_or(0)
            } else {
                rendered_tree.as_ref().map(count_extension_cards).unwrap_or(0)
            }
        } else {
            0
        };
        let view_id = view_desc.id.clone();
        let h_toggle = handle.clone();

        // Per-section action icons (Explorer: new file/folder, refresh, collapse all).
        let mut header_kids = vec![
            render_codicon(
                if is_collapsed { Codicon::ChevronRight } else { Codicon::ChevronDown },
                14.0,
                Some(fg),
            ),
            NodeBlueprint::element(
                Tag::Span,
                vec!["truncate uppercase".to_string()],
                Vec::new(),
                vec![NodeBlueprint::text(view_desc.title.clone())],
            ),
        ];
        if view_desc.id == "explorer.files" && !is_collapsed {
            let mut acts = Vec::new();
            for (icon, cmd, tip) in [
                (Codicon::NewFile, "explorer.startNewFile", "New File..."),
                (Codicon::NewFolder, "explorer.startNewFolder", "New Folder..."),
                (Codicon::Refresh, "explorer.refresh", "Refresh Explorer"),
                (Codicon::CollapseAll, "explorer.collapseAll", "Collapse Folders in Explorer"),
            ] {
                let h_act = handle.clone();
                acts.push(NodeBlueprint::element(
                    Tag::Button,
                    vec!["w-[22px] h-[22px] rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#3c3c3c] shrink-0".to_string()],
                    vec![
                        Attribute::property("title", tip),
                        Attribute::property("data-tree-action", cmd),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h_act.exec(cmd, serde_json::Value::Null);
                        }),
                    ],
                    vec![render_codicon(icon, 14.0, Some(fg))],
                ));
            }
            header_kids.push(NodeBlueprint::element(
                Tag::Div,
                vec!["ml-auto flex items-center shrink-0".to_string()],
                Vec::new(),
                acts,
            ));
        }

        if is_extensions {
            header_kids.push(NodeBlueprint::element(
                Tag::Span,
                vec!["ml-auto min-w-[18px] h-[18px] px-1.5 rounded-full text-[10px] font-semibold flex items-center justify-center shrink-0".to_string()],
                vec![
                    Attribute::property("data-section-badge", card_count.to_string()),
                    Attribute::property("style", "background-color: #0078d4; color: #ffffff;"),
                ],
                vec![NodeBlueprint::text(card_count.to_string())],
            ));
        }

        let section_header = NodeBlueprint::element(
            Tag::Div,
            vec![
                "w-full h-[22px] px-2 flex items-center gap-1 text-[11px] font-bold tracking-wide border-t border-b-0 border-l-0 border-r-0 cursor-pointer select-none shrink-0 text-left"
                    .to_string(),
            ],
            vec![
                Attribute::property("data-sidebar-section", view_desc.id.clone()),
                Attribute::property("data-collapsed", if is_collapsed { "true" } else { "false" }),
                Attribute::property(
                    "style",
                    format!(
                        "background-color: {header_bg}; color: {fg}; border-color: {border};"
                    ),
                ),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    let vid = view_id.clone();
                    h_toggle.with_mut(|state| {
                        if !state.collapsed_views.remove(&vid) {
                            state.collapsed_views.insert(vid);
                        }
                    });
                }),
            ],
            header_kids,
        );

        let is_primary_flex = if is_extensions {
            !is_collapsed && !(view_desc.id == "extensions.installed" && card_count == 0)
        } else {
            idx == 0 && !is_collapsed
        };
        let mut section_kids = vec![section_header];

        if !is_collapsed {
            let body_node = match rendered_tree.or_else(|| wb.render_plugin_view(&view_desc.id)) {
                Some(tree) => render_plugin_view_node(handle, wb, theme, &tree),
                None => NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-2 text-[12px]".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text("No items to display.")],
                ),
            };
            section_kids.push(NodeBlueprint::element(
                Tag::Div,
                vec![if is_primary_flex {
                    "flex-1 h-0 min-h-0 overflow-y-auto py-1".to_string()
                } else {
                    "max-h-[180px] overflow-y-auto py-1 shrink-0".to_string()
                }],
                vec![Attribute::property("data-sidebar-view-body", view_desc.id.clone())],
                vec![body_node],
            ));
        }

        sections.push(NodeBlueprint::element(
            Tag::Div,
            vec![if is_primary_flex {
                "flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()
            } else {
                "flex flex-col shrink-0 overflow-hidden".to_string()
            }],
            Vec::new(),
            section_kids,
        ));
    }

    if sections.is_empty() {
        sections.push(NodeBlueprint::element(
            Tag::Div,
            vec!["px-4 py-3 text-[12px]".to_string()],
            vec![Attribute::property("style", format!("color: {muted};"))],
            vec![NodeBlueprint::text(
                "No views registered for this activity container.",
            )],
        ));
    }

    let ext_header_node = match ext_header {
        Some(tree) => NodeBlueprint::element(
            Tag::Div,
            vec!["px-3 pb-2 shrink-0".to_string()],
            vec![Attribute::property("data-extensions-search-bar", "true")],
            vec![render_plugin_view_node(handle, wb, theme, &tree)],
        ),
        None => NodeBlueprint::element(Tag::Div, vec!["hidden".to_string()], Vec::new(), Vec::new()),
    };

    NodeBlueprint::element(
        Tag::Aside,
        vec!["h-full flex flex-col border-r overflow-hidden shrink-0".to_string()],
        vec![
            Attribute::property("data-studio-sidebar", "primary"),
            Attribute::property(
                "style",
                format!(
                    "width: {:.0}px; background-color: {bg}; border-color: {border}; color: {fg};",
                    wb.primary_sidebar_width
                ),
            ),
        ],
        vec![
            header,
            ext_header_node,
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()],
                Vec::new(),
                sections,
            ),
        ],
    )
}

/// Optional Right Secondary Sidebar showing live Outline & Workspace Inspector plus any
/// docked panel tabs (`PORTS`, `PROBLEMS`, `OUTPUT`, `DEBUG CONSOLE`, `TERMINAL`).
pub fn render_secondary_sidebar(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("sideBar.background", "#181818");
    let fg = theme.color("sideBar.foreground", "#cccccc");
    let border = theme.color("sideBar.border", "#2b2b2b");
    let muted = theme.color("mutedForeground", "#858585");
    let active_border = theme.color("panelTitle.activeBorder", "#0078d4");

    let active_docked = wb
        .active_secondary_panel_tab
        .filter(|t| wb.secondary_panel_tabs.contains(t));

    let body = if let Some(tab) = active_docked {
        render_panel_tab_body(handle, wb, theme, tab)
    } else {
        let outline = match wb.render_plugin_view("explorer.outline") {
            Some(node) => render_plugin_view_node(handle, wb, theme, &node),
            None => NodeBlueprint::element(
                Tag::Div,
                vec!["px-3 py-2 text-[12px]".to_string()],
                vec![Attribute::property("style", format!("color: {muted};"))],
                vec![NodeBlueprint::text(
                    "Secondary Side Bar — drag any Panel tab here (e.g. PORTS, TERMINAL) or inspect outline symbols.",
                )],
            ),
        };
        NodeBlueprint::element(
            Tag::Div,
            vec!["flex-1 min-h-0 overflow-y-auto py-1".to_string()],
            Vec::new(),
            vec![outline],
        )
    };

    let header = if wb.secondary_panel_tabs.is_empty() {
        NodeBlueprint::element(
            Tag::Div,
            vec!["h-[35px] px-3 flex items-center justify-between text-[11px] font-semibold tracking-wider border-b shrink-0".to_string()],
            vec![Attribute::property("style", format!("border-color: {border};"))],
            vec![NodeBlueprint::text("OUTLINE & INSPECTOR")],
        )
    } else {
        let h_outline = handle.clone();
        let outline_active = active_docked.is_none();
        let mut tab_strip = vec![NodeBlueprint::element(
            Tag::Button,
            vec!["h-full px-2 flex items-center text-[11px] font-semibold border-0 border-b-2 bg-transparent cursor-pointer whitespace-nowrap shrink-0".to_string()],
            vec![
                Attribute::property(
                    "style",
                    format!(
                        "color: {}; border-color: {};",
                        if outline_active { "#ffffff" } else { muted },
                        if outline_active { active_border } else { "transparent" }
                    ),
                ),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    h_outline.with_mut(|st| st.active_secondary_panel_tab = None);
                }),
            ],
            vec![NodeBlueprint::text("OUTLINE")],
        )];

        for &tab in &wb.secondary_panel_tabs {
            let is_act = active_docked == Some(tab);
            let h_sel = handle.clone();
            let h_drag = handle.clone();
            tab_strip.push(NodeBlueprint::element(
                Tag::Button,
                vec!["h-full px-2 flex items-center text-[11px] font-semibold border-0 border-b-2 bg-transparent cursor-pointer whitespace-nowrap shrink-0".to_string()],
                vec![
                    Attribute::property("data-secondary-panel-tab", tab.title()),
                    Attribute::property("title", "Drag back to Panel or switch view"),
                    Attribute::property(
                        "style",
                        format!(
                            "color: {}; border-color: {};",
                            if is_act { "#ffffff" } else { muted },
                            if is_act { active_border } else { "transparent" }
                        ),
                    ),
                    Attribute::event_listener(EventType::MouseDown, move |e: Event| {
                        if e.button == 0 {
                            e.stop_propagation();
                            let (cx, cy) = (e.client_x as f32, e.client_y as f32);
                            h_drag.with_mut(|st| {
                                st.begin_tab_drag(LayoutDragItem::PanelTab(tab), cx, cy);
                            });
                        }
                    }),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_sel.with_mut(|st| {
                            st.end_layout_interaction();
                            st.active_secondary_panel_tab = Some(tab);
                        });
                    }),
                ],
                vec![NodeBlueprint::text(tab.title())],
            ));
        }

        let mut header_children = vec![NodeBlueprint::element(
            Tag::Div,
            vec!["flex items-center gap-1 h-full overflow-x-auto min-w-0".to_string()],
            Vec::new(),
            tab_strip,
        )];
        if let Some(tab) = active_docked {
            let h_back = handle.clone();
            header_children.push(NodeBlueprint::element(
                Tag::Button,
                vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e] shrink-0".to_string()],
                vec![
                    Attribute::property("title", "Move Back to Bottom Panel"),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_back.with_mut(|st| st.dock_panel_tab_to_panel(tab));
                    }),
                ],
                vec![render_codicon(Codicon::ArrowDown, 12.0, Some(muted))],
            ));
        }
        NodeBlueprint::element(
            Tag::Div,
            vec!["h-[35px] px-2 flex items-center justify-between gap-1 border-b shrink-0".to_string()],
            vec![Attribute::property("style", format!("border-color: {border};"))],
            header_children,
        )
    };

    NodeBlueprint::element(
        Tag::Aside,
        vec!["h-full flex flex-col border-l overflow-hidden shrink-0".to_string()],
        vec![
            Attribute::property("data-studio-sidebar", "secondary"),
            Attribute::property(
                "style",
                format!(
                    "width: {:.0}px; background-color: {bg}; border-color: {border}; color: {fg};",
                    wb.secondary_sidebar_width
                ),
            ),
        ],
        vec![
            header,
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()],
                Vec::new(),
                vec![body],
            ),
        ],
    )
}

/// Generic renderer transforming any plugin's declarative [`PluginViewNode`] tree
/// (from built-in Rust plugins OR sandboxed WASM extensions!) into native themed Strata DOM.
pub fn render_plugin_view_node(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
    node: &PluginViewNode,
) -> NodeBlueprint {
    let fg = theme.color("sideBar.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#858585");
    let border = theme.color("sideBar.border", "#2b2b2b");
    let sel_bg = theme.color("list.activeSelectionBackground", "#04395e");
    let sel_fg = theme.color("list.activeSelectionForeground", "#ffffff");
    let btn_bg = theme.color("button.background", "#0078d4");
    let btn_fg = theme.color("button.foreground", "#ffffff");
    let input_bg = theme.color("input.background", "#313131");
    let input_fg = theme.color("input.foreground", "#cccccc");
    let input_border = theme.color("input.border", "#3c3c3c");

    match node {
        PluginViewNode::Column {
            gap,
            padding,
            children,
        } => {
            let kids = children
                .iter()
                .map(|c| render_plugin_view_node(handle, wb, theme, c))
                .collect();
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex flex-col w-full".to_string()],
                vec![Attribute::property(
                    "style",
                    format!("gap: {gap}px; padding: {padding}px;"),
                )],
                kids,
            )
        }
        PluginViewNode::Row {
            gap,
            padding,
            children,
        } => {
            let kids = children
                .iter()
                .map(|c| render_plugin_view_node(handle, wb, theme, c))
                .collect();
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex flex-wrap items-center w-full".to_string()],
                vec![Attribute::property(
                    "style",
                    format!("gap: {gap}px; padding: {padding}px;"),
                )],
                kids,
            )
        }
        PluginViewNode::Text {
            text,
            muted: is_muted,
            mono,
            bold,
            color,
        } => {
            let mut cls = String::from("text-[12px] leading-snug");
            if *mono {
                cls.push_str(" font-mono");
            }
            if *bold {
                cls.push_str(" font-semibold truncate whitespace-nowrap flex-1 min-w-0");
            }
            let c = color
                .as_deref()
                .unwrap_or(if *is_muted { muted } else { fg });
            NodeBlueprint::element(
                Tag::Span,
                vec![cls],
                vec![Attribute::property("style", format!("color: {c};"))],
                vec![NodeBlueprint::text(text.clone())],
            )
        }
        PluginViewNode::TreeItem {
            id,
            label,
            description,
            codicon,
            file_icon_path,
            is_dir,
            depth,
            expandable,
            expanded,
            selected,
            dimmed,
            label_color,
            badge,
            badge_color,
            click_command,
            click_args,
            actions,
        } => {
            let indent_px = 8 + (*depth as usize) * 14;
            let row_style = if *selected {
                format!(
                    "padding-left: {indent_px}px; background-color: {sel_bg}; color: {sel_fg};"
                )
            } else if *dimmed {
                format!("padding-left: {indent_px}px; color: {muted}; opacity: 0.72;")
            } else {
                format!("padding-left: {indent_px}px; color: {fg};")
            };

            let mut kids = Vec::new();
            if *expandable {
                kids.push(render_codicon(
                    if *expanded {
                        Codicon::ChevronDown
                    } else {
                        Codicon::ChevronRight
                    },
                    13.0,
                    Some(if *selected { sel_fg } else { muted }),
                ));
            } else {
                kids.push(NodeBlueprint::element(
                    Tag::Span,
                    vec!["inline-block w-[13px] shrink-0".to_string()],
                    Vec::new(),
                    Vec::new(),
                ));
            }

            if let Some(fpath) = file_icon_path {
                // Folders show only their chevron; file-type icons are for files.
                if !*is_dir {
                    let spec = wb.icon_theme.resolve(fpath, *is_dir, *expanded);
                    kids.push(render_file_icon(&spec, 15.0));
                }
            } else if let Some(icon_name) = codicon {
                let ic = Codicon::from_name(icon_name).unwrap_or(Codicon::File);
                kids.push(render_codicon(
                    ic,
                    14.0,
                    Some(if *selected { sel_fg } else { fg }),
                ));
            }

            let text_color = if *selected {
                sel_fg
            } else if let Some(lc) = label_color {
                lc.as_str()
            } else if *dimmed {
                muted
            } else {
                fg
            };

            kids.push(NodeBlueprint::element(
                Tag::Span,
                vec!["text-[13px] truncate ml-1".to_string()],
                vec![Attribute::property("style", format!("color: {text_color};"))],
                vec![NodeBlueprint::text(label.clone())],
            ));

            if let Some(desc) = description {
                kids.push(NodeBlueprint::element(
                    Tag::Span,
                    vec!["text-[11px] truncate ml-1.5".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(desc.clone())],
                ));
            }

            // Inline action buttons (e.g., Git Stage `+`, Discard `↺`, Run `▶`)
            if !actions.is_empty() {
                let mut act_nodes = Vec::new();
                for act in actions {
                    let h_act = handle.clone();
                    let cmd = act.command.clone();
                    let args = act.args.clone();
                    let ic = Codicon::from_name(&act.icon).unwrap_or(Codicon::Play);
                    act_nodes.push(NodeBlueprint::element(
                        Tag::Button,
                        vec!["w-5 h-5 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#3c3c3c] shrink-0".to_string()],
                        vec![
                            Attribute::property("title", act.tooltip.clone()),
                            Attribute::property("data-tree-action", act.command.clone()),
                            Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                h_act.exec(&cmd, args.clone());
                            }),
                        ],
                        vec![render_codicon(ic, 12.0, Some(fg))],
                    ));
                }
                kids.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["ml-auto flex items-center gap-0.5 shrink-0".to_string()],
                    Vec::new(),
                    act_nodes,
                ));
            }

            if let Some(b_txt) = badge {
                let bc = badge_color.as_deref().unwrap_or(muted);
                kids.push(NodeBlueprint::element(
                    Tag::Span,
                    vec![if actions.is_empty() {
                        "ml-auto pr-2 text-[11px] font-mono font-bold shrink-0".to_string()
                    } else {
                        "pl-1 pr-2 text-[11px] font-mono font-bold shrink-0".to_string()
                    }],
                    vec![Attribute::property("style", format!("color: {bc};"))],
                    vec![NodeBlueprint::text(b_txt.clone())],
                ));
            }

            let mut attrs = vec![
                Attribute::property("data-tree-item", id.clone()),
                Attribute::property("style", row_style),
            ];
            if let Some(fpath) = file_icon_path {
                let h_ctx = handle.clone();
                let rel_owned = fpath.clone();
                let is_dir_flag = *is_dir;
                attrs.push(Attribute::event_listener(EventType::MouseDown, move |e: Event| {
                    if e.button == 2 {
                        e.stop_propagation();
                        h_ctx.with_mut(|st| {
                            st.dismiss_menus();
                            st.context_menu = Some(crate::state::ContextMenuState {
                                x: e.client_x as f32,
                                y: e.client_y as f32,
                                kind: crate::state::ContextMenuKind::Explorer {
                                    rel_path: rel_owned.clone(),
                                    is_dir: is_dir_flag,
                                },
                            });
                        });
                    }
                }));
            }
            if let Some(cmd) = click_command {
                let h_click = handle.clone();
                let cmd_owned = cmd.clone();
                let args_owned = click_args.clone();
                attrs.push(Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    h_click.exec(&cmd_owned, args_owned.clone());
                }));
            }

            NodeBlueprint::element(
                Tag::Div,
                vec![
                    "w-full h-[22px] pr-1 flex items-center gap-1 cursor-pointer select-none hover:bg-[#2a2d2e] shrink-0"
                        .to_string(),
                ],
                attrs,
                kids,
            )
        }
        PluginViewNode::Button {
            label,
            codicon,
            primary,
            command,
            args,
            tooltip,
        } => {
            let h_btn = handle.clone();
            let cmd = command.clone();
            let args_c = args.clone();
            let icon_only = label.is_empty() && codicon.is_some();
            let style = if *primary {
                format!("background-color: {btn_bg}; color: {btn_fg};")
            } else if icon_only {
                format!("background-color: transparent; color: {fg};")
            } else {
                format!("background-color: {input_bg}; color: {fg}; border: 1px solid {input_border};")
            };
            let mut kids = Vec::new();
            if let Some(ic_name) = codicon {
                let ic = Codicon::from_name(ic_name).unwrap_or(Codicon::Play);
                kids.push(render_codicon(
                    ic,
                    if icon_only { 14.0 } else { 13.0 },
                    Some(if *primary { btn_fg } else { fg }),
                ));
            }
            if !label.is_empty() {
                kids.push(NodeBlueprint::text(label.clone()));
            }

            let mut attrs = vec![
                Attribute::property("data-plugin-button", command.clone()),
                Attribute::property("style", style),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    h_btn.exec(&cmd, args_c.clone());
                }),
            ];
            if let Some(tip) = tooltip {
                attrs.push(Attribute::property("title", tip.clone()));
            }
            let cls = if icon_only {
                "w-[22px] h-[22px] rounded flex items-center justify-center border-0 cursor-pointer hover:bg-[#3c3c3c] shrink-0"
            } else if *primary && !label.is_empty() {
                // Primary labelled actions (Commit, Run and Debug) span the full sidebar width.
                "w-full px-2 py-0.5 h-[26px] rounded text-[12px] font-medium flex items-center justify-center gap-1 border-0 cursor-pointer whitespace-nowrap"
            } else {
                "px-2 py-0.5 h-[24px] rounded text-[11px] font-medium flex items-center justify-center gap-1 border-0 cursor-pointer whitespace-nowrap shrink-0"
            };
            NodeBlueprint::element(Tag::Button, vec![cls.to_string()], attrs, kids)
        }
        PluginViewNode::Input {
            id,
            placeholder,
            value,
            change_command,
            submit_command,
        } => {
            let mut attrs = vec![
                Attribute::property("id", id.clone()),
                Attribute::property("type", "text"),
                Attribute::property("placeholder", placeholder.clone()),
                Attribute::property("value", value.clone()),
                Attribute::property("data-plugin-input", id.clone()),
                Attribute::property(
                    "style",
                    format!(
                        "background-color: {input_bg}; color: {input_fg}; border-color: {input_border};"
                    ),
                ),
            ];
            if let Some(chg_cmd) = change_command {
                let h_in = handle.clone();
                let cmd = chg_cmd.clone();
                attrs.push(Attribute::value_listener(EventType::Input, move |val: String| {
                    h_in.exec(&cmd, json!(val));
                }));
            }
            if let Some(sub_cmd) = submit_command {
                let h_sub = handle.clone();
                let cmd = sub_cmd.clone();
                attrs.push(Attribute::event_listener(EventType::KeyDown, move |e: Event| {
                    if e.key == "Enter" {
                        e.prevent_default();
                        e.stop_propagation();
                        h_sub.exec(&cmd, json!(true));
                    }
                }));
            }
            NodeBlueprint::element(
                Tag::Input,
                vec!["w-full h-[26px] px-2 rounded border text-[12px] outline-none".to_string()],
                attrs,
                Vec::new(),
            )
        }
        PluginViewNode::SearchInput {
            id,
            placeholder,
            value,
            filter_active,
            change_command,
            submit_command,
            clear_command,
            filter_command,
        } => {
            let focus_border = theme.color("focusBorder", "#0078d4");
            let mut attrs = vec![
                Attribute::property("id", id.clone()),
                Attribute::property("type", "text"),
                Attribute::property("placeholder", placeholder.clone()),
                Attribute::property("value", value.clone()),
                Attribute::property("data-plugin-input", id.clone()),
                Attribute::property("style", format!("color: {input_fg};")),
            ];
            if let Some(chg_cmd) = change_command {
                let h_in = handle.clone();
                let cmd = chg_cmd.clone();
                attrs.push(Attribute::value_listener(EventType::Input, move |val: String| {
                    h_in.exec(&cmd, json!(val));
                }));
            }
            if let Some(sub_cmd) = submit_command {
                let h_sub = handle.clone();
                let cmd = sub_cmd.clone();
                attrs.push(Attribute::event_listener(EventType::KeyDown, move |e: Event| {
                    if e.key == "Enter" {
                        e.prevent_default();
                        e.stop_propagation();
                        h_sub.exec(&cmd, json!(true));
                    }
                }));
            }
            let input = NodeBlueprint::element(
                Tag::Input,
                vec!["flex-1 min-w-0 h-full px-2 bg-transparent border-0 text-[12px] outline-none".to_string()],
                attrs,
                Vec::new(),
            );
            let mut btns = Vec::new();
            if let Some(cmd) = clear_command {
                let h = handle.clone();
                let cmd = cmd.clone();
                let dim = value.is_empty() && !*filter_active;
                btns.push(NodeBlueprint::element(
                    Tag::Button,
                    vec!["w-[20px] h-[20px] rounded-[2px] flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#3c3c3c] shrink-0".to_string()],
                    vec![
                        Attribute::property("title", "Clear Extensions Search Results"),
                        Attribute::property("style", if dim { "opacity: 0.45;" } else { "opacity: 1;" }),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h.exec(&cmd, json!(null));
                        }),
                    ],
                    vec![render_codicon(Codicon::ClearAll, 14.0, Some(fg))],
                ));
            }
            if let Some(cmd) = filter_command {
                let h = handle.clone();
                let cmd = cmd.clone();
                let style = if *filter_active {
                    "background-color: #04395e; color: #3794ff;"
                } else {
                    "background-color: transparent;"
                };
                btns.push(NodeBlueprint::element(
                    Tag::Button,
                    vec!["w-[20px] h-[20px] rounded-[2px] flex items-center justify-center border-0 cursor-pointer hover:bg-[#3c3c3c] shrink-0".to_string()],
                    vec![
                        Attribute::property("title", "Filter Extensions"),
                        Attribute::property("style", style),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h.exec(&cmd, json!(null));
                        }),
                    ],
                    vec![render_codicon(
                        Codicon::Filter,
                        14.0,
                        Some(if *filter_active { "#3794ff" } else { fg }),
                    )],
                ));
            }
            NodeBlueprint::element(
                Tag::Div,
                vec!["w-full h-[26px] rounded-[2px] flex items-center border".to_string()],
                vec![Attribute::property(
                    "style",
                    format!("background-color: {input_bg}; border-color: {focus_border};"),
                )],
                vec![
                    input,
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex items-center gap-0.5 pr-1 shrink-0".to_string()],
                        Vec::new(),
                        btns,
                    ),
                ],
            )
        }
        PluginViewNode::ExtensionCard {
            id,
            name,
            description,
            publisher,
            verified,
            meta,
            downloads,
            icon_monogram: _icon_monogram,
            icon_codicon: _icon_codicon,
            icon_bg: _icon_bg,
            installed,
            installing,
            click_command,
            click_args,
            action_command,
            action_args,
            action_tooltip,
        } => {
            let palette = extension_icon_palette(id);
            let icon_box = NodeBlueprint::element(
                Tag::Div,
                vec!["w-[42px] h-[42px] rounded-[6px] border flex items-center justify-center shrink-0 mt-0.5".to_string()],
                vec![Attribute::property(
                    "style",
                    format!("background-color: {}; border-color: {};", palette.bg, palette.border),
                )],
                vec![render_extension_icon(id, 24.0)],
            );

            let mut meta_kids = Vec::new();
            if let Some(dl) = downloads {
                meta_kids.push(render_codicon(Codicon::CloudDownload, 11.0, Some(muted)));
                meta_kids.push(NodeBlueprint::text(dl.clone()));
            } else if let Some(m) = meta {
                meta_kids.push(NodeBlueprint::text(m.clone()));
            }
            let row1 = NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center justify-between gap-1.5".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["text-[13px] font-semibold truncate".to_string()],
                        vec![Attribute::property("style", "color: #ffffff;")],
                        vec![NodeBlueprint::text(name.clone())],
                    ),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["flex items-center gap-1 shrink-0 text-[11px]".to_string()],
                        vec![Attribute::property("style", format!("color: {muted};"))],
                        meta_kids,
                    ),
                ],
            );
            let row2 = NodeBlueprint::element(
                Tag::Div,
                vec!["text-[12px] truncate".to_string()],
                vec![Attribute::property("style", format!("color: {fg}; opacity: 0.82;"))],
                vec![NodeBlueprint::text(description.clone())],
            );

            let mut left3 = Vec::new();
            if *verified {
                left3.push(render_codicon(Codicon::PassFilled, 12.0, Some("#3794ff")));
            }
            left3.push(NodeBlueprint::element(
                Tag::Span,
                vec!["text-[11px] font-medium truncate".to_string()],
                vec![Attribute::property("style", format!("color: {muted};"))],
                vec![NodeBlueprint::text(publisher.clone())],
            ));
            let mut right3 = Vec::new();
            if let Some(cmd) = action_command {
                let h_act = handle.clone();
                let cmd_c = cmd.clone();
                let args_c = action_args.clone();
                let tip = action_tooltip.clone().unwrap_or_default();
                if !*installed && *installing {
                    right3.push(NodeBlueprint::element(
                        Tag::Button,
                        vec!["h-[18px] px-2 rounded-[2px] text-[11px] font-medium border-0 opacity-85".to_string()],
                        vec![
                            Attribute::property("title", "Installing extension...".to_string()),
                            Attribute::property("data-extension-action", "installing"),
                            Attribute::property(
                                "style",
                                "background-color: #3c3c3c; color: #cccccc;",
                            ),
                        ],
                        vec![NodeBlueprint::text("Installing...")],
                    ));
                } else if !*installed {
                    right3.push(NodeBlueprint::element(
                        Tag::Button,
                        vec!["h-[18px] px-2 rounded-[2px] text-[11px] font-medium border-0 cursor-pointer".to_string()],
                        vec![
                            Attribute::property("title", tip),
                            Attribute::property("data-extension-action", "install"),
                            Attribute::property(
                                "style",
                                format!("background-color: {btn_bg}; color: {btn_fg};"),
                            ),
                            Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                h_act.exec(&cmd_c, args_c.clone());
                            }),
                        ],
                        vec![NodeBlueprint::text("Install")],
                    ));
                } else {
                    right3.push(NodeBlueprint::element(
                        Tag::Button,
                        vec!["w-[20px] h-[20px] rounded-[2px] flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#3c3c3c]".to_string()],
                        vec![
                            Attribute::property("title", tip),
                            Attribute::property("data-extension-action", "manage"),
                            Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                h_act.exec(&cmd_c, args_c.clone());
                            }),
                        ],
                        vec![render_codicon(Codicon::SettingsGear, 13.0, Some(muted))],
                    ));
                }
            }
            let row3 = NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center justify-between gap-1.5 mt-[2px]".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex items-center gap-1 min-w-0".to_string()],
                        Vec::new(),
                        left3,
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["shrink-0 flex items-center".to_string()],
                        Vec::new(),
                        right3,
                    ),
                ],
            );
            let mut attrs = vec![Attribute::property("data-extension-card", id.clone())];
            if let Some(cmd) = click_command {
                let h_click = handle.clone();
                let cmd_owned = cmd.clone();
                let args_owned = click_args.clone();
                attrs.push(Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    h_click.exec(&cmd_owned, args_owned.clone());
                }));
            }
            NodeBlueprint::element(
                Tag::Div,
                vec!["w-full px-3 py-1.5 flex items-start gap-2.5 cursor-pointer select-none hover:bg-[#2a2d2e] shrink-0".to_string()],
                attrs,
                vec![
                    icon_box,
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex-1 min-w-0 flex flex-col gap-[2px]".to_string()],
                        Vec::new(),
                        vec![row1, row2, row3],
                    ),
                ],
            )
        }
        PluginViewNode::Badge { text, color } => {
            let c = color.as_deref().unwrap_or(btn_bg);
            NodeBlueprint::element(
                Tag::Span,
                vec!["px-1.5 py-0.5 rounded text-[10px] font-semibold whitespace-nowrap shrink-0".to_string()],
                vec![Attribute::property(
                    "style",
                    format!("background-color: {c}; color: #ffffff;"),
                )],
                vec![NodeBlueprint::text(text.clone())],
            )
        }
        PluginViewNode::CodeBlock { text } => NodeBlueprint::element(
            Tag::Div,
            vec!["w-full p-2 rounded font-mono text-[11px] whitespace-pre-wrap border".to_string()],
            vec![Attribute::property(
                "style",
                format!("background-color: {input_bg}; border-color: {border}; color: {fg};"),
            )],
            vec![NodeBlueprint::text(text.clone())],
        ),
        PluginViewNode::Divider => NodeBlueprint::element(
            Tag::Div,
            vec!["w-full h-[1px] my-1.5 shrink-0".to_string()],
            vec![Attribute::property("style", format!("background-color: {border};"))],
            Vec::new(),
        ),
        PluginViewNode::EmptyState {
            title,
            subtitle,
            action_label,
            action_command,
        } => {
            let mut kids = vec![NodeBlueprint::element(
                Tag::Div,
                vec!["text-[12px] font-medium".to_string()],
                vec![Attribute::property("style", format!("color: {fg};"))],
                vec![NodeBlueprint::text(title.clone())],
            )];
            if let Some(sub) = subtitle {
                kids.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["text-[11px] mt-1".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(sub.clone())],
                ));
            }
            if let (Some(lbl), Some(cmd)) = (action_label, action_command) {
                let h = handle.clone();
                let cmd_c = cmd.clone();
                kids.push(NodeBlueprint::element(
                    Tag::Button,
                    vec!["mt-2 px-3 py-1 rounded text-[12px] border-0 cursor-pointer".to_string()],
                    vec![
                        Attribute::property("style", format!("background-color: {btn_bg}; color: {btn_fg};")),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h.exec(&cmd_c, json!(null));
                        }),
                    ],
                    vec![NodeBlueprint::text(lbl.clone())],
                ));
            }
            NodeBlueprint::element(
                Tag::Div,
                vec!["p-4 flex flex-col items-start".to_string()],
                Vec::new(),
                kids,
            )
        }
    }
}
