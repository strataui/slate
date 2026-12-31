use serde::{Deserialize, Serialize};
use serde_json::Value;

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
