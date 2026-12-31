use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use slate_workbench::WorkbenchState;
use strata_editor::{GutterMarker, GutterMarkerKind};

use super::dap::{DapClient, DebugStackFrame, DebugVariable};

/// Launch configuration loaded from `.strata/launch.json` or auto-detected for the workspace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchConfig {
    pub name: String,
    #[serde(rename = "type")]
    pub adapter_type: String,
    pub request: String,
    #[serde(default)]
    pub program: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub adapter_command: Option<String>,
    #[serde(default)]
    pub adapter_args: Vec<String>,
}

/// Custom workspace task runnable from Run & Debug (`tasks.json` or auto-detected).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskConfig {
    pub label: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
}

pub(super) struct DebugState {
    pub(super) configs: Vec<LaunchConfig>,
    pub(super) selected_config: usize,
    pub(super) tasks: Vec<TaskConfig>,
    /// File relative path -> sorted set of 0-based breakpoint lines.
    pub(super) breakpoints: BTreeMap<String, BTreeSet<usize>>,
    pub(super) active_session: bool,
    pub(super) active_file: Option<String>,
    pub(super) active_line: Option<usize>,
    pub(super) step_count: usize,
    pub(super) call_stack: Vec<DebugStackFrame>,
    pub(super) variables: Vec<DebugVariable>,
    pub(super) watch_expressions: Vec<(String, String)>,
    pub(super) watch_draft: String,
    pub(super) dap: Option<Arc<DapClient>>,
}

/// Internal Run & Debug plugin (`strata.debug`).
pub struct DebugPlugin {
    pub(super) inner: RwLock<DebugState>,
}

impl DebugPlugin {
    pub fn new(wb: &WorkbenchState) -> Arc<Self> {
        let (configs, tasks) = Self::discover_configs(wb);
        Arc::new(Self {
            inner: RwLock::new(DebugState {
                configs,
                selected_config: 0,
                tasks,
                breakpoints: BTreeMap::new(),
                active_session: false,
                active_file: None,
                active_line: None,
                step_count: 0,
                call_stack: Vec::new(),
                variables: Vec::new(),
                watch_expressions: vec![("step_count".into(), "0".into())],
                watch_draft: String::new(),
                dap: None,
            }),
        })
    }

    fn discover_configs(wb: &WorkbenchState) -> (Vec<LaunchConfig>, Vec<TaskConfig>) {
        let mut configs = Vec::new();
        let mut tasks = Vec::new();

        // Check custom `.strata/launch.json`
        if let Ok(text) = wb.workspace_fs.read_file(".strata/launch.json") {
            if let Ok(val) = serde_json::from_str::<Value>(&text) {
                if let Some(arr) = val.get("configurations").and_then(Value::as_array) {
                    for item in arr {
                        if let Ok(cfg) = serde_json::from_value::<LaunchConfig>(item.clone()) {
                            configs.push(cfg);
                        }
                    }
                }
            }
        }

        // Check custom `.strata/tasks.json`
        if let Ok(text) = wb.workspace_fs.read_file(".strata/tasks.json") {
            if let Ok(val) = serde_json::from_str::<Value>(&text) {
                if let Some(arr) = val.get("tasks").and_then(Value::as_array) {
                    for item in arr {
                        if let Ok(t) = serde_json::from_value::<TaskConfig>(item.clone()) {
                            tasks.push(t);
                        }
                    }
                }
            }
        }

        // Auto-detect project profiles so Run & Debug works out of the box.
        if wb.workspace_fs.exists("Cargo.toml") {
            if configs.is_empty() {
                configs.push(LaunchConfig {
                    name: "Debug Active Rust Target".into(),
                    adapter_type: "lldb".into(),
                    request: "launch".into(),
                    program: Some("target/debug/slate".into()),
                    args: Vec::new(),
                    adapter_command: None,
                    adapter_args: Vec::new(),
                });
                configs.push(LaunchConfig {
                    name: "Debug Unit Tests (cargo test)".into(),
                    adapter_type: "lldb".into(),
                    request: "launch".into(),
                    program: Some("cargo".into()),
                    args: vec!["test".into(), "--no-run".into()],
                    adapter_command: None,
                    adapter_args: Vec::new(),
                });
            }
            if tasks.is_empty() {
                tasks.push(TaskConfig {
                    label: "cargo check --workspace".into(),
                    command: "cargo".into(),
                    args: vec!["check".into(), "--workspace".into()],
                });
                tasks.push(TaskConfig {
                    label: "cargo test -p strata-editor".into(),
                    command: "cargo".into(),
                    args: vec!["test".into(), "-p".into(), "strata-editor".into()],
                });
            }
        } else if configs.is_empty() {
            configs.push(LaunchConfig {
                name: "Debug Active File".into(),
                adapter_type: "local".into(),
                request: "launch".into(),
                program: None,
                args: Vec::new(),
                adapter_command: None,
                adapter_args: Vec::new(),
            });
        }

        (configs, tasks)
    }

    /// Synchronizes breakpoint gutter markers & active debug execution line onto every open editor tab.
    pub fn sync_editor_decorations(&self, wb: &WorkbenchState) {
        let Ok(st) = self.inner.read() else {
            return;
        };
        for group in &wb.groups {
            for tab in &group.tabs {
                if let slate_workbench::TabContent::Code {
                    rel_path, handle, ..
                } = &tab.content
                {
                    let mut markers = Vec::new();
                    if let Some(lines) = st.breakpoints.get(rel_path) {
                        for &ln in lines {
                            markers.push(GutterMarker {
                                line: ln,
                                kind: GutterMarkerKind::Breakpoint,
                                tooltip: Some(format!("Breakpoint at {}:{}", rel_path, ln + 1)),
                            });
                        }
                    }
                    let active_ln = if st.active_session
                        && st.active_file.as_deref() == Some(rel_path.as_str())
                    {
                        st.active_line
                    } else {
                        None
                    };
                    if let Some(ln) = active_ln {
                        markers.push(GutterMarker {
                            line: ln,
                            kind: GutterMarkerKind::DebugCurrentLine,
                            tooltip: Some("Active execution frame".into()),
                        });
                    }
                    handle.with_decorations_mut(|d| {
                        d.set_gutter_markers("strata.debug", markers);
                        d.set_active_debug_line(active_ln);
                    });
                }
            }
        }
    }

    pub(super) fn toggle_breakpoint(
        &self,
        wb: &mut WorkbenchState,
        rel_path: String,
        line: usize,
    ) -> bool {
        let added = if let Ok(mut st) = self.inner.write() {
            let set = st.breakpoints.entry(rel_path.clone()).or_default();
            if set.contains(&line) {
                set.remove(&line);
                if set.is_empty() {
                    st.breakpoints.remove(&rel_path);
                }
                false
            } else {
                set.insert(line);
                true
            }
        } else {
            false
        };

        // Sync with live DAP adapter if attached.
        if let Ok(st) = self.inner.read() {
            if let Some(dap) = &st.dap {
                let lines: Vec<usize> = st
                    .breakpoints
                    .get(&rel_path)
                    .map(|s| s.iter().map(|l| l + 1).collect())
                    .unwrap_or_default();
                let _ = dap.set_breakpoints(&rel_path, &lines);
            }
        }
        self.sync_editor_decorations(wb);
        added
    }

    pub(super) fn refresh_simulated_frame(st: &mut DebugState, line_text: &str) {
        let file = st
            .active_file
            .clone()
            .unwrap_or_else(|| "main.rs".to_string());
        let line = st.active_line.unwrap_or(0);
        let step = st.step_count;
        let trimmed = line_text.trim();
        let preview = if trimmed.len() > 48 {
            format!("{}...", &trimmed[..48])
        } else {
            trimmed.to_string()
        };

        st.call_stack = vec![
            DebugStackFrame {
                id: 1,
                name: format!("execute_step (L{})", line + 1),
                file: file.clone(),
                line,
            },
            DebugStackFrame {
                id: 2,
                name: "workbench::dispatch_loop".into(),
                file: file.clone(),
                line: line.saturating_sub(4),
            },
            DebugStackFrame {
                id: 3,
                name: "main".into(),
                file,
                line: 0,
            },
        ];

        st.variables = vec![
            DebugVariable {
                name: "current_line".into(),
                value: format!("{}", line + 1),
                var_type: "usize".into(),
            },
            DebugVariable {
                name: "step_count".into(),
                value: format!("{step}"),
                var_type: "usize".into(),
            },
            DebugVariable {
                name: "breakpoints_count".into(),
                value: format!("{}", st.breakpoints.values().map(BTreeSet::len).sum::<usize>()),
                var_type: "usize".into(),
            },
            DebugVariable {
                name: "statement".into(),
                value: format!("{preview:?}"),
                var_type: "&str".into(),
            },
        ];

        for (expr, val) in &mut st.watch_expressions {
            *val = Self::eval_local_expr(expr, line, step, st.breakpoints.values().map(BTreeSet::len).sum());
        }
    }

    pub(super) fn eval_local_expr(expr: &str, line: usize, step: usize, bp_count: usize) -> String {
        match expr.trim() {
            "line" | "current_line" => format!("{}", line + 1),
            "step" | "step_count" => format!("{step}"),
            "breakpoints" | "breakpoints_count" => format!("{bp_count}"),
            "1 + 1" => "2".into(),
            other => {
                // Support basic integer addition/multiplication in REPL (`a + b`, `a * b`).
                if let Some((a, b)) = other.split_once('+') {
                    if let (Ok(x), Ok(y)) = (a.trim().parse::<i64>(), b.trim().parse::<i64>()) {
                        return (x + y).to_string();
                    }
                }
                if let Some((a, b)) = other.split_once('*') {
                    if let (Ok(x), Ok(y)) = (a.trim().parse::<i64>(), b.trim().parse::<i64>()) {
                        return (x * y).to_string();
                    }
                }
                format!("<evaluated `{other}` @ L{}>", line + 1)
            }
        }
    }
}
