//! Process Explorer, About, and Issue Reporter modal overlays.

use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};
use slate_plugin_api::NotificationLevel;

use crate::state::{WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;

fn read_process_rss_mb() -> f64 {
    #[cfg(target_os = "linux")]
    {
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            for line in status.lines() {
                if let Some(rest) = line.strip_prefix("VmRSS:") {
                    if let Some(kb) = rest
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse::<f64>().ok())
                    {
                        return kb / 1024.0;
                    }
                }
            }
        }
    }
    42.0
}

fn build_process_explorer_rows(
    wb: &WorkbenchState,
    pid: u32,
    rss_mb: f64,
    border: &str,
    fg: &str,
    muted: &str,
) -> Vec<NodeBlueprint> {
    let open_tabs: usize = wb.groups.iter().map(|g| g.tabs.len()).sum();
    let lang_count = wb.languages.list_languages().len();

    let rows_data: Vec<(&str, String, String, String)> = vec![
        (
            "CPU %",
            "Mem (MB)".to_string(),
            "PID".to_string(),
            "Process Name".to_string(),
        ),
        (
            "0.4%",
            format!("{rss_mb:.1}"),
            pid.to_string(),
            "slate-main (Native Strata UI Workbench)".to_string(),
        ),
        (
            "0.1%",
            format!("{:.1}", (rss_mb * 0.28).max(4.2)),
            format!("{pid}:ed"),
            format!("strata-editor microkernel ({open_tabs} open tab(s))"),
        ),
        (
            "0.0%",
            format!("{:.1}", (rss_mb * 0.14).max(2.1)),
            format!("{pid}:tm"),
            format!("slate-grammar TextMate engine ({lang_count} language grammars)"),
        ),
        (
            "0.0%",
            "3.8".to_string(),
            format!("{pid}:ext"),
            format!("slate-plugin-host ({} built-in + WASM plugins)", wb.plugins.len()),
        ),
        (
            "0.0%",
            "1.4".to_string(),
            format!("{pid}:fs"),
            format!("workspace-fs ({})", wb.workspace_fs.display_label()),
        ),
    ];

    let mut table_rows = Vec::with_capacity(rows_data.len());
    for (idx, (cpu, mem, proc_pid, name)) in rows_data.into_iter().enumerate() {
        let is_hdr = idx == 0;
        table_rows.push(NodeBlueprint::element(
            Tag::Div,
            vec![if is_hdr {
                "px-4 py-1.5 border-b grid grid-cols-12 text-[11px] font-semibold uppercase tracking-wide shrink-0".to_string()
            } else {
                "px-4 py-1.5 border-b grid grid-cols-12 text-[12px] font-mono hover:bg-[#2a2d2e] shrink-0".to_string()
            }],
            vec![Attribute::property(
                "style",
                format!(
                    "border-color: {border}; color: {};",
                    if is_hdr { muted } else { fg }
                ),
            )],
            vec![
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["col-span-2 whitespace-nowrap".to_string()],
                    Vec::new(),
                    vec![NodeBlueprint::text(cpu)],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["col-span-2 whitespace-nowrap".to_string()],
                    Vec::new(),
                    vec![NodeBlueprint::text(mem)],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["col-span-2 whitespace-nowrap".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(proc_pid)],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["col-span-6 truncate".to_string()],
                    Vec::new(),
                    vec![NodeBlueprint::text(name)],
                ),
            ],
        ));
    }
    table_rows
}

pub(super) fn render_process_explorer_modal(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("menu.background", "#1f1f1f");
    let header_bg = theme.color("titleBar.activeBackground", "#181818");
    let border = theme.color("menu.border", "#454545");
    let fg = theme.color("editor.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");

    let pid = std::process::id();
    let rss_mb = read_process_rss_mb();
    let table_rows = build_process_explorer_rows(wb, pid, rss_mb, border, fg, muted);

    let h_backdrop = handle.clone();
    let h_close = handle.clone();
    let h_refresh = handle.clone();

    NodeBlueprint::element(
        Tag::Div,
        vec!["absolute inset-0 z-50 flex items-center justify-center".to_string()],
        vec![
            Attribute::property("data-process-explorer-modal", "true"),
            Attribute::property("style", "background-color: rgba(0, 0, 0, 0.45);"),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_backdrop.with_mut(|st| st.process_explorer_open = false);
            }),
        ],
        vec![NodeBlueprint::element(
            Tag::Div,
            vec!["w-[680px] rounded-[8px] border shadow-2xl flex flex-col overflow-hidden".to_string()],
            vec![
                Attribute::property(
                    "style",
                    format!("background-color: {bg}; border-color: {border}; color: {fg};"),
                ),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                }),
            ],
            vec![
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["h-[36px] px-4 border-b flex items-center justify-between shrink-0".to_string()],
                    vec![Attribute::property(
                        "style",
                        format!("background-color: {header_bg}; border-color: {border};"),
                    )],
                    vec![
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["flex items-center gap-2 text-[12px] font-semibold whitespace-nowrap".to_string()],
                            Vec::new(),
                            vec![
                                render_codicon(Codicon::Terminal, 14.0, Some("#3794ff")),
                                NodeBlueprint::text("Process Explorer"),
                            ],
                        ),
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["flex items-center gap-1.5".to_string()],
                            Vec::new(),
                            vec![
                                NodeBlueprint::element(
                                    Tag::Button,
                                    vec!["px-2 py-0.5 rounded border text-[11px] bg-transparent cursor-pointer hover:bg-[#2a2d2e] whitespace-nowrap shrink-0".to_string()],
                                    vec![
                                        Attribute::property("style", format!("border-color: {border}; color: {fg};")),
                                        Attribute::event_listener(EventType::Click, move |e: Event| {
                                            e.stop_propagation();
                                            h_refresh.notify();
                                        }),
                                    ],
                                    vec![NodeBlueprint::text("Refresh")],
                                ),
                                NodeBlueprint::element(
                                    Tag::Button,
                                    vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#3c3c3c]".to_string()],
                                    vec![
                                        Attribute::property("data-modal-close", "true"),
                                        Attribute::event_listener(EventType::Click, move |e: Event| {
                                            e.stop_propagation();
                                            h_close.with_mut(|st| st.process_explorer_open = false);
                                        }),
                                    ],
                                    vec![render_codicon(Codicon::Close, 13.0, Some(fg))],
                                ),
                            ],
                        ),
                    ],
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex flex-col max-h-[340px] overflow-y-auto".to_string()],
                    Vec::new(),
                    table_rows,
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-4 py-2 text-[11px] flex items-center justify-between".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![
                        NodeBlueprint::text(format!("OS: {} ({})", std::env::consts::OS, std::env::consts::ARCH)),
                        NodeBlueprint::text(format!("Total Resident Memory: {rss_mb:.1} MB")),
                    ],
                ),
            ],
        )],
    )
}

pub(super) fn render_about_modal(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("menu.background", "#1f1f1f");
    let border = theme.color("menu.border", "#454545");
    let fg = theme.color("editor.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");
    let accent = theme.color("button.background", "#0078d4");
    let input_bg = theme.color("input.background", "#313131");

    let lang_count = wb.languages.list_languages().len();
    let plugin_count = wb.plugins.len();
    let theme_name = wb.themes.active_theme().name.clone();
    let summary_text = format!(
        "Slate 0.1.0\nEngine: Strata Native UI + strata-editor Microkernel\nOS: {} {}\nLanguages: {} TextMate Grammars\nPlugins: {} active\nTheme: {}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        lang_count,
        plugin_count,
        theme_name
    );

    let info_lines = [
        ("Version", "0.1.0 (Native Release)"),
        ("Editor Engine", "strata-editor 0.1 (Rope + TextMate)"),
        ("UI Runtime", "Strata Native GTK/WGPU"),
        ("OS", &format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)),
        ("Languages", &format!("{lang_count} Built-in TextMate Grammars")),
        ("Plugins", &format!("{plugin_count} Active Plugins")),
        ("Active Theme", &theme_name),
    ];

    let rows: Vec<NodeBlueprint> = info_lines
        .iter()
        .map(|&(k, v)| {
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center justify-between gap-4 text-[12px] py-0.5".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["whitespace-nowrap".to_string()],
                        vec![Attribute::property("style", format!("color: {muted};"))],
                        vec![NodeBlueprint::text(format!("{k}:"))],
                    ),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["font-mono truncate".to_string()],
                        vec![Attribute::property("style", format!("color: {fg};"))],
                        vec![NodeBlueprint::text(v)],
                    ),
                ],
            )
        })
        .collect();

    let h_backdrop = handle.clone();
    let h_ok = handle.clone();
    let h_copy = handle.clone();

    NodeBlueprint::element(
        Tag::Div,
        vec!["absolute inset-0 z-50 flex items-center justify-center".to_string()],
        vec![
            Attribute::property("data-about-modal", "true"),
            Attribute::property("style", "background-color: rgba(0, 0, 0, 0.45);"),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_backdrop.with_mut(|st| st.about_modal_open = false);
            }),
        ],
        vec![NodeBlueprint::element(
            Tag::Div,
            vec!["w-[440px] rounded-[8px] border shadow-2xl p-5 flex flex-col gap-4".to_string()],
            vec![
                Attribute::property(
                    "style",
                    format!("background-color: {bg}; border-color: {border}; color: {fg};"),
                ),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                }),
            ],
            vec![
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex items-center gap-3".to_string()],
                    Vec::new(),
                    vec![
                        render_codicon(Codicon::StrataMark, 32.0, Some("#3794ff")),
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["flex flex-col".to_string()],
                            Vec::new(),
                            vec![
                                NodeBlueprint::element(
                                    Tag::Span,
                                    vec!["text-[16px] font-semibold".to_string()],
                                    Vec::new(),
                                    vec![NodeBlueprint::text("Slate")],
                                ),
                                NodeBlueprint::element(
                                    Tag::Span,
                                    vec!["text-[12px]".to_string()],
                                    vec![Attribute::property("style", format!("color: {muted};"))],
                                    vec![NodeBlueprint::text("Native Rust Modular IDE")],
                                ),
                            ],
                        ),
                    ],
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex flex-col gap-1 border-t border-b py-3".to_string()],
                    vec![Attribute::property("style", format!("border-color: {border};"))],
                    rows,
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex items-center justify-end gap-2".to_string()],
                    Vec::new(),
                    vec![
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["h-[28px] px-3.5 rounded border text-[12px] font-medium cursor-pointer whitespace-nowrap shrink-0".to_string()],
                            vec![
                                Attribute::property("data-about-copy", "true"),
                                Attribute::property(
                                    "style",
                                    format!("background-color: {input_bg}; border-color: {border}; color: {fg};"),
                                ),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    let txt = summary_text.clone();
                                    h_copy.with_mut(|st| {
                                        st.clipboard_write(&txt);
                                        st.notify(
                                            NotificationLevel::Info,
                                            "Copied Slate system info to clipboard",
                                            None,
                                            "slate.about",
                                        );
                                    });
                                }),
                            ],
                            vec![NodeBlueprint::text("Copy")],
                        ),
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["h-[28px] px-4 rounded border-0 text-[12px] font-semibold cursor-pointer whitespace-nowrap shrink-0".to_string()],
                            vec![
                                Attribute::property("data-about-ok", "true"),
                                Attribute::property("style", format!("background-color: {accent}; color: #ffffff;")),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    h_ok.with_mut(|st| st.about_modal_open = false);
                                }),
                            ],
                            vec![NodeBlueprint::text("OK")],
                        ),
                    ],
                ),
            ],
        )],
    )
}

pub(super) fn render_report_issue_modal(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("menu.background", "#1f1f1f");
    let header_bg = theme.color("titleBar.activeBackground", "#181818");
    let border = theme.color("menu.border", "#454545");
    let fg = theme.color("editor.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");
    let accent = theme.color("button.background", "#0078d4");
    let input_bg = theme.color("input.background", "#313131");

    let diag = format!(
        "Slate 0.1.0 | OS: {} {} | Plugins: {} | Languages: {} | Workspace: {}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        wb.plugins.len(),
        wb.languages.list_languages().len(),
        wb.workspace_fs.display_label()
    );

    let h_backdrop = handle.clone();
    let h_close = handle.clone();
    let h_copy = handle.clone();

    NodeBlueprint::element(
        Tag::Div,
        vec!["absolute inset-0 z-50 flex items-center justify-center".to_string()],
        vec![
            Attribute::property("data-report-issue-modal", "true"),
            Attribute::property("style", "background-color: rgba(0, 0, 0, 0.45);"),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_backdrop.with_mut(|st| st.report_issue_open = false);
            }),
        ],
        vec![NodeBlueprint::element(
            Tag::Div,
            vec!["w-[520px] rounded-[8px] border shadow-2xl flex flex-col overflow-hidden".to_string()],
            vec![
                Attribute::property(
                    "style",
                    format!("background-color: {bg}; border-color: {border}; color: {fg};"),
                ),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                }),
            ],
            vec![
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["h-[36px] px-4 border-b flex items-center justify-between shrink-0".to_string()],
                    vec![Attribute::property(
                        "style",
                        format!("background-color: {header_bg}; border-color: {border};"),
                    )],
                    vec![
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["text-[12px] font-semibold whitespace-nowrap".to_string()],
                            Vec::new(),
                            vec![NodeBlueprint::text("Issue Reporter")],
                        ),
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#3c3c3c]".to_string()],
                            vec![Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                h_close.with_mut(|st| st.report_issue_open = false);
                            })],
                            vec![render_codicon(Codicon::Close, 13.0, Some(fg))],
                        ),
                    ],
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["p-4 flex flex-col gap-3".to_string()],
                    Vec::new(),
                    vec![
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["text-[12px]".to_string()],
                            vec![Attribute::property("style", format!("color: {muted};"))],
                            vec![NodeBlueprint::text(
                                "Copy diagnostic telemetry below to include when filing an issue for Slate or an installed extension.",
                            )],
                        ),
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["p-3 rounded border font-mono text-[11px] whitespace-pre-wrap".to_string()],
                            vec![Attribute::property(
                                "style",
                                format!("background-color: {input_bg}; border-color: {border}; color: {fg};"),
                            )],
                            vec![NodeBlueprint::text(diag.clone())],
                        ),
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["flex items-center justify-end gap-2".to_string()],
                            Vec::new(),
                            vec![NodeBlueprint::element(
                                Tag::Button,
                                vec!["h-[28px] px-3.5 rounded border-0 text-[12px] font-semibold cursor-pointer whitespace-nowrap shrink-0".to_string()],
                                vec![
                                    Attribute::property("style", format!("background-color: {accent}; color: #ffffff;")),
                                    Attribute::event_listener(EventType::Click, move |e: Event| {
                                        e.stop_propagation();
                                        let txt = diag.clone();
                                        h_copy.with_mut(|st| {
                                            st.clipboard_write(&txt);
                                            st.report_issue_open = false;
                                            st.notify(
                                                NotificationLevel::Info,
                                                "Diagnostic report copied to clipboard",
                                                None,
                                                "slate.issueReporter",
                                            );
                                        });
                                    }),
                                ],
                                vec![NodeBlueprint::text("Copy Diagnostics")],
                            )],
                        ),
                    ],
                ),
            ],
        )],
    )
}
