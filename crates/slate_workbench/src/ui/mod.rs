//! Top-level Workbench Shell Composition (`render_workbench`).

pub mod activity_bar;
pub mod bottom_panel;
pub mod editor_area;
pub mod menu_popup;
pub mod overlays;
pub mod preferences_ui;
pub mod sidebar;
pub mod status_bar;
pub mod title_bar;

use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag, View};

use crate::state::{BottomPanelTab, LayoutDragItem, ResizeSash, WorkbenchHandle};

fn render_sash(handle: &WorkbenchHandle, sash: ResizeSash, horizontal: bool, border: &str) -> NodeBlueprint {
    let h = handle.clone();
    let cls = if horizontal {
        "w-full h-[4px] shrink-0 cursor-row-resize hover:bg-[#0078d4] transition-colors"
    } else {
        "h-full w-[4px] shrink-0 cursor-col-resize hover:bg-[#0078d4] transition-colors"
    };
    let tag = match sash {
        ResizeSash::PrimarySidebar => "primary-sidebar",
        ResizeSash::SecondarySidebar => "secondary-sidebar",
        ResizeSash::BottomPanel => "bottom-panel",
        ResizeSash::EditorGroupSplit(_) => "editor-split",
    };
    NodeBlueprint::element(
        Tag::Div,
        vec![cls.to_string()],
        vec![
            Attribute::property("data-sash", tag),
            Attribute::property("style", format!("background-color: {border};")),
            Attribute::event_listener(EventType::MouseDown, move |e: Event| {
                if e.button == 0 {
                    e.stop_propagation();
                    e.prevent_default();
                    let (cx, cy) = (e.client_x as f32, e.client_y as f32);
                    h.with_mut(|st| st.start_sash_drag(sash, cx, cy));
                }
            }),
        ],
        Vec::new(),
    )
}

fn render_panel_drop_overlay(
    handle: &WorkbenchHandle,
    dragged: BottomPanelTab,
    is_secondary_origin: bool,
) -> NodeBlueprint {
    let zone = |label: &str, attr: &str, on_drop: Box<dyn Fn()>| {
        NodeBlueprint::element(
            Tag::Div,
            vec!["flex-1 h-[40px] rounded border border-dashed flex items-center justify-center text-[11px] font-semibold cursor-pointer hover:bg-[#0078d4]/35".to_string()],
            vec![
                Attribute::property("data-drop-zone", attr),
                Attribute::property(
                    "style",
                    "background-color: rgba(0, 120, 212, 0.22); border-color: #0078d4; color: #ffffff;",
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
    if is_secondary_origin {
        let h = handle.clone();
        zones.push(zone(
            &format!("Dock {} to Panel", dragged.title()),
            "dock-to-panel",
            Box::new(move || {
                h.with_mut(|st| {
                    st.dock_panel_tab_to_panel(dragged);
                    st.end_layout_interaction();
                });
            }),
        ));
    } else {
        let h = handle.clone();
        zones.push(zone(
            &format!("Dock {} to Secondary Sidebar", dragged.title()),
            "dock-to-secondary",
            Box::new(move || {
                h.with_mut(|st| {
                    st.dock_panel_tab_to_secondary(dragged);
                    st.end_layout_interaction();
                });
            }),
        ));
    }
    for (label, pos, attr) in [
        ("Panel Left", "left", "panel-left"),
        ("Panel Bottom", "bottom", "panel-bottom"),
        ("Panel Top", "top", "panel-top"),
        ("Panel Right", "right", "panel-right"),
    ] {
        let h = handle.clone();
        zones.push(zone(
            label,
            attr,
            Box::new(move || {
                h.with_mut(|st| {
                    st.panel_position = pos.to_string();
                    st.bottom_panel_visible = true;
                    if st.secondary_panel_tabs.contains(&dragged) {
                        st.dock_panel_tab_to_panel(dragged);
                    } else {
                        st.active_panel_tab = dragged;
                    }
                    st.end_layout_interaction();
                });
            }),
        ));
    }
    NodeBlueprint::element(
        Tag::Div,
        vec!["absolute top-3 left-1/2 -translate-x-1/2 w-[620px] max-w-[92%] z-50 flex items-center gap-2 p-2.5 rounded-md border shadow-2xl".to_string()],
        vec![
            Attribute::property("data-layout-drop-overlay", "true"),
            Attribute::property("style", "background-color: rgba(24, 24, 24, 0.94); border-color: #3c3c3c;"),
        ],
        zones,
    )
}

/// Renders the entire Slate IDE workbench shell as a Strata [`NodeBlueprint`].
pub fn render_workbench(handle: &WorkbenchHandle) -> NodeBlueprint {
    // Subscribe to reactive workbench revision updates.
    let _rev = handle.version();

    handle.with(|wb| {
        let theme = wb.themes.active_theme();
        let bg = theme.color("editor.background", "#1f1f1f");
        let fg = theme.color("editor.foreground", "#cccccc");
        let sash_border = theme.color("panel.border", "#2b2b2b");

        // 1. Custom 35px CSD Top Title Bar
        let title_bar = title_bar::render_title_bar(handle, wb, &theme);

        // 2. Center Area: Editor Groups + Bottom/Top/Left/Right Panel (with draggable ResizeSash)
        let editor_groups = if wb.centered_layout {
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-0 min-h-0 w-full flex justify-center overflow-hidden".to_string()],
                Vec::new(),
                vec![NodeBlueprint::element(
                    Tag::Div,
                    vec!["w-[860px] max-w-full h-full flex flex-col overflow-hidden".to_string()],
                    Vec::new(),
                    vec![editor_area::render_editor_groups(handle, wb, &theme)],
                )],
            )
        } else {
            editor_area::render_editor_groups(handle, wb, &theme)
        };

        let center_area = if wb.bottom_panel_visible {
            let panel = bottom_panel::render_bottom_panel(handle, wb, &theme);
            let is_side = wb.panel_position == "left" || wb.panel_position == "right";
            let panel_sash = render_sash(handle, ResizeSash::BottomPanel, !is_side, sash_border);
            match wb.panel_position.as_str() {
                "top" => NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex-1 min-w-0 h-full min-h-0 flex flex-col overflow-hidden".to_string()],
                    Vec::new(),
                    vec![panel, panel_sash, editor_groups],
                ),
                "left" => NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex-1 min-w-0 h-full min-h-0 flex flex-row overflow-hidden".to_string()],
                    Vec::new(),
                    vec![panel, panel_sash, editor_groups],
                ),
                "right" => NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex-1 min-w-0 h-full min-h-0 flex flex-row overflow-hidden".to_string()],
                    Vec::new(),
                    vec![editor_groups, panel_sash, panel],
                ),
                _ => NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex-1 min-w-0 h-full min-h-0 flex flex-col overflow-hidden".to_string()],
                    Vec::new(),
                    vec![editor_groups, panel_sash, panel],
                ),
            }
        } else {
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 min-w-0 h-full min-h-0 flex flex-col overflow-hidden".to_string()],
                Vec::new(),
                vec![editor_groups],
            )
        };

        // 3. Primary Sidebar (optionally with Top/Bottom Activity Bar inside)
        let primary_sidebar_block = if wb.primary_sidebar_visible {
            let sb = sidebar::render_primary_sidebar(handle, wb, &theme);
            match wb.activity_bar_position.as_str() {
                "top" => Some(NodeBlueprint::element(
                    Tag::Div,
                    vec!["h-full flex flex-col shrink-0 overflow-hidden".to_string()],
                    Vec::new(),
                    vec![activity_bar::render_activity_bar(handle, wb, &theme), sb],
                )),
                "bottom" => Some(NodeBlueprint::element(
                    Tag::Div,
                    vec!["h-full flex flex-col shrink-0 overflow-hidden".to_string()],
                    Vec::new(),
                    vec![sb, activity_bar::render_activity_bar(handle, wb, &theme)],
                )),
                _ => Some(sb),
            }
        } else {
            None
        };

        let mut middle_children = Vec::new();
        let show_vertical_activity = wb.activity_bar_position == "default";

        if !wb.primary_sidebar_right {
            if show_vertical_activity {
                middle_children.push(activity_bar::render_activity_bar(handle, wb, &theme));
            }
            if let Some(sb) = primary_sidebar_block {
                middle_children.push(sb);
                middle_children.push(render_sash(handle, ResizeSash::PrimarySidebar, false, sash_border));
            }
            middle_children.push(center_area);
            if wb.secondary_sidebar_visible {
                middle_children.push(render_sash(handle, ResizeSash::SecondarySidebar, false, sash_border));
                middle_children.push(sidebar::render_secondary_sidebar(handle, wb, &theme));
            }
        } else {
            if wb.secondary_sidebar_visible {
                middle_children.push(sidebar::render_secondary_sidebar(handle, wb, &theme));
                middle_children.push(render_sash(handle, ResizeSash::SecondarySidebar, false, sash_border));
            }
            middle_children.push(center_area);
            if let Some(sb) = primary_sidebar_block {
                middle_children.push(render_sash(handle, ResizeSash::PrimarySidebar, false, sash_border));
                middle_children.push(sb);
            }
            if show_vertical_activity {
                middle_children.push(activity_bar::render_activity_bar(handle, wb, &theme));
            }
        }

        if let Some(LayoutDragItem::PanelTab(tab)) = wb.active_drag {
            let from_sec = wb.secondary_panel_tabs.contains(&tab);
            middle_children.push(render_panel_drop_overlay(handle, tab, from_sec));
        }

        let main_row = NodeBlueprint::element(
            Tag::Div,
            vec!["flex-1 h-0 min-h-0 w-full flex flex-row overflow-hidden relative".to_string()],
            Vec::new(),
            middle_children,
        );

        // 4. Bottom 22px Status Bar + Floating Overlays
        let mut root_children = vec![title_bar, main_row];
        if wb.status_bar_visible {
            root_children.push(status_bar::render_status_bar(handle, wb, &theme));
        }
        root_children.extend(overlays::render_overlays(handle, wb, &theme));

        let interaction_active = wb.active_sash.is_some()
            || wb.pending_drag.is_some()
            || wb.active_drag.is_some();
        let h_dismiss = handle.clone();
        let h_move = handle.clone();
        let h_up = handle.clone();
        NodeBlueprint::element(
            Tag::Div,
            vec!["w-full h-full flex flex-col overflow-hidden relative select-none cursor-default".to_string()],
            vec![
                Attribute::property("data-slate", "true"),
                Attribute::property("data-dismiss-backdrop", "true"),
                Attribute::property("data-studio-theme", theme.id.clone()),
                Attribute::property("style", format!("background-color: {bg}; color: {fg};")),
                Attribute::event_listener(EventType::MouseMove, move |e: Event| {
                    if !interaction_active {
                        return;
                    }
                    let (cx, cy) = (e.client_x as f32, e.client_y as f32);
                    h_move.with_mut(|st| {
                        let _ = st.promote_pending_drag(cx, cy);
                        let _ = st.apply_sash_drag(cx, cy);
                    });
                }),
                Attribute::event_listener(EventType::MouseUp, move |_e: Event| {
                    if !interaction_active {
                        return;
                    }
                    h_up.with_mut(|st| {
                        let _ = st.end_layout_interaction();
                    });
                }),
                Attribute::event_listener(EventType::Click, move |_e: Event| {
                    h_dismiss.with_mut(|state| {
                        state.dismiss_menus();
                    });
                }),
            ],
            root_children,
        )
    })
}

/// Renders the complete workbench wrapped in a Strata [`View`].
pub fn render_workbench_view(handle: &WorkbenchHandle) -> View {
    View::new(render_workbench(handle))
}
