//! Keyboard Shortcuts Editor panel (`<kbd>` chips, Record Keys, Sort by Precedence, inline rebind).

use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};

use crate::keybindings::{KeybindingLayer, KeybindingRule};
use crate::state::{FloatingModalKind, TabContent, WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;

use super::TagExt;

/// Renders tactile `<kbd>` keycap chips for a formatted chord like `"Ctrl+K Ctrl+S"`.
fn render_kbd_chord(chord: &str, fg: &str) -> NodeBlueprint {
    let mut chips = Vec::new();
    for (s_idx, stroke) in chord.split_whitespace().enumerate() {
        if s_idx > 0 {
            chips.push(NodeBlueprint::element(
                Tag::Span,
                vec!["mx-1 text-[11px] opacity-50".to_string()],
                Vec::new(),
                vec![NodeBlueprint::text(" ")],
            ));
        }
        for (p_idx, part) in stroke.split('+').enumerate() {
            if p_idx > 0 {
                chips.push(NodeBlueprint::element(
                    Tag::Span,
                    vec!["mx-0.5 text-[11px] opacity-60".to_string()],
                    Vec::new(),
                    vec![NodeBlueprint::text("+")],
                ));
            }
            chips.push(NodeBlueprint::element(
                Tag::Span,
                vec!["px-1.5 py-[1px] rounded-[3px] border text-[11px] font-mono leading-tight".to_string()],
                vec![Attribute::property(
                    "style",
                    format!(
                        "background-color: #2d2d2d; border-color: #4a4a4a; color: {fg};"
                    ),
                )],
                vec![NodeBlueprint::text(part.to_string())],
            ));
        }
    }
    NodeBlueprint::element(
        Tag::Div,
        vec!["flex items-center flex-wrap".to_string()],
        Vec::new(),
        chips,
    )
}

#[allow(clippy::too_many_arguments)]
fn render_keybindings_toolbar(
    handle: &WorkbenchHandle,
    tab_group_idx: Option<usize>,
    search: &str,
    record_keys: bool,
    sort_by_precedence: bool,
    fg: &str,
    border: &str,
    input_bg: &str,
    input_border: &str,
    accent: &str,
) -> NodeBlueprint {
    let h_search = handle.clone();
    let h_rec = handle.clone();
    let h_sort = handle.clone();

    NodeBlueprint::element(
        Tag::Div,
        vec!["px-5 py-3 border-b flex items-center gap-2 shrink-0".to_string()],
        vec![Attribute::property("style", format!("border-color: {border};"))],
        vec![
            NodeBlueprint::element(
                Tag::Input,
                vec!["flex-1 h-[28px] px-2.5 rounded border text-[13px] outline-none".to_string()],
                vec![
                    Attribute::property("id", "keybindings-search-input"),
                    Attribute::property("type", "text"),
                    Attribute::property(
                        "placeholder",
                        if record_keys {
                            "Recording keys... Press any shortcut combo!"
                        } else {
                            "Type to search in keybindings"
                        },
                    ),
                    Attribute::property("value", search.to_string()),
                    Attribute::property(
                        "style",
                        format!(
                            "background-color: {input_bg}; color: {fg}; border-color: {};",
                            if record_keys { accent } else { input_border }
                        ),
                    ),
                    Attribute::value_listener(EventType::Input, move |val: String| {
                        h_search.with_mut(|st| {
                            if let Some(g_idx) = tab_group_idx {
                                if let Some(tab) = st.groups.get_mut(g_idx).and_then(|g| g.active_mut()) {
                                    if let TabContent::Keybindings { ref mut search, .. } = tab.content {
                                        *search = val;
                                    }
                                }
                            } else if let Some(FloatingModalKind::Keybindings { ref mut search, .. }) = st.floating_modal {
                                *search = val;
                            }
                        });
                    }),
                ],
                Vec::new(),
            ),
            NodeBlueprint::element(
                Tag::Button,
                vec!["h-[28px] px-2.5 rounded border flex items-center gap-1.5 text-[12px] cursor-pointer whitespace-nowrap shrink-0".to_string()],
                vec![
                    Attribute::property("data-kb-record", if record_keys { "true" } else { "false" }),
                    Attribute::property("title", "Record Keys"),
                    Attribute::property(
                        "style",
                        format!(
                            "background-color: {}; border-color: {}; color: {};",
                            if record_keys { "#04395e" } else { input_bg },
                            if record_keys { accent } else { input_border },
                            if record_keys { "#ffffff" } else { fg }
                        ),
                    ),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_rec.with_mut(|st| {
                            if let Some(FloatingModalKind::Keybindings { ref mut record_keys, .. }) = st.floating_modal {
                                *record_keys = !*record_keys;
                            }
                        });
                    }),
                ],
                vec![
                    render_codicon(Codicon::RecordKeys, 14.0, Some(if record_keys { "#ffffff" } else { fg })),
                    NodeBlueprint::text("Record Keys"),
                ],
            ),
            NodeBlueprint::element(
                Tag::Button,
                vec!["h-[28px] px-2.5 rounded border flex items-center gap-1.5 text-[12px] cursor-pointer whitespace-nowrap shrink-0".to_string()],
                vec![
                    Attribute::property("data-kb-sort", if sort_by_precedence { "true" } else { "false" }),
                    Attribute::property("title", "Sort by Precedence"),
                    Attribute::property(
                        "style",
                        format!(
                            "background-color: {}; border-color: {}; color: {};",
                            if sort_by_precedence { "#04395e" } else { input_bg },
                            if sort_by_precedence { accent } else { input_border },
                            if sort_by_precedence { "#ffffff" } else { fg }
                        ),
                    ),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_sort.with_mut(|st| {
                            if let Some(FloatingModalKind::Keybindings { ref mut sort_by_precedence, .. }) = st.floating_modal {
                                *sort_by_precedence = !*sort_by_precedence;
                            }
                        });
                    }),
                ],
                vec![
                    render_codicon(Codicon::SortPrecedence, 14.0, Some(if sort_by_precedence { "#ffffff" } else { fg })),
                    NodeBlueprint::text("Precedence"),
                ],
            ),
        ],
    )
}

#[allow(clippy::too_many_arguments)]
fn render_keybinding_row(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    idx: usize,
    r: &KeybindingRule,
    editing_command: Option<&str>,
    draft_chord: &str,
    fg: &str,
    muted: &str,
    border: &str,
    input_bg: &str,
    accent: &str,
) -> NodeBlueprint {
    let is_editing = editing_command == Some(r.command.as_str());
    let row_bg = if idx % 2 == 1 { "rgba(255,255,255,0.02)" } else { "transparent" };
    let cmd_title = wb
        .commands
        .search(&r.command)
        .into_iter()
        .find(|c| c.id == r.command)
        .map(|c| c.display_label())
        .unwrap_or_else(|| r.command.clone());

    let key_cell = if is_editing {
        let h_in = handle.clone();
        let h_save = handle.clone();
        let cmd_save = r.command.clone();
        let draft_c = draft_chord.to_string();
        NodeBlueprint::element(
            Tag::Div,
            vec!["col-span-3 flex items-center gap-1".to_string()],
            Vec::new(),
            vec![
                NodeBlueprint::element(
                    Tag::Input,
                    vec!["w-[120px] h-[22px] px-1.5 rounded border text-[11px] font-mono outline-none".to_string()],
                    vec![
                        Attribute::property("type", "text"),
                        Attribute::property("value", draft_c.clone()),
                        Attribute::property("style", format!("background-color: {input_bg}; border-color: {accent}; color: {fg};")),
                        Attribute::value_listener(EventType::Input, move |val: String| {
                            h_in.with_mut(|st| {
                                if let Some(FloatingModalKind::Keybindings { ref mut draft_chord, .. }) = st.floating_modal {
                                    *draft_chord = val;
                                }
                            });
                        }),
                    ],
                    Vec::new(),
                ),
                NodeBlueprint::element(
                    Tag::Button,
                    vec!["px-1.5 h-[22px] rounded text-[11px] border-0 cursor-pointer".to_string()],
                    vec![
                        Attribute::property("style", format!("background-color: {accent}; color: #ffffff;")),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            let c = cmd_save.clone();
                            let d = draft_c.clone();
                            h_save.with_mut(|st| {
                                if !d.trim().is_empty() {
                                    st.keybindings.register_rule(KeybindingRule::new(
                                        d,
                                        c,
                                        None,
                                        KeybindingLayer::User,
                                        "user",
                                    ));
                                }
                                if let Some(FloatingModalKind::Keybindings { ref mut editing_command, .. }) = st.floating_modal {
                                    *editing_command = None;
                                }
                            });
                        }),
                    ],
                    vec![NodeBlueprint::text("Save")],
                ),
            ],
        )
    } else {
        let h_edit = handle.clone();
        let cmd_e = r.command.clone();
        let key_e = r.key.clone();
        NodeBlueprint::element(
            Tag::Div,
            vec!["col-span-3 flex items-center gap-2 cursor-pointer".to_string()],
            vec![
                Attribute::property("title", "Click to rebind shortcut"),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    let c = cmd_e.clone();
                    let k = key_e.clone();
                    h_edit.with_mut(|st| {
                        if let Some(FloatingModalKind::Keybindings {
                            ref mut editing_command,
                            ref mut draft_chord,
                            ..
                        }) = st.floating_modal
                        {
                            *editing_command = Some(c);
                            *draft_chord = k;
                        }
                    });
                }),
            ],
            vec![render_kbd_chord(&r.key, fg)],
        )
    };

    NodeBlueprint::element(
        Tag::Div,
        vec!["px-5 py-1.5 border-b grid grid-cols-12 items-center text-[12px] hover:bg-[#2a2d2e]".to_string()],
        vec![
            Attribute::property("data-kb-row", r.command.clone()),
            Attribute::property("style", format!("border-color: {border}; background-color: {row_bg};")),
        ],
        vec![
            NodeBlueprint::element(
                Tag::div_col(),
                vec!["col-span-5 flex flex-col min-w-0 pr-2".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["truncate".to_string()],
                        vec![Attribute::property("style", format!("color: {fg};"))],
                        vec![NodeBlueprint::text(cmd_title)],
                    ),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["text-[10px] font-mono truncate".to_string()],
                        vec![Attribute::property("style", format!("color: {muted};"))],
                        vec![NodeBlueprint::text(r.command.clone())],
                    ),
                ],
            ),
            key_cell,
            NodeBlueprint::element(
                Tag::Span,
                vec!["col-span-2 text-[11px] font-mono truncate pr-2".to_string()],
                vec![Attribute::property("style", format!("color: {muted};"))],
                vec![NodeBlueprint::text(r.when.clone().unwrap_or_else(|| "—".to_string()))],
            ),
            NodeBlueprint::element(
                Tag::Span,
                vec!["col-span-2 text-[11px]".to_string()],
                vec![Attribute::property("style", format!("color: {muted};"))],
                vec![NodeBlueprint::text(match r.layer {
                    KeybindingLayer::User => "User",
                    KeybindingLayer::Plugin => "Extension",
                    KeybindingLayer::Default => "Default",
                })],
            ),
        ],
    )
}

/// Renders the complete interactive Keyboard Shortcuts Editor (`<kbd>` chips, Record Keys, Sort by Precedence).
#[allow(clippy::too_many_arguments)]
pub fn render_keybindings_panel(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
    tab_group_idx: Option<usize>,
    search: &str,
    editing_command: Option<&str>,
    draft_chord: &str,
    record_keys: bool,
    sort_by_precedence: bool,
) -> NodeBlueprint {
    let fg = theme.color("editor.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");
    let border = theme.color("tab.border", "#2b2b2b");
    let input_bg = theme.color("input.background", "#313131");
    let input_border = theme.color("input.border", "#3c3c3c");
    let accent = theme.color("focusBorder", "#0078d4");

    let mut rules = wb.keybindings.resolved_rules();
    if sort_by_precedence {
        rules.sort_by(|a, b| b.layer.cmp(&a.layer).then_with(|| a.command.cmp(&b.command)));
    } else {
        rules.sort_by(|a, b| a.command.cmp(&b.command));
    }

    let q_clean = search.trim().trim_matches('"').to_ascii_lowercase();
    let filtered: Vec<KeybindingRule> = rules
        .into_iter()
        .filter(|r| {
            if q_clean.is_empty() {
                return true;
            }
            r.command.to_ascii_lowercase().contains(&q_clean)
                || r.key.to_ascii_lowercase().contains(&q_clean)
                || r.when
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .contains(&q_clean)
        })
        .take(80)
        .collect();

    let toolbar = render_keybindings_toolbar(
        handle,
        tab_group_idx,
        search,
        record_keys,
        sort_by_precedence,
        fg,
        border,
        input_bg,
        input_border,
        accent,
    );

    let mut table_rows = vec![NodeBlueprint::element(
        Tag::Div,
        vec!["px-5 py-1.5 border-b grid grid-cols-12 text-[11px] font-semibold uppercase tracking-wide shrink-0".to_string()],
        vec![Attribute::property("style", format!("border-color: {border}; color: {muted};"))],
        vec![
            NodeBlueprint::element(Tag::Span, vec!["col-span-5".to_string()], Vec::new(), vec![NodeBlueprint::text("Command")]),
            NodeBlueprint::element(Tag::Span, vec!["col-span-3".to_string()], Vec::new(), vec![NodeBlueprint::text("Keybinding")]),
            NodeBlueprint::element(Tag::Span, vec!["col-span-2".to_string()], Vec::new(), vec![NodeBlueprint::text("When")]),
            NodeBlueprint::element(Tag::Span, vec!["col-span-2".to_string()], Vec::new(), vec![NodeBlueprint::text("Source")]),
        ],
    )];

    for (idx, r) in filtered.iter().enumerate() {
        table_rows.push(render_keybinding_row(
            handle,
            wb,
            idx,
            r,
            editing_command,
            draft_chord,
            fg,
            muted,
            border,
            input_bg,
            accent,
        ));
    }

    NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()],
        vec![Attribute::property("data-keybindings-editor", "true")],
        vec![
            toolbar,
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-0 min-h-0 overflow-y-auto flex flex-col".to_string()],
                Vec::new(),
                table_rows,
            ),
        ],
    )
}
