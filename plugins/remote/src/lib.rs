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

mod docker;
mod fs;
mod parsers;
mod plugin;
#[cfg(test)]
mod tests;
mod views;

pub use docker::{parse_http_response, ContainerInfo, DockerSocketClient};
pub use fs::DockerContainerFs;
pub use parsers::{parse_devcontainer_json, parse_ssh_config, DevContainerSpec, SshHostEntry};
pub use plugin::RemotePlugin;
