//! Exact VS Code Dark Modern Recursive Menu & Cascading Submenu Popup Renderer.
//!
//! Styling spec (1:1 VS Code 1.128):
//! - Surface: `#1f1f1f` (`menu.background`), `1px solid #454545` (`menu.border`), `5px` radius
//! - Row hover pill: `#04395e` (`menu.selectionBackground`) inset `mx-1 rounded-[4px]`
//! - Fixed `18px` left checkmark gutter (`✓`)
//! - Right-aligned `#9d9d9d` shortcut column or thin `>` submenu chevron
//! - Dimmed `#6e6e6e` disabled rows
//! - Instant `MouseEnter` cascading 2nd- and 3rd-level flyout submenus!

use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};

use crate::menus::MenuEntry;
use crate::state::{WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;

/// Renders a recursive VS Code-styled menu popup with automatic cascading flyouts
/// driven by `wb.active_submenu_path`.
#[allow(clippy::too_many_arguments)]
pub fn render_menu_popup(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
    entries: &[MenuEntry],
    depth: usize,
    popup_id: &str,
    extra_style: &str,
    open_upward: bool,
) -> NodeBlueprint {
    let menu_bg = theme.color("menu.background", "#1f1f1f");
    let menu_fg = theme.color("menu.foreground", "#cccccc");
    let menu_border = theme.color("menu.border", "#454545");
    let sel_bg = theme.color("menu.selectionBackground", "#04395e");
    let muted = theme.color("mutedForeground", "#9d9d9d");
    let sep_color = theme.color("titleBar.border", "#3a3a3a");
    let disabled_fg = "#6e6e6e";

    let popup_width = if depth == 0 { 316 } else { 280 };
    let mut rows = Vec::with_capacity(entries.len());

    for entry in entries {
        match entry {
            MenuEntry::Separator => {
                rows.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["w-full h-[1px] my-1".to_string()],
                    vec![Attribute::property(
                        "style",
                        format!("background-color: {sep_color};"),
                    )],
                    Vec::new(),
                ));
            }
            MenuEntry::Action {
                id,
                label,
                command,
                args,
                shortcut,
                checked,
                disabled,
            } => {
                let h_hover = handle.clone();
                let h_click = handle.clone();
                let cmd_owned = command.clone();
                let args_owned = args.clone();
                let is_disabled = *disabled;

                let mut row_kids = vec![
                    // Fixed 18px checkmark gutter
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["w-[18px] shrink-0 flex items-center justify-center text-[11px]".to_string()],
                        Vec::new(),
                        if *checked {
                            vec![render_codicon(
                                Codicon::Check,
                                13.0,
                                Some(if is_disabled { disabled_fg } else { menu_fg }),
                            )]
                        } else {
                            Vec::new()
                        },
                    ),
                    // Primary label
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["text-[12px] whitespace-nowrap truncate".to_string()],
                        Vec::new(),
                        vec![NodeBlueprint::text(label.clone())],
                    ),
                ];

                if let Some(sc) = shortcut {
                    row_kids.push(NodeBlueprint::element(
                        Tag::Span,
                        vec!["text-[11px] ml-auto pl-5 whitespace-nowrap shrink-0".to_string()],
                        vec![Attribute::property(
                            "style",
                            format!("color: {};", if is_disabled { disabled_fg } else { muted }),
                        )],
                        vec![NodeBlueprint::text(sc.clone())],
                    ));
                }

                let row_classes = if is_disabled {
                    "mx-1 px-2 h-[25px] rounded-[4px] flex items-center gap-1 text-left border-0 bg-transparent cursor-default select-none"
                } else {
                    "mx-1 px-2 h-[25px] rounded-[4px] flex items-center gap-1 text-left border-0 bg-transparent cursor-pointer select-none hover:bg-[#04395e] hover:text-white"
                };

                let mut attrs = vec![
                    Attribute::property("data-menu-item", id.clone()),
                    Attribute::property("data-menu-command", command.clone()),
                    Attribute::property("data-disabled", if is_disabled { "true" } else { "false" }),
                    Attribute::property(
                        "style",
                        format!(
                            "color: {};",
                            if is_disabled { disabled_fg } else { menu_fg }
                        ),
                    ),
                    Attribute::event_listener(EventType::MouseEnter, move |_e: Event| {
                        h_hover.with_mut(|st| {
                            if st.active_submenu_path.len() > depth {
                                st.active_submenu_path.truncate(depth);
                            }
                        });
                    }),
                ];

                if !is_disabled {
                    attrs.push(Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_click.exec(&cmd_owned, args_owned.clone());
                    }));
                } else {
                    attrs.push(Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                    }));
                }

                rows.push(NodeBlueprint::element(
                    Tag::Button,
                    vec![row_classes.to_string()],
                    attrs,
                    row_kids,
                ));
            }
            MenuEntry::Submenu { id, label, items } => {
                let is_sub_open = wb
                    .active_submenu_path
                    .get(depth)
                    .map(|s| s == id)
                    .unwrap_or(false);
                let h_enter = handle.clone();
                let h_click = handle.clone();
                let id_enter = id.clone();
                let id_click = id.clone();

                let row_style = if is_sub_open {
                    format!("background-color: {sel_bg}; color: #ffffff;")
                } else {
                    format!("color: {menu_fg};")
                };

                let mut wrapper_kids = vec![NodeBlueprint::element(
                    Tag::Button,
                    vec![
                        "mx-1 px-2 h-[25px] rounded-[4px] flex items-center gap-1 text-left border-0 bg-transparent cursor-pointer select-none hover:bg-[#04395e] hover:text-white"
                            .to_string(),
                    ],
                    vec![
                        Attribute::property("data-submenu-trigger", id.clone()),
                        Attribute::property("data-submenu-open", if is_sub_open { "true" } else { "false" }),
                        Attribute::property("style", row_style),
                        Attribute::event_listener(EventType::MouseEnter, move |_e: Event| {
                            let target = id_enter.clone();
                            h_enter.with_mut(|st| {
                                st.active_submenu_path.truncate(depth);
                                st.active_submenu_path.push(target);
                            });
                        }),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            let target = id_click.clone();
                            h_click.with_mut(|st| {
                                st.active_submenu_path.truncate(depth);
                                st.active_submenu_path.push(target);
                            });
                        }),
                    ],
                    vec![
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["w-[18px] shrink-0".to_string()],
                            Vec::new(),
                            Vec::new(),
                        ),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["text-[12px] whitespace-nowrap truncate".to_string()],
                            Vec::new(),
                            vec![NodeBlueprint::text(label.clone())],
                        ),
                        NodeBlueprint::element(
                            Tag::Span,
                            vec!["ml-auto pl-4 flex items-center shrink-0".to_string()],
                            Vec::new(),
                            vec![render_codicon(
                                Codicon::ChevronRight,
                                13.0,
                                Some(if is_sub_open { "#ffffff" } else { muted }),
                            )],
                        ),
                    ],
                )];

                if is_sub_open && depth < 3 {
                    let v_anchor = if open_upward {
                        "bottom: -4px;"
                    } else {
                        "top: -4px;"
                    };
                    let flyout_style = format!("left: {}px; {v_anchor}", popup_width - 4);
                    wrapper_kids.push(render_menu_popup(
                        handle,
                        wb,
                        theme,
                        items,
                        depth + 1,
                        id,
                        &flyout_style,
                        open_upward,
                    ));
                }

                rows.push(NodeBlueprint::element(
                    Tag::Div,
                    vec!["relative w-full flex flex-col".to_string()],
                    Vec::new(),
                    wrapper_kids,
                ));
            }
        }
    }

    let z_cls = match depth {
        0 => "z-50",
        1 => "z-[60]",
        _ => "z-[70]",
    };

    NodeBlueprint::element(
        Tag::Div,
        vec![format!(
            "absolute py-1 rounded-[5px] border shadow-2xl {z_cls} flex flex-col select-none"
        )],
        vec![
            Attribute::property("data-menu-dropdown", popup_id.to_string()),
            Attribute::property("data-menu-depth", depth.to_string()),
            Attribute::property(
                "style",
                format!(
                    "width: {popup_width}px; background-color: {menu_bg}; border-color: {menu_border}; {extra_style}"
                ),
            ),
            Attribute::event_listener(EventType::Click, move |e: Event| {
                e.stop_propagation();
            }),
        ],
        rows,
    )
}
