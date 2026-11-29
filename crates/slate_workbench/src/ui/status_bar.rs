//! 22px VS Code Status Bar with ALL 7 Interactive Pickers:
//! 1. Remote `><` Pill -> Remote Explorer
//! 2. Git Branch -> Branch Checkout Picker
//! 3. Diagnostics (`⊗ 0 ⚠ 0`) -> Problems Panel
//! 4. Cursor `Ln X, Col Y (N selected)` -> Go to Line/Column
//! 5. Indentation (`Spaces: N` / `Tab Size: N`) -> Indentation Picker
//! 6. Encoding (`UTF-8`) -> Encoding Picker
//! 7. EOL (`LF` / `CRLF`) -> EOL Picker
//! + Language Mode Picker (`Rust`, `Python`, etc.) & Notifications Bell!

use serde_json::Value;
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};
use slate_plugin_api::StatusBarAlignment;

use crate::state::{TabContent, WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;

pub fn render_status_bar(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = if wb.is_debugging {
        theme.color("statusBar.debuggingBackground", "#cc6633")
    } else {
        theme.color("statusBar.background", "#181818")
    };
    let fg = if wb.is_debugging {
        theme.color("statusBar.debuggingForeground", "#ffffff")
    } else {
        theme.color("statusBar.foreground", "#cccccc")
    };
    let border = theme.color("statusBar.border", "#2b2b2b");
    let remote_bg = theme.color("statusBarItem.remoteBackground", "#0078d4");
    let remote_fg = theme.color("statusBarItem.remoteForeground", "#ffffff");
    let muted = theme.color("mutedForeground", "#858585");

    let (errors, warnings) = wb.problem_counts();

    // 1. Far-left Remote Indicator Pill (`><` or `>< Container: ...`)
    let h_remote = handle.clone();
    let mut remote_kids = vec![render_codicon(Codicon::Remote, 13.0, Some(remote_fg))];
    if let Some(label) = &wb.remote_authority_label {
        remote_kids.push(NodeBlueprint::element(
            Tag::Span,
            vec!["text-[11px] font-medium ml-1 whitespace-nowrap".to_string()],
            Vec::new(),
            vec![NodeBlueprint::text(label.clone())],
        ));
    }

    let remote_pill = NodeBlueprint::element(
        Tag::Button,
        vec![
            "h-full px-2.5 flex items-center justify-center border-0 cursor-pointer shrink-0"
                .to_string(),
        ],
        vec![
            Attribute::property("data-status-remote", "true"),
            Attribute::property("title", "Open a Remote Window / Container"),
            Attribute::property(
                "style",
                format!("background-color: {remote_bg}; color: {remote_fg};"),
            ),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_remote.exec("workbench.view.remote", Value::Null);
            }),
        ],
        remote_kids,
    );

    let mut left_items = vec![remote_pill];

    // 2. Interactive Git Branch Checkout Picker
    if let Some(branch) = &wb.git_branch {
        let h_git = handle.clone();
        left_items.push(NodeBlueprint::element(
            Tag::Button,
            vec!["h-full px-2 flex items-center gap-1 text-[11px] border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e] whitespace-nowrap shrink-0".to_string()],
            vec![
                Attribute::property("data-status-git-branch", branch.clone()),
                Attribute::property("title", "Checkout Git Branch..."),
                Attribute::property("style", format!("color: {fg};")),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    h_git.exec("git.checkoutPicker", Value::Null);
                }),
            ],
            vec![
                render_codicon(Codicon::GitBranch, 12.0, Some(fg)),
                NodeBlueprint::text(branch.clone()),
            ],
        ));
    }

    // 3. Diagnostics counter (`⊗ 0 ⚠ 0`) -> Problems panel
    let h_prob = handle.clone();
    left_items.push(NodeBlueprint::element(
        Tag::Button,
        vec!["h-full px-2 flex items-center gap-1.5 text-[11px] border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e] whitespace-nowrap shrink-0".to_string()],
        vec![
            Attribute::property("data-status-problems", format!("{errors}:{warnings}")),
            Attribute::property("title", "Show Problems (Ctrl+Shift+M)"),
            Attribute::property("style", format!("color: {fg};")),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_prob.exec("workbench.actions.view.problems", Value::Null);
            }),
        ],
        vec![
            render_codicon(Codicon::Error, 12.0, Some(fg)),
            NodeBlueprint::text(errors.to_string()),
            render_codicon(Codicon::Warning, 12.0, Some(fg)),
            NodeBlueprint::text(warnings.to_string()),
        ],
    ));

    // LSP status
    left_items.push(NodeBlueprint::element(
        Tag::Span,
        vec!["px-2 text-[11px] whitespace-nowrap shrink-0".to_string()],
        vec![
            Attribute::property("data-status-lsp", wb.lsp_status.clone()),
            Attribute::property("style", format!("color: {muted};")),
        ],
        vec![NodeBlueprint::text(wb.lsp_status.clone())],
    ));

    // Plugin-contributed left status bar items
    for item in wb
        .status_items
        .iter()
        .filter(|i| i.alignment == StatusBarAlignment::Left)
    {
        left_items.push(render_plugin_status_item(handle, item, fg));
    }

    // Transient chord / notification status message (e.g. `(Ctrl+K) was pressed. Waiting for second key of chord...`)
    if let Some(msg) = &wb.status_message {
        left_items.push(NodeBlueprint::element(
            Tag::Span,
            vec!["px-2 text-[11px] truncate".to_string()],
            vec![
                Attribute::property("data-status-message", "true"),
                Attribute::property("style", format!("color: {fg};")),
            ],
            vec![NodeBlueprint::text(msg.clone())],
        ));
    }

    // Right side: Git Blame, Plugin Right items, Cursor, Indentation, Encoding, EOL, Language, Bell
    let mut right_items = Vec::new();

    if let Some(blame) = &wb.git_blame_line {
        right_items.push(NodeBlueprint::element(
            Tag::Span,
            vec!["px-2 text-[11px] whitespace-nowrap shrink-0".to_string()],
            vec![
                Attribute::property("data-status-blame", "true"),
                Attribute::property("style", format!("color: {muted};")),
            ],
            vec![NodeBlueprint::text(blame.clone())],
        ));
    }

    for item in wb
        .status_items
        .iter()
        .filter(|i| i.alignment == StatusBarAlignment::Right)
    {
        right_items.push(render_plugin_status_item(handle, item, fg));
    }

    if let Some(group) = wb.groups.get(wb.active_group) {
        if let Some(tab) = group.active() {
            let editor_info = match &tab.content {
                TabContent::Code {
                    handle: ed_h,
                    eol,
                    encoding,
                    ..
                } => Some((ed_h, eol.as_str(), encoding.as_str())),
                TabContent::Playground { handle: ed_h } => Some((ed_h, "LF", "UTF-8")),
                _ => None,
            };

            if let Some((ed_h, eol, encoding)) = editor_info {
                let (ln, col, sel_chars, cursor_cnt, tab_size, insert_spaces, lang_name) =
                    ed_h.with_editor(|ed| {
                        let p = ed.cursors().primary().focus;
                        (
                            p.line + 1,
                            p.col + 1,
                            ed.selected_char_count(),
                            ed.cursors().count(),
                            ed.tab_size(),
                            ed.insert_spaces(),
                            ed.language_display_name().to_string(),
                        )
                    });

                let cursor_label = if cursor_cnt > 1 {
                    if sel_chars > 0 {
                        format!("{cursor_cnt} selections ({sel_chars} characters selected)")
                    } else {
                        format!("{cursor_cnt} cursors")
                    }
                } else if sel_chars > 0 {
                    format!("Ln {ln}, Col {col} ({sel_chars} selected)")
                } else {
                    format!("Ln {ln}, Col {col}")
                };

                // 4. Cursor Position -> Go to Line/Column
                let h_goto = handle.clone();
                right_items.push(NodeBlueprint::element(
                    Tag::Button,
                    vec!["h-full px-2 text-[11px] border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e] whitespace-nowrap shrink-0".to_string()],
                    vec![
                        Attribute::property("data-status-cursor", format!("{ln}:{col}")),
                        Attribute::property("title", "Go to Line/Column (Ctrl+G)"),
                        Attribute::property("style", format!("color: {fg};")),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h_goto.exec("workbench.action.gotoLine", Value::Null);
                        }),
                    ],
                    vec![NodeBlueprint::text(cursor_label)],
                ));

                // 5. Indentation Picker (`Spaces: N` / `Tab Size: N`)
                let h_indent = handle.clone();
                let indent_label = if insert_spaces {
                    format!("Spaces: {tab_size}")
                } else {
                    format!("Tab Size: {tab_size}")
                };
                right_items.push(NodeBlueprint::element(
                    Tag::Button,
                    vec!["h-full px-2 text-[11px] border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e] whitespace-nowrap shrink-0".to_string()],
                    vec![
                        Attribute::property("data-status-indent", indent_label.clone()),
                        Attribute::property("title", "Select Indentation"),
                        Attribute::property("style", format!("color: {fg};")),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h_indent.exec("editor.action.changeIndentation", Value::Null);
                        }),
                    ],
                    vec![NodeBlueprint::text(indent_label)],
                ));

                // 6. Encoding Picker (`UTF-8`)
                let h_enc = handle.clone();
                right_items.push(NodeBlueprint::element(
                    Tag::Button,
                    vec!["h-full px-2 text-[11px] border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e] whitespace-nowrap shrink-0".to_string()],
                    vec![
                        Attribute::property("data-status-encoding", encoding.to_string()),
                        Attribute::property("title", "Select Encoding"),
                        Attribute::property("style", format!("color: {fg};")),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h_enc.exec("editor.action.changeEncoding", Value::Null);
                        }),
                    ],
                    vec![NodeBlueprint::text(encoding.to_string())],
                ));

                // 7. EOL Picker (`LF` / `CRLF`)
                let h_eol = handle.clone();
                right_items.push(NodeBlueprint::element(
                    Tag::Button,
                    vec!["h-full px-2 text-[11px] border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e] whitespace-nowrap shrink-0".to_string()],
                    vec![
                        Attribute::property("data-status-eol", eol.to_string()),
                        Attribute::property("title", "Select End of Line Sequence"),
                        Attribute::property("style", format!("color: {fg};")),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h_eol.exec("editor.action.changeEol", Value::Null);
                        }),
                    ],
                    vec![NodeBlueprint::text(eol.to_string())],
                ));

                // Language Mode Picker
                let h_lang = handle.clone();
                right_items.push(NodeBlueprint::element(
                    Tag::Button,
                    vec!["h-full px-2 text-[11px] font-medium border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e] whitespace-nowrap shrink-0".to_string()],
                    vec![
                        Attribute::property("data-status-language", lang_name.clone()),
                        Attribute::property("title", "Select Language Mode"),
                        Attribute::property("style", format!("color: {fg};")),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h_lang.exec("editor.action.selectLanguage", Value::Null);
                        }),
                    ],
                    vec![NodeBlueprint::text(lang_name)],
                ));
            }
        }
    }

    // Notifications Bell
    let h_bell = handle.clone();
    let bell_icon = if wb.notifications.is_empty() {
        Codicon::Bell
    } else {
        Codicon::BellDot
    };
    right_items.push(NodeBlueprint::element(
        Tag::Button,
        vec!["h-full px-2.5 flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e] shrink-0".to_string()],
        vec![
            Attribute::property("data-status-bell", "true"),
            Attribute::property("title", "Notifications"),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_bell.with_mut(|state| state.notifications_open = !state.notifications_open);
            }),
        ],
        vec![render_codicon(bell_icon, 13.0, Some(fg))],
    ));

    NodeBlueprint::element(
        Tag::Footer,
        vec![
            "w-full h-[22px] flex items-center justify-between border-t select-none shrink-0 overflow-hidden z-30"
                .to_string(),
        ],
        vec![
            Attribute::property("data-studio-statusbar", "true"),
            Attribute::property(
                "style",
                format!("background-color: {bg}; border-color: {border}; color: {fg};"),
            ),
        ],
        vec![
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center h-full min-w-0 overflow-hidden".to_string()],
                Vec::new(),
                left_items,
            ),
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center h-full shrink-0".to_string()],
                Vec::new(),
                right_items,
            ),
        ],
    )
}

fn render_plugin_status_item(
    handle: &WorkbenchHandle,
    item: &slate_plugin_api::StatusBarItem,
    default_fg: &str,
) -> NodeBlueprint {
    let fg = item.accent_fg.as_deref().unwrap_or(default_fg);
    let mut kids = Vec::new();
    if let Some(icon_name) = &item.codicon {
        if let Some(ic) = Codicon::from_name(icon_name) {
            kids.push(render_codicon(ic, 12.0, Some(fg)));
        }
    }
    kids.push(NodeBlueprint::text(item.text.clone()));

    let style = if let Some(bg) = &item.accent_bg {
        format!("color: {fg}; background-color: {bg};")
    } else {
        format!("color: {fg};")
    };
    let mut attrs = vec![
        Attribute::property("data-plugin-status", item.id.clone()),
        Attribute::property("style", style),
    ];
    if let Some(tip) = &item.tooltip {
        attrs.push(Attribute::property("title", tip.clone()));
    }
    if let Some(cmd) = &item.command {
        let h = handle.clone();
        let c = cmd.clone();
        attrs.push(Attribute::event_listener(EventType::Click, move |e: Event| {
            e.stop_propagation();
            h.exec(&c, Value::Null);
        }));
    }

    NodeBlueprint::element(
        Tag::Button,
        vec!["h-full px-2 flex items-center gap-1 text-[11px] border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e] whitespace-nowrap shrink-0".to_string()],
        attrs,
        kids,
    )
}
