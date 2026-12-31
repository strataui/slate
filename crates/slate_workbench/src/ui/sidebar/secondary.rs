//! Right Secondary Sidebar showing live Outline & Workspace Inspector plus docked panel tabs.

use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};

use crate::state::{LayoutDragItem, WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;
use crate::ui::bottom_panel::render_panel_tab_body;

use super::render_plugin_view_node;

/// Optional Right Secondary Sidebar showing live Outline & Workspace Inspector plus any
/// docked panel tabs (`PORTS`, `PROBLEMS`, `OUTPUT`, `DEBUG CONSOLE`, `TERMINAL`).
pub fn render_secondary_sidebar(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("sideBar.background", "#181818");
    let fg = theme.color("sideBar.foreground", "#cccccc");
    let border = theme.color("sideBar.border", "#2b2b2b");
    let muted = theme.color("mutedForeground", "#858585");
    let active_border = theme.color("panelTitle.activeBorder", "#0078d4");

    let active_docked = wb
        .active_secondary_panel_tab
        .filter(|t| wb.secondary_panel_tabs.contains(t));

    let body = if let Some(tab) = active_docked {
        render_panel_tab_body(handle, wb, theme, tab)
    } else {
        let outline = match wb.render_plugin_view("explorer.outline") {
            Some(node) => render_plugin_view_node(handle, wb, theme, &node),
            None => NodeBlueprint::element(
                Tag::Div,
                vec!["px-3 py-2 text-[12px]".to_string()],
                vec![Attribute::property("style", format!("color: {muted};"))],
                vec![NodeBlueprint::text(
                    "Secondary Side Bar — drag any Panel tab here (e.g. PORTS, TERMINAL) or inspect outline symbols.",
                )],
            ),
        };
        NodeBlueprint::element(
            Tag::Div,
            vec!["flex-1 min-h-0 overflow-y-auto py-1".to_string()],
            Vec::new(),
            vec![outline],
        )
    };

    let header = if wb.secondary_panel_tabs.is_empty() {
        NodeBlueprint::element(
            Tag::Div,
            vec!["h-[35px] px-3 flex items-center justify-between text-[11px] font-semibold tracking-wider border-b shrink-0".to_string()],
            vec![Attribute::property("style", format!("border-color: {border};"))],
            vec![NodeBlueprint::text("OUTLINE & INSPECTOR")],
        )
    } else {
        let h_outline = handle.clone();
        let outline_active = active_docked.is_none();
        let mut tab_strip = vec![NodeBlueprint::element(
            Tag::Button,
            vec!["h-full px-2 flex items-center text-[11px] font-semibold border-0 border-b-2 bg-transparent cursor-pointer whitespace-nowrap shrink-0".to_string()],
            vec![
                Attribute::property(
                    "style",
                    format!(
                        "color: {}; border-color: {};",
                        if outline_active { "#ffffff" } else { muted },
                        if outline_active { active_border } else { "transparent" }
                    ),
                ),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    h_outline.with_mut(|st| st.active_secondary_panel_tab = None);
                }),
            ],
            vec![NodeBlueprint::text("OUTLINE")],
        )];

        for &tab in &wb.secondary_panel_tabs {
            let is_act = active_docked == Some(tab);
            let h_sel = handle.clone();
            let h_drag = handle.clone();
            tab_strip.push(NodeBlueprint::element(
                Tag::Button,
                vec!["h-full px-2 flex items-center text-[11px] font-semibold border-0 border-b-2 bg-transparent cursor-pointer whitespace-nowrap shrink-0".to_string()],
                vec![
                    Attribute::property("data-secondary-panel-tab", tab.title()),
                    Attribute::property("title", "Drag back to Panel or switch view"),
                    Attribute::property(
                        "style",
                        format!(
                            "color: {}; border-color: {};",
                            if is_act { "#ffffff" } else { muted },
                            if is_act { active_border } else { "transparent" }
                        ),
                    ),
                    Attribute::event_listener(EventType::MouseDown, move |e: Event| {
                        if e.button == 0 {
                            e.stop_propagation();
                            let (cx, cy) = (e.client_x as f32, e.client_y as f32);
                            h_drag.with_mut(|st| {
                                st.begin_tab_drag(LayoutDragItem::PanelTab(tab), cx, cy);
                            });
                        }
                    }),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_sel.with_mut(|st| {
                            st.end_layout_interaction();
                            st.active_secondary_panel_tab = Some(tab);
                        });
                    }),
                ],
                vec![NodeBlueprint::text(tab.title())],
            ));
        }

        let mut header_children = vec![NodeBlueprint::element(
            Tag::Div,
            vec!["flex items-center gap-1 h-full overflow-x-auto min-w-0".to_string()],
            Vec::new(),
            tab_strip,
        )];
        if let Some(tab) = active_docked {
            let h_back = handle.clone();
            header_children.push(NodeBlueprint::element(
                Tag::Button,
                vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e] shrink-0".to_string()],
                vec![
                    Attribute::property("title", "Move Back to Bottom Panel"),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_back.with_mut(|st| st.dock_panel_tab_to_panel(tab));
                    }),
                ],
                vec![render_codicon(Codicon::ArrowDown, 12.0, Some(muted))],
            ));
        }
        NodeBlueprint::element(
            Tag::Div,
            vec!["h-[35px] px-2 flex items-center justify-between gap-1 border-b shrink-0".to_string()],
            vec![Attribute::property("style", format!("border-color: {border};"))],
            header_children,
        )
    };

    NodeBlueprint::element(
        Tag::Aside,
        vec!["h-full flex flex-col border-l overflow-hidden shrink-0".to_string()],
        vec![
            Attribute::property("data-studio-sidebar", "secondary"),
            Attribute::property(
                "style",
                format!(
                    "width: {:.0}px; background-color: {bg}; border-color: {border}; color: {fg};",
                    wb.secondary_sidebar_width
                ),
            ),
        ],
        vec![
            header,
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()],
                Vec::new(),
                vec![body],
            ),
        ],
    )
}
