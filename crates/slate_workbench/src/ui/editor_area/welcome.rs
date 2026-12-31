//! Workbench Welcome Page tab view.

use serde_json::{json, Value};
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, render_file_icon, Codicon};

use crate::state::{WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;

pub(super) fn render_welcome_page(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let fg = theme.color("editor.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#858585");
    let accent = theme.color("focusBorder", "#0078d4");
    let border = theme.color("tab.border", "#2b2b2b");
    let card_bg = theme.color("titleBar.activeBackground", "#181818");

    let action_link = |icon: Codicon, label: &str, cmd: &'static str| {
        let h = handle.clone();
        NodeBlueprint::element(
            Tag::Button,
            vec!["flex items-center gap-2 py-1 text-[13px] border-0 bg-transparent cursor-pointer text-left hover:underline".to_string()],
            vec![
                Attribute::property("data-welcome-action", cmd),
                Attribute::property("style", format!("color: {accent};")),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    h.exec(cmd, Value::Null);
                }),
            ],
            vec![render_codicon(icon, 15.0, Some(accent)), NodeBlueprint::text(label)],
        )
    };

    let mut recent_rows = Vec::new();
    for path in wb.recent_files.iter().take(6) {
        let h_rec = handle.clone();
        let p_owned = path.clone();
        let spec = wb.icon_theme.resolve(path, false, false);
        let file_name = path.rsplit('/').next().unwrap_or(path).to_string();
        recent_rows.push(NodeBlueprint::element(
            Tag::Button,
            vec!["flex items-center gap-2 py-1 text-[12px] border-0 bg-transparent cursor-pointer text-left min-w-0 hover:bg-[#2a2d2e] rounded px-1".to_string()],
            vec![
                Attribute::property("data-welcome-recent", path.clone()),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    h_rec.exec("workbench.openFile", json!(p_owned));
                }),
            ],
            vec![
                render_file_icon(&spec, 14.0),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["font-medium whitespace-nowrap".to_string()],
                    vec![Attribute::property("style", format!("color: {accent};"))],
                    vec![NodeBlueprint::text(file_name)],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["text-[11px] font-mono truncate".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(path.clone())],
                ),
            ],
        ));
    }
    if recent_rows.is_empty() {
        recent_rows.push(NodeBlueprint::element(
            Tag::Span,
            vec!["text-[12px]".to_string()],
            vec![Attribute::property("style", format!("color: {muted};"))],
            vec![NodeBlueprint::text("No recently opened files yet.")],
        ));
    }

    let walkthrough_card = |icon: Codicon, title: &str, desc: &str, pct: u8, cmd: &'static str| {
        let h_w = handle.clone();
        NodeBlueprint::element(
            Tag::Button,
            vec!["w-full p-3.5 rounded-[6px] border flex flex-col gap-2 text-left cursor-pointer hover:bg-[#2a2d2e]".to_string()],
            vec![
                Attribute::property("data-welcome-walkthrough", cmd),
                Attribute::property(
                    "style",
                    format!("background-color: {card_bg}; border-color: {border}; color: {fg};"),
                ),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    h_w.exec(cmd, Value::Null);
                }),
            ],
            vec![
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex items-center gap-2.5".to_string()],
                    Vec::new(),
                    vec![
                        render_codicon(icon, 16.0, Some(accent)),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["text-[13px] font-semibold".to_string()],
                            Vec::new(),
                            vec![NodeBlueprint::text(title)],
                        ),
                    ],
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["text-[12px] leading-snug".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(desc)],
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["w-full h-[3px] rounded overflow-hidden mt-1".to_string()],
                    vec![Attribute::property("style", format!("background-color: {border};"))],
                    vec![NodeBlueprint::element(
                        Tag::Div,
                        vec!["h-full rounded".to_string()],
                        vec![Attribute::property(
                            "style",
                            format!("width: {pct}%; background-color: {accent};"),
                        )],
                        Vec::new(),
                    )],
                ),
            ],
        )
    };

    NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 h-0 min-h-0 overflow-y-auto px-12 py-10 flex flex-col gap-8 max-w-[920px]".to_string()],
        vec![Attribute::property("data-studio-welcome", "true")],
        vec![
            // Top Branding Header
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center gap-4".to_string()],
                Vec::new(),
                vec![
                    render_codicon(Codicon::StrataMark, 40.0, Some(accent)),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex flex-col gap-0.5".to_string()],
                        Vec::new(),
                        vec![
                            NodeBlueprint::element(
                                Tag::Div,
                                vec!["text-[28px] font-semibold leading-tight".to_string()],
                                vec![Attribute::property("style", format!("color: {fg};"))],
                                vec![NodeBlueprint::text("Slate")],
                            ),
                            NodeBlueprint::element(
                                Tag::Div,
                                vec!["text-[14px]".to_string()],
                                vec![Attribute::property("style", format!("color: {muted};"))],
                                vec![NodeBlueprint::text(format!(
                                    "Editing evolved · {} plugins · {} languages · Workspace: {}",
                                    wb.plugins.len(),
                                    wb.languages.list_languages().len(),
                                    wb.workspace_fs.root_path()
                                ))],
                            ),
                        ],
                    ),
                ],
            ),
            // Exact 2-Column Body: Left (Start + Recent), Right (Walkthroughs)
            NodeBlueprint::element(
                Tag::Div,
                vec!["grid grid-cols-2 gap-10 items-start".to_string()],
                Vec::new(),
                vec![
                    // Left Column: Start + Recent
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex flex-col gap-6 min-w-0".to_string()],
                        Vec::new(),
                        vec![
                            NodeBlueprint::element(
                                Tag::Div,
                                vec!["flex flex-col gap-1".to_string()],
                                Vec::new(),
                                vec![
                                    NodeBlueprint::element(
                                        Tag::Div,
                                        vec!["text-[15px] font-medium mb-1".to_string()],
                                        vec![Attribute::property("style", format!("color: {fg};"))],
                                        vec![NodeBlueprint::text("Start")],
                                    ),
                                    action_link(Codicon::NewFile, "New File...", "file.newFile"),
                                    action_link(Codicon::GoToFile, "Open File... (Ctrl+P)", "workbench.action.quickOpen"),
                                    action_link(Codicon::Terminal, "Interactive Editor Playground", "workbench.action.openPlayground"),
                                    action_link(Codicon::SettingsGear, "Open Settings (Ctrl+,)", "workbench.action.openSettings"),
                                    action_link(Codicon::Sparkle, "Color Theme... (Ctrl+K Ctrl+T)", "workbench.action.selectTheme"),
                                    action_link(Codicon::Extensions, "Extensions Marketplace", "workbench.view.extensions"),
                                    action_link(Codicon::RemoteExplorer, "Connect to Remote...", "workbench.view.remote"),
                                ],
                            ),
                            NodeBlueprint::element(
                                Tag::Div,
                                vec!["flex flex-col gap-1 min-w-0".to_string()],
                                Vec::new(),
                                {
                                    let mut r = vec![NodeBlueprint::element(
                                        Tag::Div,
                                        vec!["text-[15px] font-medium mb-1".to_string()],
                                        vec![Attribute::property("style", format!("color: {fg};"))],
                                        vec![NodeBlueprint::text("Recent")],
                                    )];
                                    r.extend(recent_rows);
                                    r
                                },
                            ),
                        ],
                    ),
                    // Right Column: Walkthroughs
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex flex-col gap-3 min-w-0".to_string()],
                        Vec::new(),
                        vec![
                            NodeBlueprint::element(
                                Tag::Div,
                                vec!["text-[15px] font-medium".to_string()],
                                vec![Attribute::property("style", format!("color: {fg};"))],
                                vec![NodeBlueprint::text("Walkthroughs")],
                            ),
                            walkthrough_card(
                                Codicon::Terminal,
                                "Get Started with Slate",
                                "Try multi-cursor editing, TextMate syntax highlighting, and language commenting live in the Editor Playground.",
                                75,
                                "workbench.action.openPlayground",
                            ),
                            walkthrough_card(
                                Codicon::Sparkle,
                                "Pick Your Theme & Layout",
                                "Switch between Dark Modern, Light Modern, Abyss, Midnight Amber, and customize panel or sidebar placement.",
                                50,
                                "workbench.action.selectTheme",
                            ),
                            walkthrough_card(
                                Codicon::Extensions,
                                "Install Signed .slx Extensions",
                                "Browse the online Marketplace to install language servers, themes, and tools live.",
                                35,
                                "workbench.view.extensions",
                            ),
                        ],
                    ),
                ],
            ),
        ],
    )
}
