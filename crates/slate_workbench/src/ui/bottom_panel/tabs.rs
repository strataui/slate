//! Panel tab bodies (`PROBLEMS`, `OUTPUT`, `DEBUG CONSOLE`, `PORTS`, and `TERMINAL` dispatch).

use serde_json::json;
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};
use slate_plugin_api::ProblemSeverity;

use crate::state::{BottomPanelTab, ForwardedPort, WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;

use super::terminal::render_terminal_tab;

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
            render_problems_tab(handle, wb, active_border, fg, muted, err_c, warn_c)
        }
        BottomPanelTab::Output => render_output_tab(handle, wb, border, muted),
        BottomPanelTab::DebugConsole => {
            render_debug_console_tab(handle, wb, border, active_border, fg, input_bg, input_border)
        }
        BottomPanelTab::Terminal => {
            render_terminal_tab(handle, wb, theme, bg, border, active_border, fg, muted, input_bg, btn_bg)
        }
        BottomPanelTab::Ports => {
            render_ports_tab(handle, wb, border, fg, muted, input_bg, input_border, btn_bg)
        }
    }
}

fn render_problems_tab(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    active_border: &str,
    fg: &str,
    muted: &str,
    err_c: &str,
    warn_c: &str,
) -> NodeBlueprint {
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

fn render_output_tab(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    border: &str,
    muted: &str,
) -> NodeBlueprint {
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

fn render_debug_console_tab(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    border: &str,
    active_border: &str,
    fg: &str,
    input_bg: &str,
    input_border: &str,
) -> NodeBlueprint {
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

#[allow(clippy::too_many_arguments)]
fn render_ports_tab(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    border: &str,
    fg: &str,
    muted: &str,
    input_bg: &str,
    input_border: &str,
    btn_bg: &str,
) -> NodeBlueprint {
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
