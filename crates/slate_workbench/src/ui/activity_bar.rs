//! Left 48px VS Code Activity Bar (plus Top/Bottom/Hidden position modes) with Plugin Containers,
//! Active Indicator Bar, Dynamic Badges, Accounts/Profiles, and Manage Gear Cascading Menu (`Themes ▶`).

use serde_json::Value;
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};

use crate::menus::MenuRegistry;
use crate::state::{WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;
use crate::ui::menu_popup::render_menu_popup;

pub fn render_activity_bar(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("activityBar.background", "#181818");
    let active_fg = theme.color("activityBar.foreground", "#ffffff");
    let inactive_fg = theme.color("activityBar.inactiveForeground", "#868686");
    let active_border = theme.color("activityBar.activeBorder", "#0078d4");
    let border = theme.color("activityBar.border", "#2b2b2b");
    let badge_bg = theme.color("activityBarBadge.background", "#0078d4");
    let badge_fg = theme.color("activityBarBadge.foreground", "#ffffff");

    let is_horizontal = matches!(wb.activity_bar_position.as_str(), "top" | "bottom");

    let mut top_buttons = Vec::new();
    for container in &wb.activity_containers {
        let is_active = wb.primary_sidebar_visible && wb.active_activity_id == container.id;
        let icon = Codicon::from_name(&container.icon).unwrap_or(Codicon::Extensions);
        let cid = container.id.clone();
        let h_click = handle.clone();
        let badge = wb.container_badge(&container.id);

        let mut btn_children = Vec::new();
        if is_active {
            let indicator_cls = if is_horizontal {
                "absolute left-1.5 right-1.5 bottom-0 h-[2px] rounded-t"
            } else {
                "absolute left-0 top-1.5 bottom-1.5 w-[2px] rounded-r"
            };
            btn_children.push(NodeBlueprint::element(
                Tag::Span,
                vec![indicator_cls.to_string()],
                vec![Attribute::property(
                    "style",
                    format!("background-color: {active_border};"),
                )],
                Vec::new(),
            ));
        }

        btn_children.push(render_codicon(
            icon,
            if is_horizontal { 17.0 } else { 22.0 },
            Some(if is_active { active_fg } else { inactive_fg }),
        ));

        if let Some(badge_txt) = badge {
            btn_children.push(NodeBlueprint::element(
                Tag::Span,
                vec![
                    "absolute right-1.5 bottom-1.5 min-w-[16px] h-[16px] px-1 rounded-full text-[10px] font-bold flex items-center justify-center leading-none"
                        .to_string(),
                ],
                vec![
                    Attribute::property("data-activity-badge", container.id.clone()),
                    Attribute::property(
                        "style",
                        format!("background-color: {badge_bg}; color: {badge_fg};"),
                    ),
                ],
                vec![NodeBlueprint::text(badge_txt)],
            ));
        }

        let btn_size = if is_horizontal {
            "relative w-[36px] h-[32px] flex items-center justify-center border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer shrink-0"
        } else {
            "relative w-[48px] h-[48px] flex items-center justify-center border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer shrink-0"
        };

        top_buttons.push(NodeBlueprint::element(
            Tag::Button,
            vec![btn_size.to_string()],
            vec![
                Attribute::property("data-activity-item", container.id.clone()),
                Attribute::property("data-active", if is_active { "true" } else { "false" }),
                Attribute::property("title", container.title.clone()),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    let id = cid.clone();
                    h_click.with_mut(|state| state.toggle_activity_container(&id));
                }),
            ],
            btn_children,
        ));
    }

    // Bottom Actions: Accounts (Profiles) + Manage Gear Cascading Menu (`Themes ▶`)
    let h_gear = handle.clone();
    let mut gear_wrapper_kids = vec![NodeBlueprint::element(
        Tag::Button,
        vec![if is_horizontal {
            "w-[36px] h-[32px] flex items-center justify-center border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer shrink-0".to_string()
        } else {
            "w-[48px] h-[44px] flex items-center justify-center border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer shrink-0".to_string()
        }],
        vec![
            Attribute::property("data-activity-gear", "true"),
            Attribute::property("title", "Manage (Settings, Shortcuts, Profiles, Themes)"),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
                h_gear.with_mut(|state| {
                    let next = !state.gear_menu_open;
                    state.dismiss_menus();
                    state.gear_menu_open = next;
                });
            }),
        ],
        vec![render_codicon(
            Codicon::SettingsGear,
            if is_horizontal { 17.0 } else { 21.0 },
            Some(if wb.gear_menu_open { active_fg } else { inactive_fg }),
        )],
    )];

    if wb.gear_menu_open {
        let eval_ctx = wb.menu_eval_context();
        let entries = MenuRegistry::build_gear_menu(&eval_ctx, &wb.keybindings);
        let popup_pos = if is_horizontal {
            "left: 0px; top: 34px;"
        } else {
            "left: 48px; bottom: 6px;"
        };
        gear_wrapper_kids.push(render_menu_popup(
            handle,
            wb,
            theme,
            &entries,
            0,
            "gear-menu",
            popup_pos,
            !is_horizontal,
        ));
    }

    let h_acc = handle.clone();
    let bottom_group = NodeBlueprint::element(
        Tag::Div,
        vec![if is_horizontal {
            "flex flex-row items-center gap-0.5 shrink-0".to_string()
        } else {
            "flex flex-col items-center pb-1 shrink-0".to_string()
        }],
        Vec::new(),
        vec![
            NodeBlueprint::element(
                Tag::Button,
                vec![if is_horizontal {
                    "w-[36px] h-[32px] flex items-center justify-center border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer shrink-0".to_string()
                } else {
                    "w-[48px] h-[44px] flex items-center justify-center border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer shrink-0".to_string()
                }],
                vec![
                    Attribute::property("data-activity-accounts", "true"),
                    Attribute::property("title", "Accounts & Profiles"),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_acc.exec("workbench.action.openProfiles", Value::Null);
                    }),
                ],
                vec![render_codicon(
                    Codicon::Account,
                    if is_horizontal { 17.0 } else { 21.0 },
                    Some(inactive_fg),
                )],
            ),
            NodeBlueprint::element(
                Tag::Div,
                vec!["relative".to_string()],
                Vec::new(),
                gear_wrapper_kids,
            ),
        ],
    );

    if is_horizontal {
        NodeBlueprint::element(
            Tag::Div,
            vec!["w-full h-[34px] px-1 flex flex-row items-center justify-between border-b select-none shrink-0 z-30".to_string()],
            vec![
                Attribute::property("data-studio-activity-bar", "horizontal"),
                Attribute::property(
                    "style",
                    format!("background-color: {bg}; border-color: {border};"),
                ),
            ],
            vec![
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex flex-row items-center gap-0.5".to_string()],
                    Vec::new(),
                    top_buttons,
                ),
                bottom_group,
            ],
        )
    } else {
        NodeBlueprint::element(
            Tag::Aside,
            vec![
                "w-[48px] h-full flex flex-col justify-between border-r select-none shrink-0 z-30"
                    .to_string(),
            ],
            vec![
                Attribute::property("data-studio-activity-bar", "true"),
                Attribute::property(
                    "style",
                    format!("background-color: {bg}; border-color: {border};"),
                ),
            ],
            vec![
                NodeBlueprint::element(
                    Tag::Div,
                    vec!["flex flex-col items-center pt-0.5".to_string()],
                    Vec::new(),
                    top_buttons,
                ),
                bottom_group,
            ],
        )
    }
}
