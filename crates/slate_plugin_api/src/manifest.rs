//! Declarative Plugin Manifest (`manifest.json`), Capabilities, Activation Events, and Contribution Points.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Granular permission capability declared by a plugin in `manifest.json` and enforced by `PluginHost`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Capability {
    FsReadWorkspace,
    FsWriteWorkspace,
    FsReadOutsideWorkspace,
    ProcessSpawn,
    TerminalExec,
    NetworkHttp,
    DockerSocket,
    EditorDecorations,
    LanguageProvider,
    DebugAdapter,
    Keybindings,
    Settings,
    StatusBar,
    SidebarViews,
    Themes,
    Commands,
}

impl Capability {
    pub const fn label(self) -> &'static str {
        match self {
            Self::FsReadWorkspace => "Read Workspace Files",
            Self::FsWriteWorkspace => "Write Workspace Files",
            Self::FsReadOutsideWorkspace => "Read Files Outside Workspace",
            Self::ProcessSpawn => "Spawn Subprocesses",
            Self::TerminalExec => "Execute Terminal Shells",
            Self::NetworkHttp => "Network HTTP Access",
            Self::DockerSocket => "Docker/Podman Container Socket",
            Self::EditorDecorations => "Editor Decorations & Popups",
            Self::LanguageProvider => "Language Syntax & LSP",
            Self::DebugAdapter => "Debug Adapter Protocol",
            Self::Keybindings => "Register Keybindings",
            Self::Settings => "Register Settings",
            Self::StatusBar => "Status Bar Items",
            Self::SidebarViews => "Sidebar & Panel Views",
            Self::Themes => "Color & Icon Themes",
            Self::Commands => "Register Commands",
        }
    }
}

/// Runtime execution model of an extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum RuntimeKind {
    /// Compiled-in internal Rust plugin (Explorer, Search, Git, Terminal, LSP, Debug, Remote, Marketplace).
    Builtin,
    /// Sandboxed WebAssembly module (`plugin.wasm`) loaded dynamically from `.slx` via `wasmtime`.
    Wasm,
    /// Pure declarative JSON/grammar/theme/icon pack requiring zero code execution.
    #[default]
    Declarative,
    /// Sandboxed Lua 5.4 script (`main.lua`) with a capability-checked `slate` API.
    Lua,
    /// Out-of-process stdio JSON-RPC helper (e.g. LSP server / DAP adapter bridge).
    ExternalProcess,
}

/// Lazy activation trigger controlling when a plugin starts up.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ActivationEvent {
    /// Activate eagerly when Slate launches (`"*"`).
    OnStartup,
    /// Activate when a file of the specified language ID is opened (`"onLanguage:rust"`).
    OnLanguage(String),
    /// Activate on demand when a contributed command is invoked (`"onCommand:..."`).
    OnCommand(String),
    /// Activate when a sidebar/panel view becomes visible (`"onView:..."`).
    OnView(String),
    /// Activate when workspace contains a file (e.g. `"Cargo.toml"`, `".devcontainer/devcontainer.json"`).
    OnWorkspaceContains(String),
    /// Activate when a debug session of this type starts.
    OnDebugType(String),
    /// Activate when attaching to a remote authority (`"docker"`, `"ssh"`).
    OnRemoteAuthority(String),
}

impl ActivationEvent {
    /// Parses standard activation strings (`"*"`, `"onLanguage:rust"`, `"onCommand:foo.bar"`, etc.).
    pub fn parse_str(s: &str) -> Option<Self> {
        let trimmed = s.trim();
        if trimmed == "*" || trimmed == "onStartupFinished" {
            return Some(Self::OnStartup);
        }
        let (prefix, arg) = trimmed.split_once(':')?;
        match prefix {
            "onLanguage" => Some(Self::OnLanguage(arg.to_string())),
            "onCommand" => Some(Self::OnCommand(arg.to_string())),
            "onView" => Some(Self::OnView(arg.to_string())),
            "workspaceContains" => Some(Self::OnWorkspaceContains(arg.to_string())),
            "onDebug" => Some(Self::OnDebugType(arg.to_string())),
            "onRemoteAuthority" => Some(Self::OnRemoteAuthority(arg.to_string())),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContributedCommand {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub when: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContributedKeybinding {
    pub key: String,
    pub command: String,
    #[serde(default)]
    pub when: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContributedActivityContainer {
    pub id: String,
    pub title: String,
    pub icon: String,
    #[serde(default)]
    pub order: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContributedView {
    pub id: String,
    pub container_id: String,
    pub title: String,
    #[serde(default)]
    pub order: i32,
    #[serde(default)]
    pub when: Option<String>,
    #[serde(default)]
    pub default_collapsed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContributedLanguage {
    pub id: String,
    pub display_name: String,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub filenames: Vec<String>,
    #[serde(default)]
    pub line_comment: Option<String>,
    #[serde(default)]
    pub grammar_path: Option<String>,
    #[serde(default)]
    pub lsp_command: Option<String>,
    #[serde(default)]
    pub lsp_args: Vec<String>,
}

/// Language server contributed by an extension. Installing the extension installs and enables
/// the server; uninstalling or disabling it shuts the server down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContributedLsp {
    pub language: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub root_markers: Vec<String>,
    /// How to obtain the server binary when it is not on `$PATH`:
    /// `managed` (built-in installer), `npm:<pkg>`, `cargo:<crate>`, `go:<module>`, `pip:<pkg>`.
    #[serde(default)]
    pub install_method: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContributedTheme {
    pub id: String,
    pub label: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContributedSetting {
    pub key: String,
    pub title: String,
    pub description: String,
    pub category: String,
    pub default: Value,
}

/// Static declarative contribution points declared in `manifest.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PluginContributes {
    #[serde(default)]
    pub commands: Vec<ContributedCommand>,
    #[serde(default)]
    pub keybindings: Vec<ContributedKeybinding>,
    #[serde(default)]
    pub activity_containers: Vec<ContributedActivityContainer>,
    #[serde(default)]
    pub views: Vec<ContributedView>,
    #[serde(default)]
    pub languages: Vec<ContributedLanguage>,
    #[serde(default)]
    pub themes: Vec<ContributedTheme>,
    #[serde(default)]
    pub icon_themes: Vec<ContributedTheme>,
    #[serde(default)]
    pub settings: Vec<ContributedSetting>,
    #[serde(default)]
    pub lsp: Vec<ContributedLsp>,
}

/// Complete extension manifest stored as `manifest.json` inside every `.slx` bundle and
/// declared by every internal Slate plugin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginManifest {
    /// Globally unique extension ID (`"publisher.name"`, e.g. `"strata.explorer"`).
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub runtime: RuntimeKind,
    /// Relative path inside `.slx` to WASM entry module (e.g. `"plugin.wasm"`).
    #[serde(default)]
    pub entry: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub capabilities: Vec<Capability>,
    #[serde(default)]
    pub activation_events: Vec<String>,
    #[serde(default)]
    pub contributes: PluginContributes,
}

impl PluginManifest {
    pub fn builtin(id: &str, name: &str, description: &str) -> Self {
        Self {
            id: id.to_string(),
            name: name.to_string(),
            publisher: "strata".to_string(),
            version: "0.1.0".to_string(),
            description: description.to_string(),
            categories: vec!["Built-in".to_string()],
            runtime: RuntimeKind::Builtin,
            entry: None,
            icon: None,
            capabilities: Vec::new(),
            activation_events: vec!["*".to_string()],
            contributes: PluginContributes::default(),
        }
    }

    pub fn has_capability(&self, cap: Capability) -> bool {
        self.capabilities.contains(&cap)
    }

    pub fn parsed_activation_events(&self) -> Vec<ActivationEvent> {
        self.activation_events
            .iter()
            .filter_map(|s| ActivationEvent::parse_str(s))
            .collect()
    }
}

/// File extensions of native machine-code libraries. Extensions may never ship these:
/// Slate does not load native code into its process.
pub const NATIVE_CODE_SUFFIXES: &[&str] = &[".so", ".dylib", ".dll", ".pyd", ".node", ".rlib", ".a", ".o", ".exe"];

/// Returns a user-facing warning when an extension attempts direct native/Rust code injection,
/// either by declaring a native runtime or by bundling a native library.
pub fn native_injection_warning<'a>(
    declared_runtime: Option<&str>,
    file_names: impl IntoIterator<Item = &'a str>,
) -> Option<String> {
    const GUIDANCE: &str = "Slate does not load native or Rust code into the editor process. \
Extensions must be written as declarative JSON, sandboxed Lua (main.lua) or sandboxed WebAssembly.";
    if let Some(rt) = declared_runtime {
        let rt = rt.trim().to_ascii_lowercase();
        if matches!(rt.as_str(), "native" | "rust" | "dylib" | "cdylib" | "binary") {
            return Some(format!("Blocked extension: runtime \"{rt}\" is not allowed. {GUIDANCE}"));
        }
    }
    for name in file_names {
        let lower = name.to_ascii_lowercase();
        if NATIVE_CODE_SUFFIXES.iter().any(|s| lower.ends_with(s)) {
            return Some(format!("Blocked extension: it bundles native code ('{name}'). {GUIDANCE}"));
        }
    }
    None
}
