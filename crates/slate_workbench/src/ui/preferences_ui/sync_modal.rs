//! Settings Sync (`Backup and Sync Settings`) modal.

use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};
use slate_plugin_api::NotificationLevel;

use crate::state::WorkbenchHandle;
use crate::themes::WorkbenchTheme;

/// Renders the `Backup and Sync Settings` checklist modal.
pub fn render_settings_sync_modal(
    handle: &WorkbenchHandle,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("menu.background", "#1f1f1f");
    let border = theme.color("menu.border", "#454545");
    let fg = theme.color("menu.foreground", "#cccccc");
    let muted = theme.color("mutedForeground", "#9d9d9d");
    let btn_bg = theme.color("button.background", "#0078d4");

    let h_bg = handle.clone();
    let h_enable = handle.clone();
    let h_cancel = handle.clone();

    let items = [
        "Settings",
        "Keyboard Shortcuts",
        "User Snippets",
        "User Tasks",
        "Extensions",
        "UI State",
    ];
    let rows: Vec<NodeBlueprint> = items
        .iter()
        .map(|&name| {
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center gap-2 py-1 text-[12px]".to_string()],
                Vec::new(),
                vec![
                    render_codicon(Codicon::PassFilled, 14.0, Some("#3794ff")),
                    NodeBlueprint::text(name),
                ],
            )
        })
        .collect();

    NodeBlueprint::element(
        Tag::Div,
        vec!["absolute inset-0 flex items-center justify-center z-50".to_string()],
        vec![
            Attribute::property("style", "background-color: rgba(0, 0, 0, 0.45);"),
            Attribute::event_listener(EventType::Click, move |_e: Event| {
                h_bg.with_mut(|st| st.settings_sync_open = false);
            }),
        ],
        vec![NodeBlueprint::element(
            Tag::Div,
            vec!["w-[420px] rounded-[8px] border shadow-2xl p-5 flex flex-col gap-3".to_string()],
            vec![
                Attribute::property("data-settings-sync-modal", "true"),
                Attribute::property(
                    "style",
                    format!("background-color: {bg}; border-color: {border}; color: {fg};"),
                ),
                Attribute::event_listener(EventType::Click, move |e: Event| e.stop_propagation()),
            ],
            vec![
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex items-center gap-2 text-[14px] font-semibold".to_string()],
                    Vec::new(),
                    vec![
                        render_codicon(Codicon::CloudSync, 16.0, Some("#3794ff")),
                        NodeBlueprint::text("Backup and Sync Settings"),
                    ],
                ),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["text-[12px]".to_string()],
                    vec![Attribute::property("style", format!("color: {muted};"))],
                    vec![NodeBlueprint::text(
                        "Choose the configuration items to include in local/profile settings backup:",
                    )],
                ),
                NodeBlueprint::element(Tag::Div, vec!["flex flex-col pl-1".to_string()], Vec::new(), rows),
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex items-center justify-end gap-2 pt-2".to_string()],
                    Vec::new(),
                    vec![
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["px-3 h-[28px] rounded border text-[12px] bg-transparent cursor-pointer".to_string()],
                            vec![
                                Attribute::property("style", format!("border-color: {border}; color: {fg};")),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    h_cancel.with_mut(|st| st.settings_sync_open = false);
                                }),
                            ],
                            vec![NodeBlueprint::text("Cancel")],
                        ),
                        NodeBlueprint::element(
                            Tag::Button,
                            vec!["px-3 h-[28px] rounded border-0 text-[12px] font-semibold cursor-pointer".to_string()],
                            vec![
                                Attribute::property("style", format!("background-color: {btn_bg}; color: #ffffff;")),
                                Attribute::event_listener(EventType::Click, move |e: Event| {
                                    e.stop_propagation();
                                    h_enable.with_mut(|st| {
                                        st.settings_sync_open = false;
                                        st.notify(
                                            NotificationLevel::Info,
                                            "Settings Backup & Sync enabled for active profile",
                                            None,
                                            "sync",
                                        );
                                    });
                                }),
                            ],
                            vec![NodeBlueprint::text("Turn On")],
                        ),
                    ],
                ),
            ],
        )],
    )
}
