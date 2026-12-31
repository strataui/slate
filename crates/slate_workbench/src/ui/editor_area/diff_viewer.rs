//! Inline and Side-by-Side Diff Viewer with Overview Ruler.

use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};

use crate::state::{DiffLineKind, TabContent, WorkbenchHandle};
use crate::themes::WorkbenchTheme;

struct SideBySideRow<'a> {
    left: Option<&'a crate::state::DiffLine>,
    right: Option<&'a crate::state::DiffLine>,
}

fn build_side_by_side_rows(lines: &[crate::state::DiffLine]) -> Vec<SideBySideRow<'_>> {
    let mut out = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        match lines[i].kind {
            DiffLineKind::Context => {
                out.push(SideBySideRow {
                    left: Some(&lines[i]),
                    right: Some(&lines[i]),
                });
                i += 1;
            }
            DiffLineKind::Removed | DiffLineKind::Added => {
                let mut removed = Vec::new();
                let mut added = Vec::new();
                while i < lines.len() && lines[i].kind == DiffLineKind::Removed {
                    removed.push(&lines[i]);
                    i += 1;
                }
                while i < lines.len() && lines[i].kind == DiffLineKind::Added {
                    added.push(&lines[i]);
                    i += 1;
                }
                let max_len = removed.len().max(added.len());
                for k in 0..max_len {
                    out.push(SideBySideRow {
                        left: removed.get(k).copied(),
                        right: added.get(k).copied(),
                    });
                }
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn render_diff_toolbar(
    handle: &WorkbenchHandle,
    group_idx: usize,
    title: &str,
    left_label: &str,
    right_label: &str,
    added_count: usize,
    removed_count: usize,
    inline_mode: bool,
    border: &str,
    muted: &str,
    fg: &str,
    header_bg: &str,
    input_bg: &str,
    input_border: &str,
) -> NodeBlueprint {
    let h_toggle = handle.clone();
    NodeBlueprint::element(
        Tag::Div,
        vec!["px-4 py-1.5 border-b flex items-center justify-between gap-3 text-[12px] shrink-0".to_string()],
        vec![Attribute::property(
            "style",
            format!("background-color: {header_bg}; border-color: {border};"),
        )],
        vec![
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center gap-2 min-w-0".to_string()],
                Vec::new(),
                vec![
                    render_codicon(Codicon::Diff, 14.0, Some("#3794ff")),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["font-semibold truncate".to_string()],
                        vec![Attribute::property("style", format!("color: {fg};"))],
                        vec![NodeBlueprint::text(title.to_string())],
                    ),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["px-1.5 py-0.5 rounded text-[11px] font-mono font-semibold whitespace-nowrap shrink-0".to_string()],
                        vec![Attribute::property(
                            "style",
                            "background-color: rgba(46, 160, 67, 0.22); color: #7ee787;",
                        )],
                        vec![NodeBlueprint::text(format!("+{added_count}"))],
                    ),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["px-1.5 py-0.5 rounded text-[11px] font-mono font-semibold whitespace-nowrap shrink-0".to_string()],
                        vec![Attribute::property(
                            "style",
                            "background-color: rgba(248, 81, 73, 0.22); color: #ffa198;",
                        )],
                        vec![NodeBlueprint::text(format!("-{removed_count}"))],
                    ),
                ],
            ),
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center gap-2 shrink-0".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["font-mono text-[11px] whitespace-nowrap".to_string()],
                        vec![Attribute::property("style", format!("color: {muted};"))],
                        vec![NodeBlueprint::text(format!("{left_label}  ↔  {right_label}"))],
                    ),
                    NodeBlueprint::element(
                        Tag::Button,
                        vec!["h-[24px] px-2.5 rounded border flex items-center gap-1.5 text-[11px] font-medium cursor-pointer whitespace-nowrap shrink-0 hover:bg-[#3c3c3c]".to_string()],
                        vec![
                            Attribute::property(
                                "data-diff-mode-toggle",
                                if inline_mode { "inline" } else { "side-by-side" },
                            ),
                            Attribute::property(
                                "title",
                                if inline_mode {
                                    "Switch to Side-by-Side Diff View"
                                } else {
                                    "Switch to Inline Diff View"
                                },
                            ),
                            Attribute::property(
                                "style",
                                format!(
                                    "background-color: {input_bg}; border-color: {input_border}; color: {fg};"
                                ),
                            ),
                            Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                h_toggle.with_mut(|st| {
                                    if let Some(tab) =
                                        st.groups.get_mut(group_idx).and_then(|g| g.active_mut())
                                    {
                                        if let TabContent::Diff {
                                            ref mut inline_mode,
                                            ..
                                        } = tab.content
                                        {
                                            *inline_mode = !*inline_mode;
                                        }
                                    }
                                });
                            }),
                        ],
                        vec![
                            render_codicon(Codicon::SplitHorizontal, 12.0, Some(fg)),
                            NodeBlueprint::text(if inline_mode {
                                "Side-by-Side"
                            } else {
                                "Inline View"
                            }),
                        ],
                    ),
                ],
            ),
        ],
    )
}

fn render_diff_overview_ruler(
    lines: &[crate::state::DiffLine],
    header_bg: &str,
    border: &str,
) -> NodeBlueprint {
    // Compact right-edge overview ruler showing red/green diff marks proportionally
    let ruler_marks: Vec<NodeBlueprint> = lines
        .iter()
        .take(120)
        .map(|dl| {
            let color = match dl.kind {
                DiffLineKind::Added => "#2ea043",
                DiffLineKind::Removed => "#f85149",
                DiffLineKind::Context => "transparent",
            };
            NodeBlueprint::element(
                Tag::Div,
                vec!["w-full h-[3px] shrink-0".to_string()],
                vec![Attribute::property("style", format!("background-color: {color};"))],
                Vec::new(),
            )
        })
        .collect();
    NodeBlueprint::element(
        Tag::Div,
        vec!["w-[12px] h-full border-l flex flex-col gap-[1px] py-1 px-[2px] shrink-0 overflow-hidden".to_string()],
        vec![
            Attribute::property("data-diff-overview-ruler", "true"),
            Attribute::property(
                "style",
                format!("background-color: {header_bg}; border-color: {border};"),
            ),
        ],
        ruler_marks,
    )
}

fn render_inline_diff(
    lines: &[crate::state::DiffLine],
    overview_ruler: NodeBlueprint,
    fg: &str,
    muted: &str,
) -> NodeBlueprint {
    let mut rows = Vec::with_capacity(lines.len());
    for dl in lines {
        let (bg, prefix, text_color) = match dl.kind {
            DiffLineKind::Added => ("rgba(46, 160, 67, 0.20)", "+", "#7ee787"),
            DiffLineKind::Removed => ("rgba(248, 81, 73, 0.20)", "-", "#ffa198"),
            DiffLineKind::Context => ("transparent", " ", fg),
        };
        let old_ln = dl.old_line.map(|n| n.to_string()).unwrap_or_default();
        let new_ln = dl.new_line.map(|n| n.to_string()).unwrap_or_default();

        rows.push(NodeBlueprint::element(
            Tag::Div,
            vec!["flex items-center font-mono text-[12px] leading-[20px] px-2 whitespace-pre".to_string()],
            vec![Attribute::property("style", format!("background-color: {bg};"))],
            vec![
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["w-10 text-right pr-2 select-none shrink-0".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(old_ln)],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["w-10 text-right pr-2 select-none shrink-0".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(new_ln)],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["w-4 font-bold select-none shrink-0".to_string()],
                    vec![Attribute::property("style", format!("color: {text_color};"))],
                    vec![NodeBlueprint::text(prefix)],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["flex-1".to_string()],
                    vec![Attribute::property("style", format!("color: {text_color};"))],
                    vec![NodeBlueprint::text(dl.text.clone())],
                ),
            ],
        ));
    }
    NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 h-0 min-h-0 flex flex-row overflow-hidden".to_string()],
        vec![Attribute::property("data-diff-layout", "inline")],
        vec![
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-full overflow-y-auto py-1".to_string()],
                Vec::new(),
                rows,
            ),
            overview_ruler,
        ],
    )
}

#[allow(clippy::too_many_arguments)]
fn render_side_by_side_diff(
    lines: &[crate::state::DiffLine],
    left_label: &str,
    right_label: &str,
    overview_ruler: NodeBlueprint,
    border: &str,
    header_bg: &str,
    fg: &str,
    muted: &str,
) -> NodeBlueprint {
    let paired = build_side_by_side_rows(lines);
    let mut sbs_rows = Vec::with_capacity(paired.len() + 1);

    // Column header strip (`HEAD` | `Working Tree`)
    sbs_rows.push(NodeBlueprint::element(
        Tag::Div,
        vec!["grid grid-cols-2 border-b text-[11px] font-semibold shrink-0".to_string()],
        vec![Attribute::property(
            "style",
            format!("background-color: {header_bg}; border-color: {border}; color: {muted};"),
        )],
        vec![
            NodeBlueprint::element(
                Tag::Div,
                vec!["px-3 py-1 border-r truncate".to_string()],
                vec![Attribute::property("style", format!("border-color: {border};"))],
                vec![NodeBlueprint::text(format!("Original ({left_label})"))],
            ),
            NodeBlueprint::element(
                Tag::Div,
                vec!["px-3 py-1 truncate".to_string()],
                Vec::new(),
                vec![NodeBlueprint::text(format!("Modified ({right_label})"))],
            ),
        ],
    ));

    for pair in paired {
        let left_cell = match pair.left {
            Some(dl) => {
                let is_rem = dl.kind == DiffLineKind::Removed;
                let bg = if is_rem {
                    "rgba(248, 81, 73, 0.20)"
                } else {
                    "transparent"
                };
                let tc = if is_rem { "#ffa198" } else { fg };
                let ln = dl.old_line.map(|n| n.to_string()).unwrap_or_default();
                let pref = if is_rem { "-" } else { " " };
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex items-center font-mono text-[12px] leading-[20px] px-2 border-r min-w-0 overflow-hidden whitespace-pre".to_string()],
                    vec![Attribute::property(
                        "style",
                        format!("background-color: {bg}; border-color: {border};"),
                    )],
                    vec![
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["w-9 text-right pr-2 select-none shrink-0".to_string()],
                            vec![Attribute::property("style", format!("color: {muted};"))],
                            vec![NodeBlueprint::text(ln)],
                        ),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["w-3.5 font-bold select-none shrink-0".to_string()],
                            vec![Attribute::property("style", format!("color: {tc};"))],
                            vec![NodeBlueprint::text(pref)],
                        ),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["flex-1 truncate".to_string()],
                            vec![Attribute::property("style", format!("color: {tc};"))],
                            vec![NodeBlueprint::text(dl.text.clone())],
                        ),
                    ],
                )
            }
            None => NodeBlueprint::element(
                Tag::Div,
                vec!["h-[20px] border-r".to_string()],
                vec![Attribute::property(
                    "style",
                    format!("background-color: rgba(128, 128, 128, 0.08); border-color: {border};"),
                )],
                Vec::new(),
            ),
        };

        let right_cell = match pair.right {
            Some(dl) => {
                let is_add = dl.kind == DiffLineKind::Added;
                let bg = if is_add {
                    "rgba(46, 160, 67, 0.20)"
                } else {
                    "transparent"
                };
                let tc = if is_add { "#7ee787" } else { fg };
                let ln = dl.new_line.map(|n| n.to_string()).unwrap_or_default();
                let pref = if is_add { "+" } else { " " };
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex items-center font-mono text-[12px] leading-[20px] px-2 min-w-0 overflow-hidden whitespace-pre".to_string()],
                    vec![Attribute::property("style", format!("background-color: {bg};"))],
                    vec![
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["w-9 text-right pr-2 select-none shrink-0".to_string()],
                            vec![Attribute::property("style", format!("color: {muted};"))],
                            vec![NodeBlueprint::text(ln)],
                        ),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["w-3.5 font-bold select-none shrink-0".to_string()],
                            vec![Attribute::property("style", format!("color: {tc};"))],
                            vec![NodeBlueprint::text(pref)],
                        ),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["flex-1 truncate".to_string()],
                            vec![Attribute::property("style", format!("color: {tc};"))],
                            vec![NodeBlueprint::text(dl.text.clone())],
                        ),
                    ],
                )
            }
            None => NodeBlueprint::element(
                Tag::Div,
                vec!["h-[20px]".to_string()],
                vec![Attribute::property(
                    "style",
                    "background-color: rgba(128, 128, 128, 0.08);",
                )],
                Vec::new(),
            ),
        };

        sbs_rows.push(NodeBlueprint::element(
            Tag::Div,
            vec!["grid grid-cols-2 shrink-0".to_string()],
            Vec::new(),
            vec![left_cell, right_cell],
        ));
    }

    NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 h-0 min-h-0 flex flex-row overflow-hidden".to_string()],
        vec![Attribute::property("data-diff-layout", "side-by-side")],
        vec![
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-full overflow-y-auto flex flex-col".to_string()],
                Vec::new(),
                sbs_rows,
            ),
            overview_ruler,
        ],
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_diff_viewer(
    handle: &WorkbenchHandle,
    group_idx: usize,
    title: &str,
    left_label: &str,
    right_label: &str,
    lines: &[crate::state::DiffLine],
    inline_mode: bool,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let border = theme.color("tab.border", "#2b2b2b");
    let muted = theme.color("mutedForeground", "#858585");
    let fg = theme.color("editor.foreground", "#cccccc");
    let header_bg = theme.color("titleBar.activeBackground", "#181818");
    let input_bg = theme.color("input.background", "#313131");
    let input_border = theme.color("input.border", "#3c3c3c");

    let added_count = lines
        .iter()
        .filter(|l| l.kind == DiffLineKind::Added)
        .count();
    let removed_count = lines
        .iter()
        .filter(|l| l.kind == DiffLineKind::Removed)
        .count();

    let toolbar = render_diff_toolbar(
        handle,
        group_idx,
        title,
        left_label,
        right_label,
        added_count,
        removed_count,
        inline_mode,
        border,
        muted,
        fg,
        header_bg,
        input_bg,
        input_border,
    );
    let overview_ruler = render_diff_overview_ruler(lines, header_bg, border);

    let body = if inline_mode {
        render_inline_diff(lines, overview_ruler, fg, muted)
    } else {
        render_side_by_side_diff(
            lines,
            left_label,
            right_label,
            overview_ruler,
            border,
            header_bg,
            fg,
            muted,
        )
    };

    NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()],
        vec![Attribute::property("data-diff-viewer", title.to_string())],
        vec![toolbar, body],
    )
}
