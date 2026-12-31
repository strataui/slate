//! Command Palette overlay shell, input controls, and Enter-key dispatch.

use serde_json::Value;
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};

use crate::state::{PaletteMode, WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;

use super::palette_rows::{render_palette_rows, PaletteColors};

fn palette_mode_meta(mode: PaletteMode) -> (&'static str, &'static str) {
    match mode {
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
    }
}

fn handle_palette_enter(state: &mut WorkbenchState) {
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
}

pub(super) fn render_command_palette(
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

    let (prefix_label, placeholder) = palette_mode_meta(wb.palette.mode);
    let q_lower = wb.palette.query.trim().to_ascii_lowercase();
    let colors = PaletteColors {
        fg,
        muted,
        input_bg,
        sel_bg,
    };
    let rows = render_palette_rows(handle, wb, &colors, &q_lower);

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
                                            h_key.with_mut(handle_palette_enter);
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
