//! Resizable 5-Tab Bottom Panel (`PROBLEMS`, `OUTPUT`, `DEBUG CONSOLE`, `TERMINAL`, `PORTS`)
//! with Tab-Specific Context Right Toolbars and Interactive Port Forwarding.

mod tabs;
mod terminal;

pub use self::tabs::render_panel_tab_body;

use serde_json::Value;
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};

use crate::state::{BottomPanelTab, LayoutDragItem, WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;

#[allow(clippy::too_many_arguments)]
fn render_panel_tab_strip(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    total_probs: usize,
    active_fg: &str,
    active_border: &str,
    inactive_fg: &str,
    fg: &str,
    input_bg: &str,
) -> Vec<NodeBlueprint> {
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
    tabs
}

fn render_panel_right_actions(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    errs: usize,
    warns: usize,
    inactive_fg: &str,
    muted: &str,
) -> Vec<NodeBlueprint> {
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

    right_actions
}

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

    let tabs = render_panel_tab_strip(
        handle,
        wb,
        total_probs,
        active_fg,
        active_border,
        inactive_fg,
        fg,
        input_bg,
    );
    let right_actions = render_panel_right_actions(handle, wb, errs, warns, inactive_fg, muted);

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
