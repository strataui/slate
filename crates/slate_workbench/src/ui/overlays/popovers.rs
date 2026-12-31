//! Command Center dropdown, Customize Layout popover, Notifications drawer, and Debug toolbar.

use serde_json::{json, Value};
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, render_file_icon, Codicon};
use slate_plugin_api::NotificationLevel;

use crate::state::{WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;

pub(super) fn render_command_center_dropdown(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("menu.background", "#1f1f1f");
    let border = theme.color("menu.border", "#454545");
    let fg = theme.color("menu.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");

    let quick_actions: &[(&str, &str, &str, Codicon)] = &[
        ("Search files by name", "workbench.action.quickOpen", "Ctrl+P", Codicon::File),
        ("Show and Run Commands", "workbench.action.showCommands", "Ctrl+Shift+P", Codicon::Terminal),
        ("Search for text (%)", "workbench.view.search", "Ctrl+Shift+F", Codicon::Search),
        ("Go to Symbol in Editor (@)", "workbench.action.gotoSymbol", "Ctrl+Shift+O", Codicon::SymbolFunction),
        ("Go to Symbol in Workspace (#)", "workbench.action.gotoSymbolWorkspace", "Ctrl+T", Codicon::SymbolClass),
        ("Go to Line/Column (:)", "workbench.action.gotoLine", "Ctrl+G", Codicon::ArrowRight),
        ("Open Settings", "workbench.action.openSettings", "Ctrl+,", Codicon::SettingsGear),
        ("Color Theme", "workbench.action.selectTheme", "Ctrl+K Ctrl+T", Codicon::Sparkle),
    ];

    let mut rows = Vec::new();
    for &(label, cmd, sc, ic) in quick_actions {
        let h = handle.clone();
        let cmd_s = cmd.to_string();
        rows.push(NodeBlueprint::element(
            Tag::Button,
            vec!["mx-1 px-2.5 h-[26px] rounded-[4px] flex items-center gap-2 text-left border-0 bg-transparent cursor-pointer hover:bg-[#04395e] hover:text-white".to_string()],
            vec![
                Attribute::property("data-cc-item", cmd),
                Attribute::property("style", format!("color: {fg};")),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    h.exec(&cmd_s, Value::Null);
                }),
            ],
            vec![
                render_codicon(ic, 14.0, Some(muted)),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["text-[12px] truncate".to_string()],
                    Vec::new(),
                    vec![NodeBlueprint::text(label)],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["ml-auto text-[11px] font-mono shrink-0".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(sc)],
                ),
            ],
        ));
    }

    if !wb.recent_files.is_empty() {
        rows.push(NodeBlueprint::element(
            Tag::Div,
            vec!["px-3 pt-2 pb-1 text-[10px] font-semibold tracking-wider uppercase border-t mt-1".to_string()],
            vec![Attribute::property(
                "style",
                format!("color: {muted}; border-color: {border};"),
            )],
            vec![NodeBlueprint::text("Recently Opened")],
        ));
        for path in wb.recent_files.iter().take(5) {
            let h = handle.clone();
            let p_owned = path.clone();
            let spec = wb.icon_theme.resolve(path, false, false);
            rows.push(NodeBlueprint::element(
                Tag::Button,
                vec!["mx-1 px-2.5 h-[25px] rounded-[4px] flex items-center gap-2 text-left border-0 bg-transparent cursor-pointer hover:bg-[#04395e] hover:text-white".to_string()],
                vec![
                    Attribute::property("data-cc-recent", path.clone()),
                    Attribute::property("style", format!("color: {fg};")),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h.exec("workbench.openFile", json!(p_owned));
                    }),
                ],
                vec![
                    render_file_icon(&spec, 14.0),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["text-[12px] truncate".to_string()],
                        Vec::new(),
                        vec![NodeBlueprint::text(path.clone())],
                    ),
                ],
            ));
        }
    }

    NodeBlueprint::element(
        Tag::Div,
        vec!["absolute top-[38px] left-1/2 -translate-x-1/2 w-[500px] py-1.5 rounded-[6px] border shadow-2xl z-50 flex flex-col".to_string()],
        vec![
            Attribute::property("data-command-center-dropdown", "true"),
            Attribute::property(
                "style",
                format!("background-color: {bg}; border-color: {border}; color: {fg};"),
            ),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
            }),
        ],
        rows,
    )
}

pub(super) fn render_customize_layout_popover(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("menu.background", "#1f1f1f");
    let border = theme.color("menu.border", "#454545");
    let fg = theme.color("menu.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");

    let section_hdr = |title: &str| {
        NodeBlueprint::element(
            Tag::Div,
            vec!["px-3 pt-2 pb-1 text-[10px] font-semibold tracking-wider uppercase".to_string()],
            vec![Attribute::property("style", format!("color: {muted};"))],
            vec![NodeBlueprint::text(title)],
        )
    };

    let toggle_row = |label: &str, checked: bool, detail: &str, cmd: &'static str, args: Value| {
        let h = handle.clone();
        NodeBlueprint::element(
            Tag::Button,
            vec!["mx-1 px-2 h-[26px] rounded-[4px] flex items-center gap-2 text-left border-0 bg-transparent cursor-pointer hover:bg-[#04395e] hover:text-white".to_string()],
            vec![
                Attribute::property("data-layout-opt", label),
                Attribute::property("style", format!("color: {fg};")),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    h.exec(cmd, args.clone());
                }),
            ],
            vec![
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["w-4 flex items-center justify-center shrink-0".to_string()],
                    Vec::new(),
                    if checked {
                        vec![render_codicon(Codicon::Check, 13.0, Some("#3794ff"))]
                    } else {
                        Vec::new()
                    },
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["text-[12px]".to_string()],
                    Vec::new(),
                    vec![NodeBlueprint::text(label)],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["ml-auto text-[11px]".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(detail)],
                ),
            ],
        )
    };

    let h_reset = handle.clone();
    let h_close = handle.clone();

    NodeBlueprint::element(
        Tag::Div,
        vec!["absolute top-[38px] right-[140px] w-[360px] rounded-[6px] border shadow-2xl z-50 flex flex-col overflow-hidden".to_string()],
        vec![
            Attribute::property("data-customize-layout-popover", "true"),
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
                vec!["px-3 py-2 border-b flex items-center justify-between text-[12px] font-semibold".to_string()],
                vec![Attribute::property("style", format!("border-color: {border};"))],
                vec![
                    NodeBlueprint::text("Customize Layout"),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex items-center gap-1".to_string()],
                        Vec::new(),
                        vec![
                            NodeBlueprint::element(
                                Tag::Button,
                                vec!["px-2 h-5 rounded text-[11px] border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer".to_string()],
                                vec![
                                    Attribute::property("data-layout-reset", "true"),
                                    Attribute::property("style", format!("color: {muted};")),
                                    Attribute::event_listener(EventType::Click, move |e: Event| {
                                        e.stop_propagation();
                                        h_reset.exec("workbench.action.resetLayout", Value::Null);
                                    }),
                                ],
                                vec![NodeBlueprint::text("Reset")],
                            ),
                            NodeBlueprint::element(
                                Tag::Button,
                                vec!["w-5 h-5 rounded flex items-center justify-center border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer".to_string()],
                                vec![Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    h_close.with_mut(|st| st.customize_layout_open = false);
                                })],
                                vec![render_codicon(Codicon::Close, 12.0, Some(fg))],
                            ),
                        ],
                    ),
                ],
            ),
            NodeBlueprint::element(
                Tag::Div,
                vec!["py-1 flex flex-col max-h-[420px] overflow-y-auto".to_string()],
                Vec::new(),
                vec![
                    section_hdr("Visibility"),
                    toggle_row("Menu Bar", wb.menu_bar_visible, "", "workbench.action.toggleMenuBar", Value::Null),
                    toggle_row("Primary Side Bar", wb.primary_sidebar_visible, "Ctrl+B", "workbench.action.toggleSidebarVisibility", Value::Null),
                    toggle_row("Secondary Side Bar", wb.secondary_sidebar_visible, "Ctrl+Alt+B", "workbench.action.toggleAuxiliaryBar", Value::Null),
                    toggle_row("Panel", wb.bottom_panel_visible, "Ctrl+J", "workbench.action.togglePanel", Value::Null),
                    toggle_row("Status Bar", wb.status_bar_visible, "", "workbench.action.toggleStatusbarVisibility", Value::Null),
                    section_hdr("Primary Side Bar Position"),
                    toggle_row("Left", !wb.primary_sidebar_right, "", "workbench.action.toggleSidebarPosition", Value::Null),
                    toggle_row("Right", wb.primary_sidebar_right, "", "workbench.action.toggleSidebarPosition", Value::Null),
                    section_hdr("Activity Bar Position"),
                    toggle_row("Default (Side)", wb.activity_bar_position == "default", "", "workbench.action.setActivityBarPosition", json!("default")),
                    toggle_row("Top", wb.activity_bar_position == "top", "", "workbench.action.setActivityBarPosition", json!("top")),
                    toggle_row("Bottom", wb.activity_bar_position == "bottom", "", "workbench.action.setActivityBarPosition", json!("bottom")),
                    toggle_row("Hidden", wb.activity_bar_position == "hidden", "", "workbench.action.setActivityBarPosition", json!("hidden")),
                    section_hdr("Modes"),
                    toggle_row("Full Screen", wb.full_screen, "F11", "workbench.action.toggleFullScreen", Value::Null),
                    toggle_row("Zen Mode", wb.zen_mode, "Ctrl+K Z", "workbench.action.toggleZenMode", Value::Null),
                    toggle_row("Centered Layout", wb.centered_layout, "", "workbench.action.toggleCenteredLayout", Value::Null),
                ],
            ),
        ],
    )
}

pub(super) fn render_notifications_drawer(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("menu.background", "#1f1f1f");
    let border = theme.color("menu.border", "#454545");
    let fg = theme.color("menu.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#858585");

    let h_clear = handle.clone();
    let h_close = handle.clone();

    let rows: Vec<NodeBlueprint> = if wb.notifications.is_empty() {
        vec![NodeBlueprint::element(
            Tag::Div,
            vec!["p-4 text-[12px]".to_string()],
            vec![Attribute::property("style", format!("color: {muted};"))],
            vec![NodeBlueprint::text("No new notifications.")],
        )]
    } else {
        wb.notifications
            .iter()
            .take(8)
            .map(|n| {
                let (ic, col) = match n.level {
                    NotificationLevel::Error => (Codicon::Error, "#f14c4c"),
                    NotificationLevel::Warning => (Codicon::Warning, "#cca700"),
                    NotificationLevel::Info => (Codicon::Info, "#3794ff"),
                };
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-2 border-b flex items-start gap-2 text-[12px]".to_string()],
                    vec![Attribute::property("style", format!("border-color: {border};"))],
                    vec![
                        render_codicon(ic, 14.0, Some(col)),
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["flex flex-col min-w-0".to_string()],
                            Vec::new(),
                            vec![
                                NodeBlueprint::text(n.title.clone()),
                                NodeBlueprint::element(
                                    Tag::Span,
                                    vec!["text-[10px]".to_string()],
                                    vec![Attribute::property("style", format!("color: {muted};"))],
                                    vec![NodeBlueprint::text(format!("Source: {}", n.source))],
                                ),
                            ],
                        ),
                    ],
                )
            })
            .collect()
    };

    NodeBlueprint::element(
        Tag::Div,
        vec!["absolute right-3 bottom-[28px] w-[360px] rounded border shadow-2xl z-50 flex flex-col overflow-hidden".to_string()],
        vec![
            Attribute::property("data-studio-notifications", "true"),
            Attribute::property(
                "style",
                format!("background-color: {bg}; border-color: {border}; color: {fg};"),
            ),
        ],
        vec![
            NodeBlueprint::element(
                Tag::Div,
                vec!["px-3 py-1.5 border-b flex items-center justify-between text-[11px] font-semibold".to_string()],
                vec![Attribute::property("style", format!("border-color: {border};"))],
                vec![
                    NodeBlueprint::text(format!("NOTIFICATIONS ({})", wb.notifications.len())),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex items-center gap-2".to_string()],
                        Vec::new(),
                        vec![
                            NodeBlueprint::element(
                                Tag::Button,
                                vec!["text-[11px] border-0 bg-transparent cursor-pointer".to_string()],
                                vec![
                                    Attribute::property("style", format!("color: {muted};")),
                                    Attribute::event_listener(EventType::Click, move |e: Event| {
                                        e.stop_propagation();
                                        h_clear.with_mut(|state| state.notifications.clear());
                                    }),
                                ],
                                vec![NodeBlueprint::text("Clear All")],
                            ),
                            NodeBlueprint::element(
                                Tag::Button,
                                vec!["w-5 h-5 flex items-center justify-center border-0 bg-transparent cursor-pointer".to_string()],
                                vec![Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    h_close.with_mut(|state| state.notifications_open = false);
                                })],
                                vec![render_codicon(Codicon::Close, 12.0, Some(fg))],
                            ),
                        ],
                    ),
                ],
            ),
            NodeBlueprint::element(
                Tag::Div,
                vec!["max-h-[260px] overflow-y-auto flex flex-col".to_string()],
                Vec::new(),
                rows,
            ),
        ],
    )
}

pub(super) fn render_debug_toolbar(
    handle: &WorkbenchHandle,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("menu.background", "#1f1f1f");
    let border = theme.color("menu.border", "#454545");

    let btn = |icon: Codicon, color: &str, tip: &str, cmd: &'static str| {
        let h = handle.clone();
        NodeBlueprint::element(
            Tag::Button,
            vec!["w-7 h-7 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e]".to_string()],
            vec![
                Attribute::property("data-debug-btn", cmd),
                Attribute::property("title", tip),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    h.exec(cmd, json!(null));
                }),
            ],
            vec![render_codicon(icon, 14.0, Some(color))],
        )
    };

    NodeBlueprint::element(
        Tag::Div,
        vec!["absolute top-[42px] left-1/2 -translate-x-1/2 px-2 py-1 rounded border shadow-xl z-40 flex items-center gap-1".to_string()],
        vec![
            Attribute::property("data-studio-debug-toolbar", "true"),
            Attribute::property(
                "style",
                format!("background-color: {bg}; border-color: {border};"),
            ),
        ],
        vec![
            btn(Codicon::Play, "#73c991", "Continue (F5)", "workbench.action.debug.continue"),
            btn(Codicon::DebugStepOver, "#3794ff", "Step Over (F10)", "workbench.action.debug.stepOver"),
            btn(Codicon::DebugStepInto, "#3794ff", "Step Into (F11)", "workbench.action.debug.stepInto"),
            btn(Codicon::DebugStepOut, "#3794ff", "Step Out (Shift+F11)", "workbench.action.debug.stepOut"),
            btn(Codicon::DebugRestart, "#73c991", "Restart", "workbench.action.debug.restart"),
            btn(Codicon::DebugStop, "#f14c4c", "Stop (Shift+F5)", "workbench.action.debug.stop"),
        ],
    )
}
