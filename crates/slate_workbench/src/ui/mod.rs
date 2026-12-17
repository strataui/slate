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

use crate::state::WorkbenchHandle;

/// Renders the entire Slate IDE workbench shell as a Strata [`NodeBlueprint`].
pub fn render_workbench(handle: &WorkbenchHandle) -> NodeBlueprint {
    // Subscribe to reactive workbench revision updates.
    let _rev = handle.version();

    handle.with(|wb| {
        let theme = wb.themes.active_theme();
        let bg = theme.color("editor.background", "#1f1f1f");
        let fg = theme.color("editor.foreground", "#cccccc");

        // 1. Custom 35px CSD Top Title Bar
        let title_bar = title_bar::render_title_bar(handle, wb, &theme);

        // 2. Center Area: Editor Groups + Bottom/Top/Left/Right Panel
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
            match wb.panel_position.as_str() {
                "top" => NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex-1 min-w-0 h-full min-h-0 flex flex-col overflow-hidden".to_string()],
                    Vec::new(),
                    vec![panel, editor_groups],
                ),
                "left" => NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex-1 min-w-0 h-full min-h-0 flex flex-row overflow-hidden".to_string()],
                    Vec::new(),
                    vec![panel, editor_groups],
                ),
                "right" => NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex-1 min-w-0 h-full min-h-0 flex flex-row overflow-hidden".to_string()],
                    Vec::new(),
                    vec![editor_groups, panel],
                ),
                _ => NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex-1 min-w-0 h-full min-h-0 flex flex-col overflow-hidden".to_string()],
                    Vec::new(),
                    vec![editor_groups, panel],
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
            }
            middle_children.push(center_area);
            if wb.secondary_sidebar_visible {
                middle_children.push(sidebar::render_secondary_sidebar(handle, wb, &theme));
            }
        } else {
            if wb.secondary_sidebar_visible {
                middle_children.push(sidebar::render_secondary_sidebar(handle, wb, &theme));
            }
            middle_children.push(center_area);
            if let Some(sb) = primary_sidebar_block {
                middle_children.push(sb);
            }
            if show_vertical_activity {
                middle_children.push(activity_bar::render_activity_bar(handle, wb, &theme));
            }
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

        let h_dismiss = handle.clone();
        NodeBlueprint::element(
            Tag::Div,
            vec!["w-full h-full flex flex-col overflow-hidden relative select-none cursor-default".to_string()],
            vec![
                Attribute::property("data-slate", "true"),
                Attribute::property("data-dismiss-backdrop", "true"),
                Attribute::property("data-studio-theme", theme.id.clone()),
                Attribute::property("style", format!("background-color: {bg}; color: {fg};")),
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
