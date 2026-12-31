//! Extension Details tab view (hero header, tab strip, README, metadata sidebar).

use serde_json::json;
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{extension_icon_palette, render_codicon, render_extension_icon, Codicon};

use crate::state::{ExtensionDetailViewData, WorkbenchHandle};
use crate::themes::WorkbenchTheme;

#[allow(clippy::too_many_arguments)]
fn render_extension_hero(
    handle: &WorkbenchHandle,
    data: &ExtensionDetailViewData,
    border: &str,
    muted: &str,
    accent: &str,
    input_bg: &str,
    fg: &str,
    card_bg: &str,
) -> NodeBlueprint {
    let h_act = handle.clone();
    let ext_id = data.id.clone();
    let installed = data.installed;
    let icon_pal = extension_icon_palette(&data.id);

    NodeBlueprint::element(
        Tag::Div,
        vec!["px-8 pt-6 pb-5 border-b flex items-start gap-5 shrink-0".to_string()],
        vec![Attribute::property(
            "style",
            format!("background-color: {card_bg}; border-color: {border};"),
        )],
        vec![
            // 64x64 rounded vector icon tile
            NodeBlueprint::element(
                Tag::Div,
                vec!["w-[68px] h-[68px] rounded-[12px] border flex items-center justify-center shrink-0".to_string()],
                vec![Attribute::property(
                    "style",
                    format!("background-color: {}; border-color: {};", icon_pal.bg, icon_pal.border),
                )],
                vec![render_extension_icon(&data.id, 38.0)],
            ),
            // Title, Publisher, Version, Description, Actions
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 min-w-0 flex flex-col gap-1.5".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex items-center gap-2.5 flex-wrap".to_string()],
                        Vec::new(),
                        vec![
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["text-[22px] font-semibold leading-tight".to_string()],
                                vec![Attribute::property("style", format!("color: {fg};"))],
                                vec![NodeBlueprint::text(data.name.clone())],
                            ),
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["px-2 py-0.5 rounded text-[11px] font-mono border whitespace-nowrap".to_string()],
                                vec![Attribute::property(
                                    "style",
                                    format!("background-color: {input_bg}; border-color: {border}; color: {muted};"),
                                )],
                                vec![NodeBlueprint::text(format!("v{}", data.version))],
                            ),
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["px-2 py-0.5 rounded text-[10px] font-semibold whitespace-nowrap".to_string()],
                                vec![Attribute::property(
                                    "style",
                                    if installed {
                                        "background-color: rgba(115,201,145,0.18); color: #73c991;"
                                    } else {
                                        "background-color: rgba(55,148,255,0.16); color: #3794ff;"
                                    },
                                )],
                                vec![NodeBlueprint::text(if installed {
                                    "INSTALLED"
                                } else {
                                    "VERIFIED"
                                })],
                            ),
                        ],
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex items-center gap-3 text-[12px]".to_string()],
                        vec![Attribute::property("style", format!("color: {muted};"))],
                        vec![
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["flex items-center gap-1 font-medium whitespace-nowrap shrink-0".to_string()],
                                vec![Attribute::property("style", format!("color: {fg};"))],
                                vec![
                                    render_codicon(Codicon::PassFilled, 12.0, Some("#3794ff")),
                                    NodeBlueprint::text(data.publisher.clone()),
                                ],
                            ),
                            NodeBlueprint::text("·"),
                            NodeBlueprint::text(format!("{} downloads", data.downloads)),
                            NodeBlueprint::text("·"),
                            NodeBlueprint::text("★★★★★ 5.0"),
                        ],
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["text-[13px] mt-0.5".to_string()],
                        vec![Attribute::property("style", format!("color: {fg};"))],
                        vec![NodeBlueprint::text(data.description.clone())],
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex items-center gap-2 mt-2".to_string()],
                        Vec::new(),
                        vec![NodeBlueprint::element(
                            Tag::Button,
                            vec!["h-[28px] px-4 rounded text-[12px] font-semibold border-0 cursor-pointer whitespace-nowrap shrink-0".to_string()],
                            vec![
                                Attribute::property(
                                    "data-extension-action",
                                    if installed { "uninstall" } else { "install" },
                                ),
                                Attribute::property(
                                    "style",
                                    format!(
                                        "background-color: {}; color: #ffffff;",
                                        if installed { "#c74e39" } else { accent }
                                    ),
                                ),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    if installed {
                                        h_act.exec("marketplace.uninstall", json!(ext_id));
                                    } else {
                                        h_act.exec("marketplace.install", json!(ext_id));
                                    }
                                }),
                            ],
                            vec![NodeBlueprint::text(if installed {
                                "Uninstall"
                            } else {
                                "Install"
                            })],
                        )],
                    ),
                ],
            ),
        ],
    )
}

fn render_extension_sidebar(
    data: &ExtensionDetailViewData,
    border: &str,
    muted: &str,
    input_bg: &str,
    fg: &str,
    card_bg: &str,
) -> NodeBlueprint {
    let cap_badges: Vec<NodeBlueprint> = data
        .capabilities
        .iter()
        .map(|cap| {
            NodeBlueprint::element(
                Tag::Span,
                vec!["px-2 py-0.5 rounded text-[11px] font-mono border whitespace-nowrap".to_string()],
                vec![Attribute::property(
                    "style",
                    format!("background-color: {input_bg}; border-color: {border}; color: {fg};"),
                )],
                vec![NodeBlueprint::text(cap.clone())],
            )
        })
        .collect();

    let cat_badges: Vec<NodeBlueprint> = data
        .categories
        .iter()
        .map(|cat| {
            NodeBlueprint::element(
                Tag::Span,
                vec!["px-2 py-0.5 rounded text-[11px] border whitespace-nowrap".to_string()],
                vec![Attribute::property(
                    "style",
                    format!("background-color: {card_bg}; border-color: {border}; color: {muted};"),
                )],
                vec![NodeBlueprint::text(cat.clone())],
            )
        })
        .collect();

    let meta_row = |k: &str, v: String| {
        NodeBlueprint::element(
            Tag::Div,
            vec!["flex items-center justify-between gap-2 text-[11px] py-1 border-b".to_string()],
            vec![Attribute::property("style", format!("border-color: {border};"))],
            vec![
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["whitespace-nowrap".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(k)],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["font-mono truncate".to_string()],
                    vec![Attribute::property("style", format!("color: {fg};"))],
                    vec![NodeBlueprint::text(v)],
                ),
            ],
        )
    };

    NodeBlueprint::element(
        Tag::Div,
        vec!["w-[230px] pl-5 border-l flex flex-col gap-4 shrink-0".to_string()],
        vec![Attribute::property("style", format!("border-color: {border};"))],
        vec![
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex flex-col gap-1".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["text-[11px] font-semibold uppercase tracking-wider mb-1".to_string()],
                        vec![Attribute::property("style", format!("color: {muted};"))],
                        vec![NodeBlueprint::text("Marketplace")],
                    ),
                    meta_row("Identifier", data.id.clone()),
                    meta_row("Version", data.version.clone()),
                    meta_row("Publisher", data.publisher.clone()),
                    meta_row("Downloads", data.downloads.to_string()),
                ],
            ),
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex flex-col gap-1.5".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["text-[11px] font-semibold uppercase tracking-wider".to_string()],
                        vec![Attribute::property("style", format!("color: {muted};"))],
                        vec![NodeBlueprint::text("Categories")],
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex flex-wrap gap-1.5".to_string()],
                        Vec::new(),
                        cat_badges,
                    ),
                ],
            ),
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex flex-col gap-1.5".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["text-[11px] font-semibold uppercase tracking-wider".to_string()],
                        vec![Attribute::property("style", format!("color: {muted};"))],
                        vec![NodeBlueprint::text("Capabilities")],
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex flex-wrap gap-1.5".to_string()],
                        Vec::new(),
                        cap_badges,
                    ),
                ],
            ),
        ],
    )
}

pub(super) fn render_extension_detail(
    handle: &WorkbenchHandle,
    data: &ExtensionDetailViewData,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let border = theme.color("tab.border", "#2b2b2b");
    let muted = theme.color("mutedForeground", "#858585");
    let accent = theme.color("button.background", "#0078d4");
    let input_bg = theme.color("input.background", "#313131");
    let fg = theme.color("editor.foreground", "#cccccc");
    let card_bg = theme.color("titleBar.activeBackground", "#181818");

    let tab_labels = ["Details", "Feature Contributions", "Changelog", "Dependencies"];
    let tab_strip: Vec<NodeBlueprint> = tab_labels
        .iter()
        .enumerate()
        .map(|(i, lbl)| {
            let active = i == 0;
            NodeBlueprint::element(
                Tag::Div,
                vec!["px-3 py-2 text-[12px] font-medium border-b-2 whitespace-nowrap shrink-0 select-none".to_string()],
                vec![Attribute::property(
                    "style",
                    if active {
                        format!("border-color: {accent}; color: {fg};")
                    } else {
                        format!("border-color: transparent; color: {muted};")
                    },
                )],
                vec![NodeBlueprint::text(*lbl)],
            )
        })
        .collect();

    NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 h-0 min-h-0 overflow-y-auto flex flex-col".to_string()],
        vec![Attribute::property("data-extension-detail", data.id.clone())],
        vec![
            render_extension_hero(handle, data, border, muted, accent, input_bg, fg, card_bg),
            // Tab strip (`Details | Feature Contributions | Changelog | Dependencies`)
            NodeBlueprint::element(
                Tag::Div,
                vec!["px-8 border-b flex items-center gap-2 shrink-0".to_string()],
                vec![Attribute::property("style", format!("border-color: {border};"))],
                tab_strip,
            ),
            // 2-Column Body: Left README, Right Metadata Sidebar
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 px-8 py-6 flex flex-row gap-8 items-start".to_string()],
                Vec::new(),
                vec![
                    // Left README pane
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex-1 min-w-0 flex flex-col gap-3".to_string()],
                        Vec::new(),
                        vec![NodeBlueprint::element(
                            Tag::Div,
                            vec!["font-mono text-[12px] whitespace-pre-wrap leading-relaxed".to_string()],
                            vec![Attribute::property("style", format!("color: {fg};"))],
                            vec![NodeBlueprint::text(data.readme.clone())],
                        )],
                    ),
                    render_extension_sidebar(data, border, muted, input_bg, fg, card_bg),
                ],
            ),
        ],
    )
}
