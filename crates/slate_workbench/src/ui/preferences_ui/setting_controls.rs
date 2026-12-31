//! Individual setting cards, interactive input widgets, and value application helper.

use serde_json::{json, Value};
use strata_dom::{Attribute, Event, EventType, NodeBlueprint, Tag};
use slate_icons::{render_codicon, Codicon};

use crate::settings::{SettingSchema, SettingScope, SettingType};
use crate::state::{WorkbenchHandle, WorkbenchState};

pub(super) struct SettingsCardColors<'a> {
    pub(super) fg: &'a str,
    pub(super) muted: &'a str,
    pub(super) input_bg: &'a str,
    pub(super) input_border: &'a str,
    pub(super) accent: &'a str,
}

pub(super) fn render_settings_cards(
    handle: &WorkbenchHandle,
    wb: &WorkbenchState,
    scope: &SettingScope,
    filtered: Vec<&SettingSchema>,
    colors: &SettingsCardColors<'_>,
) -> Vec<NodeBlueprint> {
    // Right Scrollable Settings Cards
    let mut cards = Vec::new();
    for schema in filtered {
        let cur_val = wb
            .settings
            .get(&schema.key, None)
            .unwrap_or_else(|| schema.default_value.clone());
        let is_mod = wb.settings.is_modified(scope, &schema.key);
        let key_prefix = schema.key.split('.').next().unwrap_or("");
        let scope_c = scope.clone();

        let control = render_setting_control(handle, schema, &cur_val, scope_c, colors);

        let mut header_row = vec![
            NodeBlueprint::element(
                Tag::Span,
                vec!["text-[12px]".to_string()],
                vec![Attribute::property("style", format!("color: {};", colors.muted))],
                vec![NodeBlueprint::text(format!("{key_prefix}: "))],
            ),
            NodeBlueprint::element(
                Tag::Span,
                vec!["text-[13px] font-semibold".to_string()],
                vec![Attribute::property("style", "color: #ffffff;")],
                vec![NodeBlueprint::text(schema.title.clone())],
            ),
            NodeBlueprint::element(
                Tag::Span,
                vec!["ml-2 text-[11px] font-mono".to_string()],
                vec![Attribute::property("style", format!("color: {};", colors.muted))],
                vec![NodeBlueprint::text(schema.key.clone())],
            ),
        ];

        if is_mod {
            let h_reset = handle.clone();
            let k_reset = schema.key.clone();
            let s_reset = scope.clone();
            header_row.push(NodeBlueprint::element(
                Tag::Button,
                vec!["ml-auto px-2 h-5 rounded text-[11px] border-0 bg-transparent hover:bg-[#2a2d2e] cursor-pointer".to_string()],
                vec![
                    Attribute::property("data-setting-reset", schema.key.clone()),
                    Attribute::property("title", "Reset Setting to Default"),
                    Attribute::property("style", format!("color: {};", colors.accent)),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        h_reset.with_mut(|st| {
                            st.settings.reset_setting(s_reset.clone(), &k_reset);
                            st.sync_all_editors_preferences();
                        });
                    }),
                ],
                vec![NodeBlueprint::text("↺ Reset")],
            ));
        }

        let mut card_kids = vec![NodeBlueprint::element(
            Tag::Div,
            vec!["flex items-center flex-wrap gap-0.5".to_string()],
            Vec::new(),
            header_row,
        )];
        if !matches!(schema.setting_type, SettingType::Boolean) {
            card_kids.push(NodeBlueprint::element(
                Tag::Div,
                vec!["text-[12px] mt-0.5".to_string()],
                vec![Attribute::property("style", format!("color: {};", colors.muted))],
                vec![NodeBlueprint::text(schema.description.clone())],
            ));
        }
        card_kids.push(control);

        cards.push(NodeBlueprint::element(
            Tag::Div,
            vec!["px-4 py-3 border-l-2 flex flex-col gap-1".to_string()],
            vec![
                Attribute::property("data-setting-card", schema.key.clone()),
                Attribute::property("data-modified", if is_mod { "true" } else { "false" }),
                Attribute::property(
                    "style",
                    format!(
                        "border-color: {};",
                        if is_mod { colors.accent } else { "transparent" }
                    ),
                ),
            ],
            card_kids,
        ));
    }

    if cards.is_empty() {
        cards.push(NodeBlueprint::element(
            Tag::Div,
            vec!["p-6 text-[13px]".to_string()],
            vec![Attribute::property("style", format!("color: {};", colors.muted))],
            vec![NodeBlueprint::text("No settings match your current search filter.")],
        ));
    }

    cards
}

fn render_setting_control(
    handle: &WorkbenchHandle,
    schema: &SettingSchema,
    cur_val: &Value,
    scope_c: SettingScope,
    colors: &SettingsCardColors<'_>,
) -> NodeBlueprint {
    let fg = colors.fg;
    let input_bg = colors.input_bg;
    let input_border = colors.input_border;
    let accent = colors.accent;

    match &schema.setting_type {
        SettingType::Boolean => {
            let checked = cur_val.as_bool().unwrap_or(false);
            let h = handle.clone();
            let k = schema.key.clone();
            let sc = scope_c;
            NodeBlueprint::element(
                Tag::Button,
                vec!["flex items-center gap-2 border-0 bg-transparent cursor-pointer p-0 text-left".to_string()],
                vec![
                    Attribute::property("data-setting-control", schema.key.clone()),
                    Attribute::event_listener(EventType::Click, move |e: Event| {
                        e.stop_propagation();
                        let next = !checked;
                        let kk = k.clone();
                        let s = sc.clone();
                        h.with_mut(|st| apply_setting_value(st, s, &kk, json!(next)));
                    }),
                ],
                vec![
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["w-4 h-4 rounded-[3px] border flex items-center justify-center shrink-0".to_string()],
                        vec![Attribute::property(
                            "style",
                            format!(
                                "background-color: {}; border-color: {};",
                                if checked { accent } else { input_bg },
                                if checked { accent } else { input_border }
                            ),
                        )],
                        if checked {
                            vec![render_codicon(Codicon::Check, 11.0, Some("#ffffff"))]
                        } else {
                            Vec::new()
                        },
                    ),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["text-[12px]".to_string()],
                        vec![Attribute::property("style", format!("color: {fg};"))],
                        vec![NodeBlueprint::text(schema.description.clone())],
                    ),
                ],
            )
        }
        SettingType::Enum(variants) => {
            let active_v = cur_val.as_str().unwrap_or("");
            let mut pills = Vec::new();
            for opt in variants {
                let is_act = opt == active_v;
                let h = handle.clone();
                let k = schema.key.clone();
                let sc = scope_c.clone();
                let v = opt.clone();
                pills.push(NodeBlueprint::element(
                    Tag::Button,
                    vec!["px-2.5 h-[24px] rounded border text-[12px] cursor-pointer".to_string()],
                    vec![
                        Attribute::property("data-setting-opt", format!("{}={}", schema.key, opt)),
                        Attribute::property(
                            "style",
                            format!(
                                "background-color: {}; border-color: {}; color: {};",
                                if is_act { "#04395e" } else { input_bg },
                                if is_act { accent } else { input_border },
                                if is_act { "#ffffff" } else { fg }
                            ),
                        ),
                        Attribute::event_listener(EventType::Click, move |e: Event| {
                            e.stop_propagation();
                            let kk = k.clone();
                            let vv = v.clone();
                            let s = sc.clone();
                            h.with_mut(|st| apply_setting_value(st, s, &kk, json!(vv)));
                        }),
                    ],
                    vec![NodeBlueprint::text(opt.clone())],
                ));
            }
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex flex-wrap items-center gap-1.5 mt-1".to_string()],
                Vec::new(),
                pills,
            )
        }
        SettingType::Integer { min, max } => {
            let n = cur_val.as_i64().unwrap_or(0);
            let lo = min.unwrap_or(i64::MIN);
            let hi = max.unwrap_or(i64::MAX);
            let h_dec = handle.clone();
            let h_inc = handle.clone();
            let k1 = schema.key.clone();
            let k2 = schema.key.clone();
            let s1 = scope_c.clone();
            let s2 = scope_c;
            NodeBlueprint::element(
                Tag::Div,
                vec!["flex items-center gap-1.5 mt-1".to_string()],
                Vec::new(),
                vec![
                    NodeBlueprint::element(
                        Tag::Button,
                        vec!["w-6 h-6 rounded border text-[12px] cursor-pointer".to_string()],
                        vec![
                            Attribute::property("style", format!("background-color: {input_bg}; border-color: {input_border}; color: {fg};")),
                            Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                let next = (n - 1).max(lo);
                                h_dec.with_mut(|st| apply_setting_value(st, s1.clone(), &k1, json!(next)));
                            }),
                        ],
                        vec![NodeBlueprint::text("-")],
                    ),
                    NodeBlueprint::element(
                        Tag::Span,
                        vec!["px-3 h-6 rounded border font-mono text-[12px] flex items-center".to_string()],
                        vec![
                            Attribute::property("data-setting-val", schema.key.clone()),
                            Attribute::property("style", format!("background-color: {input_bg}; border-color: {input_border}; color: {fg};")),
                        ],
                        vec![NodeBlueprint::text(n.to_string())],
                    ),
                    NodeBlueprint::element(
                        Tag::Button,
                        vec!["w-6 h-6 rounded border text-[12px] cursor-pointer".to_string()],
                        vec![
                            Attribute::property("style", format!("background-color: {input_bg}; border-color: {input_border}; color: {fg};")),
                            Attribute::event_listener(EventType::Click, move |e: Event| {
                                e.stop_propagation();
                                let next = (n + 1).min(hi);
                                h_inc.with_mut(|st| apply_setting_value(st, s2.clone(), &k2, json!(next)));
                            }),
                        ],
                        vec![NodeBlueprint::text("+")],
                    ),
                ],
            )
        }
        _ => {
            let s_val = cur_val.as_str().unwrap_or("").to_string();
            let h = handle.clone();
            let k = schema.key.clone();
            let sc = scope_c;
            NodeBlueprint::element(
                Tag::Input,
                vec!["w-[360px] max-w-full h-[26px] px-2 mt-1 rounded border text-[12px] outline-none".to_string()],
                vec![
                    Attribute::property("type", "text"),
                    Attribute::property("value", s_val),
                    Attribute::property("style", format!("background-color: {input_bg}; border-color: {input_border}; color: {fg};")),
                    Attribute::value_listener(EventType::Input, move |val: String| {
                        h.with_mut(|st| apply_setting_value(st, sc.clone(), &k, json!(val)));
                    }),
                ],
                Vec::new(),
            )
        }
    }
}

fn apply_setting_value(st: &mut WorkbenchState, scope: SettingScope, key: &str, val: Value) {
    st.settings.set(scope, key, val.clone());
    match key {
        "workbench.colorTheme" => {
            if let Some(name) = val.as_str() {
                st.select_theme(name);
            }
        }
        "workbench.iconTheme" => {
            if let Some(id) = val.as_str() {
                st.icon_theme = slate_icons::FileIconTheme::from_id(id);
            }
        }
        "workbench.sideBar.location" => {
            st.primary_sidebar_right = val.as_str() == Some("right");
        }
        "workbench.activityBar.location" => {
            if let Some(pos) = val.as_str() {
                st.activity_bar_position = pos.to_string();
            }
        }
        "files.autoSave" => {
            st.auto_save = val.as_str() != Some("off");
        }
        "editor.multiCursorModifier" => {
            st.multi_cursor_ctrl_click = val.as_str() == Some("ctrlCmd");
            st.sync_all_editors_preferences();
        }
        _ => {
            st.sync_all_editors_preferences();
        }
    }
}
