//! Serializable Declarative UI Tree (`PluginViewNode`) for Sidebar, Panel, and Custom Views.
//!
//! Both internal Rust plugins and sandboxed WebAssembly plugins emit `PluginViewNode` trees
//! which the workbench renders with native theme styling, Codicons, File Icons, and interactive
//! command dispatch — zero raw DOM/unsafe HTML required.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Compact inline action button rendered on the right edge of a tree row or section header.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginActionButton {
    pub icon: String,
    pub tooltip: String,
    pub command: String,
    #[serde(default)]
    pub args: Value,
}

impl PluginActionButton {
    pub fn new(icon: &str, tooltip: &str, command: &str, args: Value) -> Self {
        Self {
            icon: icon.to_string(),
            tooltip: tooltip.to_string(),
            command: command.to_string(),
            args,
        }
    }
}

/// Declarative UI primitive rendered inside Sidebar views, Bottom Panel views, or detail tabs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum PluginViewNode {
    Column {
        #[serde(default)]
        gap: u8,
        #[serde(default)]
        padding: u8,
        children: Vec<PluginViewNode>,
    },
    Row {
        #[serde(default)]
        gap: u8,
        #[serde(default)]
        padding: u8,
        children: Vec<PluginViewNode>,
    },
    Text {
        text: String,
        #[serde(default)]
        muted: bool,
        #[serde(default)]
        mono: bool,
        #[serde(default)]
        bold: bool,
        #[serde(default)]
        color: Option<String>,
    },
    TreeItem {
        id: String,
        label: String,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        codicon: Option<String>,
        #[serde(default)]
        file_icon_path: Option<String>,
        #[serde(default)]
        is_dir: bool,
        #[serde(default)]
        depth: u8,
        #[serde(default)]
        expandable: bool,
        #[serde(default)]
        expanded: bool,
        #[serde(default)]
        selected: bool,
        #[serde(default)]
        dimmed: bool,
        #[serde(default)]
        label_color: Option<String>,
        #[serde(default)]
        badge: Option<String>,
        #[serde(default)]
        badge_color: Option<String>,
        #[serde(default)]
        click_command: Option<String>,
        #[serde(default)]
        click_args: Value,
        #[serde(default)]
        actions: Vec<PluginActionButton>,
    },
    Button {
        label: String,
        #[serde(default)]
        codicon: Option<String>,
        #[serde(default)]
        primary: bool,
        command: String,
        #[serde(default)]
        args: Value,
        #[serde(default)]
        tooltip: Option<String>,
    },
    Input {
        id: String,
        placeholder: String,
        value: String,
        #[serde(default)]
        change_command: Option<String>,
        #[serde(default)]
        submit_command: Option<String>,
    },
    SearchInput {
        id: String,
        placeholder: String,
        value: String,
        #[serde(default)]
        filter_active: bool,
        #[serde(default)]
        change_command: Option<String>,
        #[serde(default)]
        submit_command: Option<String>,
        #[serde(default)]
        clear_command: Option<String>,
        #[serde(default)]
        filter_command: Option<String>,
    },
    ExtensionCard {
        id: String,
        name: String,
        description: String,
        publisher: String,
        #[serde(default)]
        verified: bool,
        #[serde(default)]
        meta: Option<String>,
        #[serde(default)]
        downloads: Option<String>,
        #[serde(default)]
        icon_monogram: Option<String>,
        #[serde(default)]
        icon_codicon: Option<String>,
        #[serde(default)]
        icon_bg: Option<String>,
        #[serde(default)]
        installed: bool,
        #[serde(default)]
        installing: bool,
        #[serde(default)]
        click_command: Option<String>,
        #[serde(default)]
        click_args: Value,
        #[serde(default)]
        action_command: Option<String>,
        #[serde(default)]
        action_args: Value,
        #[serde(default)]
        action_tooltip: Option<String>,
    },
    Badge {
        text: String,
        #[serde(default)]
        color: Option<String>,
    },
    CodeBlock {
        text: String,
    },
    Divider,
    EmptyState {
        title: String,
        #[serde(default)]
        subtitle: Option<String>,
        #[serde(default)]
        action_label: Option<String>,
        #[serde(default)]
        action_command: Option<String>,
    },
}
