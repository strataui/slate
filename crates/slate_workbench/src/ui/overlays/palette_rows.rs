//! Row builders for each [`PaletteMode`] in the Command Palette.

use serde_json::{json, Value};
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::render_file_icon;
use slate_plugin_api::NotificationLevel;

use crate::settings::SettingScope;
use crate::state::{PaletteMode, TabContent, WorkbenchHandle, WorkbenchState};
use crate::themes::ThemeKind;

pub(super) struct PaletteColors<'a> {
    pub(super) fg: &'a str,
    pub(super) muted: &'a str,
    pub(super) input_bg: &'a str,
    pub(super) sel_bg: &'a str,
}

impl PaletteColors<'_> {
    fn row_style(&self, is_sel: bool) -> String {
        format!(
            "background-color: {}; color: {};",
            if is_sel { self.sel_bg } else { "transparent" },
            if is_sel { "#ffffff" } else { self.fg }
        )
    }
}

pub(super) fn render_palette_rows(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    colors: &PaletteColors<'_>,
    q_lower: &str,
) -> Vec<NodeBlueprint> {
    match wb.palette.mode {
        PaletteMode::Commands => render_command_rows(handle, wb, colors),
        PaletteMode::QuickOpen => render_quick_open_rows(handle, wb, colors, q_lower),
        PaletteMode::ThemePicker => render_theme_picker_rows(handle, wb, colors, q_lower),
        PaletteMode::IconThemePicker => render_icon_theme_rows(handle, wb, colors),
        PaletteMode::ProductIconThemePicker => render_product_icon_theme_rows(handle, wb, colors),
        PaletteMode::LanguagePicker | PaletteMode::SnippetsPicker => {
            render_language_or_snippets_rows(handle, wb, colors, q_lower)
        }
        PaletteMode::IndentationPicker => render_indentation_rows(handle, wb, colors),
        PaletteMode::EncodingPicker => render_encoding_rows(handle, wb, colors),
        PaletteMode::EolPicker => render_eol_rows(handle, wb, colors),
        PaletteMode::BranchPicker => render_branch_rows(handle, wb, colors),
        PaletteMode::GoToLine => render_goto_line_rows(handle, wb, colors),
        PaletteMode::GoToSymbol | PaletteMode::GoToSymbolWorkspace => {
            render_symbol_rows(handle, wb, colors, q_lower)
        }
    }
}

fn render_command_rows(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    colors: &PaletteColors<'_>,
) -> Vec<NodeBlueprint> {
    let mut rows = Vec::new();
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
                    format!("background-color: {}; color: {};", colors.input_bg, colors.muted),
                )],
                vec![NodeBlueprint::text(s)],
            ));
        }
        rows.push(NodeBlueprint::element(
            Tag::Div,
            vec!["px-3 py-1.5 flex items-center gap-2 cursor-pointer".to_string()],
            vec![
                Attribute::property("data-palette-item", desc.id.clone()),
                Attribute::property("style", colors.row_style(is_sel)),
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
    rows
}

fn render_quick_open_rows(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    colors: &PaletteColors<'_>,
    q_lower: &str,
) -> Vec<NodeBlueprint> {
    let mut rows = Vec::new();
    let matching: Vec<&String> = wb
        .quick_open_files
        .iter()
        .filter(|f| q_lower.is_empty() || f.to_ascii_lowercase().contains(q_lower))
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
                Attribute::property("style", colors.row_style(is_sel)),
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
    rows
}

fn render_theme_picker_rows(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    colors: &PaletteColors<'_>,
    q_lower: &str,
) -> Vec<NodeBlueprint> {
    let mut rows = Vec::new();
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
            .filter(|t| q_lower.is_empty() || t.name.to_ascii_lowercase().contains(q_lower))
            .collect();
        if group_themes.is_empty() {
            continue;
        }
        rows.push(NodeBlueprint::element(
            Tag::Div,
            vec!["px-3 pt-1.5 pb-0.5 text-[10px] font-semibold uppercase tracking-wider".to_string()],
            vec![Attribute::property("style", format!("color: {};", colors.muted))],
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
                    Attribute::property("style", colors.row_style(is_sel)),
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
                        vec![Attribute::property("style", format!("color: {};", colors.muted))],
                        vec![NodeBlueprint::text(if is_cur { "✓ Active" } else { "" })],
                    ),
                ],
            ));
        }
    }
    rows
}

fn render_icon_theme_rows(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    colors: &PaletteColors<'_>,
) -> Vec<NodeBlueprint> {
    let options = [
        ("seti", "Seti (Slate Default)", "Rich colored file type SVG icons"),
        ("minimal", "Minimal (Slate)", "Monochrome structural file & folder icons"),
        ("none", "None", "Disable file icons in Explorer and Tabs"),
    ];
    let cur_id = wb.icon_theme.id.as_str();
    let mut rows = Vec::new();
    for (idx, &(id, label, desc)) in options.iter().enumerate() {
        let is_sel = idx == wb.palette.selected;
        let h = handle.clone();
        rows.push(NodeBlueprint::element(
            Tag::Div,
            vec!["px-3 py-1.5 flex items-center justify-between cursor-pointer".to_string()],
            vec![
                Attribute::property("data-palette-icon-theme", id),
                Attribute::property("style", colors.row_style(is_sel)),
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
                            vec![Attribute::property("style", format!("color: {};", colors.muted))],
                            vec![NodeBlueprint::text(desc)],
                        ),
                    ],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["text-[11px]".to_string()],
                    vec![Attribute::property("style", format!("color: {};", colors.muted))],
                    vec![NodeBlueprint::text(if cur_id == id { "✓ Active" } else { "" })],
                ),
            ],
        ));
    }
    rows
}

fn render_product_icon_theme_rows(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    colors: &PaletteColors<'_>,
) -> Vec<NodeBlueprint> {
    let options = [
        ("Default", "Standard Codicon vector icon set"),
        ("Minimal Outline", "Ultra-thin monochrome workbench glyphs"),
    ];
    let mut rows = Vec::new();
    for (idx, &(name, desc)) in options.iter().enumerate() {
        let is_sel = idx == wb.palette.selected;
        let h = handle.clone();
        rows.push(NodeBlueprint::element(
            Tag::Div,
            vec!["px-3 py-1.5 flex items-center justify-between cursor-pointer".to_string()],
            vec![
                Attribute::property("data-palette-product-icon", name),
                Attribute::property("style", colors.row_style(is_sel)),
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
                            vec![Attribute::property("style", format!("color: {};", colors.muted))],
                            vec![NodeBlueprint::text(desc)],
                        ),
                    ],
                ),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["text-[11px]".to_string()],
                    vec![Attribute::property("style", format!("color: {};", colors.muted))],
                    vec![NodeBlueprint::text(if wb.product_icon_theme == name {
                        "✓ Active"
                    } else {
                        ""
                    })],
                ),
            ],
        ));
    }
    rows
}

fn render_language_or_snippets_rows(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    colors: &PaletteColors<'_>,
    q_lower: &str,
) -> Vec<NodeBlueprint> {
    let is_snippets = wb.palette.mode == PaletteMode::SnippetsPicker;
    let mut langs = wb.languages.list_languages();
    langs.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    let mut rows = Vec::new();
    for (idx, lang) in langs
        .into_iter()
        .filter(|l| {
            q_lower.is_empty()
                || l.display_name.to_ascii_lowercase().contains(q_lower)
                || l.id.as_str().contains(q_lower)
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
                Attribute::property("style", colors.row_style(is_sel)),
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
                    vec![Attribute::property("style", format!("color: {};", colors.muted))],
                    vec![NodeBlueprint::text(lang.id.as_str().to_string())],
                ),
            ],
        ));
    }
    rows
}

fn render_indentation_rows(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    colors: &PaletteColors<'_>,
) -> Vec<NodeBlueprint> {
    let items: &[(&str, &str, Value)] = &[
        ("Indent Using Spaces (2)", "indent.spaces.2", json!(2)),
        ("Indent Using Spaces (4)", "indent.spaces.4", json!(4)),
        ("Indent Using Tabs (2)", "indent.tabs.2", json!(2)),
        ("Indent Using Tabs (4)", "indent.tabs.4", json!(4)),
        ("Convert Indentation to Spaces", "editor.action.convertIndentToSpaces", Value::Null),
        ("Convert Indentation to Tabs", "editor.action.convertIndentToTabs", Value::Null),
        ("Trim Trailing Whitespace", "editor.action.trimTrailingWhitespace", Value::Null),
    ];
    let mut rows = Vec::new();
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
                Attribute::property("style", colors.row_style(is_sel)),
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
    rows
}

fn render_encoding_rows(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    colors: &PaletteColors<'_>,
) -> Vec<NodeBlueprint> {
    let mut rows = Vec::new();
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
                Attribute::property("style", colors.row_style(is_sel)),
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
    rows
}

fn render_eol_rows(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    colors: &PaletteColors<'_>,
) -> Vec<NodeBlueprint> {
    let mut rows = Vec::new();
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
                Attribute::property("style", colors.row_style(is_sel)),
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
    rows
}

fn render_branch_rows(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    colors: &PaletteColors<'_>,
) -> Vec<NodeBlueprint> {
    let current = wb.git_branch.clone().unwrap_or_else(|| "main".to_string());
    let branches = [current.as_str(), "develop", "release"];
    let mut rows = Vec::new();
    for (idx, br) in branches.iter().enumerate() {
        let is_sel = idx == wb.palette.selected;
        let h = handle.clone();
        let br_s = br.to_string();
        rows.push(NodeBlueprint::element(
            Tag::Div,
            vec!["px-3 py-1.5 flex items-center justify-between cursor-pointer text-[12px]".to_string()],
            vec![
                Attribute::property("data-palette-branch", *br),
                Attribute::property("style", colors.row_style(is_sel)),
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
                    vec![Attribute::property("style", format!("color: {};", colors.muted))],
                    vec![NodeBlueprint::text(if *br == current { "✓ Current" } else { "" })],
                ),
            ],
        ));
    }
    rows
}

fn render_goto_line_rows(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    colors: &PaletteColors<'_>,
) -> Vec<NodeBlueprint> {
    let h_go = handle.clone();
    let q_num = wb.palette.query.trim().parse::<usize>().ok();
    let label = match q_num {
        Some(n) if n > 0 => format!("Jump to line {n} in active editor"),
        _ => "Enter a 1-based line number and press Enter".to_string(),
    };
    vec![NodeBlueprint::element(
        Tag::Div,
        vec!["px-3 py-2 text-[12px] cursor-pointer".to_string()],
        vec![
            Attribute::property("style", format!("color: {};", colors.fg)),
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
    )]
}

fn render_symbol_rows(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    colors: &PaletteColors<'_>,
    q_lower: &str,
) -> Vec<NodeBlueprint> {
    let mut rows = Vec::new();
    if let (Some(h_ed), Some(path)) = (wb.active_code_handle(), wb.active_file_path()) {
        let lang_id = h_ed.language_id();
        let text = h_ed.text();
        let syms = wb.languages.provide_symbols(&lang_id, &text);
        for (idx, sym) in syms
            .into_iter()
            .filter(|s| q_lower.is_empty() || s.name.to_ascii_lowercase().contains(q_lower))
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
                    Attribute::property("style", colors.row_style(is_sel)),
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
                        vec![Attribute::property("style", format!("color: {};", colors.muted))],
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
            vec![Attribute::property("style", format!("color: {};", colors.muted))],
            vec![NodeBlueprint::text("No matching symbols found.")],
        ));
    }
    rows
}
