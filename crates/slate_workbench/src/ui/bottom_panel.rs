//! Resizable 5-Tab Bottom Panel (`PROBLEMS`, `OUTPUT`, `DEBUG CONSOLE`, `TERMINAL`, `PORTS`)
//! with Tab-Specific Context Right Toolbars and Interactive Port Forwarding.

use serde_json::{json, Value};
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};
use slate_plugin_api::ProblemSeverity;

use crate::state::{
    BottomPanelTab, ForwardedPort, LayoutDragItem, WorkbenchHandle, WorkbenchState,
};
use crate::terminal::{dom_key_to_pty_bytes, TerminalProfile};
use crate::themes::WorkbenchTheme;

pub fn render_bottom_panel(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("panel.background", "#181818");
    let border = theme.color("panel.border", "#2b2b2b");
    let active_fg = theme.color("panelTitle.activeForeground", "#ffffff");
    let active_border = theme.color("panelTitle.activeBorder", "#0078d4");
    let inactive_fg = theme.color("panelTitle.inactiveForeground", "#9d9d9d");
    let fg = theme.color("editor.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#858585");
    let input_bg = theme.color("input.background", "#313131");

    let (errs, warns) = wb.problem_counts();
    let total_probs = errs + warns;

    // 1. Panel Header Tab Strip (reorderable & draggable to dock out)
    let mut tabs = Vec::new();
    let dragging_panel_tab = match wb.active_drag {
        Some(LayoutDragItem::PanelTab(t)) => Some(t),
        _ => None,
    };
    for &tab in &wb.panel_tab_order {
        let active = wb.active_panel_tab == tab;
        let h_tab = handle.clone();
        let h_drag = handle.clone();
        let h_drop = handle.clone();
        let badge_num = match tab {
            BottomPanelTab::Problems if total_probs > 0 => Some(total_probs),
            BottomPanelTab::Ports if !wb.forwarded_ports.is_empty() => {
                Some(wb.forwarded_ports.len())
            }
            _ => None,
        };

        let mut tab_kids = vec![NodeBlueprint::text(tab.title())];
        if let Some(n) = badge_num {
            tab_kids.push(NodeBlueprint::element(
                Tag::Span,
                vec!["ml-1.5 px-1.5 py-[1px] rounded-full text-[10px] font-bold leading-none".to_string()],
                vec![Attribute::property(
                    "style",
                    format!("background-color: {input_bg}; color: {fg};"),
                )],
                vec![NodeBlueprint::text(n.to_string())],
            ));
        }

        let mut attrs = vec![
            Attribute::property("data-panel-tab", tab.title()),
            Attribute::property("data-active", if active { "true" } else { "false" }),
            Attribute::property("title", format!("{} — Drag to reorder or dock to sidebar", tab.title())),
            Attribute::property(
                "style",
                format!(
                    "color: {}; border-color: {};",
                    if active { active_fg } else { inactive_fg },
                    if active { active_border } else { "transparent" }
                ),
            ),
            Attribute::event_listener(EventType::MouseDown, move |e: Event| {
                if e.button == 0 {
                    e.stop_propagation();
                    let (cx, cy) = (e.client_x as f32, e.client_y as f32);
                    h_drag.with_mut(|st| st.begin_tab_drag(LayoutDragItem::PanelTab(tab), cx, cy));
                }
            }),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_tab.with_mut(|state| {
                    state.end_layout_interaction();
                    state.active_panel_tab = tab;
                    state.terminal_focused = tab == BottomPanelTab::Terminal;
                    if tab == BottomPanelTab::Terminal && state.terminals.is_empty() {
                        state.spawn_terminal_with_profile(None);
                    }
                    state.reset_caret_blink();
                });
            }),
        ];
        if let Some(dragged) = dragging_panel_tab {
            attrs.push(Attribute::event_listener(EventType::MouseUp, move |e: Event| {
                e.stop_propagation();
                h_drop.with_mut(|st| {
                    st.reorder_panel_tab(dragged, tab);
                    st.end_layout_interaction();
                });
            }));
        }

        tabs.push(NodeBlueprint::element(
            Tag::Button,
            vec!["h-full px-3 flex items-center text-[11px] font-semibold tracking-wide border-0 border-b-2 bg-transparent cursor-pointer whitespace-nowrap shrink-0".to_string()],
            attrs,
            tab_kids,
        ));
    }

    // 2. Per-Tab Context Right Toolbar Actions
    let mut right_actions = Vec::new();
    match wb.active_panel_tab {
        BottomPanelTab::Problems => {
            right_actions.push(NodeBlueprint::element(
                Tag::Span,
                vec!["text-[11px] px-2 whitespace-nowrap".to_string()],
                vec![Attribute::property("style", format!("color: {muted};"))],
                vec![NodeBlueprint::text(format!("{errs} errors, {warns} warnings"))],
            ));
        }
        BottomPanelTab::Output => {
            let h_clear = handle.clone();
            right_actions.push(NodeBlueprint::element(
                Tag::Button,
                vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e]".to_string()],
                vec![
                    Attribute::property("title", "Clear Output"),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_clear.with_mut(|st| {
                            if let Some(lines) = st.output_channels.get_mut(&st.active_output_channel) {
                                lines.clear();
                            }
                        });
                    }),
                ],
                vec![render_codicon(Codicon::Trash, 13.0, Some(inactive_fg))],
            ));
        }
        BottomPanelTab::DebugConsole => {
            let h_clear = handle.clone();
            right_actions.push(NodeBlueprint::element(
                Tag::Button,
                vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e]".to_string()],
                vec![
                    Attribute::property("title", "Clear Debug Console"),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_clear.with_mut(|st| st.debug_console_lines.clear());
                    }),
                ],
                vec![render_codicon(Codicon::Trash, 13.0, Some(inactive_fg))],
            ));
        }
        BottomPanelTab::Terminal => {
            let h_new = handle.clone();
            let h_prof = handle.clone();
            let h_split = handle.clone();
            let h_kill = handle.clone();
            right_actions.push(NodeBlueprint::element(
                Tag::Button,
                vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e]".to_string()],
                vec![
                    Attribute::property("data-panel-action", "new-terminal"),
                    Attribute::property("title", "New Terminal (bash) — Ctrl+Shift+`"),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_new.exec("workbench.action.terminal.new", Value::Null);
                    }),
                ],
                vec![render_codicon(Codicon::Add, 13.0, Some(inactive_fg))],
            ));
            right_actions.push(NodeBlueprint::element(
                Tag::Button,
                vec!["w-5 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e]".to_string()],
                vec![
                    Attribute::property("data-panel-action", "terminal-profiles"),
                    Attribute::property("title", "Launch Profile... (bash, zsh, sh, Python)"),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_prof.with_mut(|st| {
                            st.terminal_profile_menu_open = !st.terminal_profile_menu_open;
                        });
                    }),
                ],
                vec![render_codicon(Codicon::ChevronDown, 12.0, Some(inactive_fg))],
            ));
            right_actions.push(NodeBlueprint::element(
                Tag::Button,
                vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e]".to_string()],
                vec![
                    Attribute::property("data-panel-action", "split-terminal"),
                    Attribute::property("title", "Split Terminal (Ctrl+Shift+5)"),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_split.exec("workbench.action.terminal.split", Value::Null);
                    }),
                ],
                vec![render_codicon(Codicon::SplitHorizontal, 13.0, Some(inactive_fg))],
            ));
            right_actions.push(NodeBlueprint::element(
                Tag::Button,
                vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e]".to_string()],
                vec![
                    Attribute::property("data-panel-action", "kill-terminal"),
                    Attribute::property("title", "Kill Active Terminal"),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_kill.exec("workbench.action.terminal.kill", Value::Null);
                    }),
                ],
                vec![render_codicon(Codicon::Trash, 13.0, Some(inactive_fg))],
            ));
        }
        BottomPanelTab::Ports => {
            right_actions.push(NodeBlueprint::element(
                Tag::Span,
                vec!["text-[11px] px-2 whitespace-nowrap".to_string()],
                vec![Attribute::property("style", format!("color: {muted};"))],
                vec![NodeBlueprint::text("Local Port Forwarding")],
            ));
        }
    }

    let h_max = handle.clone();
    let h_close = handle.clone();
    right_actions.push(NodeBlueprint::element(
        Tag::Button,
        vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e]".to_string()],
        vec![
            Attribute::property("data-panel-action", "maximize"),
            Attribute::property("title", if wb.bottom_panel_maximized { "Restore Panel Size" } else { "Maximize Panel Size" }),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_max.with_mut(|state| {
                    state.bottom_panel_maximized = !state.bottom_panel_maximized;
                    state.resize_all_terminals();
                });
            }),
        ],
        vec![render_codicon(
            if wb.bottom_panel_maximized {
                Codicon::ArrowDown
            } else {
                Codicon::ArrowUp
            },
            13.0,
            Some(inactive_fg),
        )],
    ));
    right_actions.push(NodeBlueprint::element(
        Tag::Button,
        vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e]".to_string()],
        vec![
            Attribute::property("data-panel-action", "close"),
            Attribute::property("title", "Close Panel"),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_close.exec("workbench.action.togglePanel", Value::Null);
            }),
        ],
        vec![render_codicon(Codicon::Close, 13.0, Some(inactive_fg))],
    ));

    let header = NodeBlueprint::element(
        Tag::Div,
        vec!["h-[32px] px-3 flex items-center justify-between border-b select-none shrink-0".to_string()],
        vec![Attribute::property("style", format!("border-color: {border};"))],
        vec![
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center h-full gap-1".to_string()],
                Vec::new(),
                tabs,
            ),
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center gap-1".to_string()],
                Vec::new(),
                right_actions,
            ),
        ],
    );

    // 3. Panel Body per active tab
    let body = render_panel_tab_body(handle, wb, theme, wb.active_panel_tab);

    let is_side = wb.panel_position == "left" || wb.panel_position == "right";
    let (panel_cls, size_style) = if is_side {
        let w = wb.bottom_panel_height.clamp(220.0, 560.0);
        let border_cls = if wb.panel_position == "left" { "border-r" } else { "border-l" };
        (
            format!("h-full flex flex-col {border_cls} overflow-hidden shrink-0"),
            format!("width: {w:.0}px; background-color: {bg}; border-color: {border}; color: {fg};"),
        )
    } else {
        let height_px = if wb.bottom_panel_maximized {
            (wb.window_height - 120.0).max(320.0)
        } else {
            wb.bottom_panel_height
        };
        let border_cls = if wb.panel_position == "top" { "border-b" } else { "border-t" };
        (
            format!("w-full flex flex-col {border_cls} overflow-hidden shrink-0"),
            format!("height: {height_px:.0}px; background-color: {bg}; border-color: {border}; color: {fg};"),
        )
    };

    NodeBlueprint::element(
        Tag::Div,
        vec![panel_cls],
        vec![
            Attribute::property("data-studio-bottom-panel", "true"),
            Attribute::property("style", size_style),
        ],
        vec![header, body],
    )
}

/// Renders the interactive content body for any [`BottomPanelTab`] (shared between Bottom Panel and
/// Secondary Sidebar docked views).
pub fn render_panel_tab_body(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
    tab: BottomPanelTab,
) -> NodeBlueprint {
    let bg = theme.color("panel.background", "#181818");
    let border = theme.color("panel.border", "#2b2b2b");
    let active_border = theme.color("panelTitle.activeBorder", "#0078d4");
    let fg = theme.color("editor.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#858585");
    let input_bg = theme.color("input.background", "#313131");
    let input_border = theme.color("input.border", "#3c3c3c");
    let btn_bg = theme.color("button.background", "#0078d4");
    let err_c = theme.color("editorError.foreground", "#f14c4c");
    let warn_c = theme.color("editorWarning.foreground", "#cca700");

    match tab {
        BottomPanelTab::Problems => {
            if wb.problems.is_empty() {
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["p-4 text-[12px]".to_string()],
                    vec![
                        Attribute::property("data-problems-empty", "true"),
                        Attribute::property("style", format!("color: {muted};")),
                    ],
                    vec![NodeBlueprint::text(
                        "No problems have been detected in the workspace.",
                    )],
                )
            } else {
                let mut rows = Vec::new();
                for p in &wb.problems {
                    let (icon, col) = match p.severity {
                        ProblemSeverity::Error => (Codicon::Error, err_c),
                        ProblemSeverity::Warning => (Codicon::Warning, warn_c),
                        _ => (Codicon::Info, active_border),
                    };
                    let h_jump = handle.clone();
                    let fp = p.file_path.clone();
                    let ln = p.line;
                    let c = p.col;
                    rows.push(NodeBlueprint::element(
                        Tag::Div,
                        vec!["px-3 py-1 flex items-center gap-2 text-[12px] cursor-pointer hover:bg-[#2a2d2e]".to_string()],
                        vec![
                            Attribute::property("data-problem-row", format!("{}:{}", p.file_path, p.line + 1)),
                            Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                h_jump.exec(
                                    "workbench.openFile",
                                    json!({ "path": fp, "line": ln, "col": c }),
                                );
                            }),
                        ],
                        vec![
                            render_codicon(icon, 13.0, Some(col)),
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["truncate".to_string()],
                                vec![Attribute::property("style", format!("color: {fg};"))],
                                vec![NodeBlueprint::text(p.message.clone())],
                            ),
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["text-[11px] font-mono shrink-0".to_string()],
                                vec![Attribute::property("style", format!("color: {muted};"))],
                                vec![NodeBlueprint::text(format!(
                                    "[{}] {}:{}",
                                    p.source,
                                    p.file_path,
                                    p.line + 1
                                ))],
                            ),
                        ],
                    ));
                }
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex-1 h-0 min-h-0 overflow-y-auto py-1 flex flex-col".to_string()],
                    Vec::new(),
                    rows,
                )
            }
        }
        BottomPanelTab::Output => {
            let mut channel_pills = Vec::new();
            for ch in wb.output_channels.keys() {
                let is_act = ch == &wb.active_output_channel;
                let h_ch = handle.clone();
                let name = ch.clone();
                channel_pills.push(NodeBlueprint::element(
                    Tag::Button,
                    vec!["px-2 py-0.5 rounded text-[11px] border-0 cursor-pointer whitespace-nowrap".to_string()],
                    vec![
                        Attribute::property("data-output-channel", ch.clone()),
                        Attribute::property(
                            "style",
                            format!(
                                "background-color: {}; color: {};",
                                if is_act { "#04395e" } else { "transparent" },
                                if is_act { "#ffffff" } else { muted }
                            ),
                        ),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            let n = name.clone();
                            h_ch.with_mut(|st| st.active_output_channel = n);
                        }),
                    ],
                    vec![NodeBlueprint::text(ch.clone())],
                ));
            }
            let lines: Vec<NodeBlueprint> = wb
                .output_channels
                .get(&wb.active_output_channel)
                .map(|v| {
                    v.iter()
                        .map(|l| {
                            NodeBlueprint::element(
                                Tag::Div,
                                vec!["font-mono text-[12px] leading-[18px] whitespace-pre".to_string()],
                                Vec::new(),
                                vec![NodeBlueprint::text(l.clone())],
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();

            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()],
                vec![Attribute::property("data-panel-output", "true")],
                vec![
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["px-3 py-1 border-b flex items-center gap-1 shrink-0".to_string()],
                        vec![Attribute::property("style", format!("border-color: {border};"))],
                        channel_pills,
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex-1 h-0 min-h-0 overflow-y-auto px-3 py-2 flex flex-col".to_string()],
                        Vec::new(),
                        lines,
                    ),
                ],
            )
        }
        BottomPanelTab::DebugConsole => {
            let lines: Vec<NodeBlueprint> = wb
                .debug_console_lines
                .iter()
                .map(|l| {
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["font-mono text-[12px] leading-[18px] whitespace-pre".to_string()],
                        Vec::new(),
                        vec![NodeBlueprint::text(l.clone())],
                    )
                })
                .collect();
            let h_in = handle.clone();
            let h_enter = handle.clone();
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()],
                vec![Attribute::property("data-panel-debug-console", "true")],
                vec![
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex-1 h-0 min-h-0 overflow-y-auto px-3 py-2 flex flex-col".to_string()],
                        Vec::new(),
                        lines,
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["h-[28px] px-3 border-t flex items-center gap-2 shrink-0".to_string()],
                        vec![Attribute::property("style", format!("border-color: {border};"))],
                        vec![
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["font-mono text-[12px] font-bold".to_string()],
                                vec![Attribute::property("style", format!("color: {active_border};"))],
                                vec![NodeBlueprint::text(">")],
                            ),
                            NodeBlueprint::element(
                                Tag::Input,
                                vec!["flex-1 h-[22px] px-2 rounded border text-[12px] font-mono outline-none".to_string()],
                                vec![
                                    Attribute::property("id", "debug-repl-input"),
                                    Attribute::property("type", "text"),
                                    Attribute::property("placeholder", "Evaluate expression in Debug Console..."),
                                    Attribute::property("value", wb.debug_console_input.clone()),
                                    Attribute::property("style", format!("background-color: {input_bg}; color: {fg}; border-color: {input_border};")),
                                    Attribute::value_listener(EventType::Input, move |val: String| {
                                        h_in.with_mut(|st| st.debug_console_input = val);
                                    }),
                                    Attribute::event_listener(EventType::KeyDown, move |e: Event| {
                                        if e.key == "Enter" {
                                            e.prevent_default();
                                            e.stop_propagation();
                                            h_enter.with_mut(|st| {
                                                let expr = std::mem::take(&mut st.debug_console_input);
                                                if !expr.trim().is_empty() {
                                                    let _ = st.execute_command("debug.eval", json!(expr));
                                                }
                                            });
                                        }
                                    }),
                                ],
                                Vec::new(),
                            ),
                        ],
                    ),
                ],
            )
        }
        BottomPanelTab::Terminal => {
            let term_font = wb
                .settings
                .get_f64("terminal.integrated.fontSize", None, 13.0) as f32;
            let term_lh = (term_font * 1.38).max(17.0);
            let cursor_style = wb
                .settings
                .get_string("terminal.integrated.cursorStyle", None, "block");
            let term_bg = theme.color("terminal.background", bg);
            let term_fg = theme.color("terminal.foreground", "#cccccc");
            let cursor_fg = theme.color("terminalCursor.foreground", "#aeafad");

            // Right-side Terminal Instances & Split Panes List
            let mut term_tab_pills = Vec::new();
            for (t_idx, t) in wb.terminals.iter().enumerate() {
                let is_active_tab = t_idx == wb.active_terminal;
                if t.panes.len() <= 1 {
                    let h_sel = handle.clone();
                    let h_kill = handle.clone();
                    let display_title = t
                        .active_pane_ref()
                        .map(|p| {
                            let s = p.title.as_str();
                            if s.len() > 20 {
                                p.profile_id.clone()
                            } else {
                                s.to_string()
                            }
                        })
                        .unwrap_or_else(|| t.profile_id.clone());
                    term_tab_pills.push(NodeBlueprint::element(
                        Tag::Div,
                        vec!["w-full px-2 h-[24px] rounded text-left text-[12px] flex items-center gap-1.5 cursor-pointer hover:bg-[#2a2d2e] shrink-0".to_string()],
                        vec![
                            Attribute::property("data-terminal-tab", t.id.clone()),
                            Attribute::property("title", t.title.clone()),
                            Attribute::property(
                                "style",
                                format!(
                                    "background-color: {}; color: {};",
                                    if is_active_tab { "#2a2d2e" } else { "transparent" },
                                    if is_active_tab { "#ffffff" } else { muted }
                                ),
                            ),
                            Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                h_sel.with_mut(|st| {
                                    st.active_terminal = t_idx;
                                    st.terminal_focused = true;
                                    st.reset_caret_blink();
                                });
                            }),
                        ],
                        vec![
                            render_codicon(
                                Codicon::Terminal,
                                13.0,
                                Some(if is_active_tab { "#ffffff" } else { muted }),
                            ),
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["flex-1 truncate whitespace-nowrap".to_string()],
                                Vec::new(),
                                vec![NodeBlueprint::text(display_title)],
                            ),
                            NodeBlueprint::element(
                                Tag::Button,
                                vec!["w-5 h-5 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#3c3c3c] shrink-0".to_string()],
                                vec![
                                    Attribute::property("title", "Kill Terminal"),
                                    Attribute::event_listener(EventType::Click, move |e: Event| {
                                        e.stop_propagation();
                                        h_kill.with_mut(|st| st.kill_terminal_pane(t_idx, 0));
                                    }),
                                ],
                                vec![render_codicon(Codicon::Trash, 11.0, Some(muted))],
                            ),
                        ],
                    ));
                } else {
                    for (p_idx, pane) in t.panes.iter().enumerate() {
                        let is_act = is_active_tab && p_idx == t.active_pane;
                        let h_sel = handle.clone();
                        let h_kill = handle.clone();
                        let tree_glyph = if p_idx == 0 {
                            "┌"
                        } else if p_idx + 1 == t.panes.len() {
                            "└"
                        } else {
                            "├"
                        };
                        term_tab_pills.push(NodeBlueprint::element(
                            Tag::Div,
                            vec!["w-full px-1.5 h-[24px] rounded text-left text-[12px] flex items-center gap-1 cursor-pointer hover:bg-[#2a2d2e] shrink-0".to_string()],
                            vec![
                                Attribute::property("data-terminal-tab", pane.id.clone()),
                                Attribute::property("title", pane.title.clone()),
                                Attribute::property(
                                    "style",
                                    format!(
                                        "background-color: {}; color: {};",
                                        if is_act { "#2a2d2e" } else { "transparent" },
                                        if is_act { "#ffffff" } else { muted }
                                    ),
                                ),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    h_sel.with_mut(|st| {
                                        st.active_terminal = t_idx;
                                        if let Some(tab) = st.terminals.get_mut(t_idx) {
                                            tab.active_pane = p_idx;
                                        }
                                        st.terminal_focused = true;
                                        st.reset_caret_blink();
                                    });
                                }),
                            ],
                            vec![
                                NodeBlueprint::element(
                                    Tag::Span,
                                    vec!["font-mono text-[11px] opacity-60 shrink-0".to_string()],
                                    Vec::new(),
                                    vec![NodeBlueprint::text(tree_glyph)],
                                ),
                                render_codicon(
                                    Codicon::Terminal,
                                    12.0,
                                    Some(if is_act { "#ffffff" } else { muted }),
                                ),
                                NodeBlueprint::element(
                                    Tag::Span,
                                    vec!["flex-1 truncate whitespace-nowrap".to_string()],
                                    Vec::new(),
                                    vec![NodeBlueprint::text(pane.profile_id.clone())],
                                ),
                                NodeBlueprint::element(
                                    Tag::Button,
                                    vec!["w-5 h-5 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#3c3c3c] shrink-0".to_string()],
                                    vec![
                                        Attribute::property("title", "Kill Split Pane"),
                                        Attribute::event_listener(EventType::Click, move |e: Event| {
                                            e.stop_propagation();
                                            h_kill.with_mut(|st| st.kill_terminal_pane(t_idx, p_idx));
                                        }),
                                    ],
                                    vec![render_codicon(Codicon::Trash, 11.0, Some(muted))],
                                ),
                            ],
                        ));
                    }
                }
            }

            // Render active terminal tab's split pane(s) side-by-side!
            let active_tab_idx = wb
                .active_terminal
                .min(wb.terminals.len().saturating_sub(1));
            let mut pane_nodes: Vec<NodeBlueprint> = Vec::new();

            if let Some(tab) = wb.terminals.get(active_tab_idx) {
                for (p_idx, pane) in tab.panes.iter().enumerate() {
                    let is_focused_pane = wb.terminal_focused && p_idx == tab.active_pane;
                    let pty_opt = pane.pty.clone();
                    let sep_cls = if p_idx > 0 {
                        "flex-1 h-full min-w-0 flex flex-col relative overflow-hidden px-3 py-1.5 cursor-text outline-none border-l"
                    } else {
                        "flex-1 h-full min-w-0 flex flex-col relative overflow-hidden px-3 py-1.5 cursor-text outline-none"
                    };

                    let mut row_nodes = Vec::new();
                    let mut scroll_badge: Option<NodeBlueprint> = None;

                    if let Some(pty) = &pty_opt {
                        let snap = pty.snapshot();
                        for (r_idx, runs) in snap.lines.iter().enumerate() {
                            let mut spans = Vec::with_capacity(runs.len().max(1));
                            if runs.is_empty() {
                                spans.push(NodeBlueprint::text(" "));
                            } else {
                                for run in runs {
                                    let mut fg_css = if run.style.inverse {
                                        run.style
                                            .bg
                                            .to_bg_css(term_fg)
                                            .unwrap_or_else(|| term_bg.to_string())
                                    } else {
                                        run.style
                                            .fg
                                            .to_css(term_fg, term_bg, run.style.bold)
                                            .unwrap_or_else(|| term_fg.to_string())
                                    };
                                    let mut bg_css = if run.style.inverse {
                                        run.style
                                            .fg
                                            .to_css(term_fg, term_bg, run.style.bold)
                                            .or_else(|| Some(term_fg.to_string()))
                                    } else {
                                        run.style.bg.to_bg_css(term_fg)
                                    };

                                    let mut extra_style = String::new();
                                    if run.is_cursor {
                                        let show_solid = is_focused_pane && wb.caret_blink_visible;
                                        if is_focused_pane {
                                            match cursor_style.as_str() {
                                                "line" => {
                                                    if show_solid {
                                                        extra_style.push_str(&format!(
                                                            " border-left: 2px solid {cursor_fg}; margin-left: -2px;"
                                                        ));
                                                    }
                                                }
                                                "underline" => {
                                                    if show_solid {
                                                        extra_style.push_str(&format!(
                                                            " border-bottom: 2px solid {cursor_fg};"
                                                        ));
                                                    }
                                                }
                                                _ => {
                                                    if show_solid {
                                                        bg_css = Some(cursor_fg.to_string());
                                                        fg_css = term_bg.to_string();
                                                    }
                                                }
                                            }
                                        } else {
                                            // Unfocused terminal cursor: hollow outline box
                                            extra_style.push_str(&format!(
                                                " border: 1px solid {cursor_fg};"
                                            ));
                                        }
                                    }

                                    let mut st = format!("color: {fg_css};");
                                    if let Some(bg_c) = bg_css {
                                        st.push_str(&format!(" background-color: {bg_c};"));
                                    }
                                    if run.style.bold {
                                        st.push_str(" font-weight: 700;");
                                    }
                                    if run.style.dim {
                                        st.push_str(" opacity: 0.65;");
                                    }
                                    if run.style.italic {
                                        st.push_str(" font-style: italic;");
                                    }
                                    if run.style.underline {
                                        st.push_str(" text-decoration: underline;");
                                    }
                                    st.push_str(&extra_style);

                                    let mut attrs = vec![Attribute::property("style", st)];
                                    if run.is_cursor {
                                        attrs.push(Attribute::property(
                                            "data-terminal-cursor",
                                            if is_focused_pane && wb.caret_blink_visible {
                                                "visible"
                                            } else if is_focused_pane {
                                                "blink-off"
                                            } else {
                                                "unfocused"
                                            },
                                        ));
                                    }
                                    spans.push(NodeBlueprint::element(
                                        Tag::Span,
                                        vec!["whitespace-pre shrink-0 pointer-events-none".to_string()],
                                        attrs,
                                        vec![NodeBlueprint::text(run.text.clone())],
                                    ));
                                }
                            }
                            row_nodes.push(NodeBlueprint::element(
                                Tag::Div,
                                vec!["flex items-center font-mono whitespace-pre shrink-0 overflow-hidden pointer-events-none".to_string()],
                                vec![
                                    Attribute::property("data-term-row", r_idx.to_string()),
                                    Attribute::property(
                                        "style",
                                        format!(
                                            "height: {term_lh:.1}px; line-height: {term_lh:.1}px; font-size: {term_font:.1}px;"
                                        ),
                                    ),
                                ],
                                spans,
                            ));
                        }

                        if snap.scroll_offset > 0 {
                            let pty_bot = pty.clone();
                            let h_bot = handle.clone();
                            scroll_badge = Some(NodeBlueprint::element(
                                Tag::Button,
                                vec!["absolute right-2 bottom-2 px-2 py-0.5 rounded border text-[11px] cursor-pointer whitespace-nowrap".to_string()],
                                vec![
                                    Attribute::property(
                                        "style",
                                        format!("background-color: {input_bg}; border-color: {border}; color: {fg};"),
                                    ),
                                    Attribute::event_listener(EventType::Click, move |e: Event| {
                                        e.stop_propagation();
                                        pty_bot.scroll_lines(-(snap.scroll_offset as isize));
                                        h_bot.notify();
                                    }),
                                ],
                                vec![NodeBlueprint::text(format!(
                                    "↑ {} lines (click to jump to bottom)",
                                    snap.scroll_offset
                                ))],
                            ));
                        }
                    } else {
                        row_nodes.push(NodeBlueprint::element(
                            Tag::Div,
                            vec!["font-mono text-[12px]".to_string()],
                            vec![Attribute::property("style", format!("color: {muted};"))],
                            vec![NodeBlueprint::text("Shell process unavailable on this platform.")],
                        ));
                    }

                    let mut pane_children = row_nodes;
                    if let Some(sb) = scroll_badge {
                        pane_children.push(sb);
                    }

                    let h_down = handle.clone();
                    let h_key = handle.clone();
                    let h_inp = handle.clone();
                    let h_wheel = handle.clone();
                    let pty_down = pty_opt.clone();
                    let pty_key = pty_opt.clone();
                    let pty_inp = pty_opt.clone();
                    let pty_wheel = pty_opt.clone();

                    pane_nodes.push(NodeBlueprint::element(
                        Tag::Div,
                        vec![sep_cls.to_string()],
                        vec![
                            Attribute::property("tabindex", "0"),
                            Attribute::property("role", "textbox"),
                            Attribute::property("data-terminal-pane", pane.id.clone()),
                            Attribute::property(
                                "data-terminal-focused",
                                if is_focused_pane { "true" } else { "false" },
                            ),
                            Attribute::property(
                                "style",
                                format!(
                                    "background-color: {term_bg}; border-color: {};",
                                    if is_focused_pane && tab.panes.len() > 1 {
                                        active_border
                                    } else {
                                        border
                                    }
                                ),
                            ),
                            Attribute::event_listener(EventType::MouseDown, move |e: Event| {
                                e.stop_propagation();
                                let is_right = e.button == 2;
                                let pty_c = pty_down.clone();
                                h_down.with_mut(|st| {
                                    st.dismiss_menus();
                                    st.active_terminal = active_tab_idx;
                                    if let Some(tab_m) = st.terminals.get_mut(active_tab_idx) {
                                        tab_m.active_pane = p_idx;
                                    }
                                    st.terminal_focused = true;
                                    st.reset_caret_blink();
                                    if is_right {
                                        let clip = st.clipboard_read();
                                        if let Some(p) = &pty_c {
                                            p.paste_text(&clip);
                                        }
                                    }
                                });
                            }),
                            Attribute::event_listener(EventType::Wheel, move |e: Event| {
                                e.prevent_default();
                                e.stop_propagation();
                                if let Some(p) = &pty_wheel {
                                    let lines_delta = if e.delta_y < 0.0 { 3 } else { -3 };
                                    p.scroll_lines(lines_delta);
                                    h_wheel.notify();
                                }
                            }),
                            Attribute::event_listener(EventType::KeyDown, move |e: Event| {
                                let Some(p) = &pty_key else {
                                    return;
                                };
                                if e.meta_key {
                                    return;
                                }
                                // terminal scrollback keyboard shortcuts
                                if e.shift_key && !e.ctrl_key && !e.alt_key {
                                    if e.key == "PageUp" {
                                        e.prevent_default();
                                        e.stop_propagation();
                                        p.scroll_lines(10);
                                        h_key.notify();
                                        return;
                                    }
                                    if e.key == "PageDown" {
                                        e.prevent_default();
                                        e.stop_propagation();
                                        p.scroll_lines(-10);
                                        h_key.notify();
                                        return;
                                    }
                                }
                                // terminal clipboard & clear chords
                                if e.ctrl_key && e.shift_key {
                                    let low = e.key.to_ascii_lowercase();
                                    if low == "c" {
                                        e.prevent_default();
                                        e.stop_propagation();
                                        let text = p.visible_plain_text();
                                        h_key.with_mut(|st| st.clipboard_write(&text));
                                        return;
                                    }
                                    if low == "v" {
                                        e.prevent_default();
                                        e.stop_propagation();
                                        let clip = h_key.with(|st| st.clipboard_read());
                                        p.paste_text(&clip);
                                        h_key.with_mut(|st| st.reset_caret_blink());
                                        return;
                                    }
                                    if low == "k" {
                                        e.prevent_default();
                                        e.stop_propagation();
                                        p.clear();
                                        h_key.with_mut(|st| st.reset_caret_blink());
                                        return;
                                    }
                                }
                                if let Some(bytes) = dom_key_to_pty_bytes(
                                    &e.key,
                                    e.ctrl_key,
                                    e.alt_key,
                                    e.shift_key,
                                    p.app_cursor_keys(),
                                ) {
                                    e.prevent_default();
                                    e.stop_propagation();
                                    p.write_bytes(&bytes);
                                    h_key.with_mut(|st| st.reset_caret_blink());
                                }
                            }),
                            Attribute::event_listener(EventType::Input, move |e: Event| {
                                let Some(p) = &pty_inp else {
                                    return;
                                };
                                let text = if !e.value.is_empty() {
                                    e.value.as_str()
                                } else if let Some(ref data) = e.data {
                                    data.as_str()
                                } else {
                                    ""
                                };
                                if !text.is_empty()
                                    && text.chars().all(|c| !c.is_control() && c != '\x7f')
                                {
                                    e.prevent_default();
                                    e.stop_propagation();
                                    p.write_bytes(text.as_bytes());
                                    h_inp.with_mut(|st| st.reset_caret_blink());
                                }
                            }),
                        ],
                        pane_children,
                    ));
                }
            } else {
                let h_spawn = handle.clone();
                pane_nodes.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex-1 h-full flex flex-col items-center justify-center gap-2 text-[12px]".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![
                        NodeBlueprint::text("No active terminal sessions."),
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["px-3 py-1 rounded border-0 text-[12px] font-medium cursor-pointer whitespace-nowrap".to_string()],
                            vec![
                                Attribute::property("style", format!("background-color: {btn_bg}; color: #ffffff;")),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    h_spawn.exec("workbench.action.terminal.new", Value::Null);
                                }),
                            ],
                            vec![NodeBlueprint::text("New bash Terminal")],
                        ),
                    ],
                ));
            }

            let mut container_children = vec![
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex-1 h-full min-w-0 flex flex-row overflow-hidden".to_string()],
                    Vec::new(),
                    pane_nodes,
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["w-[152px] border-l p-1.5 flex flex-col gap-0.5 overflow-y-auto shrink-0".to_string()],
                    vec![Attribute::property("style", format!("border-color: {border};"))],
                    term_tab_pills,
                ),
            ];

            // Optional Launch Profile Dropdown (`+ ▾`)
            if wb.terminal_profile_menu_open {
                let menu_bg = theme.color("menu.background", "#1f1f1f");
                let menu_border = theme.color("menu.border", "#454545");
                let mut profile_items = Vec::new();
                for (i, prof) in TerminalProfile::discover_profiles().into_iter().enumerate() {
                    let h_p = handle.clone();
                    let pid = prof.id.clone();
                    let label = if i == 0 {
                        format!("{} (Default)", prof.label)
                    } else {
                        prof.label.clone()
                    };
                    profile_items.push(NodeBlueprint::element(
                        Tag::Button,
                        vec!["mx-1 px-2.5 h-[26px] rounded-[4px] flex items-center gap-2 text-left text-[12px] border-0 bg-transparent cursor-pointer hover:bg-[#04395e] hover:text-white whitespace-nowrap".to_string()],
                        vec![
                            Attribute::property("data-terminal-profile", prof.id.clone()),
                            Attribute::property("style", format!("color: {fg};")),
                            Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                h_p.exec("workbench.action.terminal.new", json!(pid));
                            }),
                        ],
                        vec![
                            render_codicon(Codicon::Terminal, 13.0, Some(muted)),
                            NodeBlueprint::text(label),
                        ],
                    ));
                }
                let h_sp = handle.clone();
                let h_cl = handle.clone();
                profile_items.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["my-1 h-[1px] w-full".to_string()],
                    vec![Attribute::property("style", format!("background-color: {menu_border};"))],
                    Vec::new(),
                ));
                profile_items.push(NodeBlueprint::element(
                    Tag::Button,
                    vec!["mx-1 px-2.5 h-[26px] rounded-[4px] flex items-center gap-2 text-left text-[12px] border-0 bg-transparent cursor-pointer hover:bg-[#04395e] hover:text-white whitespace-nowrap".to_string()],
                    vec![
                        Attribute::property("style", format!("color: {fg};")),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h_sp.exec("workbench.action.terminal.split", Value::Null);
                        }),
                    ],
                    vec![
                        render_codicon(Codicon::SplitHorizontal, 13.0, Some(muted)),
                        NodeBlueprint::text("Split Terminal"),
                    ],
                ));
                profile_items.push(NodeBlueprint::element(
                    Tag::Button,
                    vec!["mx-1 px-2.5 h-[26px] rounded-[4px] flex items-center gap-2 text-left text-[12px] border-0 bg-transparent cursor-pointer hover:bg-[#04395e] hover:text-white whitespace-nowrap".to_string()],
                    vec![
                        Attribute::property("style", format!("color: {fg};")),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h_cl.exec("workbench.action.terminal.clear", Value::Null);
                        }),
                    ],
                    vec![
                        render_codicon(Codicon::Trash, 13.0, Some(muted)),
                        NodeBlueprint::text("Clear Terminal"),
                    ],
                ));
                container_children.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["absolute top-1 right-[56px] w-[210px] py-1 rounded-[5px] border shadow-2xl z-40 flex flex-col".to_string()],
                    vec![
                        Attribute::property("data-terminal-profile-menu", "true"),
                        Attribute::property(
                            "style",
                            format!("background-color: {menu_bg}; border-color: {menu_border}; color: {fg};"),
                        ),
                    ],
                    profile_items,
                ));
            }

            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-0 min-h-0 flex flex-row relative overflow-hidden".to_string()],
                vec![Attribute::property("data-panel-terminal", "true")],
                container_children,
            )
        }
        BottomPanelTab::Ports => {
            let h_in = handle.clone();
            let h_add = handle.clone();
            let draft_port = wb.port_input_draft.clone();

            let mut port_rows = vec![
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-2 border-b flex items-center gap-2 shrink-0".to_string()],
                    vec![Attribute::property("style", format!("border-color: {border};"))],
                    vec![
                        NodeBlueprint::element(
                            Tag::Input,
                            vec!["w-[180px] h-[24px] px-2 rounded border text-[12px] font-mono outline-none".to_string()],
                            vec![
                                Attribute::property("id", "ports-forward-input"),
                                Attribute::property("type", "text"),
                                Attribute::property("placeholder", "Port number (e.g. 3000)"),
                                Attribute::property("value", draft_port.clone()),
                                Attribute::property("style", format!("background-color: {input_bg}; border-color: {input_border}; color: {fg};")),
                                Attribute::value_listener(EventType::Input, move |val: String| {
                                    h_in.with_mut(|st| st.port_input_draft = val);
                                }),
                            ],
                            Vec::new(),
                        ),
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["px-3 h-[24px] rounded border-0 text-[12px] font-medium cursor-pointer whitespace-nowrap".to_string()],
                            vec![
                                Attribute::property("data-port-forward-btn", "true"),
                                Attribute::property("style", format!("background-color: {btn_bg}; color: #ffffff;")),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    let p_num = draft_port.trim().parse::<u16>().unwrap_or(3000);
                                    h_add.with_mut(|st| {
                                        if !st.forwarded_ports.iter().any(|x| x.port == p_num) {
                                            st.forwarded_ports.push(ForwardedPort {
                                                port: p_num,
                                                local_address: format!("127.0.0.1:{p_num}"),
                                                process: "dev-server".to_string(),
                                                visibility: "Private".to_string(),
                                                label: format!("Port {p_num}"),
                                            });
                                        }
                                        st.port_input_draft.clear();
                                    });
                                }),
                            ],
                            vec![NodeBlueprint::text("Forward a Port")],
                        ),
                    ],
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-1.5 border-b grid grid-cols-12 text-[11px] font-semibold".to_string()],
                    vec![Attribute::property("style", format!("border-color: {border}; color: {muted};"))],
                    vec![
                        NodeBlueprint::element(Tag::Span, vec!["col-span-2".to_string()], Vec::new(), vec![NodeBlueprint::text("Port")]),
                        NodeBlueprint::element(Tag::Span, vec!["col-span-2".to_string()], Vec::new(), vec![NodeBlueprint::text("Label")]),
                        NodeBlueprint::element(Tag::Span, vec!["col-span-3".to_string()], Vec::new(), vec![NodeBlueprint::text("Forwarded Address")]),
                        NodeBlueprint::element(Tag::Span, vec!["col-span-2".to_string()], Vec::new(), vec![NodeBlueprint::text("Running Process")]),
                        NodeBlueprint::element(Tag::Span, vec!["col-span-2".to_string()], Vec::new(), vec![NodeBlueprint::text("Visibility")]),
                        NodeBlueprint::element(Tag::Span, vec!["col-span-1".to_string()], Vec::new(), vec![NodeBlueprint::text("")]),
                    ],
                ),
            ];
            for p in &wb.forwarded_ports {
                let h_rm = handle.clone();
                let port_num = p.port;
                port_rows.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-1.5 border-b grid grid-cols-12 items-center text-[12px] font-mono hover:bg-[#2a2d2e]".to_string()],
                    vec![
                        Attribute::property("data-port-row", p.port.to_string()),
                        Attribute::property("style", format!("border-color: {border}; color: {fg};")),
                    ],
                    vec![
                        NodeBlueprint::element(Tag::Span, vec!["col-span-2 flex items-center gap-1.5".to_string()], Vec::new(), vec![
                            render_codicon(Codicon::Ports, 13.0, Some("#73c991")),
                            NodeBlueprint::text(p.port.to_string()),
                        ]),
                        NodeBlueprint::element(Tag::Span, vec!["col-span-2".to_string()], Vec::new(), vec![NodeBlueprint::text(p.label.clone())]),
                        NodeBlueprint::element(Tag::Span, vec!["col-span-3".to_string()], vec![Attribute::property("style", "color: #3794ff;")], vec![NodeBlueprint::text(p.local_address.clone())]),
                        NodeBlueprint::element(Tag::Span, vec!["col-span-2".to_string()], Vec::new(), vec![NodeBlueprint::text(p.process.clone())]),
                        NodeBlueprint::element(Tag::Span, vec!["col-span-2".to_string()], Vec::new(), vec![NodeBlueprint::text(p.visibility.clone())]),
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["col-span-1 w-5 h-5 rounded flex items-center justify-center border-0 bg-transparent hover:bg-[#3c3c3c] cursor-pointer".to_string()],
                            vec![
                                Attribute::property("title", "Stop Forwarding Port"),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    h_rm.with_mut(|st| st.forwarded_ports.retain(|x| x.port != port_num));
                                }),
                            ],
                            vec![render_codicon(Codicon::Close, 11.0, Some(muted))],
                        ),
                    ],
                ));
            }
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-0 min-h-0 flex flex-col overflow-y-auto".to_string()],
                vec![Attribute::property("data-panel-ports", "true")],
                port_rows,
            )
        }
    }
}
