use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use serde_json::{json, Value};
use slate_plugin_api::NotificationLevel;
use slate_workbench::{LocalFs, WorkbenchActionHook, WorkbenchState, WorkspaceFs};

use super::docker::{ContainerInfo, DockerSocketClient};
use super::fs::DockerContainerFs;
use super::parsers::{parse_devcontainer_json, parse_ssh_config, DevContainerSpec, SshHostEntry};

pub(super) struct RemoteState {
    local_root: PathBuf,
    pub(super) socket_detected: Option<String>,
    pub(super) containers: Vec<ContainerInfo>,
    pub(super) docker_error: Option<String>,
    pub(super) devcontainers: Vec<DevContainerSpec>,
    pub(super) ssh_hosts: Vec<SshHostEntry>,
    pub(super) attached_container: Option<String>,
}

/// Internal Remote Explorer plugin (`strata.remote`).
pub struct RemotePlugin {
    pub(super) inner: RwLock<RemoteState>,
}

impl RemotePlugin {
    pub fn new(workspace_root: impl Into<PathBuf>) -> Arc<Self> {
        let p = Arc::new(Self {
            inner: RwLock::new(RemoteState {
                local_root: workspace_root.into(),
                socket_detected: None,
                containers: Vec::new(),
                docker_error: None,
                devcontainers: Vec::new(),
                ssh_hosts: Vec::new(),
                attached_container: None,
            }),
        });
        p.refresh();
        p
    }

    pub fn refresh(&self) {
        let local_root = self
            .inner
            .read()
            .ok()
            .map(|s| s.local_root.clone())
            .unwrap_or_default();

        // 1. Docker / Podman Unix socket discovery
        let (socket_detected, containers, docker_error) = match DockerSocketClient::detect() {
            Some(client) => {
                let sock = client.socket_path().display().to_string();
                match client.list_containers() {
                    Ok(list) => (Some(sock), list, None),
                    Err(e) => (Some(sock), Vec::new(), Some(e)),
                }
            }
            None => (
                None,
                Vec::new(),
                Some("No local Docker/Podman socket detected (/var/run/docker.sock)".into()),
            ),
        };

        // 2. `.devcontainer/devcontainer.json` discovery
        let mut devcontainers = Vec::new();
        for rel in [".devcontainer/devcontainer.json", ".devcontainer.json"] {
            let full = local_root.join(rel);
            if let Ok(raw) = std::fs::read_to_string(&full) {
                if let Some(spec) = parse_devcontainer_json(rel, &raw) {
                    devcontainers.push(spec);
                }
            }
        }

        // 3. `~/.ssh/config` host parsing
        let ssh_hosts = std::env::var("HOME")
            .ok()
            .map(|h| PathBuf::from(h).join(".ssh/config"))
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|raw| parse_ssh_config(&raw))
            .unwrap_or_default();

        if let Ok(mut st) = self.inner.write() {
            st.socket_detected = socket_detected;
            st.containers = containers;
            st.docker_error = docker_error;
            st.devcontainers = devcontainers;
            st.ssh_hosts = ssh_hosts;
        }
    }

    pub fn action_hook(
        self: &Arc<Self>,
        on_fs_swap: Arc<dyn Fn(Arc<dyn WorkspaceFs>) + Send + Sync>,
    ) -> WorkbenchActionHook {
        let plugin = Arc::clone(self);
        Arc::new(
            move |wb: &mut WorkbenchState, cmd: &str, args: Value| -> Option<Result<Value, String>> {
                match cmd {
                    "remote.refresh" => {
                        plugin.refresh();
                        Some(Ok(json!(true)))
                    }
                    "remote.startContainer" => {
                        let id = args.as_str()?.to_string();
                        if let Some(client) = DockerSocketClient::detect() {
                            if let Err(e) = client.start_container(&id) {
                                wb.notify(NotificationLevel::Error, "Start Container Failed", Some(e.clone()), "strata.remote");
                                return Some(Err(e));
                            }
                        }
                        plugin.refresh();
                        Some(Ok(json!(true)))
                    }
                    "remote.stopContainer" => {
                        let id = args.as_str()?.to_string();
                        if let Some(client) = DockerSocketClient::detect() {
                            if let Err(e) = client.stop_container(&id) {
                                wb.notify(NotificationLevel::Error, "Stop Container Failed", Some(e.clone()), "strata.remote");
                                return Some(Err(e));
                            }
                        }
                        plugin.refresh();
                        Some(Ok(json!(true)))
                    }
                    "remote.attachContainer" => {
                        let id = args.as_str()?.to_string();
                        let name = plugin
                            .inner
                            .read()
                            .ok()
                            .and_then(|s| {
                                s.containers
                                    .iter()
                                    .find(|c| c.id == id || c.short_id == id)
                                    .map(|c| c.name.clone())
                            })
                            .unwrap_or_else(|| id.clone());
                        let fs: Arc<dyn WorkspaceFs> = Arc::new(DockerContainerFs::new(
                            id.clone(),
                            name.clone(),
                            "/".to_string(),
                        ));
                        wb.set_workspace_fs(fs.clone(), Some(format!("Container: {name}")));
                        on_fs_swap(fs);
                        if let Ok(mut st) = plugin.inner.write() {
                            st.attached_container = Some(name.clone());
                        }
                        wb.notify(
                            NotificationLevel::Info,
                            format!("Attached to Container: {name}"),
                            Some("Explorer, Search, Git, and Terminal are now scoped to this container.".into()),
                            "strata.remote",
                        );
                        Some(Ok(json!(name)))
                    }
                    "remote.detach" => {
                        let local_root = plugin
                            .inner
                            .read()
                            .ok()
                            .map(|s| s.local_root.clone())
                            .unwrap_or_else(|| PathBuf::from("."));
                        let fs: Arc<dyn WorkspaceFs> = Arc::new(LocalFs::new(&local_root));
                        wb.set_workspace_fs(fs.clone(), None);
                        on_fs_swap(fs);
                        if let Ok(mut st) = plugin.inner.write() {
                            st.attached_container = None;
                        }
                        wb.notify(
                            NotificationLevel::Info,
                            "Detached from Remote — returned to Local Workspace",
                            None,
                            "strata.remote",
                        );
                        Some(Ok(json!(true)))
                    }
                    _ => None,
                }
            },
        )
    }
}
