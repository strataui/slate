//! Single Editor Group container, Tab Bar, Breadcrumbs, Code/Playground bodies, and Drag-Drop overlay.

use std::rc::Rc;

use serde_json::{json, Value};
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use strata_editor::{render_interactive_editor, CodeEditorHandle, CodeEditorOptions};
use slate_icons::{render_codicon, render_file_icon, Codicon};

use crate::state::{
    EditorGroup, EditorSplitMode, LayoutDragItem, TabContent, WorkbenchHandle, WorkbenchState,
};
use crate::themes::WorkbenchTheme;
use crate::ui::preferences_ui;

use super::diff_viewer::render_diff_viewer;
use super::extension_detail::render_extension_detail;
use super::welcome::render_welcome_page;

#[allow(clippy::too_many_arguments)]
fn render_tab_bar(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    group_idx: usize,
    group: &EditorGroup,
    is_active_group: bool,
    tabs_bg: &str,
    tabs_border: &str,
    active_tab_bg: &str,
    active_tab_fg: &str,
    active_tab_top: &str,
    inactive_tab_bg: &str,
    inactive_tab_fg: &str,
    tab_border: &str,
) -> NodeBlueprint {
    // 1. Tab Bar (`35px`)
    let mut tab_nodes = Vec::with_capacity(group.tabs.len());
    for (t_idx, tab) in group.tabs.iter().enumerate() {
        let is_active = t_idx == group.active_tab;
        // With Auto Save on, buffers flush within ~1s; never flash the unsaved dot.
        let is_dirty = tab.is_dirty() && !wb.auto_save;
        let h_select = handle.clone();
        let h_close = handle.clone();

        let style = if is_active {
            format!(
                "background-color: {active_tab_bg}; color: {active_tab_fg}; border-bottom: 2px solid {};",
                if is_active_group { active_tab_top } else { tab_border }
            )
        } else {
            format!(
                "background-color: {inactive_tab_bg}; color: {inactive_tab_fg}; border-bottom: 2px solid transparent;"
            )
        };

        let mut tab_kids = Vec::new();
        if let Some(path) = &tab.icon_path {
            let spec = wb.icon_theme.resolve(path, false, false);
            tab_kids.push(render_file_icon(&spec, 14.0));
        } else {
            tab_kids.push(render_codicon(Codicon::StrataMark, 13.0, Some(active_tab_top)));
        }

        tab_kids.push(NodeBlueprint::element(
            Tag::Span,
            vec!["text-[12px] ml-1.5 whitespace-nowrap".to_string()],
            Vec::new(),
            vec![NodeBlueprint::text(tab.title.clone())],
        ));

        if is_dirty {
            tab_kids.push(NodeBlueprint::element(
                Tag::Span,
                vec!["ml-1.5 text-[10px]".to_string()],
                vec![
                    Attribute::property("data-tab-dirty", "true"),
                    Attribute::property("style", format!("color: {active_tab_fg};")),
                ],
                vec![NodeBlueprint::text("●")],
            ));
        }

        tab_kids.push(NodeBlueprint::element(
            Tag::Button,
            vec!["ml-2 w-4 h-4 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#3c3c3c] shrink-0".to_string()],
            vec![
                Attribute::property("data-tab-close", tab.id.clone()),
                Attribute::property("title", "Close"),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    h_close.with_mut(|state| state.close_tab(group_idx, t_idx));
                }),
            ],
            vec![render_codicon(
                Codicon::Close,
                11.0,
                Some(if is_active { active_tab_fg } else { inactive_tab_fg }),
            )],
        ));

        let h_tab_ctx = handle.clone();
        let h_mid_close = handle.clone();
        let h_tab_drag = handle.clone();
        let h_tab_drop = handle.clone();
        let dragging_editor_tab = match wb.active_drag {
            Some(LayoutDragItem::EditorTab {
                group_idx: fg,
                tab_idx: ft,
            }) => Some((fg, ft)),
            _ => None,
        };
        let mut tab_attrs = vec![
            Attribute::property("data-editor-tab", tab.id.clone()),
            Attribute::property("data-active", if is_active { "true" } else { "false" }),
            Attribute::property("style", style),
            Attribute::event_listener(EventType::MouseDown, move |e: Event| {
                if e.button == 1 {
                    e.stop_propagation();
                    e.prevent_default();
                    h_mid_close.with_mut(|state| state.close_tab(group_idx, t_idx));
                } else if e.button == 2 {
                    e.stop_propagation();
                    h_tab_ctx.with_mut(|st| {
                        st.dismiss_menus();
                        st.context_menu = Some(crate::state::ContextMenuState {
                            x: e.client_x as f32,
                            y: e.client_y as f32,
                            kind: crate::state::ContextMenuKind::Tab {
                                group_idx,
                                tab_idx: t_idx,
                            },
                        });
                    });
                } else if e.button == 0 {
                    let (cx, cy) = (e.client_x as f32, e.client_y as f32);
                    h_tab_drag.with_mut(|st| {
                        st.begin_tab_drag(
                            LayoutDragItem::EditorTab {
                                group_idx,
                                tab_idx: t_idx,
                            },
                            cx,
                            cy,
                        );
                    });
                }
            }),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                if e.button != 0 {
                    return;
                }
                h_select.with_mut(|state| {
                    state.end_layout_interaction();
                    state.active_group = group_idx;
                    if let Some(g) = state.groups.get_mut(group_idx) {
                        g.active_tab = t_idx;
                    }
                    state.sync_active_editor_context();
                });
            }),
        ];
        if let Some((fg, ft)) = dragging_editor_tab {
            tab_attrs.push(Attribute::event_listener(EventType::MouseUp, move |e: Event| {
                e.stop_propagation();
                h_tab_drop.with_mut(|st| {
                    st.move_editor_tab_to_group(fg, ft, group_idx, Some(t_idx));
                    st.end_layout_interaction();
                });
            }));
        }
        tab_nodes.push(NodeBlueprint::element(
            Tag::Div,
            vec![
                "h-full px-3 flex items-center cursor-pointer select-none shrink-0"
                    .to_string(),
            ],
            tab_attrs,
            tab_kids,
        ));
    }

    let h_split = handle.clone();
    let h_split_down = handle.clone();
    let visible_tabs = if wb.tab_bar_mode == "single" {
        tab_nodes
            .into_iter()
            .enumerate()
            .filter(|(i, _)| *i == group.active_tab)
            .map(|(_, n)| n)
            .collect()
    } else {
        tab_nodes
    };
    NodeBlueprint::element(
        Tag::Div,
        vec![
            "h-[35px] w-full flex items-center justify-between border-b shrink-0 overflow-hidden"
                .to_string(),
        ],
        vec![
            Attribute::property("data-editor-tabbar", group_idx.to_string()),
            Attribute::property(
                "style",
                format!("background-color: {tabs_bg}; border-color: {tabs_border};"),
            ),
        ],
        vec![
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center h-full overflow-x-auto min-w-0".to_string()],
                Vec::new(),
                visible_tabs,
            ),
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center gap-1 px-2 shrink-0".to_string()],
                Vec::new(),
                if wb.editor_actions_position == "hidden" {
                    Vec::new()
                } else {
                    vec![
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e]".to_string()],
                            vec![
                                Attribute::property("title", "Split Editor Right (Ctrl+\\)"),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    h_split.exec("workbench.action.splitEditorRight", Value::Null);
                                }),
                            ],
                            vec![render_codicon(Codicon::SplitHorizontal, 14.0, Some(inactive_tab_fg))],
                        ),
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e]".to_string()],
                            vec![
                                Attribute::property("title", "Split Editor Down"),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    h_split_down.exec("workbench.action.splitEditorDown", Value::Null);
                                }),
                            ],
                            vec![render_codicon(Codicon::SplitVertical, 14.0, Some(inactive_tab_fg))],
                        ),
                    ]
                },
            ),
        ],
    )
}

fn render_breadcrumbs(
    wb: &WorkbenchState,
    rel_path: &str,
    bc_bg: &str,
    bc_fg: &str,
    tabs_border: &str,
) -> NodeBlueprint {
    let mut crumbs = Vec::new();
    let parts: Vec<&str> = rel_path.split('/').filter(|p| !p.is_empty()).collect();
    for (idx, part) in parts.iter().enumerate() {
        if idx > 0 {
            crumbs.push(NodeBlueprint::element(
                Tag::Span,
                vec!["mx-1 text-[11px] opacity-60".to_string()],
                Vec::new(),
                vec![NodeBlueprint::text("›")],
            ));
        }
        if idx + 1 == parts.len() {
            let spec = wb.icon_theme.resolve(rel_path, false, false);
            crumbs.push(NodeBlueprint::element(
                Tag::Span,
                vec!["mr-1 flex items-center shrink-0".to_string()],
                Vec::new(),
                vec![render_file_icon(&spec, 13.0)],
            ));
        }
        crumbs.push(NodeBlueprint::element(
            Tag::Span,
            vec!["text-[12px] whitespace-nowrap".to_string()],
            Vec::new(),
            vec![NodeBlueprint::text(*part)],
        ));
    }
    NodeBlueprint::element(
        Tag::Div,
        vec!["h-[22px] px-3 flex items-center select-none shrink-0 overflow-hidden".to_string()],
        vec![
            Attribute::property("data-editor-breadcrumbs", rel_path.to_string()),
            Attribute::property(
                "style",
                format!(
                    "background-color: {bc_bg}; color: {bc_fg}; border-color: {tabs_border};"
                ),
            ),
        ],
        crumbs,
    )
}

fn render_code_editor_body(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
    rel_path: &str,
    ed_handle: &CodeEditorHandle,
) -> NodeBlueprint {
    let font_size = wb.settings.get_f64("editor.fontSize", None, 13.0) as f32;
    let line_height = wb.settings.get_f64("editor.lineHeight", None, 21.0) as f32;
    let show_minimap = wb.settings.get_bool("editor.minimap.enabled", None, true);
    let show_sticky = wb
        .settings
        .get_bool("editor.stickyScroll.enabled", None, true);
    let cursor_style = wb
        .settings
        .get_string("editor.cursorStyle", None, "line");
    let caret_vis = if wb.terminal_focused {
        true
    } else {
        wb.caret_blink_visible
    };
    let h_gutter = handle.clone();
    let path_for_bp = rel_path.to_string();
    let h_change = handle.clone();
    let h_ctx = handle.clone();
    let h_focus = handle.clone();
    let h_def = handle.clone();
    let abs_path = if std::path::Path::new(rel_path).is_absolute() {
        std::path::PathBuf::from(rel_path)
    } else {
        std::path::Path::new(wb.workspace_fs.root_path()).join(rel_path)
    };

    let opts = CodeEditorOptions {
        show_line_numbers: true,
        show_fold_gutter: true,
        show_minimap,
        show_status_bar: false,
        show_sticky_scroll: show_sticky,
        read_only: false,
        font_size,
        line_height,
        viewport_height: None,
        caret_visible: caret_vis,
        cursor_style,
        theme: Some(theme.to_editor_theme()),
        class: "flex-1 h-0 min-h-0 rounded-none border-0".to_string(),
        language_registry: Some(wb.languages.clone()),
        document_uri: Some(format!("file://{}", abs_path.display())),
        workspace_root: Some(wb.workspace_fs.root_path().to_string()),
        on_goto_definition: Some(Rc::new(move |loc| {
            h_def.with_mut(|st| {
                let _ = st.open_location(&loc);
            });
        })),
        on_change: Some(Rc::new(move |_| {
            h_change.with_mut(|st| {
                st.terminal_focused = false;
                st.reset_caret_blink();
            });
        })),
        on_gutter_click: Some(Rc::new(move |line| {
            h_gutter.exec(
                "editor.debug.action.toggleBreakpoint",
                json!({ "path": path_for_bp, "line": line }),
            );
        })),
        on_context_menu: Some(Rc::new(move |x, y| {
            h_ctx.with_mut(|st| {
                st.terminal_focused = false;
                st.dismiss_menus();
                st.context_menu = Some(crate::state::ContextMenuState {
                    x,
                    y,
                    kind: crate::state::ContextMenuKind::Editor,
                });
            });
        })),
        on_focus: Some(Rc::new(move || {
            h_focus.with_mut(|st| {
                st.terminal_focused = false;
                st.reset_caret_blink();
            });
        })),
        ..CodeEditorOptions::default()
    };
    render_interactive_editor(ed_handle, &opts)
}

fn render_playground_body(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
    ed_handle: &CodeEditorHandle,
    tabs_border: &str,
    bc_fg: &str,
) -> NodeBlueprint {
    let font_size = wb.settings.get_f64("editor.fontSize", None, 13.0) as f32;
    let line_height = wb.settings.get_f64("editor.lineHeight", None, 21.0) as f32;
    let cursor_style = wb
        .settings
        .get_string("editor.cursorStyle", None, "line");
    let caret_vis = if wb.terminal_focused {
        true
    } else {
        wb.caret_blink_visible
    };
    let h_change = handle.clone();
    let h_ctx = handle.clone();
    let h_focus = handle.clone();
    let opts = CodeEditorOptions {
        show_line_numbers: true,
        show_fold_gutter: true,
        show_minimap: true,
        show_status_bar: false,
        show_sticky_scroll: true,
        read_only: false,
        font_size,
        line_height,
        viewport_height: None,
        caret_visible: caret_vis,
        cursor_style,
        theme: Some(theme.to_editor_theme()),
        class: "flex-1 h-0 min-h-0 rounded-none border-0".to_string(),
        on_change: Some(Rc::new(move |_| {
            h_change.with_mut(|st| {
                st.terminal_focused = false;
                st.reset_caret_blink();
            });
        })),
        on_context_menu: Some(Rc::new(move |x, y| {
            h_ctx.with_mut(|st| {
                st.terminal_focused = false;
                st.dismiss_menus();
                st.context_menu = Some(crate::state::ContextMenuState {
                    x,
                    y,
                    kind: crate::state::ContextMenuKind::Editor,
                });
            });
        })),
        on_focus: Some(Rc::new(move || {
            h_focus.with_mut(|st| {
                st.terminal_focused = false;
                st.reset_caret_blink();
            });
        })),
        ..CodeEditorOptions::default()
    };
    NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()],
        vec![Attribute::property("data-editor-playground", "true")],
        vec![
            NodeBlueprint::element(
                Tag::Div,
                vec!["px-4 py-2 border-b text-[12px] flex items-center justify-between shrink-0".to_string()],
                vec![Attribute::property("style", format!("border-color: {tabs_border}; color: {bc_fg};"))],
                vec![
                    NodeBlueprint::text("Interactive Editor Playground — Live Multi-Cursor, Commenting & Auto-Closing Sandbox"),
                    NodeBlueprint::text("Rust"),
                ],
            ),
            render_interactive_editor(ed_handle, &opts),
        ],
    )
}

fn render_drag_drop_overlay(
    handle: &WorkbenchHandle,
    fg: usize,
    ft: usize,
    group_idx: usize,
) -> NodeBlueprint {
    let drop_zone = |label: &str, attr: &str, on_drop: Box<dyn Fn()>| {
        NodeBlueprint::element(
            Tag::Div,
            vec!["flex-1 h-[36px] rounded border border-dashed flex items-center justify-center text-[11px] font-semibold cursor-pointer hover:bg-[#0078d4]/35".to_string()],
            vec![
                Attribute::property("data-drop-zone", attr),
                Attribute::property(
                    "style",
                    "background-color: rgba(0, 120, 212, 0.18); border-color: #0078d4; color: #ffffff;",
                ),
                Attribute::event_listener(EventType::MouseUp, move |e: Event| {
                    e.stop_propagation();
                    on_drop();
                }),
            ],
            vec![NodeBlueprint::text(label)],
        )
    };
    let mut zones = Vec::new();
    if fg != group_idx {
        let h_mv = handle.clone();
        zones.push(drop_zone(
            "Move Tab Here",
            "move-editor-tab",
            Box::new(move || {
                h_mv.with_mut(|st| {
                    st.move_editor_tab_to_group(fg, ft, group_idx, None);
                    st.end_layout_interaction();
                });
            }),
        ));
    }
    let h_sr = handle.clone();
    zones.push(drop_zone(
        "Split Right",
        "split-editor-right",
        Box::new(move || {
            h_sr.with_mut(|st| {
                st.split_and_move_editor_tab(fg, ft, EditorSplitMode::Horizontal);
                st.end_layout_interaction();
            });
        }),
    ));
    let h_sd = handle.clone();
    zones.push(drop_zone(
        "Split Down",
        "split-editor-down",
        Box::new(move || {
            h_sd.with_mut(|st| {
                st.split_and_move_editor_tab(fg, ft, EditorSplitMode::Vertical);
                st.end_layout_interaction();
            });
        }),
    ));
    NodeBlueprint::element(
        Tag::Div,
        vec!["absolute top-[38px] left-3 right-3 z-40 flex items-center gap-2 p-2 rounded shadow-xl".to_string()],
        vec![Attribute::property("style", "background-color: rgba(24, 24, 24, 0.92);")],
        zones,
    )
}

pub(super) fn render_single_group(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
    group_idx: usize,
    group: &EditorGroup,
    is_active_group: bool,
) -> NodeBlueprint {
    let tabs_bg = theme.color("editorGroupHeader.tabsBackground", "#181818");
    let tabs_border = theme.color("editorGroupHeader.tabsBorder", "#2b2b2b");
    let active_tab_bg = theme.color("tab.activeBackground", "#1f1f1f");
    let active_tab_fg = theme.color("tab.activeForeground", "#ffffff");
    let active_tab_top = theme.color("tab.activeBorderTop", "#0078d4");
    let inactive_tab_bg = theme.color("tab.inactiveBackground", "#181818");
    let inactive_tab_fg = theme.color("tab.inactiveForeground", "#9d9d9d");
    let tab_border = theme.color("tab.border", "#2b2b2b");
    let editor_bg = theme.color("editor.background", "#1f1f1f");
    let editor_fg = theme.color("editor.foreground", "#cccccc");
    let bc_bg = theme.color("breadcrumb.background", "#1f1f1f");
    let bc_fg = theme.color("breadcrumb.foreground", "#a9a9a9");

    let tab_bar = render_tab_bar(
        handle,
        wb,
        group_idx,
        group,
        is_active_group,
        tabs_bg,
        tabs_border,
        active_tab_bg,
        active_tab_fg,
        active_tab_top,
        inactive_tab_bg,
        inactive_tab_fg,
        tab_border,
    );

    let mut group_children = Vec::new();
    if wb.tab_bar_mode != "hidden" {
        group_children.push(tab_bar);
    }

    // 2. Breadcrumbs Bar + Active Tab Body
    let show_breadcrumbs = wb.settings.get_bool("breadcrumbs.enabled", None, true);
    if let Some(tab) = group.active() {
        if show_breadcrumbs {
            if let Some(rel_path) = tab.rel_path() {
                group_children.push(render_breadcrumbs(wb, rel_path, bc_bg, bc_fg, tabs_border));
            }
        }

        let body = match &tab.content {
            TabContent::Code {
                rel_path,
                handle: ed_handle,
                ..
            } => render_code_editor_body(handle, wb, theme, rel_path, ed_handle),
            TabContent::Playground { handle: ed_handle } => {
                render_playground_body(handle, wb, theme, ed_handle, tabs_border, bc_fg)
            }
            TabContent::Diff {
                title,
                left_label,
                right_label,
                lines,
                inline_mode,
                ..
            } => render_diff_viewer(
                handle,
                group_idx,
                title,
                left_label,
                right_label,
                lines,
                *inline_mode,
                theme,
            ),
            TabContent::Settings {
                search,
                scope_workspace,
                json_mode,
                category_filter,
            } => preferences_ui::render_settings_panel(
                handle,
                wb,
                theme,
                Some(group_idx),
                search,
                *scope_workspace,
                *json_mode,
                category_filter.as_deref(),
                false,
            ),
            TabContent::Keybindings {
                search,
                editing_command,
                draft_chord,
            } => preferences_ui::render_keybindings_panel(
                handle,
                wb,
                theme,
                Some(group_idx),
                search,
                editing_command.as_deref(),
                draft_chord,
                false,
                false,
            ),
            TabContent::Profiles {
                selected_profile,
                new_profile_name,
            } => preferences_ui::render_profiles_panel(
                handle,
                wb,
                theme,
                Some(group_idx),
                selected_profile,
                new_profile_name,
            ),
            TabContent::ExtensionDetail(data) => render_extension_detail(handle, data, theme),
            TabContent::Welcome => render_welcome_page(handle, wb, theme),
        };

        group_children.push(NodeBlueprint::element(
            Tag::Div,
            vec!["flex-1 h-0 min-h-0 w-full flex flex-col overflow-hidden".to_string()],
            vec![Attribute::property(
                "style",
                format!("background-color: {editor_bg}; color: {editor_fg};"),
            )],
            vec![body],
        ));
    }

    if let Some(LayoutDragItem::EditorTab {
        group_idx: fg,
        tab_idx: ft,
    }) = wb.active_drag
    {
        group_children.push(render_drag_drop_overlay(handle, fg, ft, group_idx));
    }

    NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 h-0 min-h-0 min-w-0 flex flex-col overflow-hidden relative".to_string()],
        Vec::new(),
        group_children,
    )
}
