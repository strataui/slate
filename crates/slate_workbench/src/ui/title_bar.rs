//! Custom 35px VS Code Dark Modern CSD Top Title Bar.
//!
//! Features:
//! - All 8 top-level menus (`File`, `Edit`, `Selection`, `View`, `Go`, `Run`, `Terminal`, `Help`)
//!   with zero-lag `MouseEnter` hover-switching and 2nd-/3rd-level cascading submenus
//! - Functional Back / Forward navigation arrows
//! - Enhanced Command Center pill with quick dropdown
//! - 4 right-side Layout toggles (Primary Sidebar, Panel, Secondary Sidebar, Customize Layout...)
//! - Working native CSD Minimize / Maximize-Restore / Close window buttons with `data-app-region="no-drag"`.

use serde_json::Value;
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};

use crate::menus::MenuRegistry;
use crate::state::{WorkbenchHandle, WorkbenchState};
use crate::themes::WorkbenchTheme;
use crate::ui::menu_popup::render_menu_popup;

pub fn render_title_bar(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    theme: &WorkbenchTheme,
) -> NodeBlueprint {
    let bg = theme.color("titleBar.activeBackground", "#181818");
    let fg = theme.color("titleBar.activeForeground", "#cccccc");
    let border = theme.color("titleBar.border", "#2b2b2b");
    let cmd_bg = theme.color("commandCenter.background", "#242424");
    let cmd_border = theme.color("commandCenter.border", "#3c3c3c");
    let hover_bg = theme.color("list.hoverBackground", "#2a2d2e");
    let muted = theme.color("mutedForeground", "#858585");
    let accent = theme.color("focusBorder", "#0078d4");

    let eval_ctx = wb.menu_eval_context();

    // 1. Left: Brand Mark + Top Menu Bar (hover-switching enabled when any menu is open!)
    let mut left_items = vec![NodeBlueprint::element(
        Tag::Div,
        vec!["flex items-center justify-center w-8 h-full shrink-0".to_string()],
        vec![
            Attribute::property("data-app-region", "drag"),
            Attribute::property("title", "Slate"),
        ],
        vec![render_codicon(Codicon::StrataMark, 16.0, Some(accent))],
    )];

    if wb.menu_bar_visible {
        for &menu_name in MenuRegistry::top_bar_menus() {
            let is_open = wb.open_menu.as_deref() == Some(menu_name);
            let h_toggle = handle.clone();
            let h_hover = handle.clone();
            let name_click = menu_name.to_string();
            let name_hover = menu_name.to_string();

            let btn_style = if is_open {
                format!("background-color: {hover_bg}; color: #ffffff;")
            } else {
                format!("color: {fg};")
            };

            let mut menu_wrapper_children = vec![NodeBlueprint::element(
                Tag::Button,
                vec![
                    "px-2 h-[24px] rounded-[4px] text-[12px] flex items-center cursor-pointer border-0 bg-transparent hover:bg-[#2a2d2e] whitespace-nowrap shrink-0"
                        .to_string(),
                ],
                vec![
                    Attribute::property("data-app-region", "no-drag"),
                    Attribute::property("data-menu-trigger", menu_name),
                    Attribute::property("data-menu-open", if is_open { "true" } else { "false" }),
                    Attribute::property("style", btn_style),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        let name = name_click.clone();
                        h_toggle.with_mut(|state| {
                            if state.open_menu.as_deref() == Some(name.as_str()) {
                                state.dismiss_menus();
                            } else {
                                state.dismiss_menus();
                                state.open_menu = Some(name);
                            }
                        });
                    }),
                    Attribute::event_listener(EventType::MouseEnter, move |_e: Event| {
                        let name = name_hover.clone();
                        h_hover.with_mut(|state| {
                            if state.open_menu.is_some()
                                && state.open_menu.as_deref() != Some(name.as_str())
                            {
                                state.open_menu = Some(name);
                                state.active_submenu_path.clear();
                            }
                        });
                    }),
                ],
                vec![NodeBlueprint::text(menu_name)],
            )];

            if is_open {
                let entries = MenuRegistry::build_top_menu(menu_name, &eval_ctx, &wb.keybindings);
                menu_wrapper_children.push(render_menu_popup(
                    handle,
                    wb,
                    theme,
                    &entries,
                    0,
                    menu_name,
                    "left: 0px; top: 29px;",
                    false,
                ));
            }

            left_items.push(NodeBlueprint::element(
                Tag::Div,
                vec!["relative flex items-center".to_string()],
                Vec::new(),
                menu_wrapper_children,
            ));
        }
    }

    let left_group = NodeBlueprint::element(
        Tag::Div,
        vec!["flex items-center gap-0.5 shrink-0 h-full".to_string()],
        Vec::new(),
        left_items,
    );

    // 2. Center: Back / Forward Navigation Arrows + Enhanced Command Center Pill
    let h_back = handle.clone();
    let h_fwd = handle.clone();
    let h_cmd_pill = handle.clone();
    let workspace_label = wb.workspace_fs.display_label();
    let can_back = eval_ctx.can_go_back;
    let can_fwd = eval_ctx.can_go_forward;

    let center_group = NodeBlueprint::element(
        Tag::Div,
        vec!["flex-1 min-w-0 flex items-center justify-center gap-1.5 px-3 h-full".to_string()],
        vec![Attribute::property("data-app-region", "drag")],
        vec![
            NodeBlueprint::element(
                Tag::Button,
                vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer shrink-0".to_string()],
                vec![
                    Attribute::property("data-app-region", "no-drag"),
                    Attribute::property("data-nav-action", "back"),
                    Attribute::property("title", "Go Back (Alt+Left)"),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_back.exec("workbench.nav.back", Value::Null);
                    }),
                ],
                vec![render_codicon(
                    Codicon::ArrowLeft,
                    14.0,
                    Some(if can_back { fg } else { "#555555" }),
                )],
            ),
            NodeBlueprint::element(
                Tag::Button,
                vec!["w-6 h-6 rounded flex items-center justify-center border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer shrink-0".to_string()],
                vec![
                    Attribute::property("data-app-region", "no-drag"),
                    Attribute::property("data-nav-action", "forward"),
                    Attribute::property("title", "Go Forward (Alt+Right)"),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_fwd.exec("workbench.nav.forward", Value::Null);
                    }),
                ],
                vec![render_codicon(
                    Codicon::ArrowRight,
                    14.0,
                    Some(if can_fwd { fg } else { "#555555" }),
                )],
            ),
            NodeBlueprint::element(
                Tag::Button,
                vec![
                    "h-[22px] w-[360px] max-w-[440px] rounded-[6px] border px-3 flex items-center justify-center gap-2 cursor-pointer shrink-0 overflow-hidden hover:border-[#555555]"
                        .to_string(),
                ],
                vec![
                    Attribute::property("data-app-region", "no-drag"),
                    Attribute::property("data-command-center", "true"),
                    Attribute::property("title", "Command Center / Quick Open (Ctrl+P)"),
                    Attribute::property(
                        "style",
                        format!(
                            "background-color: {cmd_bg}; border-color: {cmd_border}; color: {fg};"
                        ),
                    ),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_cmd_pill.with_mut(|st| {
                            let next = !st.command_center_open;
                            st.dismiss_menus();
                            st.command_center_open = next;
                        });
                    }),
                ],
                vec![
                    render_codicon(Codicon::Search, 13.0, Some(muted)),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["text-[12px] truncate".to_string()],
                        Vec::new(),
                        vec![NodeBlueprint::text(workspace_label)],
                    ),
                ],
            ),
        ],
    );

    // 3. Right: 4 Layout Toggles + Native CSD Window Controls (Minimize, Maximize/Restore, Close)
    let layout_btn = |icon: Codicon, active: bool, title: &str, attr: &str, cmd: &'static str| {
        let h = handle.clone();
        let icon_color = if active { fg } else { muted };
        NodeBlueprint::element(
            Tag::Button,
            vec![
                "w-7 h-6 rounded flex items-center justify-center border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer shrink-0"
                    .to_string(),
            ],
            vec![
                Attribute::property("data-app-region", "no-drag"),
                Attribute::property("data-layout-toggle", attr),
                Attribute::property("title", title),
                Attribute::event_listener(EventType::Click, move |e: Event| {
                    e.stop_propagation();
                    h.exec(cmd, Value::Null);
                }),
            ],
            vec![render_codicon(icon, 15.0, Some(icon_color))],
        )
    };

    let h_min = handle.clone();
    let h_max = handle.clone();
    let h_close = handle.clone();

    let right_group = NodeBlueprint::element(
        Tag::Div,
        vec!["flex items-center gap-0.5 shrink-0 h-full".to_string()],
        vec![Attribute::property("data-app-region", "no-drag")],
        vec![
            layout_btn(
                if wb.primary_sidebar_visible {
                    Codicon::LayoutSidebarLeft
                } else {
                    Codicon::LayoutSidebarLeftOff
                },
                wb.primary_sidebar_visible,
                "Toggle Primary Side Bar (Ctrl+B)",
                "primary-sidebar",
                "workbench.action.toggleSidebarVisibility",
            ),
            layout_btn(
                if wb.bottom_panel_visible {
                    Codicon::LayoutPanel
                } else {
                    Codicon::LayoutPanelOff
                },
                wb.bottom_panel_visible,
                "Toggle Panel (Ctrl+J)",
                "bottom-panel",
                "workbench.action.togglePanel",
            ),
            layout_btn(
                if wb.secondary_sidebar_visible {
                    Codicon::LayoutSidebarRight
                } else {
                    Codicon::LayoutSidebarRightOff
                },
                wb.secondary_sidebar_visible,
                "Toggle Secondary Side Bar (Ctrl+Alt+B)",
                "secondary-sidebar",
                "workbench.action.toggleAuxiliaryBar",
            ),
            layout_btn(
                Codicon::Layout,
                wb.customize_layout_open,
                "Customize Layout...",
                "customize-layout",
                "workbench.action.customizeLayout",
            ),
            // Vertical separator before CSD controls
            NodeBlueprint::element(
                Tag::Div,
                vec!["w-[1px] h-4 mx-1.5 shrink-0".to_string()],
                vec![Attribute::property(
                    "style",
                    format!("background-color: {border};"),
                )],
                Vec::new(),
            ),
            // Working Native CSD Window Controls
            NodeBlueprint::element(
                Tag::Button,
                vec!["w-11 h-full flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e] shrink-0".to_string()],
                vec![
                    Attribute::property("data-app-region", "no-drag"),
                    Attribute::property("data-window-action", "minimize"),
                    Attribute::property("title", "Minimize"),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_min.exec("window.minimize", Value::Null);
                    }),
                ],
                vec![render_codicon(Codicon::ChromeMinimize, 14.0, Some(fg))],
            ),
            NodeBlueprint::element(
                Tag::Button,
                vec!["w-11 h-full flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#2a2d2e] shrink-0".to_string()],
                vec![
                    Attribute::property("data-app-region", "no-drag"),
                    Attribute::property("data-window-action", "maximize"),
                    Attribute::property(
                        "data-maximized",
                        if wb.window_maximized { "true" } else { "false" },
                    ),
                    Attribute::property(
                        "title",
                        if wb.window_maximized {
                            "Restore Down"
                        } else {
                            "Maximize"
                        },
                    ),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_max.exec("window.toggleMaximize", Value::Null);
                    }),
                ],
                vec![render_codicon(
                    if wb.window_maximized {
                        Codicon::ChromeRestore
                    } else {
                        Codicon::ChromeMaximize
                    },
                    13.0,
                    Some(fg),
                )],
            ),
            NodeBlueprint::element(
                Tag::Button,
                vec!["w-11 h-full flex items-center justify-center border-0 bg-transparent cursor-pointer hover:bg-[#e81123] hover:text-white shrink-0".to_string()],
                vec![
                    Attribute::property("data-app-region", "no-drag"),
                    Attribute::property("data-window-action", "close"),
                    Attribute::property("title", "Close"),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_close.exec("window.close", Value::Null);
                    }),
                ],
                vec![render_codicon(Codicon::ChromeClose, 14.0, Some(fg))],
            ),
        ],
    );

    NodeBlueprint::element(
        Tag::Header,
        vec![
            "w-full h-[35px] flex items-center justify-between border-b select-none shrink-0 relative z-40"
                .to_string(),
        ],
        vec![
            Attribute::property("data-studio-titlebar", "true"),
            Attribute::property("data-app-region", "drag"),
            Attribute::property(
                "style",
                format!("background-color: {bg}; border-color: {border}; color: {fg};"),
            ),
        ],
        vec![left_group, center_group, right_group],
    )
}
