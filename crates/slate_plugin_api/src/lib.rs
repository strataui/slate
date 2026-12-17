//! Slate Plugin API: Manifests, Capabilities, Declarative Views, Disposables, and WASM ABI.

pub mod manifest;
pub mod view;
pub mod wasm_abi;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use manifest::{
    native_injection_warning, NATIVE_CODE_SUFFIXES,
    ActivationEvent, Capability, ContributedActivityContainer, ContributedCommand,
    ContributedKeybinding, ContributedLanguage, ContributedLsp, ContributedSetting, ContributedTheme,
    ContributedView, PluginContributes, PluginManifest, RuntimeKind,
};
pub use view::{PluginActionButton, PluginViewNode};
pub use wasm_abi::{
    WasmHostCall, WasmHostReply, WasmPluginRequest, WasmPluginResponse, WasmSyntaxToken,
};

/// Alignment side for a status bar item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatusBarAlignment {
    Left,
    Right,
}

/// Dynamic item rendered inside Slate's 22px bottom Status Bar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusBarItem {
    pub id: String,
    pub source: String,
    pub text: String,
    pub tooltip: Option<String>,
    pub codicon: Option<String>,
    pub command: Option<String>,
    pub alignment: StatusBarAlignment,
    pub priority: i32,
    pub accent_bg: Option<String>,
    pub accent_fg: Option<String>,
}

/// Severity of a diagnostic shown in the bottom `PROBLEMS` panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProblemSeverity {
    Error,
    Warning,
    Info,
    Hint,
}

/// Single workspace problem displayed in the `PROBLEMS` bottom panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProblemEntry {
    pub file_path: String,
    pub line: usize,
    pub col: usize,
    pub severity: ProblemSeverity,
    pub message: String,
    pub source: String,
    pub code: Option<String>,
}

/// Toast notification severity shown in the notifications bell drawer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotificationLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationToast {
    pub id: u64,
    pub level: NotificationLevel,
    pub title: String,
    pub detail: Option<String>,
    pub source: String,
}

/// Tracks every resource registered by a plugin so hot-unload / disable cleans up with zero leaks.
#[derive(Debug, Clone, Default)]
pub struct DisposableBag {
    pub plugin_id: String,
    pub command_ids: Vec<String>,
    pub view_ids: Vec<String>,
    pub container_ids: Vec<String>,
    pub status_bar_ids: Vec<String>,
    pub theme_ids: Vec<String>,
    pub language_ids: Vec<String>,
}

impl DisposableBag {
    pub fn new(plugin_id: impl Into<String>) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            ..Self::default()
        }
    }
}

/// Lifecycle state of a registered extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PluginLifecycle {
    Registered,
    Active,
    Disabled,
    Failed,
}

/// Command execution hook trait implemented by in-process Rust plugins (Explorer, Search,
/// Git, Terminal, Outline/Timeline, Languages, LSP, Debug, Remote, Marketplace).
pub trait StudioPlugin: Send + Sync {
    /// Static manifest describing metadata, capabilities, activation events, and contributions.
    fn manifest(&self) -> PluginManifest;

    /// Called once upon plugin activation.
    fn on_activate(&self) -> Result<(), String> {
        Ok(())
    }

    /// Called before plugin disable/uninstall.
    fn on_deactivate(&self) {}

    /// Executes a command contributed by this plugin.
    fn execute_command(&self, _command: &str, _args: Value) -> Result<Value, String> {
        Err("Command not handled by plugin".to_string())
    }

    /// Renders a declarative view tree for any sidebar/panel view ID contributed by this plugin.
    fn render_view(&self, _view_id: &str) -> Option<PluginViewNode> {
        None
    }

    /// Optional badge count shown on this plugin's Activity Bar container (e.g. Git changed files).
    fn activity_badge(&self) -> Option<String> {
        None
    }

    /// Optional status bar items emitted by this plugin.
    fn status_bar_items(&self) -> Vec<StatusBarItem> {
        Vec::new()
    }

    /// Optional workspace diagnostics emitted by this plugin (e.g. LSP diagnostics).
    fn problems(&self) -> Vec<ProblemEntry> {
        Vec::new()
    }

    /// Periodic poll hook invoked on the workbench frame tick; returns `true` if UI state changed.
    fn poll_background(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_manifest_activation_events_and_capabilities() {
        let mut m = PluginManifest::builtin("strata.git", "Source Control", "Git integration");
        m.capabilities = vec![Capability::FsReadWorkspace, Capability::ProcessSpawn];
        m.activation_events = vec![
            "*".to_string(),
            "onLanguage:rust".to_string(),
            "onCommand:git.commit".to_string(),
            "workspaceContains:Cargo.toml".to_string(),
        ];
        assert!(m.has_capability(Capability::ProcessSpawn));
        assert!(!m.has_capability(Capability::DockerSocket));
        let parsed = m.parsed_activation_events();
        assert_eq!(parsed.len(), 4);
        assert_eq!(parsed[0], ActivationEvent::OnStartup);
        assert_eq!(parsed[1], ActivationEvent::OnLanguage("rust".to_string()));
    }

    #[test]
    fn test_wasm_abi_and_view_node_roundtrip() {
        let node = PluginViewNode::Column {
            gap: 4,
            padding: 6,
            children: vec![PluginViewNode::TreeItem {
                id: "src/main.rs".into(),
                label: "main.rs".into(),
                description: None,
                codicon: None,
                file_icon_path: Some("src/main.rs".into()),
                is_dir: false,
                depth: 1,
                expandable: false,
                expanded: false,
                selected: true,
                dimmed: false,
                label_color: None,
                badge: Some("M".into()),
                badge_color: Some("#e2c08d".into()),
                click_command: Some("workbench.openFile".into()),
                click_args: serde_json::json!("src/main.rs"),
                actions: vec![PluginActionButton::new("add", "Stage", "git.stage", serde_json::json!("src/main.rs"))],
            }],
        };
        let encoded = serde_json::to_string(&node).unwrap();
        let decoded: PluginViewNode = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, node);
    }
}
