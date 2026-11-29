//! Floating Overlays:
//! - Command Palette / Quick Open / Theme, Icon, Language, Snippets, Indentation, Encoding, EOL & Branch Pickers
//! - Customize Layout... Quick Pick Popover
//! - Enhanced Command Center Dropdown
//! - Floating Right-Click Context Menus (`Editor`, `Editor Tab`, `Explorer`)
//! - Notifications Toast Drawer & Floating Debug Toolbar.

use serde_json::{json, Value};
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, render_file_icon, Codicon};
use slate_plugin_api::NotificationLevel;

use crate::menus::MenuRegistry;
use crate::settings::SettingScope;
use crate::state::{
    ContextMenuKind, PaletteMode, TabContent, WorkbenchHandle, WorkbenchState,
};
use crate::themes::{ThemeKind, WorkbenchTheme};
use crate::ui::menu_popup::render_menu_popup;
use crate::ui::preferences_ui;

pub fn render_overlays(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> Vec<NodeBlueprint> {
    let mut nodes = Vec::new();

    if wb.debug_toolbar_visible {
        nodes.push(render_debug_toolbar(handle, theme));
    }

    if wb.command_center_open {
        nodes.push(render_command_center_dropdown(handle, wb, theme));
    }

    if wb.customize_layout_open {
        nodes.push(render_customize_layout_popover(handle, wb, theme));
    }

    if let Some(ctx_menu) = &wb.context_menu {
        let eval_ctx = wb.menu_eval_context();
        let (popup_id, entries) = match &ctx_menu.kind {
            ContextMenuKind::Editor => (
                "context-editor",
                MenuRegistry::build_editor_context_menu(&eval_ctx, &wb.keybindings),
            ),
            ContextMenuKind::Tab { group_idx, tab_idx } => (
                "context-tab",
                MenuRegistry::build_tab_context_menu(*group_idx, *tab_idx, &wb.keybindings),
            ),
            ContextMenuKind::Explorer { rel_path, is_dir } => (
                "context-explorer",
                MenuRegistry::build_explorer_context_menu(rel_path, *is_dir, &wb.keybindings),
            ),
        };
        let x = ctx_menu.x.clamp(8.0, 1100.0);
        let y = ctx_menu.y.clamp(38.0, 560.0);
        nodes.push(render_menu_popup(
            handle,
            wb,
            theme,
            &entries,
            0,
            popup_id,
            &format!("left: {x:.0}px; top: {y:.0}px;"),
            false,
        ));
    }

    if let Some(modal) = preferences_ui::render_floating_modal(handle, wb, theme) {
        nodes.push(modal);
    }

    if wb.settings_sync_open {
        nodes.push(preferences_ui::render_settings_sync_modal(handle, theme));
    }

    if wb.process_explorer_open {
        nodes.push(render_process_explorer_modal(handle, wb, theme));
    }

    if wb.about_modal_open {
        nodes.push(render_about_modal(handle, wb, theme));
    }

    if wb.report_issue_open {
        nodes.push(render_report_issue_modal(handle, wb, theme));
    }

    if wb.palette.open {
        nodes.push(render_command_palette(handle, wb, theme));
    }

    if wb.notifications_open {
        nodes.push(render_notifications_drawer(handle, wb, theme));
    }

    nodes
}

fn render_command_center_dropdown(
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

fn render_customize_layout_popover(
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

fn render_command_palette(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("menu.background", "#1f1f1f");
    let border = theme.color("menu.border", "#454545");
    let fg = theme.color("menu.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#858585");
    let input_bg = theme.color("input.background", "#313131");
    let accent = theme.color("focusBorder", "#0078d4");
    let sel_bg = theme.color("list.activeSelectionBackground", "#04395e");

    let (prefix_label, placeholder) = match wb.palette.mode {
        PaletteMode::Commands => (">", "Type a command to execute (Esc to close)..."),
        PaletteMode::QuickOpen => ("", "Search files by name to open..."),
        PaletteMode::GoToLine => (":", "Type a line number to go to (e.g. 42)..."),
        PaletteMode::GoToSymbol => ("@", "Go to symbol in active editor..."),
        PaletteMode::GoToSymbolWorkspace => ("#", "Go to symbol in workspace..."),
        PaletteMode::ThemePicker => ("Theme:", "Select Color Theme (Up/Down to preview)..."),
        PaletteMode::IconThemePicker => ("Icons:", "Select File Icon Theme..."),
        PaletteMode::ProductIconThemePicker => ("Product:", "Select Product Icon Theme..."),
        PaletteMode::LanguagePicker => ("Lang:", "Select Language Mode for active buffer..."),
        PaletteMode::SnippetsPicker => ("Snippets:", "Select language or snippet to inspect/insert..."),
        PaletteMode::IndentationPicker => ("Indent:", "Select Indentation Action or Tab Size..."),
        PaletteMode::EncodingPicker => ("Encoding:", "Select File Encoding..."),
        PaletteMode::EolPicker => ("EOL:", "Select End of Line Sequence..."),
        PaletteMode::BranchPicker => ("Branch:", "Select Git Branch to checkout..."),
    };

    let q_lower = wb.palette.query.trim().to_ascii_lowercase();
    let mut rows = Vec::new();

    match wb.palette.mode {
        PaletteMode::Commands => {
            let matches = wb.commands.search(&wb.palette.query);
            for (idx, desc) in matches.into_iter().take(14).enumerate() {
                let is_sel = idx == wb.palette.selected;
                let h_run = handle.clone();
                let cid = desc.id.clone();
                let sc = wb.keybindings.shortcut_for_command(&desc.id);
                let mut kids = vec![NodeBlueprint::element(
                    Tag::Span,
                    vec!["text-[13px] truncate".to_string()],
                    Vec::new(),
                    vec![NodeBlueprint::text(desc.display_label())],
                )];
                if let Some(s) = sc {
                    kids.push(NodeBlueprint::element(
                        Tag::Span,
                        vec!["ml-auto text-[11px] font-mono px-1.5 py-0.5 rounded shrink-0".to_string()],
                        vec![Attribute::property(
                            "style",
                            format!("background-color: {input_bg}; color: {muted};"),
                        )],
                        vec![NodeBlueprint::text(s)],
                    ));
                }
                rows.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-1.5 flex items-center gap-2 cursor-pointer".to_string()],
                    vec![
                        Attribute::property("data-palette-item", desc.id.clone()),
                        Attribute::property(
                            "style",
                            format!(
                                "background-color: {}; color: {};",
                                if is_sel { sel_bg } else { "transparent" },
                                if is_sel { "#ffffff" } else { fg }
                            ),
                        ),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            let cmd = cid.clone();
                            h_run.with_mut(|state| {
                                state.palette.open = false;
                                let _ = state.execute_command(&cmd, Value::Null);
                            });
                        }),
                    ],
                    kids,
                ));
            }
        }
        PaletteMode::QuickOpen => {
            let matching: Vec<&String> = wb
                .quick_open_files
                .iter()
                .filter(|f| q_lower.is_empty() || f.to_ascii_lowercase().contains(&q_lower))
                .take(14)
                .collect();
            for (idx, path) in matching.into_iter().enumerate() {
                let is_sel = idx == wb.palette.selected;
                let h_open = handle.clone();
                let p_owned = path.clone();
                let spec = wb.icon_theme.resolve(path, false, false);
                rows.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-1.5 flex items-center gap-2 cursor-pointer".to_string()],
                    vec![
                        Attribute::property("data-palette-file", path.clone()),
                        Attribute::property(
                            "style",
                            format!(
                                "background-color: {}; color: {};",
                                if is_sel { sel_bg } else { "transparent" },
                                if is_sel { "#ffffff" } else { fg }
                            ),
                        ),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            let p = p_owned.clone();
                            h_open.with_mut(|state| {
                                state.palette.open = false;
                                let _ = state.open_file(&p);
                            });
                        }),
                    ],
                    vec![
                        render_file_icon(&spec, 14.0),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["text-[13px] truncate".to_string()],
                            Vec::new(),
                            vec![NodeBlueprint::text(path.clone())],
                        ),
                    ],
                ));
            }
        }
        PaletteMode::ThemePicker => {
            let themes = wb.themes.list_themes();
            let active_name = wb.themes.active_theme().name;
            let groups = [
                ("Dark Themes", ThemeKind::Dark),
                ("Light Themes", ThemeKind::Light),
                ("High Contrast Themes", ThemeKind::HighContrast),
            ];
            let mut row_idx = 0usize;
            for (hdr, kind) in groups {
                let group_themes: Vec<_> = themes
                    .iter()
                    .filter(|t| t.kind == kind)
                    .filter(|t| {
                        q_lower.is_empty() || t.name.to_ascii_lowercase().contains(&q_lower)
                    })
                    .collect();
                if group_themes.is_empty() {
                    continue;
                }
                rows.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 pt-1.5 pb-0.5 text-[10px] font-semibold uppercase tracking-wider".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(hdr)],
                ));
                for th in group_themes {
                    let is_cur = th.name == active_name;
                    let is_sel = row_idx == wb.palette.selected;
                    row_idx += 1;
                    let h_th = handle.clone();
                    let name = th.name.clone();
                    rows.push(NodeBlueprint::element(
                        Tag::Div,
                        vec!["px-3 py-1.5 flex items-center justify-between cursor-pointer".to_string()],
                        vec![
                            Attribute::property("data-palette-theme", th.name.clone()),
                            Attribute::property(
                                "style",
                                format!(
                                    "background-color: {}; color: {};",
                                    if is_sel { sel_bg } else { "transparent" },
                                    if is_sel { "#ffffff" } else { fg }
                                ),
                            ),
                            Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                let n = name.clone();
                                h_th.with_mut(|state| {
                                    state.select_theme(&n);
                                    state.palette.open = false;
                                });
                            }),
                        ],
                        vec![
                            NodeBlueprint::text(th.name.clone()),
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["text-[11px]".to_string()],
                                vec![Attribute::property("style", format!("color: {muted};"))],
                                vec![NodeBlueprint::text(if is_cur { "✓ Active" } else { "" })],
                            ),
                        ],
                    ));
                }
            }
        }
        PaletteMode::IconThemePicker => {
            let options = [
                ("seti", "Seti (Slate Default)", "Rich colored file type SVG icons"),
                ("minimal", "Minimal (Slate)", "Monochrome structural file & folder icons"),
                ("none", "None", "Disable file icons in Explorer and Tabs"),
            ];
            let cur_id = wb.icon_theme.id.as_str();
            for (idx, &(id, label, desc)) in options.iter().enumerate() {
                let is_sel = idx == wb.palette.selected;
                let h = handle.clone();
                rows.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-1.5 flex items-center justify-between cursor-pointer".to_string()],
                    vec![
                        Attribute::property("data-palette-icon-theme", id),
                        Attribute::property(
                            "style",
                            format!(
                                "background-color: {}; color: {};",
                                if is_sel { sel_bg } else { "transparent" },
                                if is_sel { "#ffffff" } else { fg }
                            ),
                        ),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h.with_mut(|st| {
                                st.palette.open = false;
                                let _ = st.execute_command("workbench.action.selectIconTheme", json!(id));
                            });
                        }),
                    ],
                    vec![
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["flex flex-col".to_string()],
                            Vec::new(),
                            vec![
                                NodeBlueprint::text(label),
                                NodeBlueprint::element(
                                    Tag::Span,
                                    vec!["text-[11px]".to_string()],
                                    vec![Attribute::property("style", format!("color: {muted};"))],
                                    vec![NodeBlueprint::text(desc)],
                                ),
                            ],
                        ),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["text-[11px]".to_string()],
                            vec![Attribute::property("style", format!("color: {muted};"))],
                            vec![NodeBlueprint::text(if cur_id == id { "✓ Active" } else { "" })],
                        ),
                    ],
                ));
            }
        }
        PaletteMode::ProductIconThemePicker => {
            let options = [
                ("Default", "Standard Codicon vector icon set"),
                ("Minimal Outline", "Ultra-thin monochrome workbench glyphs"),
            ];
            for (idx, &(name, desc)) in options.iter().enumerate() {
                let is_sel = idx == wb.palette.selected;
                let h = handle.clone();
                rows.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-1.5 flex items-center justify-between cursor-pointer".to_string()],
                    vec![
                        Attribute::property("data-palette-product-icon", name),
                        Attribute::property(
                            "style",
                            format!(
                                "background-color: {}; color: {};",
                                if is_sel { sel_bg } else { "transparent" },
                                if is_sel { "#ffffff" } else { fg }
                            ),
                        ),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h.with_mut(|st| {
                                st.palette.open = false;
                                let _ = st.execute_command(
                                    "workbench.action.selectProductIconTheme",
                                    json!(name),
                                );
                            });
                        }),
                    ],
                    vec![
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["flex flex-col".to_string()],
                            Vec::new(),
                            vec![
                                NodeBlueprint::text(name),
                                NodeBlueprint::element(
                                    Tag::Span,
                                    vec!["text-[11px]".to_string()],
                                    vec![Attribute::property("style", format!("color: {muted};"))],
                                    vec![NodeBlueprint::text(desc)],
                                ),
                            ],
                        ),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["text-[11px]".to_string()],
                            vec![Attribute::property("style", format!("color: {muted};"))],
                            vec![NodeBlueprint::text(if wb.product_icon_theme == name {
                                "✓ Active"
                            } else {
                                ""
                            })],
                        ),
                    ],
                ));
            }
        }
        PaletteMode::LanguagePicker | PaletteMode::SnippetsPicker => {
            let is_snippets = wb.palette.mode == PaletteMode::SnippetsPicker;
            let mut langs = wb.languages.list_languages();
            langs.sort_by(|a, b| a.display_name.cmp(&b.display_name));
            for (idx, lang) in langs
                .into_iter()
                .filter(|l| {
                    q_lower.is_empty()
                        || l.display_name.to_ascii_lowercase().contains(&q_lower)
                        || l.id.as_str().contains(&q_lower)
                })
                .take(18)
                .enumerate()
            {
                let is_sel = idx == wb.palette.selected;
                let h_lang = handle.clone();
                let lid = lang.id.as_str().to_string();
                let dname = lang.display_name.clone();
                rows.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-1.5 flex items-center justify-between cursor-pointer".to_string()],
                    vec![
                        Attribute::property("data-palette-lang", lid.clone()),
                        Attribute::property(
                            "style",
                            format!(
                                "background-color: {}; color: {};",
                                if is_sel { sel_bg } else { "transparent" },
                                if is_sel { "#ffffff" } else { fg }
                            ),
                        ),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            let id = lid.clone();
                            let disp = dname.clone();
                            h_lang.with_mut(|state| {
                                state.palette.open = false;
                                if is_snippets {
                                    state.notify(
                                        NotificationLevel::Info,
                                        format!("Snippets active for {disp} ({id}.json)"),
                                        None,
                                        "snippets",
                                    );
                                } else {
                                    state.set_active_editor_language(&id);
                                }
                            });
                        }),
                    ],
                    vec![
                        NodeBlueprint::text(if is_snippets {
                            format!("{}.json ({})", lang.id.as_str(), lang.display_name)
                        } else {
                            lang.display_name
                        }),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["text-[11px] font-mono".to_string()],
                            vec![Attribute::property("style", format!("color: {muted};"))],
                            vec![NodeBlueprint::text(lang.id.as_str().to_string())],
                        ),
                    ],
                ));
            }
        }
        PaletteMode::IndentationPicker => {
            let items: &[(&str, &str, Value)] = &[
                ("Indent Using Spaces (2)", "indent.spaces.2", json!(2)),
                ("Indent Using Spaces (4)", "indent.spaces.4", json!(4)),
                ("Indent Using Tabs (2)", "indent.tabs.2", json!(2)),
                ("Indent Using Tabs (4)", "indent.tabs.4", json!(4)),
                ("Convert Indentation to Spaces", "editor.action.convertIndentToSpaces", Value::Null),
                ("Convert Indentation to Tabs", "editor.action.convertIndentToTabs", Value::Null),
                ("Trim Trailing Whitespace", "editor.action.trimTrailingWhitespace", Value::Null),
            ];
            for (idx, &(label, cmd, ref arg)) in items.iter().enumerate() {
                let is_sel = idx == wb.palette.selected;
                let h = handle.clone();
                let cmd_s = cmd.to_string();
                let arg_c = arg.clone();
                rows.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-1.5 flex items-center justify-between cursor-pointer text-[12px]".to_string()],
                    vec![
                        Attribute::property("data-palette-indent", cmd),
                        Attribute::property(
                            "style",
                            format!(
                                "background-color: {}; color: {};",
                                if is_sel { sel_bg } else { "transparent" },
                                if is_sel { "#ffffff" } else { fg }
                            ),
                        ),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h.with_mut(|st| {
                                st.palette.open = false;
                                if cmd_s.starts_with("indent.spaces.") {
                                    st.settings.set(SettingScope::User, "editor.insertSpaces", json!(true));
                                    st.settings.set(SettingScope::User, "editor.tabSize", arg_c.clone());
                                    st.sync_all_editors_preferences();
                                } else if cmd_s.starts_with("indent.tabs.") {
                                    st.settings.set(SettingScope::User, "editor.insertSpaces", json!(false));
                                    st.settings.set(SettingScope::User, "editor.tabSize", arg_c.clone());
                                    st.sync_all_editors_preferences();
                                } else {
                                    let _ = st.execute_command(&cmd_s, arg_c.clone());
                                }
                            });
                        }),
                    ],
                    vec![NodeBlueprint::text(label)],
                ));
            }
        }
        PaletteMode::EncodingPicker => {
            for (idx, enc) in ["UTF-8", "UTF-8 with BOM", "UTF-16 LE", "ISO 8859-1", "ASCII"]
                .iter()
                .enumerate()
            {
                let is_sel = idx == wb.palette.selected;
                let h = handle.clone();
                let enc_s = enc.to_string();
                rows.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-1.5 cursor-pointer text-[12px]".to_string()],
                    vec![
                        Attribute::property("data-palette-encoding", *enc),
                        Attribute::property(
                            "style",
                            format!(
                                "background-color: {}; color: {};",
                                if is_sel { sel_bg } else { "transparent" },
                                if is_sel { "#ffffff" } else { fg }
                            ),
                        ),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h.with_mut(|st| {
                                st.palette.open = false;
                                if let Some(group) = st.groups.get_mut(st.active_group) {
                                    if let Some(tab) = group.active_mut() {
                                        if let TabContent::Code { ref mut encoding, .. } = tab.content {
                                            *encoding = enc_s.clone();
                                        }
                                    }
                                }
                            });
                        }),
                    ],
                    vec![NodeBlueprint::text(*enc)],
                ));
            }
        }
        PaletteMode::EolPicker => {
            for (idx, &(eol_id, desc)) in [("LF", "LF (Unix / macOS)"), ("CRLF", "CRLF (Windows)")]
                .iter()
                .enumerate()
            {
                let is_sel = idx == wb.palette.selected;
                let h = handle.clone();
                let eol_s = eol_id.to_string();
                rows.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-1.5 cursor-pointer text-[12px]".to_string()],
                    vec![
                        Attribute::property("data-palette-eol", eol_id),
                        Attribute::property(
                            "style",
                            format!(
                                "background-color: {}; color: {};",
                                if is_sel { sel_bg } else { "transparent" },
                                if is_sel { "#ffffff" } else { fg }
                            ),
                        ),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h.with_mut(|st| {
                                st.palette.open = false;
                                if let Some(group) = st.groups.get_mut(st.active_group) {
                                    if let Some(tab) = group.active_mut() {
                                        if let TabContent::Code { ref mut eol, .. } = tab.content {
                                            *eol = eol_s.clone();
                                        }
                                    }
                                }
                            });
                        }),
                    ],
                    vec![NodeBlueprint::text(desc)],
                ));
            }
        }
        PaletteMode::BranchPicker => {
            let current = wb.git_branch.clone().unwrap_or_else(|| "main".to_string());
            let branches = [current.as_str(), "develop", "release"];
            for (idx, br) in branches.iter().enumerate() {
                let is_sel = idx == wb.palette.selected;
                let h = handle.clone();
                let br_s = br.to_string();
                rows.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-1.5 flex items-center justify-between cursor-pointer text-[12px]".to_string()],
                    vec![
                        Attribute::property("data-palette-branch", *br),
                        Attribute::property(
                            "style",
                            format!(
                                "background-color: {}; color: {};",
                                if is_sel { sel_bg } else { "transparent" },
                                if is_sel { "#ffffff" } else { fg }
                            ),
                        ),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h.with_mut(|st| {
                                st.palette.open = false;
                                let _ = st.execute_command("git.checkout", json!(br_s));
                            });
                        }),
                    ],
                    vec![
                        NodeBlueprint::text(*br),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["text-[11px]".to_string()],
                            vec![Attribute::property("style", format!("color: {muted};"))],
                            vec![NodeBlueprint::text(if *br == current { "✓ Current" } else { "" })],
                        ),
                    ],
                ));
            }
        }
        PaletteMode::GoToLine => {
            let h_go = handle.clone();
            let q_num = wb.palette.query.trim().parse::<usize>().ok();
            let label = match q_num {
                Some(n) if n > 0 => format!("Jump to line {n} in active editor"),
                _ => "Enter a 1-based line number and press Enter".to_string(),
            };
            rows.push(NodeBlueprint::element(
                Tag::Div,
                vec!["px-3 py-2 text-[12px] cursor-pointer".to_string()],
                vec![
                    Attribute::property("style", format!("color: {fg};")),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        if let Some(n) = q_num {
                            h_go.with_mut(|state| {
                                if let Some(path) = state.active_file_path() {
                                    let _ = state.open_file_at(&path, n.saturating_sub(1), 0);
                                }
                                state.palette.open = false;
                            });
                        }
                    }),
                ],
                vec![NodeBlueprint::text(label)],
            ));
        }
        PaletteMode::GoToSymbol | PaletteMode::GoToSymbolWorkspace => {
            if let (Some(h_ed), Some(path)) = (wb.active_code_handle(), wb.active_file_path()) {
                let lang_id = h_ed.language_id();
                let text = h_ed.text();
                let syms = wb.languages.provide_symbols(&lang_id, &text);
                for (idx, sym) in syms
                    .into_iter()
                    .filter(|s| {
                        q_lower.is_empty() || s.name.to_ascii_lowercase().contains(&q_lower)
                    })
                    .take(16)
                    .enumerate()
                {
                    let is_sel = idx == wb.palette.selected;
                    let h = handle.clone();
                    let p_c = path.clone();
                    let ln = sym.start_line;
                    rows.push(NodeBlueprint::element(
                        Tag::Div,
                        vec!["px-3 py-1.5 flex items-center justify-between cursor-pointer text-[12px]".to_string()],
                        vec![
                            Attribute::property(
                                "style",
                                format!(
                                    "background-color: {}; color: {};",
                                    if is_sel { sel_bg } else { "transparent" },
                                    if is_sel { "#ffffff" } else { fg }
                                ),
                            ),
                            Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                h.with_mut(|st| {
                                    st.palette.open = false;
                                    let _ = st.open_file_at(&p_c, ln, 0);
                                });
                            }),
                        ],
                        vec![
                            NodeBlueprint::text(sym.name),
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["text-[11px] font-mono".to_string()],
                                vec![Attribute::property("style", format!("color: {muted};"))],
                                vec![NodeBlueprint::text(format!("Ln {}", ln + 1))],
                            ),
                        ],
                    ));
                }
            }
            if rows.is_empty() {
                rows.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-2 text-[12px]".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text("No matching symbols found.")],
                ));
            }
        }
    }

    let h_in = handle.clone();
    let h_key = handle.clone();
    let h_bg_close = handle.clone();

    NodeBlueprint::element(
        Tag::Div,
        vec!["absolute inset-0 flex justify-center items-start pt-[42px] z-50".to_string()],
        vec![
            Attribute::property("data-studio-command-palette", "true"),
            Attribute::property("style", "background-color: rgba(0, 0, 0, 0.25);"),
            Attribute::event_listener(EventType::Click, move |_e: Event| {
                h_bg_close.with_mut(|state| state.palette.open = false);
            }),
        ],
        vec![NodeBlueprint::element(
            Tag::Div,
            vec!["w-[560px] max-w-[90%] rounded-md border shadow-2xl overflow-hidden flex flex-col".to_string()],
            vec![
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
                    vec!["p-2 border-b flex items-center gap-2".to_string()],
                    vec![Attribute::property("style", format!("border-color: {border};"))],
                    vec![
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["text-[12px] font-mono font-bold px-1".to_string()],
                            vec![Attribute::property("style", format!("color: {accent};"))],
                            vec![NodeBlueprint::text(prefix_label)],
                        ),
                        NodeBlueprint::element(
                            Tag::Input,
                            vec!["flex-1 h-[26px] px-2 rounded border text-[13px] outline-none".to_string()],
                            vec![
                                Attribute::property("id", "command-palette-input"),
                                Attribute::property("type", "text"),
                                Attribute::property("placeholder", placeholder),
                                Attribute::property("value", wb.palette.query.clone()),
                                Attribute::property(
                                    "style",
                                    format!("background-color: {input_bg}; color: {fg}; border-color: {accent};"),
                                ),
                                Attribute::value_listener(EventType::Input, move |val: String| {
                                    h_in.with_mut(|state| {
                                        state.palette.query = val;
                                        state.palette.selected = 0;
                                    });
                                }),
                                Attribute::event_listener(EventType::KeyDown, move |e: Event| {
                                    match e.key.as_str() {
                                        "Escape" => {
                                            e.prevent_default();
                                            e.stop_propagation();
                                            h_key.with_mut(|state| state.palette.open = false);
                                        }
                                        "ArrowDown" => {
                                            e.prevent_default();
                                            h_key.with_mut(|state| state.palette.selected += 1);
                                        }
                                        "ArrowUp" => {
                                            e.prevent_default();
                                            h_key.with_mut(|state| {
                                                state.palette.selected =
                                                    state.palette.selected.saturating_sub(1);
                                            });
                                        }
                                        "Enter" => {
                                            e.prevent_default();
                                            e.stop_propagation();
                                            h_key.with_mut(|state| {
                                                let mode = state.palette.mode;
                                                let q = state.palette.query.clone();
                                                let sel = state.palette.selected;
                                                state.palette.open = false;
                                                match mode {
                                                    PaletteMode::Commands => {
                                                        let matches = state.commands.search(&q);
                                                        if let Some(d) = matches.get(sel).or_else(|| matches.first()) {
                                                            let id = d.id.clone();
                                                            let _ = state.execute_command(&id, Value::Null);
                                                        }
                                                    }
                                                    PaletteMode::QuickOpen => {
                                                        let ql = q.trim().to_ascii_lowercase();
                                                        let matches: Vec<String> = state
                                                            .quick_open_files
                                                            .iter()
                                                            .filter(|f| ql.is_empty() || f.to_ascii_lowercase().contains(&ql))
                                                            .cloned()
                                                            .collect();
                                                        if let Some(p) = matches.get(sel).or_else(|| matches.first()) {
                                                            let _ = state.open_file(p);
                                                        }
                                                    }
                                                    PaletteMode::ThemePicker => {
                                                        let ql = q.trim().to_ascii_lowercase();
                                                        let matches: Vec<String> = state
                                                            .themes
                                                            .list_themes()
                                                            .into_iter()
                                                            .filter(|t| ql.is_empty() || t.name.to_ascii_lowercase().contains(&ql))
                                                            .map(|t| t.name)
                                                            .collect();
                                                        if let Some(name) = matches.get(sel).or_else(|| matches.first()) {
                                                            state.select_theme(name);
                                                        }
                                                    }
                                                    PaletteMode::LanguagePicker => {
                                                        let ql = q.trim().to_ascii_lowercase();
                                                        let matches: Vec<String> = state
                                                            .languages
                                                            .list_languages()
                                                            .into_iter()
                                                            .filter(|l| ql.is_empty() || l.display_name.to_ascii_lowercase().contains(&ql))
                                                            .map(|l| l.id.as_str().to_string())
                                                            .collect();
                                                        if let Some(id) = matches.get(sel).or_else(|| matches.first()) {
                                                            state.set_active_editor_language(id);
                                                        }
                                                    }
                                                    PaletteMode::GoToLine => {
                                                        if let Ok(line) = q.trim().parse::<usize>() {
                                                            if let Some(path) = state.active_file_path() {
                                                                let _ = state.open_file_at(&path, line.saturating_sub(1), 0);
                                                            }
                                                        }
                                                    }
                                                    _ => {}
                                                }
                                            });
                                        }
                                        _ => {}
                                    }
                                }),
                            ],
                            Vec::new(),
                        ),
                    ],
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["max-h-[360px] overflow-y-auto py-1 flex flex-col".to_string()],
                    Vec::new(),
                    rows,
                ),
            ],
        )],
    )
}

fn render_notifications_drawer(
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

fn render_debug_toolbar(handle: &WorkbenchHandle, theme: &WorkbenchTheme) -> NodeBlueprint {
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

fn read_process_rss_mb() -> f64 {
    #[cfg(target_os = "linux")]
    {
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            for line in status.lines() {
                if let Some(rest) = line.strip_prefix("VmRSS:") {
                    if let Some(kb) = rest
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse::<f64>().ok())
                    {
                        return kb / 1024.0;
                    }
                }
            }
        }
    }
    42.0
}

fn render_process_explorer_modal(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("menu.background", "#1f1f1f");
    let header_bg = theme.color("titleBar.activeBackground", "#181818");
    let border = theme.color("menu.border", "#454545");
    let fg = theme.color("editor.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");

    let pid = std::process::id();
    let rss_mb = read_process_rss_mb();
    let open_tabs: usize = wb.groups.iter().map(|g| g.tabs.len()).sum();
    let lang_count = wb.languages.list_languages().len();

    let rows_data: Vec<(&str, String, String, String)> = vec![
        (
            "CPU %",
            "Mem (MB)".to_string(),
            "PID".to_string(),
            "Process Name".to_string(),
        ),
        (
            "0.4%",
            format!("{rss_mb:.1}"),
            pid.to_string(),
            "slate-main (Native Strata UI Workbench)".to_string(),
        ),
        (
            "0.1%",
            format!("{:.1}", (rss_mb * 0.28).max(4.2)),
            format!("{pid}:ed"),
            format!("strata-editor microkernel ({open_tabs} open tab(s))"),
        ),
        (
            "0.0%",
            format!("{:.1}", (rss_mb * 0.14).max(2.1)),
            format!("{pid}:tm"),
            format!("slate-grammar TextMate engine ({lang_count} language grammars)"),
        ),
        (
            "0.0%",
            "3.8".to_string(),
            format!("{pid}:ext"),
            format!("slate-plugin-host ({} built-in + WASM plugins)", wb.plugins.len()),
        ),
        (
            "0.0%",
            "1.4".to_string(),
            format!("{pid}:fs"),
            format!("workspace-fs ({})", wb.workspace_fs.display_label()),
        ),
    ];

    let mut table_rows = Vec::with_capacity(rows_data.len());
    for (idx, (cpu, mem, proc_pid, name)) in rows_data.into_iter().enumerate() {
        let is_hdr = idx == 0;
        table_rows.push(NodeBlueprint::element(
            Tag::Div,
            vec![if is_hdr {
                "px-4 py-1.5 border-b grid grid-cols-12 text-[11px] font-semibold uppercase tracking-wide shrink-0".to_string()
            } else {
                "px-4 py-1.5 border-b grid grid-cols-12 text-[12px] font-mono hover:bg-[#2a2d2e] shrink-0".to_string()
            }],
            vec![Attribute::property(
                "style",
                format!(
                    "border-color: {border}; color: {};",
                    if is_hdr { muted } else { fg }
                ),
            )],
            vec![
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["col-span-2 whitespace-nowrap".to_string()],
                    Vec::new(),
                    vec![NodeBlueprint::text(cpu)],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["col-span-2 whitespace-nowrap".to_string()],
                    Vec::new(),
                    vec![NodeBlueprint::text(mem)],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["col-span-2 whitespace-nowrap".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(proc_pid)],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["col-span-6 truncate".to_string()],
                    Vec::new(),
                    vec![NodeBlueprint::text(name)],
                ),
            ],
        ));
    }

    let h_backdrop = handle.clone();
    let h_close = handle.clone();
    let h_refresh = handle.clone();

    NodeBlueprint::element(
        Tag::Div,
        vec!["absolute inset-0 z-50 flex items-center justify-center".to_string()],
        vec![
            Attribute::property("data-process-explorer-modal", "true"),
            Attribute::property("style", "background-color: rgba(0, 0, 0, 0.45);"),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_backdrop.with_mut(|st| st.process_explorer_open = false);
            }),
        ],
        vec![NodeBlueprint::element(
            Tag::Div,
            vec!["w-[680px] rounded-[8px] border shadow-2xl flex flex-col overflow-hidden".to_string()],
            vec![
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
                    vec!["h-[36px] px-4 border-b flex items-center justify-between shrink-0".to_string()],
                    vec![Attribute::property(
                        "style",
                        format!("background-color: {header_bg}; border-color: {border};"),
                    )],
                    vec![
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["flex items-center gap-2 text-[12px] font-semibold whitespace-nowrap".to_string()],
                            Vec::new(),
                            vec![
                                render_codicon(Codicon::Terminal, 14.0, Some("#3794ff")),
                                NodeBlueprint::text("Process Explorer"),
                            ],
                        ),
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["flex items-center gap-1.5".to_string()],
                            Vec::new(),
                            vec![
                                NodeBlueprint::element(
                                    Tag::Button,
                                    vec!["px-2 py-0.5 rounded border text-[11px] bg-transparent cursor-pointer hover:bg-[#2a2d2e] whitespace-nowrap shrink-0".to_string()],
                                    vec![
                                        Attribute::property("style", format!("border-color: {border}; color: {fg};")),
                                        Attribute::event_listener(EventType::Click, move |e: Event| {
                                            e.stop_propagation();
                                            h_refresh.notify();
                                        }),
                                    ],
                                    vec![NodeBlueprint::text("Refresh")],
                                ),
                                NodeBlueprint::element(
                                    Tag::Button,
                                    vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#3c3c3c]".to_string()],
                                    vec![
                                        Attribute::property("data-modal-close", "true"),
                                        Attribute::event_listener(EventType::Click, move |e: Event| {
                                            e.stop_propagation();
                                            h_close.with_mut(|st| st.process_explorer_open = false);
                                        }),
                                    ],
                                    vec![render_codicon(Codicon::Close, 13.0, Some(fg))],
                                ),
                            ],
                        ),
                    ],
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex flex-col max-h-[340px] overflow-y-auto".to_string()],
                    Vec::new(),
                    table_rows,
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-4 py-2 text-[11px] flex items-center justify-between".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![
                        NodeBlueprint::text(format!("OS: {} ({})", std::env::consts::OS, std::env::consts::ARCH)),
                        NodeBlueprint::text(format!("Total Resident Memory: {rss_mb:.1} MB")),
                    ],
                ),
            ],
        )],
    )
}

fn render_about_modal(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("menu.background", "#1f1f1f");
    let border = theme.color("menu.border", "#454545");
    let fg = theme.color("editor.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");
    let accent = theme.color("button.background", "#0078d4");
    let input_bg = theme.color("input.background", "#313131");

    let lang_count = wb.languages.list_languages().len();
    let plugin_count = wb.plugins.len();
    let theme_name = wb.themes.active_theme().name.clone();
    let summary_text = format!(
        "Slate 0.1.0\nEngine: Strata Native UI + strata-editor Microkernel\nOS: {} {}\nLanguages: {} TextMate Grammars\nPlugins: {} active\nTheme: {}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        lang_count,
        plugin_count,
        theme_name
    );

    let info_lines = [
        ("Version", "0.1.0 (Native Release)"),
        ("Editor Engine", "strata-editor 0.1 (Rope + TextMate)"),
        ("UI Runtime", "Strata Native GTK/WGPU"),
        ("OS", &format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)),
        ("Languages", &format!("{lang_count} Built-in TextMate Grammars")),
        ("Plugins", &format!("{plugin_count} Active Plugins")),
        ("Active Theme", &theme_name),
    ];

    let rows: Vec<NodeBlueprint> = info_lines
        .iter()
        .map(|&(k, v)| {
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center justify-between gap-4 text-[12px] py-0.5".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["whitespace-nowrap".to_string()],
                        vec![Attribute::property("style", format!("color: {muted};"))],
                        vec![NodeBlueprint::text(format!("{k}:"))],
                    ),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["font-mono truncate".to_string()],
                        vec![Attribute::property("style", format!("color: {fg};"))],
                        vec![NodeBlueprint::text(v)],
                    ),
                ],
            )
        })
        .collect();

    let h_backdrop = handle.clone();
    let h_ok = handle.clone();
    let h_copy = handle.clone();

    NodeBlueprint::element(
        Tag::Div,
        vec!["absolute inset-0 z-50 flex items-center justify-center".to_string()],
        vec![
            Attribute::property("data-about-modal", "true"),
            Attribute::property("style", "background-color: rgba(0, 0, 0, 0.45);"),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_backdrop.with_mut(|st| st.about_modal_open = false);
            }),
        ],
        vec![NodeBlueprint::element(
            Tag::Div,
            vec!["w-[440px] rounded-[8px] border shadow-2xl p-5 flex flex-col gap-4".to_string()],
            vec![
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
                    vec!["flex items-center gap-3".to_string()],
                    Vec::new(),
                    vec![
                        render_codicon(Codicon::StrataMark, 32.0, Some("#3794ff")),
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["flex flex-col".to_string()],
                            Vec::new(),
                            vec![
                                NodeBlueprint::element(
                                    Tag::Span,
                                    vec!["text-[16px] font-semibold".to_string()],
                                    Vec::new(),
                                    vec![NodeBlueprint::text("Slate")],
                                ),
                                NodeBlueprint::element(
                                    Tag::Span,
                                    vec!["text-[12px]".to_string()],
                                    vec![Attribute::property("style", format!("color: {muted};"))],
                                    vec![NodeBlueprint::text("Native Rust Modular IDE")],
                                ),
                            ],
                        ),
                    ],
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex flex-col gap-1 border-t border-b py-3".to_string()],
                    vec![Attribute::property("style", format!("border-color: {border};"))],
                    rows,
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex items-center justify-end gap-2".to_string()],
                    Vec::new(),
                    vec![
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["h-[28px] px-3.5 rounded border text-[12px] font-medium cursor-pointer whitespace-nowrap shrink-0".to_string()],
                            vec![
                                Attribute::property("data-about-copy", "true"),
                                Attribute::property(
                                    "style",
                                    format!("background-color: {input_bg}; border-color: {border}; color: {fg};"),
                                ),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    let txt = summary_text.clone();
                                    h_copy.with_mut(|st| {
                                        st.clipboard_write(&txt);
                                        st.notify(
                                            NotificationLevel::Info,
                                            "Copied Slate system info to clipboard",
                                            None,
                                            "slate.about",
                                        );
                                    });
                                }),
                            ],
                            vec![NodeBlueprint::text("Copy")],
                        ),
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["h-[28px] px-4 rounded border-0 text-[12px] font-semibold cursor-pointer whitespace-nowrap shrink-0".to_string()],
                            vec![
                                Attribute::property("data-about-ok", "true"),
                                Attribute::property("style", format!("background-color: {accent}; color: #ffffff;")),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    h_ok.with_mut(|st| st.about_modal_open = false);
                                }),
                            ],
                            vec![NodeBlueprint::text("OK")],
                        ),
                    ],
                ),
            ],
        )],
    )
}

fn render_report_issue_modal(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("menu.background", "#1f1f1f");
    let header_bg = theme.color("titleBar.activeBackground", "#181818");
    let border = theme.color("menu.border", "#454545");
    let fg = theme.color("editor.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");
    let accent = theme.color("button.background", "#0078d4");
    let input_bg = theme.color("input.background", "#313131");

    let diag = format!(
        "Slate 0.1.0 | OS: {} {} | Plugins: {} | Languages: {} | Workspace: {}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        wb.plugins.len(),
        wb.languages.list_languages().len(),
        wb.workspace_fs.display_label()
    );

    let h_backdrop = handle.clone();
    let h_close = handle.clone();
    let h_copy = handle.clone();

    NodeBlueprint::element(
        Tag::Div,
        vec!["absolute inset-0 z-50 flex items-center justify-center".to_string()],
        vec![
            Attribute::property("data-report-issue-modal", "true"),
            Attribute::property("style", "background-color: rgba(0, 0, 0, 0.45);"),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_backdrop.with_mut(|st| st.report_issue_open = false);
            }),
        ],
        vec![NodeBlueprint::element(
            Tag::Div,
            vec!["w-[520px] rounded-[8px] border shadow-2xl flex flex-col overflow-hidden".to_string()],
            vec![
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
                    vec!["h-[36px] px-4 border-b flex items-center justify-between shrink-0".to_string()],
                    vec![Attribute::property(
                        "style",
                        format!("background-color: {header_bg}; border-color: {border};"),
                    )],
                    vec![
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["text-[12px] font-semibold whitespace-nowrap".to_string()],
                            Vec::new(),
                            vec![NodeBlueprint::text("Issue Reporter")],
                        ),
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#3c3c3c]".to_string()],
                            vec![Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                h_close.with_mut(|st| st.report_issue_open = false);
                            })],
                            vec![render_codicon(Codicon::Close, 13.0, Some(fg))],
                        ),
                    ],
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["p-4 flex flex-col gap-3".to_string()],
                    Vec::new(),
                    vec![
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["text-[12px]".to_string()],
                            vec![Attribute::property("style", format!("color: {muted};"))],
                            vec![NodeBlueprint::text(
                                "Copy diagnostic telemetry below to include when filing an issue for Slate or an installed extension.",
                            )],
                        ),
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["p-3 rounded border font-mono text-[11px] whitespace-pre-wrap".to_string()],
                            vec![Attribute::property(
                                "style",
                                format!("background-color: {input_bg}; border-color: {border}; color: {fg};"),
                            )],
                            vec![NodeBlueprint::text(diag.clone())],
                        ),
                        NodeBlueprint::element(
                            Tag::Div,
                            vec!["flex items-center justify-end gap-2".to_string()],
                            Vec::new(),
                            vec![NodeBlueprint::element(
                                Tag::Button,
                                vec!["h-[28px] px-3.5 rounded border-0 text-[12px] font-semibold cursor-pointer whitespace-nowrap shrink-0".to_string()],
                                vec![
                                    Attribute::property("style", format!("background-color: {accent}; color: #ffffff;")),
                                    Attribute::event_listener(EventType::Click, move |e: Event| {
                                        e.stop_propagation();
                                        let txt = diag.clone();
                                        h_copy.with_mut(|st| {
                                            st.clipboard_write(&txt);
                                            st.report_issue_open = false;
                                            st.notify(
                                                NotificationLevel::Info,
                                                "Diagnostic report copied to clipboard",
                                                None,
                                                "slate.issueReporter",
                                            );
                                        });
                                    }),
                                ],
                                vec![NodeBlueprint::text("Copy Diagnostics")],
                            )],
                        ),
                    ],
                ),
            ],
        )],
    )
}
