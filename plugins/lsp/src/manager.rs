use std::collections::{HashMap, HashSet};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use slate_plugin_api::{Capability, ContributedLsp, PluginManifest, ProblemEntry, StudioPlugin};
use strata_editor::{LanguageId, LanguageRegistry, LspInstaller, ManagedLspServer};

use super::client::LspClient;
use super::providers::SlateLspProvider;

/// Declarative LSP server specification registered by language extensions (`contributes.lsp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredLspServer {
    pub language_id: String,
    pub command: String,
    pub args: Vec<String>,
    /// Extension-declared install strategy (`managed`, `npm:<pkg>`, `cargo:<crate>`, ...).
    pub install_method: Option<String>,
}

/// Generic LSP Manager Plugin coordinating per-language [`LspClient`] connections
/// and automated language server downloads into Slate's application data directory.
pub struct LspPlugin {
    clients: Arc<Mutex<HashMap<String, Arc<LspClient>>>>,
    server_configs: Arc<Mutex<HashMap<String, RegisteredLspServer>>>,
    installer: LspInstaller,
    install_status: Arc<Mutex<HashMap<ManagedLspServer, String>>>,
    external_status: Arc<Mutex<HashMap<String, String>>>,
    spawning: Arc<Mutex<HashSet<String>>>,
    sync_state: Mutex<HashMap<String, (u64, u64)>>,
    saved_sent: Mutex<HashMap<String, u64>>,
    registered_provider_langs: Mutex<HashSet<String>>,
}

impl LspPlugin {
    /// Creates a new `LspPlugin` storing managed language servers in Slate's OS-standard
    /// app-data directory (`~/.local/share/slate/lsp` on Linux, `~/Library/Application Support/slate/lsp`
    /// on macOS, `%LOCALAPPDATA%\slate\lsp` on Windows).
    pub fn new() -> Arc<Self> {
        Self::with_installer(LspInstaller::for_app("slate"))
    }

    /// Creates a new `LspPlugin` backed by an explicit application data directory.
    pub fn with_app_data_dir(app_data_dir: impl Into<std::path::PathBuf>) -> Arc<Self> {
        Self::with_installer(LspInstaller::new(app_data_dir))
    }

    /// Creates a new `LspPlugin` caching managed language servers in `cache_dir`.
    pub fn with_cache_dir(cache_dir: impl Into<std::path::PathBuf>) -> Arc<Self> {
        Self::with_installer(LspInstaller::new(cache_dir))
    }

    /// Directory where managed language servers are cached.
    pub fn cache_dir(&self) -> &std::path::Path {
        self.installer.app_data_dir()
    }

    /// Creates a new `LspPlugin` with a custom [`LspInstaller`].
    pub fn with_installer(installer: LspInstaller) -> Arc<Self> {
        Arc::new(Self {
            clients: Arc::new(Mutex::new(HashMap::new())),
            server_configs: Arc::new(Mutex::new(HashMap::new())),
            installer,
            install_status: Arc::new(Mutex::new(HashMap::new())),
            external_status: Arc::new(Mutex::new(HashMap::new())),
            spawning: Arc::new(Mutex::new(HashSet::new())),
            sync_state: Mutex::new(HashMap::new()),
            saved_sent: Mutex::new(HashMap::new()),
            registered_provider_langs: Mutex::new(HashSet::new()),
        })
    }

    /// Returns the managed [`LspInstaller`] targeting Slate's app-data directory.
    pub fn installer(&self) -> &LspInstaller {
        &self.installer
    }

    /// Returns the latest installation status message for `server`, if an install was triggered.
    pub fn install_status(&self, server: ManagedLspServer) -> Option<String> {
        self.install_status.lock().ok()?.get(&server).cloned()
    }

    /// Triggers a non-blocking background download of `server` into Slate's app-data directory
    /// if it is not already installed.
    pub fn install_server_async(&self, server: ManagedLspServer) -> bool {
        if self.installer.is_installed(server) {
            return false;
        }
        {
            let Ok(mut st) = self.install_status.lock() else {
                return false;
            };
            if st
                .get(&server)
                .is_some_and(|s| s.starts_with("Installing") || s.starts_with("Downloading"))
            {
                return false;
            }
            st.insert(
                server,
                format!("Downloading {}...", server.display_name()),
            );
        }
        let st_prog = Arc::clone(&self.install_status);
        let prog_cb = Arc::new(move |p: strata_editor::LspInstallProgress| {
            if let Ok(mut st) = st_prog.lock() {
                st.insert(p.server, p.stage);
            }
        });
        let st_done = Arc::clone(&self.install_status);
        self.installer
            .install_async(server, Some(prog_cb), move |res| {
                if let Ok(mut st) = st_done.lock() {
                    match res {
                        Ok(path) => {
                            st.insert(server, format!("Installed ({})", path.display()));
                        }
                        Err(err) => {
                            st.insert(server, format!("Failed: {err}"));
                        }
                    }
                }
            });
        true
    }

    /// Triggers non-blocking background downloads into Slate's app-data directory for all
    /// built-in managed language servers (`Python`, `C/C++`, `Rust`, `TypeScript`) that are not
    /// yet installed on `$PATH` or in Slate's app-data.
    pub fn ensure_managed_servers_async(&self) {
        for &server in ManagedLspServer::ALL {
            let _ = self.install_server_async(server);
        }
    }

    /// Registers a language extension's `contributes.lsp` launch configuration.
    pub fn register_server_config(&self, language_id: &str, command: &str, args: Vec<String>) {
        if let Ok(mut cfgs) = self.server_configs.lock() {
            cfgs.insert(
                language_id.to_ascii_lowercase(),
                RegisteredLspServer {
                    language_id: language_id.to_ascii_lowercase(),
                    command: command.to_string(),
                    args,
                    install_method: None,
                },
            );
        }
    }

    /// Shuts down the running client for `language_id` (if any), clears its diagnostics and
    /// removes its launch configuration. Called when an LSP extension is uninstalled/disabled.
    pub fn unregister_server_config(&self, language_id: &str) {
        let key = language_id.to_ascii_lowercase();
        if let Ok(mut cfgs) = self.server_configs.lock() {
            cfgs.remove(&key);
        }
        let client = self.clients.lock().ok().and_then(|mut m| m.remove(&key));
        if let Some(c) = client {
            c.shutdown();
        }
    }

    /// Installs (in the background) and enables the language server contributed by an LSP
    /// extension. Installing the extension is the *only* way a language server becomes active.
    pub fn install_and_enable_extension_lsp(&self, spec: &ContributedLsp) {
        let key = spec.language.to_ascii_lowercase();
        if let Ok(mut cfgs) = self.server_configs.lock() {
            cfgs.insert(
                key.clone(),
                RegisteredLspServer {
                    language_id: key.clone(),
                    command: spec.command.clone(),
                    args: spec.args.clone(),
                    install_method: spec.install_method.clone(),
                },
            );
        }
        if let Some(managed) = ManagedLspServer::from_language_id(&key) {
            if matches!(spec.install_method.as_deref(), None | Some("managed")) {
                let _ = self.install_server_async(managed);
                return;
            }
        }
        self.install_external_async(spec);
    }

    fn external_dir(&self, kind: &str) -> std::path::PathBuf {
        self.installer.lsp_root().join("extensions").join(kind)
    }

    /// Resolves an extension-declared server binary: Slate's per-method install dirs, then `$PATH`.
    pub fn resolve_extension_binary(&self, command: &str) -> Option<std::path::PathBuf> {
        let candidates = [
            self.external_dir("npm").join("node_modules").join(".bin"),
            self.external_dir("cargo").join("bin"),
            self.external_dir("go").join("bin"),
            self.external_dir("pip").join("bin"),
            self.external_dir("dotnet"),
        ];
        for dir in candidates {
            let p = dir.join(command);
            if p.is_file() {
                return Some(p);
            }
        }
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path)
            .map(|d| d.join(command))
            .find(|p| p.is_file())
    }

    fn install_external_async(&self, spec: &ContributedLsp) {
        let Some(method) = spec.install_method.clone() else {
            return;
        };
        if self.resolve_extension_binary(&spec.command).is_some() {
            return;
        }
        let Some((kind, pkg)) = method.split_once(':') else {
            return;
        };
        let (kind, pkg) = (kind.to_string(), pkg.to_string());
        let dir = self.external_dir(&kind);
        let status_key = format!("{}:{}", spec.language, spec.command);
        let status = Arc::clone(&self.external_status);
        if let Ok(mut st) = status.lock() {
            st.insert(status_key.clone(), format!("Installing {}...", spec.command));
        }
        std::thread::spawn(move || {
            let _ = std::fs::create_dir_all(&dir);
            let mut cmd = match kind.as_str() {
                "npm" => {
                    let mut c = Command::new("npm");
                    c.args(["install", "--no-audit", "--no-fund", "--prefix"]).arg(&dir).arg(&pkg);
                    c
                }
                "cargo" => {
                    let mut c = Command::new("cargo");
                    c.args(["install", "--locked", "--root"]).arg(&dir).arg(&pkg);
                    c
                }
                "go" => {
                    let mut c = Command::new("go");
                    c.args(["install", &format!("{pkg}@latest")]).env("GOBIN", dir.join("bin"));
                    c
                }
                "dotnet" => {
                    let mut c = Command::new("dotnet");
                    c.args(["tool", "install", "--tool-path"]).arg(&dir).arg(&pkg);
                    c
                }
                "pip" => {
                    let mut c = Command::new("python3");
                    c.args(["-m", "pip", "install", "--prefix"]).arg(&dir).arg(&pkg);
                    c
                }
                _ => return,
            };
            let res = cmd.stdout(Stdio::null()).stderr(Stdio::null()).status();
            if let Ok(mut st) = status.lock() {
                st.insert(
                    status_key,
                    match res {
                        Ok(s) if s.success() => "Installed".to_string(),
                        Ok(s) => format!("Failed (exit {s})"),
                        Err(e) => format!("Failed: {e}"),
                    },
                );
            }
        });
    }

    /// Latest background install status for extension-provided servers, keyed `lang:command`.
    pub fn external_install_status(&self) -> HashMap<String, String> {
        self.external_status.lock().map(|m| m.clone()).unwrap_or_default()
    }

    /// Lists all registered language server specifications.
    pub fn registered_servers(&self) -> Vec<RegisteredLspServer> {
        self.server_configs
            .lock()
            .map(|m| m.values().cloned().collect())
            .unwrap_or_default()
    }

    /// Lazily spawns the configured LSP server for `language_id`, resolving first from Slate's
    /// managed app-data directory (`<appdata>/slate/lsp/`) and then `$PATH`. If the server is a
    /// managed language server and not yet installed, kicks off a non-blocking background download
    /// into Slate's app-data directory.
    pub fn ensure_client_for(&self, language_id: &str, root_uri: &str) -> Option<Arc<LspClient>> {
        let key = language_id.to_ascii_lowercase();
        if let Some(existing) = self.client_for(&key) {
            return Some(existing);
        }
        let spec = self.server_configs.lock().ok()?.get(&key)?.clone();
        let managed = ManagedLspServer::from_language_id(&key)
            .filter(|_| matches!(spec.install_method.as_deref(), None | Some("managed")));
        let command = if let Some(managed) = managed {
            if let Some(resolved) = self.installer.resolve_binary(managed) {
                resolved.to_string_lossy().into_owned()
            } else {
                let _ = self.install_server_async(managed);
                return None;
            }
        } else {
            self.resolve_extension_binary(&spec.command)?
                .to_string_lossy()
                .into_owned()
        };
        if let Ok(mut sp) = self.spawning.lock() {
            if !sp.insert(key.clone()) {
                return None;
            }
        } else {
            return None;
        }
        let arg_owned = spec.args;
        let clients = Arc::clone(&self.clients);
        let spawning = Arc::clone(&self.spawning);
        let root_uri_owned = root_uri.to_string();
        std::thread::spawn(move || {
            let arg_refs: Vec<&str> = arg_owned.iter().map(String::as_str).collect();
            if let Ok(client) = LspClient::spawn(&key, &command, &arg_refs, &root_uri_owned) {
                if let Ok(mut map) = clients.lock() {
                    map.insert(client.language_id.clone(), client);
                }
            }
            if let Ok(mut sp) = spawning.lock() {
                sp.remove(&key);
            }
        });
        None
    }

    /// Maps a file path to the LSP `languageId` used by extension-contributed servers.
    pub fn language_id_for_path(path: &str) -> Option<&'static str> {
        let ext = path.rsplit('.').next()?.to_ascii_lowercase();
        Some(match ext.as_str() {
            "rs" => "rust",
            "py" | "pyi" | "pyw" => "python",
            "c" | "h" => "c",
            "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" => "cpp",
            "cs" => "csharp",
            "go" => "go",
            "java" => "java",
            "lua" => "lua",
            "nix" => "nix",
            "sh" | "bash" | "zsh" => "shellscript",
            "toml" => "toml",
            "ts" | "tsx" | "mts" | "cts" => "typescript",
            "js" | "jsx" | "mjs" | "cjs" => "javascript",
            "json" | "jsonc" => "json",
            "css" => "css",
            "yml" | "yaml" => "yaml",
            "zig" => "zig",
            _ => return None,
        })
    }

    /// Non-blocking per-frame sync: opens/updates documents on ready servers, pushes published
    /// diagnostics into open editors, and refreshes the status-bar server label.
    /// Returns `true` when visible state (diagnostics or status) changed.
    pub fn sync_workbench(&self, wb: &mut slate_workbench::WorkbenchState) -> bool {
        use slate_workbench::TabContent;
        let root = wb.workspace_fs.root_path().to_string();
        let root_uri = format!("file://{root}");
        let active_path = wb.active_file_path();
        let mut changed = false;
        let mut active_status: Option<String> = None;
        let mut touched = false;

        for g in &wb.groups {
            for tab in &g.tabs {
                let TabContent::Code { rel_path, handle, saved_revision, .. } = &tab.content else {
                    continue;
                };
                let Some(lang) = Self::language_id_for_path(rel_path) else {
                    continue;
                };
                if !self.has_server_config(lang) {
                    continue;
                }
                let is_active = active_path.as_deref() == Some(rel_path.as_str());
                let abs = if rel_path.starts_with('/') {
                    rel_path.clone()
                } else {
                    format!("{root}/{rel_path}")
                };
                let uri = format!("file://{abs}");
                let Some(client) = self.ensure_client_for(lang, &root_uri) else {
                    if is_active {
                        active_status = Some(self.pending_status(lang));
                    }
                    continue;
                };
                let rev = handle.with_editor(|ed| ed.edit_revision());
                let diag_ver = client.diagnostics_version();
                let prev = self
                    .sync_state
                    .lock()
                    .ok()
                    .and_then(|m| m.get(&uri).copied());
                if prev.map(|p| p.0) != Some(rev) {
                    client.did_open_or_sync(&uri, lang, &handle.text());
                }
                if prev != Some((rev, diag_ver)) {
                    let diags = client.diagnostics_for(&uri);
                    handle.set_diagnostics(diags);
                    touched = true;
                }
                if *saved_revision == rev {
                    if let Ok(mut m) = self.saved_sent.lock() {
                        if m.get(&uri) != Some(&rev) {
                            m.insert(uri.clone(), rev);
                            let _ = client.did_save(&uri, None);
                        }
                    }
                }
                if let Ok(mut m) = self.sync_state.lock() {
                    m.insert(uri, (rev, diag_ver));
                }
                if is_active {
                    active_status = Some(client.status());
                }
            }
        }
        if touched {
            wb.refresh_plugin_feeds();
            changed = true;
        }
        let new_status = active_status.unwrap_or_else(|| "LSP: Idle".to_string());
        if wb.lsp_status != new_status {
            wb.lsp_status = new_status;
            changed = true;
        }
        changed
    }

    fn pending_status(&self, lang: &str) -> String {
        if let Some(m) = ManagedLspServer::from_language_id(lang) {
            if let Some(st) = self.install_status(m) {
                return st;
            }
        }
        let name = self
            .server_configs
            .lock()
            .ok()
            .and_then(|m| m.get(lang).map(|c| c.command.clone()))
            .unwrap_or_else(|| lang.to_string());
        format!("{name}: Starting...")
    }

    /// Notifies the language server that `rel_path` was saved (`textDocument/didSave`).
    pub fn notify_saved(&self, wb: &slate_workbench::WorkbenchState, rel_path: &str) {
        let Some(lang) = Self::language_id_for_path(rel_path) else {
            return;
        };
        let Some(client) = self.client_for(lang) else {
            return;
        };
        let root = wb.workspace_fs.root_path();
        let uri = if rel_path.starts_with('/') {
            format!("file://{rel_path}")
        } else {
            format!("file://{root}/{rel_path}")
        };
        let _ = client.did_save(&uri, None);
    }

    pub fn attach_client(&self, client: Arc<LspClient>) {
        if let Ok(mut map) = self.clients.lock() {
            map.insert(client.language_id.clone(), client);
        }
    }

    pub fn client_for(&self, language_id: &str) -> Option<Arc<LspClient>> {
        self.clients.lock().ok()?.get(language_id).cloned()
    }

    pub fn has_server_config(&self, language_id: &str) -> bool {
        let key = language_id.to_ascii_lowercase();
        self.server_configs
            .lock()
            .map(|m| m.contains_key(&key))
            .unwrap_or(false)
    }

    /// Registers LSP-backed [`HoverProvider`], [`DefinitionProvider`], and [`CompletionProvider`]
    /// on `registry` for `language_id` (no-op if already registered for that language).
    pub fn register_providers_for(
        self: &Arc<Self>,
        registry: &LanguageRegistry,
        language_id: &str,
    ) {
        let key = language_id.to_ascii_lowercase();
        if let Ok(mut seen) = self.registered_provider_langs.lock() {
            if !seen.insert(key.clone()) {
                return;
            }
        }
        let provider = Arc::new(SlateLspProvider {
            language_id: LanguageId::new(&key),
            lsp: Arc::clone(self),
        });
        registry.prepend_hover_provider(provider.clone());
        registry.prepend_definition_provider(provider.clone());
        registry.prepend_completion_provider(provider);
    }
}

impl StudioPlugin for LspPlugin {
    fn manifest(&self) -> PluginManifest {
        let mut m = PluginManifest::builtin(
            "strata.lsp",
            "Language Server Client",
            "Generic JSON-RPC 2.0 Content-Length LSP client supporting rust-analyzer, gopls, pyright, and custom servers.",
        );
        m.capabilities = vec![
            Capability::ProcessSpawn,
            Capability::LanguageProvider,
            Capability::EditorDecorations,
            Capability::StatusBar,
        ];
        m
    }

    fn problems(&self) -> Vec<ProblemEntry> {
        let Ok(map) = self.clients.lock() else {
            return Vec::new();
        };
        let mut all = Vec::new();
        for c in map.values() {
            all.extend(c.all_problems());
        }
        all
    }
}
