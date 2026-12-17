//! Sandboxed Lua 5.4 extension runtime.
//!
//! A Lua extension is a ZIP (`.slx`/`.zip`) containing `manifest.json` (`"runtime": "lua"`) and
//! `main.lua`. The script runs in a locked-down interpreter:
//! - only the `table`, `string`, `math`, `utf8` and `coroutine` libraries are loaded; there is no
//!   `os`, `io`, `package`, `debug`, `load`, `dofile` or `loadfile`,
//! - every call has an instruction budget and the state has a memory cap,
//! - all host access goes through the capability-checked `slate` table.
//!
//! The script defines two global functions:
//! - `render_view(view_id)` returns a declarative view tree (a Lua table shaped like
//!   `slate_plugin_api::PluginViewNode`),
//! - `on_command(command_id, args)` handles contributed commands.
//!
//! View output is cached until a command runs so rendering never re-spawns subprocesses.

use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mlua::{HookTriggers, Lua, LuaOptions, LuaSerdeExt, StdLib, Value as LuaValue, VmState};
use serde_json::Value;
use slate_plugin_api::{Capability, PluginManifest, PluginViewNode, StudioPlugin};
use slate_workbench::{FsEntryKind, WorkspaceFs};

/// Instructions executed per hook tick.
const HOOK_STEP: u32 = 10_000;
/// Instruction budget for a single entry-point call.
const INSTRUCTION_BUDGET: u64 = 5_000_000;
/// Memory cap for one extension state.
const MEMORY_LIMIT: usize = 16 * 1024 * 1024;
/// Default wall-clock limit for one subprocess (`slate.process.run` accepts up to 120s).
/// Maximum bytes captured from each subprocess stream.
const PROCESS_OUTPUT_LIMIT: usize = 512 * 1024;

const SKIP_DIRS: &[&str] = &[".git", "target", "node_modules", "dist", ".venv", "venv", "__pycache__", "build"];

/// A running sandboxed Lua extension.
pub struct LuaPluginInstance {
    manifest: PluginManifest,
    lua: Mutex<Lua>,
    budget: Arc<AtomicU64>,
    cache: Mutex<HashMap<String, Option<PluginViewNode>>>,
    logs: Arc<Mutex<Vec<String>>>,
}

impl LuaPluginInstance {
    /// Loads `source` into a fresh sandbox and runs its top level (defining the entry points).
    pub fn new(
        manifest: PluginManifest,
        source: &str,
        workspace_fs: Arc<dyn WorkspaceFs>,
    ) -> Result<Self, String> {
        let libs = StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8 | StdLib::COROUTINE;
        let lua = Lua::new_with(libs, LuaOptions::default()).map_err(|e| e.to_string())?;
        lua.set_memory_limit(MEMORY_LIMIT).map_err(|e| e.to_string())?;

        let budget = Arc::new(AtomicU64::new(0));
        let hook_budget = Arc::clone(&budget);
        lua.set_hook(
            HookTriggers::new().every_nth_instruction(HOOK_STEP),
            move |_lua, _dbg| {
                let used = hook_budget.fetch_add(HOOK_STEP as u64, Ordering::Relaxed);
                if used >= INSTRUCTION_BUDGET {
                    Err(mlua::Error::runtime(
                        "extension exceeded its instruction budget (possible infinite loop)",
                    ))
                } else {
                    Ok(VmState::Continue)
                }
            },
        )
        .map_err(|e| e.to_string())?;

        let logs = Arc::new(Mutex::new(Vec::new()));
        Self::install_api(&lua, &manifest, workspace_fs, Arc::clone(&logs))
            .map_err(|e| format!("Lua API setup failed: {e}"))?;

        // Remove remaining escape hatches from the base library.
        let globals = lua.globals();
        for name in ["dofile", "loadfile", "load", "loadstring", "require", "collectgarbage", "print"] {
            globals.set(name, LuaValue::Nil).map_err(|e| e.to_string())?;
        }
        drop(globals);

        budget.store(0, Ordering::Relaxed);
        lua.load(source)
            .set_name(manifest.id.as_str())
            .exec()
            .map_err(|e| format!("Lua error in {}: {e}", manifest.id))?;

        Ok(Self {
            manifest,
            lua: Mutex::new(lua),
            budget,
            cache: Mutex::new(HashMap::new()),
            logs,
        })
    }

    /// Lines written through `slate.log`.
    pub fn logs(&self) -> Vec<String> {
        self.logs.lock().map(|l| l.clone()).unwrap_or_default()
    }

    /// Drops all cached views so the next render re-runs the script.
    pub fn invalidate(&self) {
        if let Ok(mut c) = self.cache.lock() {
            c.clear();
        }
    }

    fn has_cap(manifest: &PluginManifest, cap: Capability) -> bool {
        manifest.has_capability(cap)
    }

    fn install_api(
        lua: &Lua,
        manifest: &PluginManifest,
        fs: Arc<dyn WorkspaceFs>,
        logs: Arc<Mutex<Vec<String>>>,
    ) -> mlua::Result<()> {
        let slate = lua.create_table()?;

        // slate.log(msg)
        {
            let logs = Arc::clone(&logs);
            slate.set(
                "log",
                lua.create_function(move |_, msg: String| {
                    if let Ok(mut l) = logs.lock() {
                        if l.len() < 500 {
                            l.push(msg);
                        }
                    }
                    Ok(())
                })?,
            )?;
        }

        // slate.workspace
        let ws = lua.create_table()?;
        let can_read_ws = Self::has_cap(manifest, Capability::FsReadWorkspace);
        {
            let fs = Arc::clone(&fs);
            ws.set("root", lua.create_function(move |_, ()| Ok(fs.root_path().to_string()))?)?;
        }
        {
            let fs = Arc::clone(&fs);
            ws.set("name", lua.create_function(move |_, ()| Ok(fs.display_label()))?)?;
        }
        {
            let fs = Arc::clone(&fs);
            ws.set(
                "exists",
                lua.create_function(move |_, rel: String| {
                    require_cap(can_read_ws, "fs-read-workspace")?;
                    Ok(safe_rel(&rel) && fs.exists(&rel))
                })?,
            )?;
        }
        {
            let fs = Arc::clone(&fs);
            ws.set(
                "read_file",
                lua.create_function(move |_, rel: String| {
                    require_cap(can_read_ws, "fs-read-workspace")?;
                    if !safe_rel(&rel) {
                        return Ok((None, Some("path escapes the workspace".to_string())));
                    }
                    match fs.read_file(&rel) {
                        Ok(t) => Ok((Some(t), None)),
                        Err(e) => Ok((None, Some(e))),
                    }
                })?,
            )?;
        }
        {
            let fs = Arc::clone(&fs);
            ws.set(
                "list_dir",
                lua.create_function(move |lua, rel: String| {
                    require_cap(can_read_ws, "fs-read-workspace")?;
                    let out = lua.create_table()?;
                    if safe_rel(&rel) {
                        if let Ok(entries) = fs.list_dir(&rel) {
                            for (i, e) in entries.into_iter().enumerate().take(2000) {
                                let t = lua.create_table()?;
                                t.set("name", e.name)?;
                                t.set("path", e.rel_path)?;
                                t.set("is_dir", e.kind == FsEntryKind::Directory)?;
                                t.set("size", e.size_bytes)?;
                                out.set(i + 1, t)?;
                            }
                        }
                    }
                    Ok(out)
                })?,
            )?;
        }
        {
            let fs = Arc::clone(&fs);
            ws.set(
                "search",
                lua.create_function(move |lua, (needles, max): (Vec<String>, Option<usize>)| {
                    require_cap(can_read_ws, "fs-read-workspace")?;
                    let hits = workspace_search(fs.as_ref(), &needles, max.unwrap_or(200).min(1000));
                    let out = lua.create_table()?;
                    for (i, (path, line, text, needle)) in hits.into_iter().enumerate() {
                        let t = lua.create_table()?;
                        t.set("path", path)?;
                        t.set("line", line)?;
                        t.set("text", text)?;
                        t.set("match", needle)?;
                        out.set(i + 1, t)?;
                    }
                    Ok(out)
                })?,
            )?;
        }
        {
            let fs = Arc::clone(&fs);
            ws.set(
                "walk",
                lua.create_function(move |lua, max: Option<usize>| {
                    require_cap(can_read_ws, "fs-read-workspace")?;
                    let out = lua.create_table()?;
                    let mut n = 0usize;
                    for (path, size) in workspace_walk(fs.as_ref(), max.unwrap_or(500).min(3000)) {
                        n += 1;
                        let t = lua.create_table()?;
                        t.set("path", path)?;
                        t.set("size", size)?;
                        out.set(n, t)?;
                    }
                    Ok(out)
                })?,
            )?;
        }
        slate.set("workspace", ws)?;

        // slate.process
        let proc_tbl = lua.create_table()?;
        let can_spawn = Self::has_cap(manifest, Capability::ProcessSpawn);
        {
            let fs = Arc::clone(&fs);
            proc_tbl.set(
                "run",
                lua.create_function(move |lua, (program, args, timeout): (String, Option<Vec<String>>, Option<u64>)| {
                    require_cap(can_spawn, "process-spawn")?;
                    if program.contains('/') || program.contains('\\') || program.is_empty() {
                        return Err(mlua::Error::runtime(
                            "slate.process.run takes a bare program name resolved from PATH",
                        ));
                    }
                    let limit = Duration::from_secs(timeout.unwrap_or(4).clamp(1, 120));
                    let res = run_process(&program, &args.unwrap_or_default(), fs.root_path(), limit);
                    let t = lua.create_table()?;
                    t.set("ok", res.ok)?;
                    t.set("code", res.code)?;
                    t.set("stdout", res.stdout)?;
                    t.set("stderr", res.stderr)?;
                    t.set("timed_out", res.timed_out)?;
                    Ok(t)
                })?,
            )?;
        }
        {
            proc_tbl.set(
                "which",
                lua.create_function(move |_, program: String| {
                    require_cap(can_spawn, "process-spawn")?;
                    Ok(which(&program).map(|p| p.to_string_lossy().into_owned()))
                })?,
            )?;
        }
        slate.set("process", proc_tbl)?;

        // slate.home (read-only, restricted to the user's home directory)
        let home_tbl = lua.create_table()?;
        let can_read_outside = Self::has_cap(manifest, Capability::FsReadOutsideWorkspace);
        home_tbl.set(
            "read_file",
            lua.create_function(move |_, rel: String| {
                require_cap(can_read_outside, "fs-read-outside-workspace")?;
                if !safe_rel(&rel) {
                    return Ok((None, Some("path escapes the home directory".to_string())));
                }
                let Some(home) = std::env::var_os("HOME") else {
                    return Ok((None, Some("HOME is not set".to_string())));
                };
                let path = PathBuf::from(home).join(&rel);
                match std::fs::read(&path) {
                    Ok(b) if b.len() <= 1024 * 1024 => Ok((Some(String::from_utf8_lossy(&b).into_owned()), None)),
                    Ok(_) => Ok((None, Some("file too large".to_string()))),
                    Err(e) => Ok((None, Some(e.to_string()))),
                }
            })?,
        )?;
        home_tbl.set(
            "exists",
            lua.create_function(move |_, rel: String| {
                require_cap(can_read_outside, "fs-read-outside-workspace")?;
                if !safe_rel(&rel) {
                    return Ok(false);
                }
                Ok(std::env::var_os("HOME")
                    .map(|h| PathBuf::from(h).join(&rel).exists())
                    .unwrap_or(false))
            })?,
        )?;
        slate.set("home", home_tbl)?;

        lua.globals().set("slate", slate)?;
        Ok(())
    }
}

fn require_cap(granted: bool, name: &str) -> mlua::Result<()> {
    if granted {
        Ok(())
    } else {
        Err(mlua::Error::runtime(format!(
            "capability '{name}' is not declared in this extension's manifest"
        )))
    }
}

fn safe_rel(rel: &str) -> bool {
    !rel.starts_with('/')
        && !rel.starts_with('\\')
        && !rel.split(['/', '\\']).any(|c| c == "..")
        && !rel.contains('\0')
}

struct ProcResult {
    ok: bool,
    code: i64,
    stdout: String,
    stderr: String,
    timed_out: bool,
}

fn read_limited<R: Read + Send + 'static>(mut r: R) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 8192];
        while let Ok(n) = r.read(&mut chunk) {
            if n == 0 {
                break;
            }
            if buf.len() < PROCESS_OUTPUT_LIMIT {
                buf.extend_from_slice(&chunk[..n.min(PROCESS_OUTPUT_LIMIT - buf.len())]);
            }
        }
        buf
    })
}

fn run_process(program: &str, args: &[String], cwd: &str, limit: Duration) -> ProcResult {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if !cwd.is_empty() && std::path::Path::new(cwd).is_dir() {
        cmd.current_dir(cwd);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return ProcResult { ok: false, code: -1, stdout: String::new(), stderr: e.to_string(), timed_out: false }
        }
    };
    let out_h = child.stdout.take().map(read_limited);
    let err_h = child.stderr.take().map(read_limited);
    let start = Instant::now();
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) => {
                if start.elapsed() > limit {
                    let _ = child.kill();
                    let _ = child.wait();
                    timed_out = true;
                    break None;
                }
                std::thread::sleep(Duration::from_millis(8));
            }
            Err(_) => break None,
        }
    };
    let stdout = out_h.and_then(|h| h.join().ok()).unwrap_or_default();
    let stderr = err_h.and_then(|h| h.join().ok()).unwrap_or_default();
    let code = status.and_then(|s| s.code()).unwrap_or(-1) as i64;
    ProcResult {
        ok: status.map(|s| s.success()).unwrap_or(false),
        code,
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        timed_out,
    }
}

fn which(program: &str) -> Option<PathBuf> {
    if program.contains('/') || program.is_empty() {
        return None;
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(program))
        .find(|p| p.is_file())
}

/// Lists workspace files (skipping build/vendor dirs), breadth-first, up to `max` entries.
fn workspace_walk(fs: &dyn WorkspaceFs, max: usize) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut queue = std::collections::VecDeque::from([String::new()]);
    while let Some(dir) = queue.pop_front() {
        let Ok(entries) = fs.list_dir(&dir) else { continue };
        for e in entries {
            if out.len() >= max {
                return out;
            }
            if e.kind == FsEntryKind::Directory {
                if !SKIP_DIRS.contains(&e.name.as_str()) && !e.name.starts_with('.') {
                    queue.push_back(e.rel_path);
                }
            } else {
                out.push((e.rel_path, e.size_bytes));
            }
        }
    }
    out
}

/// Plain-substring search across workspace text files (skips build/vendor dirs and big files).
fn workspace_search(fs: &dyn WorkspaceFs, needles: &[String], max: usize) -> Vec<(String, usize, String, String)> {
    let mut out = Vec::new();
    let mut stack = vec![String::new()];
    let mut visited = 0usize;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs.list_dir(&dir) else { continue };
        for e in entries {
            if out.len() >= max || visited > 4000 {
                return out;
            }
            if e.kind == FsEntryKind::Directory {
                if !SKIP_DIRS.contains(&e.name.as_str()) && !e.name.starts_with('.') {
                    stack.push(e.rel_path);
                }
                continue;
            }
            if e.size_bytes > 512 * 1024 {
                continue;
            }
            visited += 1;
            let Ok(text) = fs.read_file(&e.rel_path) else { continue };
            for (i, line) in text.lines().enumerate() {
                if let Some(n) = needles.iter().find(|n| line.contains(n.as_str())) {
                    let mut t: String = line.trim().chars().take(160).collect();
                    if t.is_empty() {
                        t = n.clone();
                    }
                    out.push((e.rel_path.clone(), i + 1, t, n.clone()));
                    if out.len() >= max {
                        break;
                    }
                }
            }
        }
    }
    out
}

impl StudioPlugin for LuaPluginInstance {
    fn manifest(&self) -> PluginManifest {
        self.manifest.clone()
    }

    fn execute_command(&self, command: &str, args: Value) -> Result<Value, String> {
        let out = {
            let lua = self.lua.lock().map_err(|_| "Lua state poisoned".to_string())?;
            let func: LuaValue = lua.globals().get("on_command").map_err(|e| e.to_string())?;
            let LuaValue::Function(func) = func else {
                return Err("extension does not define on_command".to_string());
            };
            let lua_args = lua.to_value(&args).map_err(|e| e.to_string())?;
            self.budget.store(0, Ordering::Relaxed);
            let v = func
                .call::<LuaValue>((command.to_string(), lua_args))
                .map_err(|e| e.to_string())?;
            lua.from_value::<Value>(v).unwrap_or(Value::Null)
        };
        self.invalidate();
        Ok(if out.is_null() { Value::Bool(true) } else { out })
    }

    fn render_view(&self, view_id: &str) -> Option<PluginViewNode> {
        if let Ok(c) = self.cache.lock() {
            if let Some(hit) = c.get(view_id) {
                return hit.clone();
            }
        }
        let node = self.render_uncached(view_id);
        if let Ok(mut c) = self.cache.lock() {
            c.insert(view_id.to_string(), node.clone());
        }
        node
    }
}

impl LuaPluginInstance {
    fn render_uncached(&self, view_id: &str) -> Option<PluginViewNode> {
        let lua = self.lua.lock().ok()?;
        let func: LuaValue = lua.globals().get("render_view").ok()?;
        let LuaValue::Function(func) = func else { return None };
        self.budget.store(0, Ordering::Relaxed);
        let result = func.call::<LuaValue>(view_id.to_string());
        match result {
            Ok(LuaValue::Nil) => None,
            Ok(v) => match lua.from_value::<PluginViewNode>(v) {
                Ok(node) => Some(node),
                Err(e) => Some(error_node(&format!("Invalid view returned by {}: {e}", self.manifest.id))),
            },
            Err(e) => Some(error_node(&format!("{}: {e}", self.manifest.id))),
        }
    }
}

fn error_node(msg: &str) -> PluginViewNode {
    PluginViewNode::Text {
        text: msg.to_string(),
        muted: true,
        mono: false,
        bold: false,
        color: Some("#cca700".to_string()),
    }
}
