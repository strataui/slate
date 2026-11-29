//! Fuel-Limited, Capability-Gated `wasmtime` WebAssembly Plugin Runtime.
//!
//! Instantiates real `.wasm` modules extracted from `.slx` extension bundles inside an isolated
//! `wasmtime::Store` with deterministic instruction fuel caps and capability-checked hostcalls.

use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use strata_editor::{LanguageId, LineBuffer, SyntaxProvider, SyntaxToken};
use slate_plugin_api::{
    Capability, PluginManifest, PluginViewNode, StatusBarAlignment, StatusBarItem, StudioPlugin,
    WasmHostCall, WasmHostReply, WasmPluginRequest, WasmPluginResponse,
};
use slate_workbench::{SettingsService, WorkspaceFs};
use wasmtime::{Caller, Config, Engine, Instance, Linker, Memory, Store, TypedFunc};

/// Maximum fuel instructions allowed per single WASM plugin invocation (prevents IDE freeze).
pub const DEFAULT_FUEL_PER_CALL: u64 = 2_000_000;

/// Shared host bridge state exposed strictly through capability checks to a single WASM plugin.
#[derive(Clone)]
pub struct WasmHostContext {
    pub manifest: PluginManifest,
    pub workspace_fs: Arc<dyn WorkspaceFs>,
    pub settings: SettingsService,
    pub logs: Arc<Mutex<Vec<String>>>,
    pub status_items: Arc<Mutex<Vec<StatusBarItem>>>,
    pub notifications: Arc<Mutex<Vec<(String, String)>>>,
}

impl WasmHostContext {
    fn handle_hostcall(&self, call: WasmHostCall) -> WasmHostReply {
        match call {
            WasmHostCall::Log { message } => {
                if let Ok(mut logs) = self.logs.lock() {
                    logs.push(format!("[wasm:{}] {message}", self.manifest.id));
                }
                WasmHostReply::Ok { data: json!(true) }
            }
            WasmHostCall::Notify { level, message } => {
                if let Ok(mut notifs) = self.notifications.lock() {
                    notifs.push((level, message));
                }
                WasmHostReply::Ok { data: json!(true) }
            }
            WasmHostCall::ReadWorkspaceFile { rel_path } => {
                if !self.manifest.has_capability(Capability::FsReadWorkspace) {
                    return WasmHostReply::Denied {
                        capability: "fs-read-workspace".to_string(),
                        message: format!(
                            "Plugin '{}' lacks capability 'fs-read-workspace'",
                            self.manifest.id
                        ),
                    };
                }
                match self.workspace_fs.read_file(&rel_path) {
                    Ok(content) => WasmHostReply::Ok {
                        data: json!(content),
                    },
                    Err(e) => WasmHostReply::Error { message: e },
                }
            }
            WasmHostCall::WriteWorkspaceFile { rel_path, content } => {
                if !self.manifest.has_capability(Capability::FsWriteWorkspace) {
                    return WasmHostReply::Denied {
                        capability: "fs-write-workspace".to_string(),
                        message: format!(
                            "Plugin '{}' lacks capability 'fs-write-workspace'",
                            self.manifest.id
                        ),
                    };
                }
                match self.workspace_fs.write_file(&rel_path, &content) {
                    Ok(()) => WasmHostReply::Ok { data: json!(true) },
                    Err(e) => WasmHostReply::Error { message: e },
                }
            }
            WasmHostCall::SetStatusBarItem { id, text, tooltip } => {
                if !self.manifest.has_capability(Capability::StatusBar) {
                    return WasmHostReply::Denied {
                        capability: "status-bar".to_string(),
                        message: format!(
                            "Plugin '{}' lacks capability 'status-bar'",
                            self.manifest.id
                        ),
                    };
                }
                if let Ok(mut items) = self.status_items.lock() {
                    items.retain(|i| i.id != id);
                    items.push(StatusBarItem {
                        id,
                        source: self.manifest.id.clone(),
                        text,
                        tooltip,
                        codicon: Some("sparkle".to_string()),
                        command: None,
                        alignment: StatusBarAlignment::Right,
                        priority: 10,
                        accent_bg: None,
                        accent_fg: None,
                    });
                }
                WasmHostReply::Ok { data: json!(true) }
            }
            WasmHostCall::SetEditorGutterMarkers { path: _, markers } => {
                if !self.manifest.has_capability(Capability::EditorDecorations) {
                    return WasmHostReply::Denied {
                        capability: "editor-decorations".to_string(),
                        message: format!(
                            "Plugin '{}' lacks capability 'editor-decorations'",
                            self.manifest.id
                        ),
                    };
                }
                WasmHostReply::Ok {
                    data: json!({ "accepted": markers.len() }),
                }
            }
            WasmHostCall::GetSetting { key } => {
                let val = self.settings.get(&key, None).unwrap_or(Value::Null);
                WasmHostReply::Ok { data: val }
            }
        }
    }
}

struct WasmInner {
    store: Store<WasmHostContext>,
    memory: Memory,
    alloc: TypedFunc<i32, i32>,
    dealloc: Option<TypedFunc<(i32, i32), ()>>,
    handle_fn: TypedFunc<(i32, i32), i64>,
    fuel_per_call: u64,
}

/// Live sandboxed WASM extension implementing [`StudioPlugin`].
pub struct WasmPluginInstance {
    manifest: PluginManifest,
    ctx: WasmHostContext,
    inner: Arc<Mutex<WasmInner>>,
}

impl WasmPluginInstance {
    /// Compiles and instantiates a WASM plugin with fuel metering and capability-gated hostcalls.
    pub fn instantiate(
        manifest: PluginManifest,
        wasm_bytes: &[u8],
        workspace_fs: Arc<dyn WorkspaceFs>,
        settings: SettingsService,
        fuel_per_call: u64,
    ) -> Result<Self, String> {
        let mut config = Config::new();
        config.consume_fuel(true);
        let engine = Engine::new(&config).map_err(|e| format!("wasmtime engine error: {e}"))?;
        let module = wasmtime::Module::new(&engine, wasm_bytes)
            .map_err(|e| format!("Invalid WASM module for '{}': {e}", manifest.id))?;

        let ctx = WasmHostContext {
            manifest: manifest.clone(),
            workspace_fs,
            settings,
            logs: Arc::new(Mutex::new(Vec::new())),
            status_items: Arc::new(Mutex::new(Vec::new())),
            notifications: Arc::new(Mutex::new(Vec::new())),
        };

        let mut store = Store::new(&engine, ctx.clone());
        store
            .set_fuel(fuel_per_call)
            .map_err(|e| format!("set_fuel failed: {e}"))?;

        let mut linker = Linker::<WasmHostContext>::new(&engine);
        linker
            .func_wrap(
                "env",
                "slate_hostcall",
                |mut caller: Caller<'_, WasmHostContext>, ptr: i32, len: i32| -> i64 {
                    let Some(wasmtime::Extern::Memory(mem)) = caller.get_export("memory") else {
                        return 0;
                    };
                    if ptr < 0 || len < 0 {
                        return 0;
                    }
                    let mut req_buf = vec![0u8; len as usize];
                    if mem.read(&caller, ptr as usize, &mut req_buf).is_err() {
                        return 0;
                    }
                    let reply = match serde_json::from_slice::<WasmHostCall>(&req_buf) {
                        Ok(call) => caller.data().handle_hostcall(call),
                        Err(e) => WasmHostReply::Error {
                            message: format!("Malformed hostcall JSON: {e}"),
                        },
                    };
                    let reply_bytes = serde_json::to_vec(&reply).unwrap_or_default();
                    let Some(wasmtime::Extern::Func(alloc_f)) = caller.get_export("slate_alloc")
                    else {
                        return 0;
                    };
                    let Ok(alloc) = alloc_f.typed::<i32, i32>(&caller) else {
                        return 0;
                    };
                    let Ok(out_ptr) = alloc.call(&mut caller, reply_bytes.len() as i32) else {
                        return 0;
                    };
                    if out_ptr < 0
                        || mem
                            .write(&mut caller, out_ptr as usize, &reply_bytes)
                            .is_err()
                    {
                        return 0;
                    }
                    (((out_ptr as u64) << 32) | (reply_bytes.len() as u64 & 0xFFFF_FFFF)) as i64
                } as fn(Caller<'_, WasmHostContext>, i32, i32) -> i64,
            )
            .map_err(|e| format!("Failed linking slate_hostcall: {e}"))?;

        let instance: Instance = linker
            .instantiate(&mut store, &module)
            .map_err(|e| format!("WASM instantiation failed for '{}': {e}", manifest.id))?;

        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or_else(|| "WASM plugin must export linear 'memory'".to_string())?;
        let alloc = instance
            .get_typed_func::<i32, i32>(&mut store, "slate_alloc")
            .map_err(|_| "WASM plugin must export 'slate_alloc(len: i32) -> i32'".to_string())?;
        let dealloc = instance
            .get_typed_func::<(i32, i32), ()>(&mut store, "slate_dealloc")
            .ok();
        let handle_fn = instance
            .get_typed_func::<(i32, i32), i64>(&mut store, "slate_handle")
            .map_err(|_| {
                "WASM plugin must export 'slate_handle(ptr: i32, len: i32) -> i64'".to_string()
            })?;

        Ok(Self {
            manifest,
            ctx,
            inner: Arc::new(Mutex::new(WasmInner {
                store,
                memory,
                alloc,
                dealloc,
                handle_fn,
                fuel_per_call,
            })),
        })
    }

    /// Invokes `slate_handle` inside the fuel-metered sandbox with JSON request/response.
    pub fn invoke(&self, req: &WasmPluginRequest) -> Result<WasmPluginResponse, String> {
        let req_bytes = serde_json::to_vec(req).map_err(|e| e.to_string())?;
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| "WASM plugin lock poisoned".to_string())?;
        let WasmInner {
            store,
            memory,
            alloc,
            dealloc,
            handle_fn,
            fuel_per_call,
        } = &mut *guard;
        let fuel = *fuel_per_call;
        store
            .set_fuel(fuel)
            .map_err(|e| format!("Failed resetting WASM fuel: {e}"))?;

        let in_len = req_bytes.len() as i32;
        let in_ptr = alloc
            .call(&mut *store, in_len)
            .map_err(|e| format!("WASM alloc trapped: {e}"))?;
        if in_ptr < 0 {
            return Err("WASM alloc returned negative pointer".to_string());
        }

        memory
            .write(&mut *store, in_ptr as usize, &req_bytes)
            .map_err(|e| format!("WASM memory write error: {e}"))?;

        let packed = handle_fn
            .call(&mut *store, (in_ptr, in_len))
            .map_err(|e| {
                let is_out_of_fuel = e.downcast_ref::<wasmtime::Trap>()
                    == Some(&wasmtime::Trap::OutOfFuel)
                    || format!("{e:?}").contains("OutOfFuel");
                if is_out_of_fuel {
                    format!(
                        "WASM plugin '{}' exceeded execution fuel limit ({fuel} instructions)",
                        self.manifest.id
                    )
                } else {
                    format!("WASM plugin '{}' trapped: {e}", self.manifest.id)
                }
            })?;

        if let Some(dealloc_fn) = dealloc {
            let _ = dealloc_fn.call(&mut *store, (in_ptr, in_len));
        }

        let out_ptr = ((packed as u64) >> 32) as usize;
        let out_len = ((packed as u64) & 0xFFFF_FFFF) as usize;
        if out_len == 0 {
            return Ok(WasmPluginResponse::Ok {
                result: Value::Null,
                view: None,
                tokens: Vec::new(),
                gutter_markers: Vec::new(),
                status_message: None,
            });
        }
        if out_len > 8 * 1024 * 1024 {
            return Err("WASM response exceeded 8 MiB limit".to_string());
        }

        let mut out_buf = vec![0u8; out_len];
        memory
            .read(&*store, out_ptr, &mut out_buf)
            .map_err(|e| format!("WASM memory read error: {e}"))?;

        serde_json::from_slice(&out_buf)
            .map_err(|e| format!("Invalid JSON response from WASM plugin: {e}"))
    }

    pub fn logs(&self) -> Vec<String> {
        self.ctx
            .logs
            .lock()
            .map(|l| l.clone())
            .unwrap_or_default()
    }
}

impl StudioPlugin for WasmPluginInstance {
    fn manifest(&self) -> PluginManifest {
        self.manifest.clone()
    }

    fn on_activate(&self) -> Result<(), String> {
        let req = WasmPluginRequest::Activate {
            workspace_root: self.ctx.workspace_fs.root_path().to_string(),
        };
        match self.invoke(&req)? {
            WasmPluginResponse::Ok { .. } => Ok(()),
            WasmPluginResponse::Error { message } => Err(message),
        }
    }

    fn on_deactivate(&self) {
        let _ = self.invoke(&WasmPluginRequest::Deactivate);
    }

    fn execute_command(&self, command: &str, args: Value) -> Result<Value, String> {
        let req = WasmPluginRequest::ExecuteCommand {
            command: command.to_string(),
            args,
        };
        match self.invoke(&req)? {
            WasmPluginResponse::Ok { result, .. } => Ok(result),
            WasmPluginResponse::Error { message } => Err(message),
        }
    }

    fn render_view(&self, view_id: &str) -> Option<PluginViewNode> {
        let req = WasmPluginRequest::RenderView {
            view_id: view_id.to_string(),
        };
        match self.invoke(&req).ok()? {
            WasmPluginResponse::Ok { view, .. } => view.map(|b| *b),
            WasmPluginResponse::Error { .. } => None,
        }
    }

    fn status_bar_items(&self) -> Vec<StatusBarItem> {
        self.ctx
            .status_items
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }
}

/// Bridges a WASM plugin's `TokenizeLine` op directly to Slate's [`SyntaxProvider`] trait!
#[derive(Clone)]
pub struct WasmSyntaxProvider {
    language_id: LanguageId,
    plugin: Arc<WasmPluginInstance>,
}

impl WasmSyntaxProvider {
    pub fn new(language_id: LanguageId, plugin: Arc<WasmPluginInstance>) -> Self {
        Self {
            language_id,
            plugin,
        }
    }
}

impl SyntaxProvider for WasmSyntaxProvider {
    fn language_id(&self) -> LanguageId {
        self.language_id.clone()
    }

    fn clone_box(&self) -> Box<dyn SyntaxProvider> {
        Box::new(self.clone())
    }

    fn parse_full(&mut self, _buffer: &LineBuffer) {}

    fn tokenize_line(&self, line_idx: usize, line_text: &str) -> Vec<SyntaxToken> {
        let req = WasmPluginRequest::TokenizeLine {
            language_id: self.language_id.as_str().to_string(),
            line_idx,
            text: line_text.to_string(),
        };
        match self.plugin.invoke(&req) {
            Ok(WasmPluginResponse::Ok { tokens, .. }) => {
                tokens.into_iter().map(SyntaxToken::from).collect()
            }
            _ => Vec::new(),
        }
    }
}
