//! Resizable Primary & Secondary Sidebars with Collapsible Accordion Views and
//! Generic Declarative `PluginViewNode` Renderer.

use serde_json::json;
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, render_file_icon, Codicon};
use slate_plugin_api::PluginViewNode;

use crate::state::{WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;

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

    // Header bar (`EXPLORER`, `SOURCE CONTROL`, etc.)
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
        vec![NodeBlueprint::text(container_title)],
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
    for (idx, view_desc) in matching_views.iter().enumerate() {
        let is_collapsed = wb.collapsed_views.contains(&view_desc.id);
        let view_id = view_desc.id.clone();
        let h_toggle = handle.clone();

        let section_header = NodeBlueprint::element(
            Tag::Button,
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
            vec![
                render_codicon(
                    if is_collapsed {
                        Codicon::ChevronRight
                    } else {
                        Codicon::ChevronDown
                    },
                    14.0,
                    Some(fg),
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["truncate uppercase".to_string()],
                    Vec::new(),
                    vec![NodeBlueprint::text(view_desc.title.clone())],
                ),
            ],
        );

        let is_primary_flex = idx == 0 && !is_collapsed;
        let mut section_kids = vec![section_header];

        if !is_collapsed {
            let body_node = match wb.render_plugin_view(&view_desc.id) {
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
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()],
                Vec::new(),
                sections,
            ),
        ],
    )
}

/// Optional Right Secondary Sidebar showing live Outline & Workspace Inspector.
pub fn render_secondary_sidebar(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("sideBar.background", "#181818");
    let fg = theme.color("sideBar.foreground", "#cccccc");
    let border = theme.color("sideBar.border", "#2b2b2b");
    let muted = theme.color("mutedForeground", "#858585");

    let body = match wb.render_plugin_view("explorer.outline") {
        Some(node) => render_plugin_view_node(handle, wb, theme, &node),
        None => NodeBlueprint::element(
            Tag::Div,
            vec!["px-3 py-2 text-[12px]".to_string()],
            vec![Attribute::property("style", format!("color: {muted};"))],
            vec![NodeBlueprint::text(
                "Secondary Side Bar — open a source file to inspect outline symbols and context.",
            )],
        ),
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
            NodeBlueprint::element(
                Tag::Div,
                vec!["h-[35px] px-3 flex items-center justify-between text-[11px] font-semibold tracking-wider border-b shrink-0".to_string()],
                vec![Attribute::property("style", format!("border-color: {border};"))],
                vec![NodeBlueprint::text("OUTLINE & INSPECTOR")],
            ),
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 min-h-0 overflow-y-auto py-1".to_string()],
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
                let spec = wb.icon_theme.resolve(fpath, *is_dir, *expanded);
                kids.push(render_file_icon(&spec, 15.0));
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
