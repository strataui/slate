//! Remote Explorer Plugin (`strata.remote`) for Slate.
//!
//! Features:
//! - Pure-Rust HTTP/1.1 over Unix domain socket Docker / Podman Engine API client
//!   (`GET /containers/json?all=1`, `POST /containers/{id}/start`, `POST /containers/{id}/stop`)
//! - `DockerContainerFs` implementing [`WorkspaceFs`] so Explorer, Search, Git, and Integrated Terminal
//!   transparently browse and execute inside attached containers
//! - `.devcontainer/devcontainer.json` discovery & parser
//! - `~/.ssh/config` host parser
//! - Live Status Bar Remote Pill (`>< Container: ...`) and 1-click Detach back to Local workspace.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use slate_plugin_api::{
    Capability, ContributedActivityContainer, ContributedCommand, ContributedView,
    NotificationLevel, PluginActionButton, PluginContributes, PluginManifest, PluginViewNode,
    StudioPlugin,
};
use slate_workbench::{
    CommandOutput, FsDirEntry, FsEntryKind, FsMetadata, LocalFs, WorkbenchActionHook,
    WorkbenchState, WorkspaceFs,
};

/// Discovered Docker/Podman container metadata from Engine API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContainerInfo {
    pub id: String,
    pub short_id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub status: String,
}

/// Parsed `.devcontainer/devcontainer.json` specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevContainerSpec {
    pub path: String,
    pub name: String,
    pub image: Option<String>,
    pub dockerfile: Option<String>,
    pub workspace_folder: String,
}

/// Parsed `~/.ssh/config` target entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshHostEntry {
    pub alias: String,
    pub hostname: Option<String>,
    pub user: Option<String>,
    pub port: Option<u16>,
}

/// Pure-Rust HTTP/1.1 client speaking to Docker / Podman Engine REST API over Unix domain sockets.
#[derive(Debug, Clone)]
pub struct DockerSocketClient {
    socket_path: PathBuf,
}

impl DockerSocketClient {
    pub fn new(socket_path: impl Into<PathBuf>) -> Self {
        Self {
            socket_path: socket_path.into(),
        }
    }

    /// Probes `$DOCKER_HOST`, `/var/run/docker.sock`, and `$XDG_RUNTIME_DIR/podman/podman.sock`.
    pub fn detect() -> Option<Self> {
        if let Ok(host) = std::env::var("DOCKER_HOST") {
            if let Some(path) = host.strip_prefix("unix://") {
                let p = PathBuf::from(path);
                if p.exists() {
                    return Some(Self::new(p));
                }
            }
        }
        let default_docker = PathBuf::from("/var/run/docker.sock");
        if default_docker.exists() {
            return Some(Self::new(default_docker));
        }
        if let Ok(xdg) = std::env::var("XDG_RUNTIME_DIR") {
            let podman = PathBuf::from(xdg).join("podman/podman.sock");
            if podman.exists() {
                return Some(Self::new(podman));
            }
        }
        None
    }

    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }

    /// Performs a raw HTTP/1.1 request over the Unix socket and returns `(status_code, body)`.
    #[cfg(unix)]
    pub fn http_request(&self, method: &str, path: &str) -> Result<(u16, String), String> {
        use std::os::unix::net::UnixStream;

        let mut stream = UnixStream::connect(&self.socket_path)
            .map_err(|e| format!("Cannot connect to {}: {e}", self.socket_path.display()))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

        let req = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nUser-Agent: slate/0.1\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
        );
        stream
            .write_all(req.as_bytes())
            .and_then(|_| stream.flush())
            .map_err(|e| format!("Docker socket write error: {e}"))?;

        let mut raw = Vec::new();
        stream
            .read_to_end(&mut raw)
            .map_err(|e| format!("Docker socket read error: {e}"))?;
        parse_http_response(&raw)
    }

    #[cfg(not(unix))]
    pub fn http_request(&self, _method: &str, _path: &str) -> Result<(u16, String), String> {
        Err("Unix domain sockets are unavailable on this platform".to_string())
    }

    /// Lists all containers (`GET /containers/json?all=1`).
    pub fn list_containers(&self) -> Result<Vec<ContainerInfo>, String> {
        let (status, body) = self.http_request("GET", "/containers/json?all=1")?;
        if status >= 400 {
            return Err(format!("Docker API returned HTTP {status}: {body}"));
        }
        let arr: Vec<Value> = serde_json::from_str(&body)
            .map_err(|e| format!("Invalid Docker JSON response: {e}"))?;
        let mut out = Vec::new();
        for item in arr {
            let id = item
                .get("Id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let short_id: String = id.chars().take(12).collect();
            let name = item
                .get("Names")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(Value::as_str)
                .map(|s| s.trim_start_matches('/').to_string())
                .unwrap_or_else(|| short_id.clone());
            let image = item
                .get("Image")
                .and_then(Value::as_str)
                .unwrap_or("<image>")
                .to_string();
            let state = item
                .get("State")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            let status_txt = item
                .get("Status")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            out.push(ContainerInfo {
                id,
                short_id,
                name,
                image,
                state,
                status: status_txt,
            });
        }
        Ok(out)
    }

    pub fn start_container(&self, id: &str) -> Result<(), String> {
        let (status, body) = self.http_request("POST", &format!("/containers/{id}/start"))?;
        if status >= 400 && status != 304 {
            return Err(format!("Failed to start container ({status}): {body}"));
        }
        Ok(())
    }

    pub fn stop_container(&self, id: &str) -> Result<(), String> {
        let (status, body) = self.http_request("POST", &format!("/containers/{id}/stop"))?;
        if status >= 400 && status != 304 {
            return Err(format!("Failed to stop container ({status}): {body}"));
        }
        Ok(())
    }
}

/// Parses an HTTP/1.1 response (supporting both `Content-Length` and `Transfer-Encoding: chunked`).
pub fn parse_http_response(raw: &[u8]) -> Result<(u16, String), String> {
    let sep = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "Malformed HTTP response (missing header separator)".to_string())?;
    let header_str = String::from_utf8_lossy(&raw[..sep]);
    let status = header_str
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(500);
    let is_chunked = header_str.lines().any(|l| {
        let low = l.to_ascii_lowercase();
        low.starts_with("transfer-encoding:") && low.contains("chunked")
    });
    let body_bytes = &raw[sep + 4..];
    let body = if is_chunked {
        decode_chunked_body(body_bytes)
    } else {
        String::from_utf8_lossy(body_bytes).to_string()
    };
    Ok((status, body))
}

fn decode_chunked_body(mut data: &[u8]) -> String {
    let mut out = Vec::new();
    while !data.is_empty() {
        let Some(crlf) = data.windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let size_hex = String::from_utf8_lossy(&data[..crlf]);
        let size_hex = size_hex.split(';').next().unwrap_or("").trim();
        let Ok(len) = usize::from_str_radix(size_hex, 16) else {
            break;
        };
        data = &data[crlf + 2..];
        if len == 0 {
            break;
        }
        let take = len.min(data.len());
        out.extend_from_slice(&data[..take]);
        data = &data[take..];
        if data.starts_with(b"\r\n") {
            data = &data[2..];
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

/// [`WorkspaceFs`] implementation proxying file operations and shell execution into a live
/// Docker/Podman container via `docker exec`.
pub struct DockerContainerFs {
    container_id: String,
    container_name: String,
    workspace_dir: String,
    cli: String,
}

impl DockerContainerFs {
    pub fn new(container_id: String, container_name: String, workspace_dir: String) -> Self {
        Self {
            container_id,
            container_name,
            workspace_dir,
            cli: "docker".to_string(),
        }
    }

    fn resolve_remote(&self, rel: &str) -> String {
        let clean = rel.trim_start_matches('/');
        if clean.is_empty() {
            self.workspace_dir.clone()
        } else {
            format!("{}/{}", self.workspace_dir.trim_end_matches('/'), clean)
        }
    }

    fn exec_sh(&self, script: &str) -> Result<CommandOutput, String> {
        let out = Command::new(&self.cli)
            .args(["exec", &self.container_id, "sh", "-c", script])
            .output()
            .map_err(|e| format!("docker exec failed: {e}"))?;
        Ok(CommandOutput {
            stdout: String::from_utf8_lossy(&out.stdout).to_string(),
            stderr: String::from_utf8_lossy(&out.stderr).to_string(),
            exit_code: out.status.code().unwrap_or(-1),
        })
    }
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

impl WorkspaceFs for DockerContainerFs {
    fn is_remote(&self) -> bool {
        true
    }

    fn display_label(&self) -> String {
        format!("Container: {}", self.container_name)
    }

    fn root_path(&self) -> &str {
        &self.workspace_dir
    }

    fn list_dir(&self, rel_path: &str) -> Result<Vec<FsDirEntry>, String> {
        let dir = self.resolve_remote(rel_path);
        let cmd = format!(
            "cd {} && for f in * .*; do [ \"$f\" = \".\" ] || [ \"$f\" = \"..\" ] || [ ! -e \"$f\" ] && continue; if [ -d \"$f\" ]; then printf 'D\\t%s\\n' \"$f\"; else printf 'F\\t%s\\n' \"$f\"; fi; done",
            shell_quote(&dir)
        );
        let res = self.exec_sh(&cmd)?;
        let mut entries = Vec::new();
        for line in res.stdout.lines() {
            let Some((kind_tag, name)) = line.split_once('\t') else {
                continue;
            };
            let rel = if rel_path.is_empty() {
                name.to_string()
            } else {
                format!("{}/{}", rel_path.trim_end_matches('/'), name)
            };
            entries.push(FsDirEntry {
                name: name.to_string(),
                rel_path: rel,
                kind: if kind_tag == "D" {
                    FsEntryKind::Directory
                } else {
                    FsEntryKind::File
                },
                size_bytes: 0,
            });
        }
        entries.sort_by(|a, b| {
            let ak = matches!(a.kind, FsEntryKind::File);
            let bk = matches!(b.kind, FsEntryKind::File);
            ak.cmp(&bk)
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        Ok(entries)
    }

    fn read_file(&self, rel_path: &str) -> Result<String, String> {
        let p = self.resolve_remote(rel_path);
        let res = self.exec_sh(&format!("cat {}", shell_quote(&p)))?;
        if res.success() {
            Ok(res.stdout)
        } else {
            Err(res.stderr)
        }
    }

    fn write_file(&self, rel_path: &str, contents: &str) -> Result<(), String> {
        let p = self.resolve_remote(rel_path);
        let mut child = Command::new(&self.cli)
            .args([
                "exec",
                "-i",
                &self.container_id,
                "sh",
                "-c",
                &format!("cat > {}", shell_quote(&p)),
            ])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("docker exec write failed: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(contents.as_bytes())
                .map_err(|e| format!("write stdin failed: {e}"))?;
        }
        let st = child.wait().map_err(|e| e.to_string())?;
        if st.success() {
            Ok(())
        } else {
            Err("docker exec write exited non-zero".to_string())
        }
    }

    fn mkdir_all(&self, rel_path: &str) -> Result<(), String> {
        let p = self.resolve_remote(rel_path);
        let res = self.exec_sh(&format!("mkdir -p {}", shell_quote(&p)))?;
        if res.success() { Ok(()) } else { Err(res.stderr) }
    }

    fn delete(&self, rel_path: &str) -> Result<(), String> {
        let p = self.resolve_remote(rel_path);
        let res = self.exec_sh(&format!("rm -rf {}", shell_quote(&p)))?;
        if res.success() { Ok(()) } else { Err(res.stderr) }
    }

    fn rename(&self, from_rel: &str, to_rel: &str) -> Result<(), String> {
        let a = self.resolve_remote(from_rel);
        let b = self.resolve_remote(to_rel);
        let res = self.exec_sh(&format!("mv {} {}", shell_quote(&a), shell_quote(&b)))?;
        if res.success() { Ok(()) } else { Err(res.stderr) }
    }

    fn stat(&self, rel_path: &str) -> Result<FsMetadata, String> {
        let p = self.resolve_remote(rel_path);
        let res = self.exec_sh(&format!(
            "if [ -d {q} ]; then echo D; elif [ -f {q} ]; then echo F; else exit 1; fi",
            q = shell_quote(&p)
        ))?;
        if !res.success() {
            return Err(format!("Path not found in container: {p}"));
        }
        Ok(FsMetadata {
            kind: if res.stdout.trim() == "D" {
                FsEntryKind::Directory
            } else {
                FsEntryKind::File
            },
            size_bytes: 0,
            modified_epoch_secs: 0,
        })
    }

    fn run_command(&self, program: &str, args: &[&str]) -> Result<CommandOutput, String> {
        let mut full = vec!["exec", "-w", &self.workspace_dir, &self.container_id, program];
        full.extend_from_slice(args);
        let out = Command::new(&self.cli)
            .args(&full)
            .output()
            .map_err(|e| format!("docker exec `{program}` failed: {e}"))?;
        Ok(CommandOutput {
            stdout: String::from_utf8_lossy(&out.stdout).to_string(),
            stderr: String::from_utf8_lossy(&out.stderr).to_string(),
            exit_code: out.status.code().unwrap_or(-1),
        })
    }
}

/// Parses `.devcontainer/devcontainer.json` content (tolerating JSONC `//` line comments).
pub fn parse_devcontainer_json(path: &str, raw: &str) -> Option<DevContainerSpec> {
    let cleaned: String = raw
        .lines()
        .map(|line| {
            // Strip simple full-line or trailing `//` comments outside quotes.
            if let Some(pos) = line.find("//") {
                let prefix = &line[..pos];
                if prefix.matches('"').count() % 2 == 0 {
                    return prefix;
                }
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n");
    let val: Value = serde_json::from_str(&cleaned).ok()?;
    let name = val
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Dev Container")
        .to_string();
    let image = val.get("image").and_then(Value::as_str).map(str::to_string);
    let dockerfile = val
        .get("build")
        .and_then(|b| b.get("dockerfile"))
        .and_then(Value::as_str)
        .or_else(|| val.get("dockerFile").and_then(Value::as_str))
        .map(str::to_string);
    let workspace_folder = val
        .get("workspaceFolder")
        .and_then(Value::as_str)
        .unwrap_or("/workspace")
        .to_string();
    Some(DevContainerSpec {
        path: path.to_string(),
        name,
        image,
        dockerfile,
        workspace_folder,
    })
}

/// Parses OpenSSH config text (`~/.ssh/config`) into structured host entries.
pub fn parse_ssh_config(raw: &str) -> Vec<SshHostEntry> {
    let mut hosts: Vec<SshHostEntry> = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let key = parts.next().unwrap_or("").to_ascii_lowercase();
        let val = parts.next().unwrap_or("").trim();
        if val.is_empty() {
            continue;
        }
        match key.as_str() {
            "host" => {
                for alias in val.split_whitespace() {
                    if !alias.contains('*') && !alias.contains('?') {
                        hosts.push(SshHostEntry {
                            alias: alias.to_string(),
                            hostname: None,
                            user: None,
                            port: None,
                        });
                    }
                }
            }
            "hostname" => {
                if let Some(last) = hosts.last_mut() {
                    last.hostname = Some(val.to_string());
                }
            }
            "user" => {
                if let Some(last) = hosts.last_mut() {
                    last.user = Some(val.to_string());
                }
            }
            "port" => {
                if let Some(last) = hosts.last_mut() {
                    last.port = val.parse().ok();
                }
            }
            _ => {}
        }
    }
    hosts
}

struct RemoteState {
    local_root: PathBuf,
    socket_detected: Option<String>,
    containers: Vec<ContainerInfo>,
    docker_error: Option<String>,
    devcontainers: Vec<DevContainerSpec>,
    ssh_hosts: Vec<SshHostEntry>,
    attached_container: Option<String>,
}

/// Internal Remote Explorer plugin (`strata.remote`).
pub struct RemotePlugin {
    inner: RwLock<RemoteState>,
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
        Arc::new(move |wb: &mut WorkbenchState, cmd: &str, args: Value| -> Option<Result<Value, String>> {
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
        })
    }
}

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
            "remote.containers" => {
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
                Some(PluginViewNode::Column {
                    gap: 4,
                    padding: 6,
                    children: kids,
                })
            }
            "remote.devcontainers" => {
                if st.devcontainers.is_empty() {
                    return Some(PluginViewNode::Text {
                        text: "No .devcontainer/devcontainer.json in workspace.".into(),
                        muted: true,
                        mono: false,
                        bold: false,
                        color: None,
                    });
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
                Some(PluginViewNode::Column {
                    gap: 2,
                    padding: 6,
                    children: kids,
                })
            }
            "remote.ssh" => {
                if st.ssh_hosts.is_empty() {
                    return Some(PluginViewNode::Text {
                        text: "No hosts defined in ~/.ssh/config.".into(),
                        muted: true,
                        mono: false,
                        bold: false,
                        color: None,
                    });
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
                Some(PluginViewNode::Column {
                    gap: 2,
                    padding: 6,
                    children: kids,
                })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn pure_rust_docker_unix_socket_client_parses_chunked_containers() {
        use std::os::unix::net::UnixListener;

        let sock = std::env::temp_dir().join(format!(
            "strata_mock_docker_{}.sock",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&sock);
        let listener = UnixListener::bind(&sock).expect("bind mock docker unix socket");

        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().expect("accept");
                let mut req_buf = [0u8; 1024];
                let n = stream.read(&mut req_buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&req_buf[..n]);
                if req.starts_with("GET /containers/json") {
                    let body = r#"[{"Id":"abcdef1234567890","Names":["/strata-dev-box"],"Image":"rust:1.98-slim","State":"running","Status":"Up 12 minutes"}]"#;
                    let chunk = format!("{:x}\r\n{}\r\n0\r\n\r\n", body.len(), body);
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n{chunk}"
                    );
                    let _ = stream.write_all(resp.as_bytes());
                } else if req.starts_with("POST /containers/abcdef1234567890/start") {
                    let _ = stream.write_all(b"HTTP/1.1 204 No Content\r\n\r\n");
                }
            }
        });

        let client = DockerSocketClient::new(&sock);
        let list = client.list_containers().expect("list containers");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "strata-dev-box");
        assert_eq!(list[0].state, "running");
        assert_eq!(list[0].image, "rust:1.98-slim");

        client
            .start_container("abcdef1234567890")
            .expect("start container");

        server.join().unwrap();
        let _ = std::fs::remove_file(&sock);
    }

    #[test]
    fn parses_devcontainer_jsonc_and_ssh_config() {
        let devc = r#"{
            // Strata Rust DevContainer
            "name": "Strata Rust Workspace",
            "image": "mcr.microsoft.com/devcontainers/rust:1",
            "workspaceFolder": "/workspaces/editor"
        }"#;
        let spec = parse_devcontainer_json(".devcontainer/devcontainer.json", devc)
            .expect("devcontainer parsed");
        assert_eq!(spec.name, "Strata Rust Workspace");
        assert_eq!(spec.workspace_folder, "/workspaces/editor");

        let ssh = r#"
# Dev servers
Host build-box
    HostName 10.0.0.42
    User builder
    Port 2222

Host *
    ForwardAgent no
"#;
        let hosts = parse_ssh_config(ssh);
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].alias, "build-box");
        assert_eq!(hosts[0].hostname.as_deref(), Some("10.0.0.42"));
        assert_eq!(hosts[0].user.as_deref(), Some("builder"));
        assert_eq!(hosts[0].port, Some(2222));
    }
}
