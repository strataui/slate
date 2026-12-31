//! Resizable Primary & Secondary Sidebars with Collapsible Accordion Views and
//! Generic Declarative `PluginViewNode` Renderer.

mod plugin_view;
mod secondary;

pub use self::plugin_view::render_plugin_view_node;
pub use self::secondary::render_secondary_sidebar;

use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};
use slate_plugin_api::PluginViewNode;

use crate::state::{WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;

fn count_extension_cards(node: &PluginViewNode) -> usize {
    match node {
        PluginViewNode::ExtensionCard { .. } => 1,
        PluginViewNode::Column { children, .. } | PluginViewNode::Row { children, .. } => {
            children.iter().map(count_extension_cards).sum()
        }
        _ => 0,
    }
}

pub fn render_primary_sidebar(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("sideBar.background", "#181818");
    let fg = theme.color("sideBar.foreground", "#cccccc");
    let border = theme.color("sideBar.border", "#2b2b2b");
    let header_bg = theme.color("sideBarSectionHeader.background", "#181818");
    let muted = theme.color("mutedForeground", "#858585");

    let active_container = wb
        .activity_containers
        .iter()
        .find(|c| c.id == wb.active_activity_id);
    let container_title = active_container
        .map(|c| c.title.to_ascii_uppercase())
        .unwrap_or_else(|| wb.active_activity_id.to_ascii_uppercase());

    let is_extensions = wb.active_activity_id == "extensions";
    let ext_search_results = if is_extensions {
        wb.render_plugin_view("extensions.search_results")
    } else {
        None
    };
    let ext_header = if is_extensions {
        wb.render_plugin_view("extensions.header")
    } else {
        None
    };
    let container_title = if is_extensions && ext_search_results.is_some() {
        "EXTENSIONS: MARKETPLACE".to_string()
    } else {
        container_title
    };

    // Header bar (`EXPLORER`, `SOURCE CONTROL`, etc.)
    let mut header_kids = vec![NodeBlueprint::text(container_title)];
    if is_extensions {
        let mut acts = Vec::new();
        for (icon, cmd, tip) in [
            (Codicon::Refresh, "marketplace.refresh", "Refresh"),
            (Codicon::Ellipsis, "marketplace.toggleFilters", "Views and More Actions..."),
        ] {
            let h_act = handle.clone();
            acts.push(NodeBlueprint::element(
                Tag::Button,
                vec!["w-[22px] h-[22px] rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#3c3c3c] shrink-0".to_string()],
                vec![
                    Attribute::property("title", tip),
                    Attribute::property("data-tree-action", cmd),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_act.exec(cmd, serde_json::Value::Null);
                    }),
                ],
                vec![render_codicon(icon, 14.0, Some(fg))],
            ));
        }
        header_kids.push(NodeBlueprint::element(
            Tag::Div,
            vec!["flex items-center shrink-0".to_string()],
            Vec::new(),
            acts,
        ));
    }
    let header = NodeBlueprint::element(
        Tag::Div,
        vec![
            "h-[35px] px-4 flex items-center justify-between text-[11px] font-semibold tracking-wider select-none shrink-0"
                .to_string(),
        ],
        vec![
            Attribute::property("data-sidebar-header", wb.active_activity_id.clone()),
            Attribute::property("style", format!("color: {fg};")),
        ],
        header_kids,
    );

    // Collapsible accordion views registered to this container
    let matching_views: Vec<_> = wb
        .views
        .iter()
        .filter(|v| v.container_id == wb.active_activity_id)
        .filter(|v| {
            v.when
                .as_deref()
                .map(|w| wb.context_keys.evaluate(w))
                .unwrap_or(true)
        })
        .collect();

    let mut sections = Vec::new();
    if let (true, Some(results_tree)) = (is_extensions, ext_search_results.as_ref()) {
        sections.push(NodeBlueprint::element(
            Tag::Div,
            vec!["flex-1 h-0 min-h-0 overflow-y-auto".to_string()],
            vec![Attribute::property(
                "data-sidebar-view-body",
                "extensions.search_results",
            )],
            vec![render_plugin_view_node(handle, wb, theme, results_tree)],
        ));
    }
    let matching_views: Vec<_> = if is_extensions && ext_search_results.is_some() {
        Vec::new()
    } else {
        matching_views
    };
    for (idx, view_desc) in matching_views.iter().enumerate() {
        let is_collapsed = wb.collapsed_views.contains(&view_desc.id);
        let rendered_tree = if is_extensions && !is_collapsed {
            wb.render_plugin_view(&view_desc.id)
        } else {
            None
        };
        let card_count = if is_extensions {
            if is_collapsed {
                wb.render_plugin_view(&view_desc.id).as_ref().map(count_extension_cards).unwrap_or(0)
            } else {
                rendered_tree.as_ref().map(count_extension_cards).unwrap_or(0)
            }
        } else {
            0
        };
        let view_id = view_desc.id.clone();
        let h_toggle = handle.clone();

        // Per-section action icons (Explorer: new file/folder, refresh, collapse all).
        let mut header_kids = vec![
            render_codicon(
                if is_collapsed { Codicon::ChevronRight } else { Codicon::ChevronDown },
                14.0,
                Some(fg),
            ),
            NodeBlueprint::element(
                Tag::Span,
                vec!["truncate uppercase".to_string()],
                Vec::new(),
                vec![NodeBlueprint::text(view_desc.title.clone())],
            ),
        ];
        if view_desc.id == "explorer.files" && !is_collapsed {
            let mut acts = Vec::new();
            for (icon, cmd, tip) in [
                (Codicon::NewFile, "explorer.startNewFile", "New File..."),
                (Codicon::NewFolder, "explorer.startNewFolder", "New Folder..."),
                (Codicon::Refresh, "explorer.refresh", "Refresh Explorer"),
                (Codicon::CollapseAll, "explorer.collapseAll", "Collapse Folders in Explorer"),
            ] {
                let h_act = handle.clone();
                acts.push(NodeBlueprint::element(
                    Tag::Button,
                    vec!["w-[22px] h-[22px] rounded flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#3c3c3c] shrink-0".to_string()],
                    vec![
                        Attribute::property("title", tip),
                        Attribute::property("data-tree-action", cmd),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            h_act.exec(cmd, serde_json::Value::Null);
                        }),
                    ],
                    vec![render_codicon(icon, 14.0, Some(fg))],
                ));
            }
            header_kids.push(NodeBlueprint::element(
                Tag::Div,
                vec!["ml-auto flex items-center shrink-0".to_string()],
                Vec::new(),
                acts,
            ));
        }

        if is_extensions {
            header_kids.push(NodeBlueprint::element(
                Tag::Span,
                vec!["ml-auto min-w-[18px] h-[18px] px-1.5 rounded-full text-[10px] font-semibold flex items-center justify-center shrink-0".to_string()],
                vec![
                    Attribute::property("data-section-badge", card_count.to_string()),
                    Attribute::property("style", "background-color: #0078d4; color: #ffffff;"),
                ],
                vec![NodeBlueprint::text(card_count.to_string())],
            ));
        }

        let section_header = NodeBlueprint::element(
            Tag::Div,
            vec![
                "w-full h-[22px] px-2 flex items-center gap-1 text-[11px] font-bold tracking-wide border-t border-b-0 border-l-0 border-r-0 cursor-pointer select-none shrink-0 text-left"
                    .to_string(),
            ],
            vec![
                Attribute::property("data-sidebar-section", view_desc.id.clone()),
                Attribute::property("data-collapsed", if is_collapsed { "true" } else { "false" }),
                Attribute::property(
                    "style",
                    format!(
                        "background-color: {header_bg}; color: {fg}; border-color: {border};"
                    ),
                ),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    let vid = view_id.clone();
                    h_toggle.with_mut(|state| {
                        if !state.collapsed_views.remove(&vid) {
                            state.collapsed_views.insert(vid);
                        }
                    });
                }),
            ],
            header_kids,
        );

        let is_primary_flex = if is_extensions {
            !is_collapsed && !(view_desc.id == "extensions.installed" && card_count == 0)
        } else {
            idx == 0 && !is_collapsed
        };
        let mut section_kids = vec![section_header];

        if !is_collapsed {
            let body_node = match rendered_tree.or_else(|| wb.render_plugin_view(&view_desc.id)) {
                Some(tree) => render_plugin_view_node(handle, wb, theme, &tree),
                None => NodeBlueprint::element(
                    Tag::Div,
                    vec!["px-3 py-2 text-[12px]".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text("No items to display.")],
                ),
            };
            section_kids.push(NodeBlueprint::element(
                Tag::Div,
                vec![if is_primary_flex {
                    "flex-1 h-0 min-h-0 overflow-y-auto py-1".to_string()
                } else {
                    "max-h-[180px] overflow-y-auto py-1 shrink-0".to_string()
                }],
                vec![Attribute::property("data-sidebar-view-body", view_desc.id.clone())],
                vec![body_node],
            ));
        }

        sections.push(NodeBlueprint::element(
            Tag::Div,
            vec![if is_primary_flex {
                "flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()
            } else {
                "flex flex-col shrink-0 overflow-hidden".to_string()
            }],
            Vec::new(),
            section_kids,
        ));
    }

    if sections.is_empty() {
        sections.push(NodeBlueprint::element(
            Tag::Div,
            vec!["px-4 py-3 text-[12px]".to_string()],
            vec![Attribute::property("style", format!("color: {muted};"))],
            vec![NodeBlueprint::text(
                "No views registered for this activity container.",
            )],
        ));
    }

    let ext_header_node = match ext_header {
        Some(tree) => NodeBlueprint::element(
            Tag::Div,
            vec!["px-3 pb-2 shrink-0".to_string()],
            vec![Attribute::property("data-extensions-search-bar", "true")],
            vec![render_plugin_view_node(handle, wb, theme, &tree)],
        ),
        None => NodeBlueprint::element(Tag::Div, vec!["hidden".to_string()], Vec::new(), Vec::new()),
    };

    NodeBlueprint::element(
        Tag::Aside,
        vec!["h-full flex flex-col border-r overflow-hidden shrink-0".to_string()],
        vec![
            Attribute::property("data-studio-sidebar", "primary"),
            Attribute::property(
                "style",
                format!(
                    "width: {:.0}px; background-color: {bg}; border-color: {border}; color: {fg};",
                    wb.primary_sidebar_width
                ),
            ),
        ],
        vec![
            header,
            ext_header_node,
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-0 min-h-0 flex flex-col overflow-hidden".to_string()],
                Vec::new(),
                sections,
            ),
        ],
    )
}
