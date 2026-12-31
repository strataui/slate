//! Profiles Editor panel (`New Profile | ▾`, active profile checkmark, Contents, Folders & Workspaces).

use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};

use crate::state::{FloatingModalKind, TabContent, WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;

/// Renders the Profiles Editor (`New Profile | ▾`, active profile checkmark, Contents, Folders & Workspaces).
pub fn render_profiles_panel(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
    tab_group_idx: Option<usize>,
    selected_profile: &str,
    new_profile_name: &str,
) -> NodeBlueprint {
    let fg = theme.color("editor.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");
    let border = theme.color("tab.border", "#2b2b2b");
    let input_bg = theme.color("input.background", "#313131");
    let input_border = theme.color("input.border", "#3c3c3c");
    let btn_bg = theme.color("button.background", "#0078d4");

    let h_in = handle.clone();
    let h_create = handle.clone();
    let draft = new_profile_name.to_string();

    let mut profile_rows = Vec::new();
    for p in &wb.profiles {
        let is_active = p == &wb.active_profile;
        let is_sel = p == selected_profile;
        let h_sel = handle.clone();
        let p_c = p.clone();
        profile_rows.push(NodeBlueprint::element(
            Tag::Button,
            vec!["w-full px-3 h-[30px] rounded-[4px] flex items-center justify-between text-left text-[12px] border-0 cursor-pointer".to_string()],
            vec![
                Attribute::property("data-profile-item", p.clone()),
                Attribute::property(
                    "style",
                    format!(
                        "background-color: {}; color: {};",
                        if is_sel { "#04395e" } else { "transparent" },
                        if is_sel { "#ffffff" } else { fg }
                    ),
                ),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    let name = p_c.clone();
                    h_sel.with_mut(|st| {
                        st.active_profile = name.clone();
                        if let Some(g_idx) = tab_group_idx {
                            if let Some(tab) = st.groups.get_mut(g_idx).and_then(|g| g.active_mut()) {
                                if let TabContent::Profiles { ref mut selected_profile, .. } = tab.content {
                                    *selected_profile = name;
                                }
                            }
                        } else if let Some(FloatingModalKind::Profiles { ref mut selected_profile, .. }) = st.floating_modal {
                            *selected_profile = name;
                        }
                    });
                }),
            ],
            vec![
                NodeBlueprint::text(p.clone()),
                NodeBlueprint::element(
                    Tag::Span,
                    vec!["text-[11px]".to_string()],
                    vec![Attribute::property("style", "color: #73c991;")],
                    vec![NodeBlueprint::text(if is_active { "✓ Active" } else { "" })],
                ),
            ],
        ));
    }

    let contents = [
        ("Settings", "settings.json"),
        ("Keyboard Shortcuts", "keybindings.json"),
        ("User Snippets", "snippets/*.json"),
        ("Tasks", "tasks.json"),
        ("Extensions", "31 language packs + installed .slx"),
        ("UI State", "Sidebar, Panel & Layout preferences"),
    ];
    let content_rows: Vec<NodeBlueprint> = contents
        .iter()
        .map(|&(name, desc)| {
            NodeBlueprint::element(
                Tag::Div,
                vec!["px-3 py-2 border-b flex items-center justify-between text-[12px]".to_string()],
                vec![Attribute::property("style", format!("border-color: {border};"))],
                vec![
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex items-center gap-2 whitespace-nowrap shrink-0".to_string()],
                        Vec::new(),
                        vec![
                            render_codicon(Codicon::PassFilled, 14.0, Some("#3794ff")),
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["whitespace-nowrap".to_string()],
                                Vec::new(),
                                vec![NodeBlueprint::text(name)],
                            ),
                        ],
                    ),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["text-[11px] font-mono whitespace-nowrap".to_string()],
                        vec![Attribute::property("style", format!("color: {muted};"))],
                        vec![NodeBlueprint::text(desc)],
                    ),
                ],
            )
        })
        .collect();

    NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 h-0 min-h-0 flex flex-row overflow-hidden".to_string()],
        vec![Attribute::property("data-profiles-editor", "true")],
        vec![
            // Left sidebar: New Profile + Profile List
            NodeBlueprint::element(
                Tag::Div,
                vec!["w-[250px] h-full border-r p-3 flex flex-col gap-2 shrink-0".to_string()],
                vec![Attribute::property("style", format!("border-color: {border};"))],
                vec![
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex items-center gap-1".to_string()],
                        Vec::new(),
                        vec![
                            NodeBlueprint::element(
                                Tag::Input,
                                vec!["flex-1 h-[28px] px-2 rounded border text-[12px] outline-none".to_string()],
                                vec![
                                    Attribute::property("type", "text"),
                                    Attribute::property("placeholder", "New profile name..."),
                                    Attribute::property("value", new_profile_name.to_string()),
                                    Attribute::property("style", format!("background-color: {input_bg}; border-color: {input_border}; color: {fg};")),
                                    Attribute::value_listener(EventType::Input, move |val: String| {
                                        h_in.with_mut(|st| {
                                            if let Some(FloatingModalKind::Profiles { ref mut new_profile_name, .. }) = st.floating_modal {
                                                *new_profile_name = val;
                                            }
                                        });
                                    }),
                                ],
                                Vec::new(),
                            ),
                            NodeBlueprint::element(
                                Tag::Button,
                                vec!["h-[28px] px-2.5 rounded text-[12px] font-medium border-0 cursor-pointer whitespace-nowrap shrink-0".to_string()],
                                vec![
                                    Attribute::property("data-profile-create", "true"),
                                    Attribute::property("style", format!("background-color: {btn_bg}; color: #ffffff;")),
                                    Attribute::event_listener(EventType::Click, move |e: Event| {
                                        e.stop_propagation();
                                        let name = if draft.trim().is_empty() {
                                            "Rust Systems".to_string()
                                        } else {
                                            draft.trim().to_string()
                                        };
                                        h_create.with_mut(|st| {
                                            if !st.profiles.iter().any(|p| p == &name) {
                                                st.profiles.push(name.clone());
                                            }
                                            st.active_profile = name.clone();
                                            if let Some(FloatingModalKind::Profiles {
                                                ref mut selected_profile,
                                                ref mut new_profile_name,
                                                ..
                                            }) = st.floating_modal
                                            {
                                                *selected_profile = name;
                                                new_profile_name.clear();
                                            }
                                        });
                                    }),
                                ],
                                vec![NodeBlueprint::text("New Profile ▾")],
                            ),
                        ],
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex flex-col gap-0.5 mt-1".to_string()],
                        Vec::new(),
                        profile_rows,
                    ),
                ],
            ),
            // Right Detail Panel: Contents + Folders & Workspaces
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex-1 h-full p-5 overflow-y-auto flex flex-col gap-4".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex items-center justify-between border-b pb-2".to_string()],
                        vec![Attribute::property("style", format!("border-color: {border};"))],
                        vec![
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["text-[18px] font-semibold".to_string()],
                                Vec::new(),
                                vec![NodeBlueprint::text(selected_profile.to_string())],
                            ),
                            NodeBlueprint::element(
                                Tag::Span,
                                vec!["text-[11px] px-2 py-0.5 rounded".to_string()],
                                vec![Attribute::property("style", "background-color: #04395e; color: #ffffff;")],
                                vec![NodeBlueprint::text(if selected_profile == wb.active_profile {
                                    "Active Profile"
                                } else {
                                    "Profile"
                                })],
                            ),
                        ],
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex flex-col border rounded overflow-hidden".to_string()],
                        vec![Attribute::property("style", format!("border-color: {border};"))],
                        vec![
                            NodeBlueprint::element(
                                Tag::Div,
                                vec!["px-3 py-1.5 text-[11px] font-semibold uppercase tracking-wider border-b".to_string()],
                                vec![Attribute::property("style", format!("border-color: {border}; color: {muted};"))],
                                vec![NodeBlueprint::text("Contents")],
                            ),
                            NodeBlueprint::element(
                                Tag::Div,
                                vec!["flex flex-col".to_string()],
                                Vec::new(),
                                content_rows,
                            ),
                        ],
                    ),
                    NodeBlueprint::element(
                        Tag::Div,
                        vec!["flex flex-col border rounded overflow-hidden".to_string()],
                        vec![Attribute::property("style", format!("border-color: {border};"))],
                        vec![
                            NodeBlueprint::element(
                                Tag::Div,
                                vec!["px-3 py-1.5 text-[11px] font-semibold uppercase tracking-wider border-b".to_string()],
                                vec![Attribute::property("style", format!("border-color: {border}; color: {muted};"))],
                                vec![NodeBlueprint::text("Folders & Workspaces")],
                            ),
                            NodeBlueprint::element(
                                Tag::Div,
                                vec!["px-3 py-2 text-[12px] font-mono".to_string()],
                                vec![Attribute::property("style", format!("color: {fg};"))],
                                vec![NodeBlueprint::text(wb.workspace_fs.root_path().to_string())],
                            ),
                        ],
                    ),
                ],
            ),
        ],
    )
}
