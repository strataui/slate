//! Multi-Group Split Editor Area, Tab Bar, Breadcrumbs, Raw Slate `<CodeEditorWidget>`,
//! Diff Viewer, Interactive Settings UI, Interactive Keyboard Shortcuts UI, Extension Details,
//! and Welcome Page.

use std::rc::Rc;

use serde_json::{json, Value};
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use strata_editor::{render_interactive_editor, CodeEditorOptions};
use slate_icons::{
    extension_icon_palette, render_codicon, render_extension_icon, render_file_icon, Codicon,
};

use crate::state::{
    DiffLineKind, EditorGroup, EditorSplitMode, ExtensionDetailViewData, LayoutDragItem,
    ResizeSash, TabContent, WorkbenchHandle, WorkbenchState,
};
use crate::themes::WorkbenchTheme;
use crate::ui::preferences_ui;

pub fn render_editor_groups(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let border = theme.color("tab.border", "#2b2b2b");
    let container_cls = match wb.split_mode {
        EditorSplitMode::Vertical => "flex-1 h-0 min-h-0 min-w-0 flex flex-col overflow-hidden",
        EditorSplitMode::Single | EditorSplitMode::Horizontal => {
            "flex-1 h-0 min-h-0 min-w-0 flex flex-row overflow-hidden"
        }
    };

    let mut group_nodes = Vec::with_capacity(wb.groups.len() * 2);
    for (g_idx, group) in wb.groups.iter().enumerate() {
        let is_active_group = g_idx == wb.active_group;
        let ratio = wb
            .editor_group_ratios
            .get(g_idx)
            .copied()
            .unwrap_or(1.0 / (wb.groups.len().max(1) as f32));
        if g_idx > 0 {
            let sash_idx = g_idx - 1;
            let is_vert = wb.split_mode == EditorSplitMode::Vertical;
            let h_sash = handle.clone();
            let (sash_cls, cur) = if is_vert {
                (
                    "w-full h-[4px] shrink-0 cursor-row-resize hover:bg-[#0078d4] transition-colors",
                    ResizeSash::EditorGroupSplit(sash_idx),
                )
            } else {
                (
                    "h-full w-[4px] shrink-0 cursor-col-resize hover:bg-[#0078d4] transition-colors",
                    ResizeSash::EditorGroupSplit(sash_idx),
                )
            };
            group_nodes.push(NodeBlueprint::element(
                Tag::Div,
                vec![sash_cls.to_string()],
                vec![
                    Attribute::property("data-sash", format!("editor-split-{sash_idx}")),
                    Attribute::property("style", format!("background-color: {border};")),
                    Attribute::event_listener(EventType::MouseDown, move |e: Event| {
                        if e.button == 0 {
                            e.stop_propagation();
                            e.prevent_default();
                            let (cx, cy) = (e.client_x as f32, e.client_y as f32);
                            h_sash.with_mut(|st| st.start_sash_drag(cur, cx, cy));
                        }
                    }),
                ],
                Vec::new(),
            ));
        }

        let sep_cls = if wb.split_mode == EditorSplitMode::Vertical {
            "min-h-0 min-w-0 w-full flex flex-col overflow-hidden"
        } else {
            "min-h-0 min-w-0 h-full flex flex-col overflow-hidden"
        };

        group_nodes.push(NodeBlueprint::element(
            Tag::Div,
            vec![sep_cls.to_string()],
            vec![
                Attribute::property("data-editor-group", g_idx.to_string()),
                Attribute::property(
                    "style",
                    format!("border-color: {border}; flex-grow: {ratio:.4}; flex-basis: 0px;"),
                ),
            ],
            vec![render_single_group(
                handle,
                wb,
                theme,
                g_idx,
                group,
                is_active_group,
            )],
        ));
    }

    NodeBlueprint::element(
        Tag::Div,
        vec![container_cls.to_string()],
        vec![Attribute::property("data-studio-editor-area", "true")],
        group_nodes,
    )
}

fn render_single_group(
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
    let tab_bar = NodeBlueprint::element(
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
                group_children.push(NodeBlueprint::element(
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
                ));
            }
        }

        let body = match &tab.content {
            TabContent::Code {
                rel_path,
                handle: ed_handle,
                ..
            } => {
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
                let path_for_bp = rel_path.clone();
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
            TabContent::Playground { handle: ed_handle } => {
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
        group_children.push(NodeBlueprint::element(
            Tag::Div,
            vec!["absolute top-[38px] left-3 right-3 z-40 flex items-center gap-2 p-2 rounded shadow-xl".to_string()],
            vec![Attribute::property("style", "background-color: rgba(24, 24, 24, 0.92);")],
            zones,
        ));
    }

    NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 h-0 min-h-0 min-w-0 flex flex-col overflow-hidden relative".to_string()],
        Vec::new(),
        group_children,
    )
}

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
fn render_diff_viewer(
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

    let h_toggle = handle.clone();

    let toolbar = NodeBlueprint::element(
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
    );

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
    let overview_ruler = NodeBlueprint::element(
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
    );

    let body = if inline_mode {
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
    } else {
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
    };

    NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()],
        vec![Attribute::property("data-diff-viewer", title.to_string())],
        vec![toolbar, body],
    )
}

fn render_extension_detail(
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

    let h_act = handle.clone();
    let ext_id = data.id.clone();
    let installed = data.installed;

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
        vec!["flex-1 h-0 min-h-0 overflow-y-auto flex flex-col".to_string()],
        vec![Attribute::property("data-extension-detail", data.id.clone())],
        vec![
            // Hero Header
            NodeBlueprint::element(
                Tag::Div,
                vec!["px-8 pt-6 pb-5 border-b flex items-start gap-5 shrink-0".to_string()],
                vec![Attribute::property(
                    "style",
                    format!("background-color: {card_bg}; border-color: {border};"),
                )],
                vec![
                    // 64x64 rounded vector icon tile
                    {
                        let icon_pal = extension_icon_palette(&data.id);
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["w-[68px] h-[68px] rounded-[12px] border flex items-center justify-center shrink-0".to_string()],
                            vec![Attribute::property(
                                "style",
                                format!("background-color: {}; border-color: {};", icon_pal.bg, icon_pal.border),
                            )],
                            vec![render_extension_icon(&data.id, 38.0)],
                        )
                    },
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
                                vec![
                                    NodeBlueprint::element(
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
                                    ),
                                ],
                            ),
                        ],
                    ),
                ],
            ),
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
                        vec![
                            NodeBlueprint::element(
                                Tag::Div,
                                vec!["font-mono text-[12px] whitespace-pre-wrap leading-relaxed".to_string()],
                                vec![Attribute::property("style", format!("color: {fg};"))],
                                vec![NodeBlueprint::text(data.readme.clone())],
                            ),
                        ],
                    ),
                    // Right Metadata Sidebar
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
                    ),
                ],
            ),
        ],
    )
}

fn render_welcome_page(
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
