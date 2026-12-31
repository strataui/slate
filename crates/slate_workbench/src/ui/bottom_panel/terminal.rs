//! Integrated Terminal tab body (split pane grid, instance tab list, PTY rendering, profile menu).

use serde_json::{json, Value};
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};

use crate::state::{TerminalPaneState, WorkbenchHandle, WorkbenchState};
use crate::terminal::{dom_key_to_pty_bytes, TerminalProfile};
use crate::themes::WorkbenchTheme;

struct TerminalColors<'a> {
    border: &'a str,
    active_border: &'a str,
    fg: &'a str,
    muted: &'a str,
    input_bg: &'a str,
    term_bg: &'a str,
    term_fg: &'a str,
    cursor_fg: &'a str,
}

fn render_terminal_tab_pills(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    muted: &str,
) -> Vec<NodeBlueprint> {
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
    term_tab_pills
}

#[allow(clippy::too_many_arguments)]
fn build_terminal_pane_rows(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    pane: &TerminalPaneState,
    is_focused_pane: bool,
    term_font: f32,
    term_lh: f32,
    cursor_style: &str,
    colors: &TerminalColors<'_>,
) -> (Vec<NodeBlueprint>, Option<NodeBlueprint>) {
    let mut row_nodes = Vec::new();
    let mut scroll_badge: Option<NodeBlueprint> = None;

    if let Some(pty) = &pane.pty {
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
                            .to_bg_css(colors.term_fg)
                            .unwrap_or_else(|| colors.term_bg.to_string())
                    } else {
                        run.style
                            .fg
                            .to_css(colors.term_fg, colors.term_bg, run.style.bold)
                            .unwrap_or_else(|| colors.term_fg.to_string())
                    };
                    let mut bg_css = if run.style.inverse {
                        run.style
                            .fg
                            .to_css(colors.term_fg, colors.term_bg, run.style.bold)
                            .or_else(|| Some(colors.term_fg.to_string()))
                    } else {
                        run.style.bg.to_bg_css(colors.term_fg)
                    };

                    let mut extra_style = String::new();
                    if run.is_cursor {
                        let show_solid = is_focused_pane && wb.caret_blink_visible;
                        if is_focused_pane {
                            match cursor_style {
                                "line" => {
                                    if show_solid {
                                        extra_style.push_str(&format!(
                                            " border-left: 2px solid {}; margin-left: -2px;",
                                            colors.cursor_fg
                                        ));
                                    }
                                }
                                "underline" => {
                                    if show_solid {
                                        extra_style.push_str(&format!(
                                            " border-bottom: 2px solid {};",
                                            colors.cursor_fg
                                        ));
                                    }
                                }
                                _ => {
                                    if show_solid {
                                        bg_css = Some(colors.cursor_fg.to_string());
                                        fg_css = colors.term_bg.to_string();
                                    }
                                }
                            }
                        } else {
                            // Unfocused terminal cursor: hollow outline box
                            extra_style.push_str(&format!(
                                " border: 1px solid {};",
                                colors.cursor_fg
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
                        format!(
                            "background-color: {}; border-color: {}; color: {};",
                            colors.input_bg, colors.border, colors.fg
                        ),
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
            vec![Attribute::property("style", format!("color: {};", colors.muted))],
            vec![NodeBlueprint::text("Shell process unavailable on this platform.")],
        ));
    }

    (row_nodes, scroll_badge)
}

#[allow(clippy::too_many_arguments)]
fn render_terminal_pane(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    active_tab_idx: usize,
    pane_count: usize,
    p_idx: usize,
    pane: &TerminalPaneState,
    is_focused_pane: bool,
    term_font: f32,
    term_lh: f32,
    cursor_style: &str,
    colors: &TerminalColors<'_>,
) -> NodeBlueprint {
    let pty_opt = pane.pty.clone();
    let sep_cls = if p_idx > 0 {
        "flex-1 h-full min-w-0 flex flex-col relative overflow-hidden px-3 py-1.5 cursor-text outline-none border-l"
    } else {
        "flex-1 h-full min-w-0 flex flex-col relative overflow-hidden px-3 py-1.5 cursor-text outline-none"
    };

    let (mut pane_children, scroll_badge) = build_terminal_pane_rows(
        handle,
        wb,
        pane,
        is_focused_pane,
        term_font,
        term_lh,
        cursor_style,
        colors,
    );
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

    NodeBlueprint::element(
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
                    "background-color: {}; border-color: {};",
                    colors.term_bg,
                    if is_focused_pane && pane_count > 1 {
                        colors.active_border
                    } else {
                        colors.border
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
    )
}

fn render_terminal_profile_menu(
    handle: &WorkbenchHandle,
    theme: &WorkbenchTheme,
    fg: &str,
    muted: &str,
) -> NodeBlueprint {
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
    NodeBlueprint::element(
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
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_terminal_tab(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
    bg: &str,
    border: &str,
    active_border: &str,
    fg: &str,
    muted: &str,
    input_bg: &str,
    btn_bg: &str,
) -> NodeBlueprint {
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

    let colors = TerminalColors {
        border,
        active_border,
        fg,
        muted,
        input_bg,
        term_bg,
        term_fg,
        cursor_fg,
    };

    let term_tab_pills = render_terminal_tab_pills(handle, wb, muted);

    // Render active terminal tab's split pane(s) side-by-side!
    let active_tab_idx = wb
        .active_terminal
        .min(wb.terminals.len().saturating_sub(1));
    let mut pane_nodes: Vec<NodeBlueprint> = Vec::new();

    if let Some(tab) = wb.terminals.get(active_tab_idx) {
        let pane_count = tab.panes.len();
        for (p_idx, pane) in tab.panes.iter().enumerate() {
            let is_focused_pane = wb.terminal_focused && p_idx == tab.active_pane;
            pane_nodes.push(render_terminal_pane(
                handle,
                wb,
                active_tab_idx,
                pane_count,
                p_idx,
                pane,
                is_focused_pane,
                term_font,
                term_lh,
                &cursor_style,
                &colors,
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
        container_children.push(render_terminal_profile_menu(handle, theme, fg, muted));
    }

    NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 h-0 min-h-0 flex flex-row relative overflow-hidden".to_string()],
        vec![Attribute::property("data-panel-terminal", "true")],
        container_children,
    )
}
