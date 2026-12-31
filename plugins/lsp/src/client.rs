use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::io::BufReader;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use slate_plugin_api::{ProblemEntry, ProblemSeverity};
use strata_editor::{
    CompletionItem, CompletionItemKind, DiagnosticSeverity, EditorDiagnostic, HoverInfo,
    SourceLocation,
};

use super::protocol::{parse_publish_diagnostics, read_lsp_message, write_lsp_message};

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
        let diag_version = Arc::new(AtomicU64::new(0));
        let pending: Arc<Mutex<HashMap<i64, Sender<Value>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let diagnostics: Arc<Mutex<HashMap<String, Vec<EditorDiagnostic>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let status_label = Arc::new(Mutex::new(format!("{program}: Starting...")));

        spawn_reader_thread(
            language_id,
            program,
            stdout,
            Arc::clone(&stdin),
            Arc::clone(&pending),
            Arc::clone(&diagnostics),
            Arc::clone(&status_label),
            Arc::clone(&diag_version),
        )?;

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

#[allow(clippy::too_many_arguments)]
fn spawn_reader_thread(
    language_id: &str,
    program: &str,
    stdout: ChildStdout,
    stdin_bg: Arc<Mutex<ChildStdin>>,
    pending_bg: Arc<Mutex<HashMap<i64, Sender<Value>>>>,
    diags_bg: Arc<Mutex<HashMap<String, Vec<EditorDiagnostic>>>>,
    status_bg: Arc<Mutex<String>>,
    diag_version_bg: Arc<AtomicU64>,
) -> Result<(), String> {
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
    Ok(())
}
