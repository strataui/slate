//! Generic Language Server Protocol (LSP) Client Plugin (`strata.lsp`).
//!
//! Implements real JSON-RPC 2.0 `Content-Length: N\r\n\r\n` stdio framing over child processes
//! (`rust-analyzer`, `gopls`, `typescript-language-server`, `pyright-langserver`, `strata-lsp`,
//! or any language-plugin-contributed LSP binary):
//! - `initialize` / `initialized`
//! - `textDocument/didOpen`, `textDocument/didChange`, `textDocument/didSave`
//! - `textDocument/completion`, `textDocument/hover`, `textDocument/definition`
//! - Background listener for `textDocument/publishDiagnostics` -> `EditorDiagnostic` + `PROBLEMS`!

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use strata_editor::{
    CompletionItem, CompletionItemKind, CompletionProvider, DefinitionProvider, DiagnosticSeverity,
    EditorDiagnostic, HoverInfo, HoverProvider, LanguageId, LanguageRegistry, LspInstaller,
    ManagedLspServer, Position, RequestContext, SourceLocation,
};
use slate_plugin_api::{
    Capability, ContributedLsp, PluginManifest, ProblemEntry, ProblemSeverity, StudioPlugin,
};

/// Writes one JSON-RPC 2.0 message using LSP `Content-Length` framing.
pub fn write_lsp_message(writer: &mut impl Write, payload: &Value) -> Result<(), String> {
    let body = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
    let header = format!("Content-Length: {}\r\n\r\n", body.len());
    writer
        .write_all(header.as_bytes())
        .and_then(|_| writer.write_all(&body))
        .and_then(|_| writer.flush())
        .map_err(|e| format!("LSP write error: {e}"))
}

/// Reads one JSON-RPC 2.0 message using LSP `Content-Length` framing.
pub fn read_lsp_message(reader: &mut impl BufRead) -> Result<Option<Value>, String> {
    let mut content_length: Option<usize> = None;
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| format!("LSP read header error: {e}"))?;
        if n == 0 {
            return Ok(None);
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some(len_str) = trimmed
            .strip_prefix("Content-Length:")
            .or_else(|| trimmed.strip_prefix("content-length:"))
        {
            content_length = len_str.trim().parse::<usize>().ok();
        }
    }

    let len = content_length.ok_or_else(|| "Missing Content-Length header in LSP frame".to_string())?;
    let mut body = vec![0u8; len];
    reader
        .read_exact(&mut body)
        .map_err(|e| format!("LSP read body error: {e}"))?;
    let val: Value =
        serde_json::from_slice(&body).map_err(|e| format!("Invalid LSP JSON body: {e}"))?;
    Ok(Some(val))
}

/// Live stdio JSON-RPC 2.0 connection to a single language server process.
pub struct LspClient {
    pub language_id: String,
    pub server_name: String,
    stdin: Arc<Mutex<ChildStdin>>,
    child: Arc<Mutex<Child>>,
    next_id: AtomicI64,
    pending: Arc<Mutex<HashMap<i64, Sender<Value>>>>,
    diagnostics: Arc<Mutex<HashMap<String, Vec<EditorDiagnostic>>>>,
    opened_docs: Arc<Mutex<HashMap<String, (i32, u64)>>>,
    status_label: Arc<Mutex<String>>,
    diagnostics_version: Arc<AtomicU64>,
}

impl LspClient {
    /// Spawns `program` with `args`, starts the background reader thread, and runs `initialize`.
    pub fn spawn(
        language_id: &str,
        program: &str,
        args: &[&str],
        root_uri: &str,
    ) -> Result<Arc<Self>, String> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed spawning LSP '{program}': {e}"))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "LSP child stdin unavailable".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "LSP child stdout unavailable".to_string())?;

        let stdin: Arc<Mutex<ChildStdin>> = Arc::new(Mutex::new(stdin));
        let stdin_bg = Arc::clone(&stdin);
        let diag_version = Arc::new(AtomicU64::new(0));
        let diag_version_bg = Arc::clone(&diag_version);
        let pending: Arc<Mutex<HashMap<i64, Sender<Value>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let diagnostics: Arc<Mutex<HashMap<String, Vec<EditorDiagnostic>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let status_label = Arc::new(Mutex::new(format!("{program}: Starting...")));

        let pending_bg = Arc::clone(&pending);
        let diags_bg = Arc::clone(&diagnostics);
        let status_bg = Arc::clone(&status_label);
        let prog_name = program.to_string();

        std::thread::Builder::new()
            .name(format!("studio-lsp-{language_id}"))
            .spawn(move || {
                let mut reader = BufReader::new(stdout);
                while let Ok(Some(msg)) = read_lsp_message(&mut reader) {
                    // Server -> client requests (id + method): always answer so the server
                    // never stalls waiting on us (workspace/configuration, progress create...).
                    if msg.get("method").is_some() && msg.get("id").is_some() {
                        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
                        let result = if method == "workspace/configuration" {
                            let n = msg
                                .get("params")
                                .and_then(|p| p.get("items"))
                                .and_then(Value::as_array)
                                .map_or(1, Vec::len);
                            Value::Array(vec![Value::Null; n])
                        } else {
                            Value::Null
                        };
                        let reply = json!({
                            "jsonrpc": "2.0",
                            "id": msg.get("id").cloned().unwrap_or(Value::Null),
                            "result": result,
                        });
                        if let Ok(mut w) = stdin_bg.lock() {
                            let _ = write_lsp_message(&mut *w, &reply);
                        }
                        continue;
                    }
                    if let Some(id) = msg.get("id").and_then(Value::as_i64) {
                        if let Ok(mut map) = pending_bg.lock() {
                            if let Some(tx) = map.remove(&id) {
                                let _ = tx.send(msg);
                            }
                        }
                        continue;
                    }
                    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
                    match method {
                        "textDocument/publishDiagnostics" => {
                            if let Some(params) = msg.get("params") {
                                if let Some(uri) = params.get("uri").and_then(Value::as_str) {
                                    let parsed = parse_publish_diagnostics(params, &prog_name);
                                    if let Ok(mut dmap) = diags_bg.lock() {
                                        dmap.insert(uri.to_string(), parsed);
                                    }
                                    diag_version_bg.fetch_add(1, Ordering::Relaxed);
                                }
                            }
                        }
                        "$/progress" => {
                            let value = msg.get("params").and_then(|p| p.get("value"));
                            let kind = value
                                .and_then(|v| v.get("kind"))
                                .and_then(Value::as_str)
                                .unwrap_or("");
                            if kind == "end" {
                                if let Ok(mut st) = status_bg.lock() {
                                    *st = format!("{prog_name}: Ready");
                                }
                            } else if let Some(title) = value
                                .and_then(|v| v.get("message").or_else(|| v.get("title")))
                                .and_then(Value::as_str)
                            {
                                if let Ok(mut st) = status_bg.lock() {
                                    *st = format!("{prog_name}: {title}");
                                }
                            }
                        }
                        _ => {}
                    }
                }
            })
            .map_err(|e| format!("Failed spawning LSP reader thread: {e}"))?;

        let client = Arc::new(Self {
            language_id: language_id.to_string(),
            server_name: program.to_string(),
            stdin,
            child: Arc::new(Mutex::new(child)),
            next_id: AtomicI64::new(1),
            pending,
            diagnostics,
            opened_docs: Arc::new(Mutex::new(HashMap::new())),
            status_label,
            diagnostics_version: diag_version,
        });

        // Perform LSP initialize handshake.
        let _ = client.request(
            "initialize",
            json!({
                "processId": std::process::id(),
                "rootUri": root_uri,
                "workspaceFolders": [{ "uri": root_uri, "name": "workspace" }],
                "capabilities": {
                    "window": { "workDoneProgress": true },
                    "workspace": { "workspaceFolders": true, "configuration": true },
                    "textDocument": {
                        "synchronization": { "didSave": true },
                        "completion": { "completionItem": { "snippetSupport": false } },
                        "hover": { "contentFormat": ["markdown", "plaintext"] },
                        "publishDiagnostics": { "relatedInformation": true }
                    }
                }
            }),
            Duration::from_secs(5),
        )?;
        client.notify("initialized", json!({}))?;
        if let Ok(mut st) = client.status_label.lock() {
            *st = format!("{program}: Ready");
        }
        Ok(client)
    }

    /// Sends a JSON-RPC request and waits up to `timeout` for the response.
    pub fn request(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx): (Sender<Value>, Receiver<Value>) = mpsc::channel();
        if let Ok(mut map) = self.pending.lock() {
            map.insert(id, tx);
        }
        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        {
            let mut stdin = self
                .stdin
                .lock()
                .map_err(|_| "LSP stdin lock poisoned".to_string())?;
            write_lsp_message(&mut *stdin, &payload)?;
        }
        let msg = rx
            .recv_timeout(timeout)
            .map_err(|_| format!("LSP request '{method}' timed out"))?;
        if let Some(err) = msg.get("error") {
            return Err(format!("LSP error in '{method}': {err}"));
        }
        Ok(msg.get("result").cloned().unwrap_or(Value::Null))
    }

    /// Sends a one-way JSON-RPC notification.
    pub fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        let payload = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        });
        let mut stdin = self
            .stdin
            .lock()
            .map_err(|_| "LSP stdin lock poisoned".to_string())?;
        write_lsp_message(&mut *stdin, &payload)
    }

    pub fn did_open(&self, uri: &str, language_id: &str, version: i32, text: &str) -> Result<(), String> {
        self.notify(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": uri,
                    "languageId": language_id,
                    "version": version,
                    "text": text,
                }
            }),
        )
    }

    pub fn did_change(&self, uri: &str, version: i32, full_text: &str) -> Result<(), String> {
        self.notify(
            "textDocument/didChange",
            json!({
                "textDocument": { "uri": uri, "version": version },
                "contentChanges": [{ "text": full_text }],
            }),
        )
    }

    /// Sends `textDocument/didOpen` on first sight of `uri`, or `textDocument/didChange` when
    /// `full_text` changed since the last sync.
    pub fn did_open_or_sync(&self, uri: &str, language_id: &str, full_text: &str) {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        full_text.hash(&mut h);
        let digest = h.finish();
        if let Ok(mut docs) = self.opened_docs.lock() {
            if let Some((ver, prev_hash)) = docs.get_mut(uri) {
                if *prev_hash != digest {
                    *ver += 1;
                    *prev_hash = digest;
                    let v = *ver;
                    drop(docs);
                    let _ = self.did_change(uri, v, full_text);
                }
                return;
            }
            docs.insert(uri.to_string(), (1, digest));
        }
        let _ = self.did_open(uri, language_id, 1, full_text);
    }

    pub fn completion(&self, uri: &str, line: usize, character: usize) -> Result<Vec<CompletionItem>, String> {
        let res = self.request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri },
                "position": { "line": line, "character": character }
            }),
            Duration::from_millis(150),
        )?;
        let arr = res
            .as_array()
            .or_else(|| res.get("items").and_then(Value::as_array))
            .cloned()
            .unwrap_or_default();
        let mut out = Vec::new();
        for (idx, item) in arr.into_iter().take(40).enumerate() {
            let Some(label) = item.get("label").and_then(Value::as_str) else {
                continue;
            };
            let insert_text = item
                .get("insertText")
                .and_then(Value::as_str)
                .unwrap_or(label)
                .to_string();
            let detail = item
                .get("detail")
                .and_then(Value::as_str)
                .map(str::to_string);
            let kind = match item.get("kind").and_then(Value::as_u64).unwrap_or(1) {
                2 | 3 => CompletionItemKind::Function,
                7 | 22 => CompletionItemKind::Struct,
                13 => CompletionItemKind::Enum,
                8 => CompletionItemKind::Interface,
                5 | 10 => CompletionItemKind::Field,
                6 => CompletionItemKind::Variable,
                21 => CompletionItemKind::Constant,
                9 => CompletionItemKind::Module,
                14 => CompletionItemKind::Keyword,
                15 => CompletionItemKind::Snippet,
                _ => CompletionItemKind::Text,
            };
            out.push(CompletionItem {
                label: label.to_string(),
                insert_text,
                kind,
                detail,
                documentation: None,
                sort_priority: idx as u32,
            });
        }
        Ok(out)
    }

    pub fn hover(&self, uri: &str, line: usize, character: usize) -> Result<Option<HoverInfo>, String> {
        let res = self.request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": uri },
                "position": { "line": line, "character": character }
            }),
            Duration::from_millis(150),
        )?;
        if res.is_null() {
            return Ok(None);
        }
        let text = match res.get("contents") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Object(obj)) => obj
                .get("value")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            Some(Value::Array(arr)) => arr
                .iter()
                .filter_map(|v| {
                    v.as_str()
                        .or_else(|| v.get("value").and_then(Value::as_str))
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => String::new(),
        };
        if text.is_empty() {
            return Ok(None);
        }
        Ok(Some(HoverInfo {
            title: format!("LSP ({})", self.server_name),
            markdown: text,
            range: None,
        }))
    }

    /// Queries `textDocument/definition` (`Location` | `Location[]` | `LocationLink[]`).
    pub fn definition(
        &self,
        uri: &str,
        line: usize,
        character: usize,
    ) -> Result<Vec<SourceLocation>, String> {
        let res = self.request(
            "textDocument/definition",
            json!({
                "textDocument": { "uri": uri },
                "position": { "line": line, "character": character }
            }),
            Duration::from_millis(350),
        )?;
        if res.is_null() {
            return Ok(Vec::new());
        }
        let items: Vec<Value> = if let Some(arr) = res.as_array() {
            arr.clone()
        } else if res.is_object() {
            vec![res]
        } else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for item in items {
            let loc_uri = item
                .get("targetUri")
                .or_else(|| item.get("uri"))
                .and_then(Value::as_str);
            let range = item
                .get("targetSelectionRange")
                .or_else(|| item.get("targetRange"))
                .or_else(|| item.get("range"));
            if let (Some(u), Some(r)) = (loc_uri, range) {
                let start = r.get("start");
                let line = start.and_then(|s| s.get("line")).and_then(Value::as_u64).unwrap_or(0) as usize;
                let col = start.and_then(|s| s.get("character")).and_then(Value::as_u64).unwrap_or(0) as usize;
                out.push(SourceLocation {
                    uri: u.to_string(),
                    line,
                    col,
                });
            }
        }
        Ok(out)
    }

    /// Monotonic counter bumped whenever the server publishes diagnostics.
    pub fn diagnostics_version(&self) -> u64 {
        self.diagnostics_version.load(Ordering::Relaxed)
    }

    /// Sends `textDocument/didSave` (triggers flycheck-style analysis on save).
    pub fn did_save(&self, uri: &str, text: Option<&str>) -> Result<(), String> {
        let mut params = json!({ "textDocument": { "uri": uri } });
        if let Some(t) = text {
            params["text"] = json!(t);
        }
        self.notify("textDocument/didSave", params)
    }

    pub fn diagnostics_for(&self, uri: &str) -> Vec<EditorDiagnostic> {
        self.diagnostics
            .lock()
            .ok()
            .and_then(|m| m.get(uri).cloned())
            .unwrap_or_default()
    }

    pub fn all_problems(&self) -> Vec<ProblemEntry> {
        let Ok(map) = self.diagnostics.lock() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (uri, list) in map.iter() {
            let path = uri.strip_prefix("file://").unwrap_or(uri).to_string();
            for d in list {
                out.push(ProblemEntry {
                    file_path: path.clone(),
                    line: d.start.line,
                    col: d.start.col,
                    severity: match d.severity {
                        DiagnosticSeverity::Error => ProblemSeverity::Error,
                        DiagnosticSeverity::Warning => ProblemSeverity::Warning,
                        DiagnosticSeverity::Info => ProblemSeverity::Info,
                        DiagnosticSeverity::Hint => ProblemSeverity::Hint,
                    },
                    message: d.message.clone(),
                    source: d.source.clone().unwrap_or_else(|| self.server_name.clone()),
                    code: d.code.clone(),
                });
            }
        }
        out
    }

    pub fn status(&self) -> String {
        self.status_label
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| "LSP: Idle".to_string())
    }

    pub fn shutdown(&self) {
        let _ = self.request("shutdown", Value::Null, Duration::from_millis(500));
        let _ = self.notify("exit", Value::Null);
        if let Ok(mut ch) = self.child.lock() {
            let _ = ch.kill();
            let _ = ch.wait();
        }
    }
}

impl Drop for LspClient {
    fn drop(&mut self) {
        if let Ok(mut ch) = self.child.lock() {
            let _ = ch.kill();
            let _ = ch.wait();
        }
    }
}

fn parse_publish_diagnostics(params: &Value, source_name: &str) -> Vec<EditorDiagnostic> {
    let Some(arr) = params.get("diagnostics").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr {
        let msg = item
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Diagnostic")
            .to_string();
        let sev = match item.get("severity").and_then(Value::as_u64).unwrap_or(1) {
            1 => DiagnosticSeverity::Error,
            2 => DiagnosticSeverity::Warning,
            3 => DiagnosticSeverity::Info,
            _ => DiagnosticSeverity::Hint,
        };
        let range = item.get("range");
        let s_line = range
            .and_then(|r| r.get("start"))
            .and_then(|p| p.get("line"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let s_col = range
            .and_then(|r| r.get("start"))
            .and_then(|p| p.get("character"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let e_line = range
            .and_then(|r| r.get("end"))
            .and_then(|p| p.get("line"))
            .and_then(Value::as_u64)
            .unwrap_or(s_line as u64) as usize;
        let e_col = range
            .and_then(|r| r.get("end"))
            .and_then(|p| p.get("character"))
            .and_then(Value::as_u64)
            .unwrap_or((s_col + 1) as u64) as usize;
        let mut diag = EditorDiagnostic::new(
            Position::new(s_line, s_col),
            Position::new(e_line, e_col),
            sev,
            msg,
        )
        .with_source(source_name);
        if let Some(code) = item.get("code").and_then(Value::as_str) {
            diag = diag.with_code(code);
        }
        out.push(diag);
    }
    out
}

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

struct SlateLspProvider {
    language_id: LanguageId,
    lsp: Arc<LspPlugin>,
}

impl SlateLspProvider {
    fn ready_client(
        &self,
        text: &str,
        ctx: &RequestContext,
    ) -> Option<(Arc<LspClient>, String)> {
        if !self.lsp.has_server_config(self.language_id.as_str()) {
            return None;
        }
        let uri = ctx.uri.as_deref()?;
        let root_uri = ctx
            .workspace_root
            .as_deref()
            .map(|r| {
                if r.starts_with("file://") {
                    r.to_string()
                } else {
                    format!("file://{r}")
                }
            })
            .unwrap_or_else(|| "file:///".to_string());
        let client = self
            .lsp
            .ensure_client_for(self.language_id.as_str(), &root_uri)?;
        client.did_open_or_sync(uri, self.language_id.as_str(), text);
        Some((client, uri.to_string()))
    }
}

impl HoverProvider for SlateLspProvider {
    fn language_id(&self) -> LanguageId {
        self.language_id.clone()
    }

    fn provide_hover(&self, _text: &str, _pos: Position) -> Option<HoverInfo> {
        None
    }

    fn provide_hover_with_context(
        &self,
        text: &str,
        pos: Position,
        ctx: &RequestContext,
    ) -> Option<HoverInfo> {
        let (client, uri) = self.ready_client(text, ctx)?;
        client.hover(&uri, pos.line, pos.col).ok().flatten()
    }
}

impl DefinitionProvider for SlateLspProvider {
    fn language_id(&self) -> LanguageId {
        self.language_id.clone()
    }

    fn provide_definition(
        &self,
        text: &str,
        pos: Position,
        ctx: &RequestContext,
    ) -> Vec<SourceLocation> {
        let Some((client, uri)) = self.ready_client(text, ctx) else {
            return Vec::new();
        };
        client
            .definition(&uri, pos.line, pos.col)
            .unwrap_or_default()
    }
}

impl CompletionProvider for SlateLspProvider {
    fn language_id(&self) -> LanguageId {
        self.language_id.clone()
    }

    fn provide_completions(&self, _text: &str, _pos: Position) -> Vec<CompletionItem> {
        Vec::new()
    }

    fn provide_completions_with_context(
        &self,
        text: &str,
        pos: Position,
        ctx: &RequestContext,
    ) -> Vec<CompletionItem> {
        let Some((client, uri)) = self.ready_client(text, ctx) else {
            return Vec::new();
        };
        client
            .completion(&uri, pos.line, pos.col)
            .unwrap_or_default()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_real_stdio_jsonrpc_lsp_client_handshake_diagnostics_completion_hover() {
        // Real minimal JSON-RPC 2.0 Content-Length LSP server spawned via python3!
        let mock_server = r#"
import sys, json

def read_msg():
    length = 0
    while True:
        line = sys.stdin.buffer.readline()
        if not line:
            return None
        s = line.decode('utf-8').strip()
        if s == '':
            break
        if s.lower().startswith('content-length:'):
            length = int(s.split(':', 1)[1].strip())
    body = sys.stdin.buffer.read(length)
    return json.loads(body.decode('utf-8'))

def write_msg(obj):
    data = json.dumps(obj).encode('utf-8')
    sys.stdout.buffer.write(f"Content-Length: {len(data)}\r\n\r\n".encode('utf-8'))
    sys.stdout.buffer.write(data)
    sys.stdout.buffer.flush()

while True:
    msg = read_msg()
    if msg is None:
        break
    method = msg.get('method', '')
    req_id = msg.get('id')
    if method == 'initialize':
        write_msg({'jsonrpc': '2.0', 'id': req_id, 'result': {'capabilities': {'hoverProvider': True, 'completionProvider': {}}}})
    elif method == 'textDocument/didOpen':
        uri = msg['params']['textDocument']['uri']
        write_msg({
            'jsonrpc': '2.0',
            'method': 'textDocument/publishDiagnostics',
            'params': {
                'uri': uri,
                'diagnostics': [{
                    'range': {'start': {'line': 0, 'character': 4}, 'end': {'line': 0, 'character': 9}},
                    'severity': 1,
                    'code': 'E0425',
                    'message': 'cannot find value `ghost` in this scope'
                }]
            }
        })
    elif method == 'textDocument/completion':
        write_msg({'jsonrpc': '2.0', 'id': req_id, 'result': [
            {'label': 'println!', 'kind': 3, 'detail': 'macro_rules! println'}
        ]})
    elif method == 'textDocument/hover':
        write_msg({'jsonrpc': '2.0', 'id': req_id, 'result': {
            'contents': {'kind': 'markdown', 'value': '```rust\nfn main()\n```'}
        }})
    elif method == 'textDocument/definition':
        write_msg({'jsonrpc': '2.0', 'id': req_id, 'result': {
            'uri': 'file:///tmp/target.rs',
            'range': {'start': {'line': 4, 'character': 7}, 'end': {'line': 4, 'character': 11}}
        }})
    elif method == 'shutdown':
        write_msg({'jsonrpc': '2.0', 'id': req_id, 'result': None})
    elif method == 'exit':
        break
"#;

        let client = LspClient::spawn("rust", "python3", &["-u", "-c", mock_server], "file:///tmp")
            .expect("spawn mock stdio LSP");

        let uri = "file:///tmp/demo.rs";
        client.did_open(uri, "rust", 1, "let ghost = 1;").unwrap();

        // Wait briefly for publishDiagnostics notification.
        let mut diags = Vec::new();
        for _ in 0..30 {
            diags = client.diagnostics_for(uri);
            if !diags.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].severity, DiagnosticSeverity::Error);
        assert!(diags[0].message.contains("ghost"));

        let items = client.completion(uri, 0, 4).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label, "println!");

        let hover = client.hover(uri, 0, 4).unwrap().unwrap();
        assert!(hover.markdown.contains("fn main()"));

        let defs = client.definition(uri, 0, 4).unwrap();
        assert_eq!(defs.len(), 1);
        assert_eq!(defs[0].uri, "file:///tmp/target.rs");
        assert_eq!((defs[0].line, defs[0].col), (4, 7));

        client.shutdown();
    }
}

#[cfg(test)]
mod extension_lifecycle_tests {
    use super::*;

    fn plugin() -> Arc<LspPlugin> {
        let dir = std::env::temp_dir().join(format!("slate-lsp-test-{}", std::process::id()));
        LspPlugin::with_app_data_dir(dir)
    }

    #[test]
    fn fresh_plugin_has_zero_language_servers() {
        let p = plugin();
        assert!(p.registered_servers().is_empty());
        assert!(p.ensure_client_for("rust", "file:///tmp").is_none());
    }

    #[test]
    fn extension_install_registers_and_uninstall_unregisters() {
        let p = plugin();
        let spec = ContributedLsp {
            language: "lua".into(),
            command: "lua-language-server".into(),
            args: vec![],
            root_markers: vec![".luarc.json".into()],
            install_method: None,
        };
        p.install_and_enable_extension_lsp(&spec);
        let servers = p.registered_servers();
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].language_id, "lua");
        p.unregister_server_config("lua");
        assert!(p.registered_servers().is_empty());
        assert!(p.client_for("lua").is_none());
    }
}
