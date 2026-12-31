use serde_json::{json, Value};
use slate_plugin_api::{
    Capability, ContributedActivityContainer, ContributedCommand, ContributedKeybinding,
    ContributedView, PluginActionButton, PluginContributes, PluginManifest, PluginViewNode,
    StudioPlugin,
};

use super::plugin::{DebugPlugin, DebugState};

impl StudioPlugin for DebugPlugin {
    fn manifest(&self) -> PluginManifest {
        let mut m = PluginManifest::builtin(
            "strata.debug",
            "Run and Debug",
            "Custom run profiles, DAP debugger, gutter breakpoints, call stack, variables, and Debug Console.",
        );
        m.capabilities = vec![
            Capability::DebugAdapter,
            Capability::EditorDecorations,
            Capability::SidebarViews,
            Capability::Commands,
            Capability::ProcessSpawn,
        ];
        m.contributes = PluginContributes {
            activity_containers: vec![ContributedActivityContainer {
                id: "debug".into(),
                title: "Run and Debug".into(),
                icon: "debug-alt".into(),
                order: 3,
            }],
            views: vec![
                ContributedView {
                    id: "debug.launch".into(),
                    container_id: "debug".into(),
                    title: "RUN AND DEBUG".into(),
                    order: 0,
                    when: None,
                    default_collapsed: false,
                },
                ContributedView {
                    id: "debug.variables".into(),
                    container_id: "debug".into(),
                    title: "VARIABLES".into(),
                    order: 1,
                    when: None,
                    default_collapsed: false,
                },
                ContributedView {
                    id: "debug.watch".into(),
                    container_id: "debug".into(),
                    title: "WATCH".into(),
                    order: 2,
                    when: None,
                    default_collapsed: false,
                },
                ContributedView {
                    id: "debug.callstack".into(),
                    container_id: "debug".into(),
                    title: "CALL STACK".into(),
                    order: 3,
                    when: None,
                    default_collapsed: false,
                },
                ContributedView {
                    id: "debug.breakpoints".into(),
                    container_id: "debug".into(),
                    title: "BREAKPOINTS".into(),
                    order: 4,
                    when: None,
                    default_collapsed: false,
                },
            ],
            commands: vec![
                ContributedCommand {
                    id: "workbench.action.debug.start".into(),
                    title: "Start Debugging".into(),
                    category: Some("Debug".into()),
                    icon: Some("play".into()),
                    when: None,
                },
                ContributedCommand {
                    id: "workbench.action.debug.stop".into(),
                    title: "Stop Debugging".into(),
                    category: Some("Debug".into()),
                    icon: Some("debug-stop".into()),
                    when: Some("inDebugMode".into()),
                },
                ContributedCommand {
                    id: "workbench.action.debug.stepOver".into(),
                    title: "Step Over".into(),
                    category: Some("Debug".into()),
                    icon: Some("debug-step-over".into()),
                    when: Some("inDebugMode".into()),
                },
                ContributedCommand {
                    id: "editor.debug.action.toggleBreakpoint".into(),
                    title: "Toggle Breakpoint".into(),
                    category: Some("Debug".into()),
                    icon: Some("circle-filled".into()),
                    when: Some("editorTextFocus".into()),
                },
            ],
            keybindings: vec![
                ContributedKeybinding {
                    key: "f5".into(),
                    command: "workbench.action.debug.start".into(),
                    when: Some("!inDebugMode".into()),
                },
                ContributedKeybinding {
                    key: "f5".into(),
                    command: "workbench.action.debug.continue".into(),
                    when: Some("inDebugMode".into()),
                },
                ContributedKeybinding {
                    key: "shift+f5".into(),
                    command: "workbench.action.debug.stop".into(),
                    when: Some("inDebugMode".into()),
                },
                ContributedKeybinding {
                    key: "f9".into(),
                    command: "editor.debug.action.toggleBreakpoint".into(),
                    when: None,
                },
                ContributedKeybinding {
                    key: "f10".into(),
                    command: "workbench.action.debug.stepOver".into(),
                    when: Some("inDebugMode".into()),
                },
            ],
            ..PluginContributes::default()
        };
        m
    }

    fn render_view(&self, view_id: &str) -> Option<PluginViewNode> {
        let st = self.inner.read().ok()?;
        match view_id {
            "debug.launch" => Some(render_launch_view(&st)),
            "debug.variables" => Some(render_variables_view(&st)),
            "debug.watch" => Some(render_watch_view(&st)),
            "debug.callstack" => Some(render_callstack_view(&st)),
            "debug.breakpoints" => Some(render_breakpoints_view(&st)),
            _ => None,
        }
    }
}

fn render_launch_view(st: &DebugState) -> PluginViewNode {
    let mut kids = Vec::new();
    if !st.active_session {
        kids.push(PluginViewNode::Button {
            label: "Run and Debug".into(),
            codicon: None,
            primary: true,
            command: "workbench.action.debug.start".into(),
            args: json!(null),
            tooltip: Some("Start debugging with the selected configuration".into()),
        });
        kids.push(PluginViewNode::Text {
            text: "To customize Run and Debug, create a launch.json file.".into(),
            muted: true,
            mono: false,
            bold: false,
            color: None,
        });
    }
    for (idx, cfg) in st.configs.iter().enumerate() {
        let selected = idx == st.selected_config;
        kids.push(PluginViewNode::TreeItem {
            id: format!("dbg-cfg:{idx}"),
            label: cfg.name.clone(),
            description: Some(cfg.adapter_type.clone()),
            codicon: Some("play".into()),
            file_icon_path: None,
            is_dir: false,
            depth: 0,
            expandable: false,
            expanded: false,
            selected,
            dimmed: false,
            label_color: None,
            badge: if selected { Some("ACTIVE".into()) } else { None },
            badge_color: Some("#73c991".into()),
            click_command: Some("debug.selectConfig".into()),
            click_args: json!(idx),
            actions: Vec::new(),
        });
    }

    kids.push(PluginViewNode::Row {
        gap: 6,
        padding: 4,
        children: if st.active_session {
            vec![
                PluginViewNode::Button {
                    label: "Step Over".into(),
                    codicon: Some("debug-step-over".into()),
                    primary: true,
                    command: "workbench.action.debug.stepOver".into(),
                    args: Value::Null,
                    tooltip: Some("Step Over (F10)".into()),
                },
                PluginViewNode::Button {
                    label: "Stop".into(),
                    codicon: Some("debug-stop".into()),
                    primary: false,
                    command: "workbench.action.debug.stop".into(),
                    args: Value::Null,
                    tooltip: Some("Stop Debugging (Shift+F5)".into()),
                },
            ]
        } else {
            vec![
                PluginViewNode::Button {
                    label: "Start Debugging (F5)".into(),
                    codicon: Some("play".into()),
                    primary: true,
                    command: "workbench.action.debug.start".into(),
                    args: Value::Null,
                    tooltip: Some("Launch debug session".into()),
                },
                PluginViewNode::Button {
                    label: "Toggle BP".into(),
                    codicon: Some("circle-filled".into()),
                    primary: false,
                    command: "editor.debug.action.toggleBreakpoint".into(),
                    args: Value::Null,
                    tooltip: Some("Toggle Breakpoint on current line (F9)".into()),
                },
            ]
        },
    });

    if !st.tasks.is_empty() {
        kids.push(PluginViewNode::Divider);
        kids.push(PluginViewNode::Text {
            text: "WORKSPACE TASKS".into(),
            muted: true,
            mono: false,
            bold: true,
            color: None,
        });
        for (idx, t) in st.tasks.iter().enumerate() {
            kids.push(PluginViewNode::TreeItem {
                id: format!("dbg-task:{idx}"),
                label: t.label.clone(),
                description: None,
                codicon: Some("terminal".into()),
                file_icon_path: None,
                is_dir: false,
                depth: 0,
                expandable: false,
                expanded: false,
                selected: false,
                dimmed: false,
                label_color: None,
                badge: Some("RUN".into()),
                badge_color: Some("#3794ff".into()),
                click_command: Some("debug.runTask".into()),
                click_args: json!(idx),
                actions: Vec::new(),
            });
        }
    }

    PluginViewNode::Column {
        gap: 4,
        padding: 6,
        children: kids,
    }
}

fn render_variables_view(st: &DebugState) -> PluginViewNode {
    if st.variables.is_empty() {
        return PluginViewNode::Text {
            text: "Not paused in a debug session.".into(),
            muted: true,
            mono: false,
            bold: false,
            color: None,
        };
    }
    let kids = st
        .variables
        .iter()
        .map(|v| PluginViewNode::Row {
            gap: 6,
            padding: 2,
            children: vec![
                PluginViewNode::Text {
                    text: format!("{} ({}):", v.name, v.var_type),
                    muted: true,
                    mono: true,
                    bold: false,
                    color: None,
                },
                PluginViewNode::Text {
                    text: v.value.clone(),
                    muted: false,
                    mono: true,
                    bold: false,
                    color: Some("#9cdcfe".into()),
                },
            ],
        })
        .collect();
    PluginViewNode::Column {
        gap: 2,
        padding: 6,
        children: kids,
    }
}

fn render_watch_view(st: &DebugState) -> PluginViewNode {
    let mut kids = vec![PluginViewNode::Input {
        id: "debug-watch-input".into(),
        placeholder: "Add watch expression (Enter)...".into(),
        value: st.watch_draft.clone(),
        change_command: Some("debug.setWatchDraft".into()),
        submit_command: Some("debug.addWatch".into()),
    }];
    for (expr, val) in &st.watch_expressions {
        kids.push(PluginViewNode::Row {
            gap: 6,
            padding: 2,
            children: vec![
                PluginViewNode::Text {
                    text: format!("{expr}:"),
                    muted: true,
                    mono: true,
                    bold: false,
                    color: None,
                },
                PluginViewNode::Text {
                    text: val.clone(),
                    muted: false,
                    mono: true,
                    bold: false,
                    color: Some("#ce9178".into()),
                },
            ],
        });
    }
    PluginViewNode::Column {
        gap: 4,
        padding: 6,
        children: kids,
    }
}

fn render_callstack_view(st: &DebugState) -> PluginViewNode {
    if st.call_stack.is_empty() {
        return PluginViewNode::Text {
            text: "No active call stack.".into(),
            muted: true,
            mono: false,
            bold: false,
            color: None,
        };
    }
    let kids = st
        .call_stack
        .iter()
        .enumerate()
        .map(|(i, f)| PluginViewNode::TreeItem {
            id: format!("frame:{}", f.id),
            label: f.name.clone(),
            description: Some(format!("{}:{}", f.file, f.line + 1)),
            codicon: Some("debug-alt".into()),
            file_icon_path: None,
            is_dir: false,
            depth: 0,
            expandable: false,
            expanded: false,
            selected: i == 0,
            dimmed: false,
            label_color: None,
            badge: if i == 0 { Some("PAUSED".into()) } else { None },
            badge_color: Some("#cca700".into()),
            click_command: Some("workbench.openFile".into()),
            click_args: json!({ "path": f.file, "line": f.line, "col": 0 }),
            actions: Vec::new(),
        })
        .collect();
    PluginViewNode::Column {
        gap: 0,
        padding: 4,
        children: kids,
    }
}

fn render_breakpoints_view(st: &DebugState) -> PluginViewNode {
    let mut kids = Vec::new();
    for (file, lines) in &st.breakpoints {
        for &ln in lines {
            kids.push(PluginViewNode::TreeItem {
                id: format!("bp:{file}:{ln}"),
                label: format!("{file}:{}", ln + 1),
                description: None,
                codicon: Some("circle-filled".into()),
                file_icon_path: None,
                is_dir: false,
                depth: 0,
                expandable: false,
                expanded: false,
                selected: false,
                dimmed: false,
                label_color: Some("#e51400".into()),
                badge: Some(format!("L{}", ln + 1)),
                badge_color: Some("#e51400".into()),
                click_command: Some("workbench.openFile".into()),
                click_args: json!({ "path": file, "line": ln, "col": 0 }),
                actions: vec![PluginActionButton::new(
                    "close",
                    "Remove Breakpoint",
                    "editor.debug.action.toggleBreakpoint",
                    json!({ "path": file, "line": ln }),
                )],
            });
        }
    }
    if kids.is_empty() {
        kids.push(PluginViewNode::Text {
            text: "No breakpoints set. Press F9 or click gutter.".into(),
            muted: true,
            mono: false,
            bold: false,
            color: None,
        });
    }
    PluginViewNode::Column {
        gap: 0,
        padding: 4,
        children: kids,
    }
}
