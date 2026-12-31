//! Multi-Group Split Editor Area, Tab Bar, Breadcrumbs, Raw Slate `<CodeEditorWidget>`,
//! Diff Viewer, Interactive Settings UI, Interactive Keyboard Shortcuts UI, Extension Details,
//! and Welcome Page.

mod diff_viewer;
mod extension_detail;
mod group;
mod welcome;

use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};

use crate::state::{EditorSplitMode, ResizeSash, WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;

use self::group::render_single_group;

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
