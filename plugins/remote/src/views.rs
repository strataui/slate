use serde_json::{json, Value};
use slate_plugin_api::{
    Capability, ContributedActivityContainer, ContributedCommand, ContributedView,
    PluginActionButton, PluginContributes, PluginManifest, PluginViewNode, StudioPlugin,
};

use super::plugin::{RemotePlugin, RemoteState};

impl StudioPlugin for RemotePlugin {
    fn manifest(&self) -> PluginManifest {
        let mut m = PluginManifest::builtin(
            "strata.remote",
            "Remote Explorer",
            "Connect to Docker/Podman containers, Dev Containers, and SSH hosts.",
        );
        m.capabilities = vec![
            Capability::DockerSocket,
            Capability::SidebarViews,
            Capability::Commands,
            Capability::ProcessSpawn,
        ];
        m.contributes = PluginContributes {
            activity_containers: vec![ContributedActivityContainer {
                id: "remote".into(),
                title: "Remote Explorer".into(),
                icon: "remote-explorer".into(),
                order: 5,
            }],
            views: vec![
                ContributedView {
                    id: "remote.containers".into(),
                    container_id: "remote".into(),
                    title: "CONTAINERS (DOCKER / PODMAN)".into(),
                    order: 0,
                    when: None,
                    default_collapsed: false,
                },
                ContributedView {
                    id: "remote.devcontainers".into(),
                    container_id: "remote".into(),
                    title: "DEV CONTAINERS".into(),
                    order: 1,
                    when: None,
                    default_collapsed: false,
                },
                ContributedView {
                    id: "remote.ssh".into(),
                    container_id: "remote".into(),
                    title: "SSH TARGETS".into(),
                    order: 2,
                    when: None,
                    default_collapsed: false,
                },
            ],
            commands: vec![
                ContributedCommand {
                    id: "remote.refresh".into(),
                    title: "Refresh Remote Targets".into(),
                    category: Some("Remote".into()),
                    icon: Some("refresh".into()),
                    when: None,
                },
                ContributedCommand {
                    id: "remote.detach".into(),
                    title: "Close Remote Connection".into(),
                    category: Some("Remote".into()),
                    icon: Some("close".into()),
                    when: None,
                },
            ],
            ..PluginContributes::default()
        };
        m
    }

    fn render_view(&self, view_id: &str) -> Option<PluginViewNode> {
        let st = self.inner.read().ok()?;
        match view_id {
            "remote.containers" => Some(render_containers_view(&st)),
            "remote.devcontainers" => Some(render_devcontainers_view(&st)),
            "remote.ssh" => Some(render_ssh_view(&st)),
            _ => None,
        }
    }
}

fn render_containers_view(st: &RemoteState) -> PluginViewNode {
    let mut kids = vec![PluginViewNode::Row {
        gap: 6,
        padding: 4,
        children: vec![
            PluginViewNode::Button {
                label: "Refresh".into(),
                codicon: Some("refresh".into()),
                primary: false,
                command: "remote.refresh".into(),
                args: Value::Null,
                tooltip: Some("Query Docker/Podman socket".into()),
            },
            PluginViewNode::Button {
                label: if st.attached_container.is_some() {
                    "Detach Remote".into()
                } else {
                    "Local Mode".into()
                },
                codicon: Some("remote-explorer".into()),
                primary: st.attached_container.is_some(),
                command: "remote.detach".into(),
                args: Value::Null,
                tooltip: Some("Return to Local Workspace".into()),
            },
        ],
    }];

    if let Some(sock) = &st.socket_detected {
        kids.push(PluginViewNode::Text {
            text: format!("Socket: {sock}"),
            muted: true,
            mono: true,
            bold: false,
            color: None,
        });
    }
    if let Some(err) = &st.docker_error {
        kids.push(PluginViewNode::Text {
            text: err.clone(),
            muted: true,
            mono: false,
            bold: false,
            color: Some("#cca700".into()),
        });
    }
    if st.containers.is_empty() && st.docker_error.is_none() {
        kids.push(PluginViewNode::Text {
            text: "Docker daemon connected — 0 containers found.".into(),
            muted: true,
            mono: false,
            bold: false,
            color: None,
        });
    }
    for c in &st.containers {
        let running = c.state.eq_ignore_ascii_case("running");
        let mut actions = Vec::new();
        if running {
            actions.push(PluginActionButton::new(
                "remote-explorer",
                "Attach Container",
                "remote.attachContainer",
                json!(c.id),
            ));
            actions.push(PluginActionButton::new(
                "debug-stop",
                "Stop Container",
                "remote.stopContainer",
                json!(c.id),
            ));
        } else {
            actions.push(PluginActionButton::new(
                "play",
                "Start Container",
                "remote.startContainer",
                json!(c.id),
            ));
        }
        kids.push(PluginViewNode::TreeItem {
            id: format!("container:{}", c.short_id),
            label: c.name.clone(),
            description: Some(c.image.clone()),
            codicon: Some("container".into()),
            file_icon_path: None,
            is_dir: false,
            depth: 0,
            expandable: false,
            expanded: false,
            selected: st.attached_container.as_deref() == Some(c.name.as_str()),
            dimmed: !running,
            label_color: None,
            badge: Some(c.state.to_ascii_uppercase()),
            badge_color: Some(if running { "#73c991".into() } else { "#858585".into() }),
            click_command: if running {
                Some("remote.attachContainer".into())
            } else {
                None
            },
            click_args: json!(c.id),
            actions,
        });
    }
    PluginViewNode::Column {
        gap: 4,
        padding: 6,
        children: kids,
    }
}

fn render_devcontainers_view(st: &RemoteState) -> PluginViewNode {
    if st.devcontainers.is_empty() {
        return PluginViewNode::Text {
            text: "No .devcontainer/devcontainer.json in workspace.".into(),
            muted: true,
            mono: false,
            bold: false,
            color: None,
        };
    }
    let kids = st
        .devcontainers
        .iter()
        .map(|dc| PluginViewNode::TreeItem {
            id: format!("devc:{}", dc.path),
            label: dc.name.clone(),
            description: dc
                .image
                .clone()
                .or_else(|| dc.dockerfile.clone())
                .or_else(|| Some(dc.workspace_folder.clone())),
            codicon: Some("container".into()),
            file_icon_path: None,
            is_dir: false,
            depth: 0,
            expandable: false,
            expanded: false,
            selected: false,
            dimmed: false,
            label_color: None,
            badge: Some("JSON".into()),
            badge_color: Some("#3794ff".into()),
            click_command: Some("workbench.openFile".into()),
            click_args: json!(dc.path),
            actions: Vec::new(),
        })
        .collect();
    PluginViewNode::Column {
        gap: 2,
        padding: 6,
        children: kids,
    }
}

fn render_ssh_view(st: &RemoteState) -> PluginViewNode {
    if st.ssh_hosts.is_empty() {
        return PluginViewNode::Text {
            text: "No hosts defined in ~/.ssh/config.".into(),
            muted: true,
            mono: false,
            bold: false,
            color: None,
        };
    }
    let kids = st
        .ssh_hosts
        .iter()
        .map(|h| PluginViewNode::TreeItem {
            id: format!("ssh:{}", h.alias),
            label: h.alias.clone(),
            description: h.hostname.clone(),
            codicon: Some("terminal".into()),
            file_icon_path: None,
            is_dir: false,
            depth: 0,
            expandable: false,
            expanded: false,
            selected: false,
            dimmed: false,
            label_color: None,
            badge: h.user.clone(),
            badge_color: Some("#858585".into()),
            click_command: None,
            click_args: Value::Null,
            actions: Vec::new(),
        })
        .collect();
    PluginViewNode::Column {
        gap: 2,
        padding: 6,
        children: kids,
    }
}
