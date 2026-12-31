use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::{json, Value};
use slate_plugin_api::NotificationLevel;
use slate_workbench::{BottomPanelTab, WorkbenchActionHook, WorkbenchState};

use super::dap::DapClient;
use super::plugin::DebugPlugin;

impl DebugPlugin {
    pub fn action_hook(self: &Arc<Self>) -> WorkbenchActionHook {
        let plugin = Arc::clone(self);
        Arc::new(
            move |wb: &mut WorkbenchState, cmd: &str, args: Value| -> Option<Result<Value, String>> {
                match cmd {
                    "editor.debug.action.toggleBreakpoint" => {
                        plugin.handle_toggle_breakpoint(wb, &args)
                    }
                    "debug.selectConfig" => plugin.handle_select_config(&args),
                    "debug.runTask" => plugin.handle_run_task(wb, &args),
                    "workbench.action.debug.start" => plugin.handle_debug_start(wb),
                    "workbench.action.debug.stepOver"
                    | "workbench.action.debug.stepInto"
                    | "workbench.action.debug.stepOut"
                    | "workbench.action.debug.continue" => plugin.handle_debug_step(wb, cmd),
                    "workbench.action.debug.restart" => {
                        let _ = wb.execute_command("workbench.action.debug.stop", Value::Null);
                        let res = wb.execute_command("workbench.action.debug.start", Value::Null);
                        Some(res)
                    }
                    "workbench.action.debug.stop" => plugin.handle_debug_stop(wb),
                    "debug.evaluate" => plugin.handle_evaluate(wb, &args),
                    "debug.setWatchDraft" => plugin.handle_set_watch_draft(&args),
                    "debug.addWatch" => plugin.handle_add_watch(),
                    _ => None,
                }
            },
        )
    }

    fn handle_toggle_breakpoint(
        &self,
        wb: &mut WorkbenchState,
        args: &Value,
    ) -> Option<Result<Value, String>> {
        let (rel_path, line) = if let Some(obj) = args.as_object() {
            let p = obj
                .get("path")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| wb.active_file_path())?;
            let l = obj.get("line").and_then(Value::as_u64)? as usize;
            (p, l)
        } else {
            let p = wb.active_file_path()?;
            let l = wb
                .active_code_handle()
                .map(|h| h.with_editor(|e| e.cursors().primary().focus.line))
                .unwrap_or(0);
            (p, l)
        };
        let added = self.toggle_breakpoint(wb, rel_path.clone(), line);
        wb.log_output(
            "Slate",
            &format!(
                "[Debug] {} breakpoint at {}:{}",
                if added { "Set" } else { "Removed" },
                rel_path,
                line + 1
            ),
        );
        Some(Ok(json!({ "added": added, "path": rel_path, "line": line })))
    }

    fn handle_select_config(&self, args: &Value) -> Option<Result<Value, String>> {
        if let Some(idx) = args.as_u64() {
            if let Ok(mut st) = self.inner.write() {
                if (idx as usize) < st.configs.len() {
                    st.selected_config = idx as usize;
                }
            }
        }
        Some(Ok(json!(true)))
    }

    fn handle_run_task(
        &self,
        wb: &mut WorkbenchState,
        args: &Value,
    ) -> Option<Result<Value, String>> {
        let idx = args.as_u64().unwrap_or(0) as usize;
        let task = self
            .inner
            .read()
            .ok()
            .and_then(|st| st.tasks.get(idx).cloned());
        if let Some(t) = task {
            wb.bottom_panel_visible = true;
            wb.active_panel_tab = BottomPanelTab::Terminal;
            let cmdline = if t.args.is_empty() {
                t.command.clone()
            } else {
                format!("{} {}", t.command, t.args.join(" "))
            };
            wb.run_terminal_command(&cmdline);
            wb.notify(
                NotificationLevel::Info,
                format!("Task executed: {}", t.label),
                None,
                "strata.debug",
            );
        }
        Some(Ok(json!(true)))
    }

    fn handle_debug_start(&self, wb: &mut WorkbenchState) -> Option<Result<Value, String>> {
        let active_file = wb.active_file_path().or_else(|| {
            self.inner
                .read()
                .ok()
                .and_then(|s| s.breakpoints.keys().next().cloned())
        });
        let mut target_line = 0usize;
        let mut line_text = String::new();
        if let Some(ref file) = active_file {
            if let Ok(st) = self.inner.read() {
                if let Some(bps) = st.breakpoints.get(file) {
                    if let Some(&first_bp) = bps.iter().next() {
                        target_line = first_bp;
                    }
                }
            }
            let _ = wb.open_file_at(file, target_line, 0);
            if let Some(h) = wb.active_code_handle() {
                line_text = h.with_editor(|ed| {
                    ed.buffer().line(target_line).unwrap_or("").to_string()
                });
            }
        }

        let cfg = self
            .inner
            .read()
            .ok()
            .and_then(|s| s.configs.get(s.selected_config).cloned());

        // Attempt live DAP adapter if configured explicitly via adapter_command.
        let mut live_dap = None;
        if let Some(ref c) = cfg {
            if let Some(ref bin) = c.adapter_command {
                if let Ok(client) =
                    DapClient::spawn(bin, &c.adapter_args, wb.workspace_fs.root_path())
                {
                    if client.initialize(&c.adapter_type).is_ok() {
                        live_dap = Some(Arc::new(client));
                    }
                }
            }
        }

        if let Ok(mut st) = self.inner.write() {
            st.active_session = true;
            st.active_file = active_file.clone();
            st.active_line = Some(target_line);
            st.step_count = 1;
            st.dap = live_dap;
            Self::refresh_simulated_frame(&mut st, &line_text);
        }
        wb.is_debugging = true;
        wb.debug_toolbar_visible = true;
        wb.context_keys.set_bool("inDebugMode", true);
        wb.bottom_panel_visible = true;
        wb.active_panel_tab = BottomPanelTab::DebugConsole;
        let cfg_name = cfg
            .as_ref()
            .map(|c| c.name.as_str())
            .unwrap_or("Active Session");
        wb.debug_console_lines.push(format!(
            "[Debug] Started `{cfg_name}` — paused at {}:{}",
            active_file.as_deref().unwrap_or("<buffer>"),
            target_line + 1
        ));
        self.sync_editor_decorations(wb);
        wb.notify(
            NotificationLevel::Info,
            format!("Debugging started: {cfg_name}"),
            None,
            "strata.debug",
        );
        Some(Ok(json!(true)))
    }

    fn handle_debug_step(
        &self,
        wb: &mut WorkbenchState,
        cmd: &str,
    ) -> Option<Result<Value, String>> {
        let is_continue = cmd == "workbench.action.debug.continue";
        let (file_opt, next_line) = {
            let Ok(mut st) = self.inner.write() else {
                return Some(Ok(json!(false)));
            };
            if !st.active_session {
                return Some(Ok(json!(false)));
            }
            let cur = st.active_line.unwrap_or(0);
            let next = if is_continue {
                st.active_file
                    .as_ref()
                    .and_then(|f| st.breakpoints.get(f))
                    .and_then(|bps| bps.range((cur + 1)..).next().copied())
                    .unwrap_or(cur + 1)
            } else {
                cur + 1
            };
            st.active_line = Some(next);
            st.step_count += 1;
            (st.active_file.clone(), next)
        };
        let mut line_text = String::new();
        if let Some(ref f) = file_opt {
            let _ = wb.open_file_at(f, next_line, 0);
            if let Some(h) = wb.active_code_handle() {
                line_text = h.with_editor(|ed| {
                    ed.buffer().line(next_line).unwrap_or("").to_string()
                });
            }
        }
        if let Ok(mut st) = self.inner.write() {
            Self::refresh_simulated_frame(&mut st, &line_text);
        }
        wb.debug_console_lines.push(format!(
            "[Debug] {} -> {}:{}",
            cmd.rsplit('.').next().unwrap_or("step"),
            file_opt.as_deref().unwrap_or("<buffer>"),
            next_line + 1
        ));
        self.sync_editor_decorations(wb);
        Some(Ok(json!({ "line": next_line })))
    }

    fn handle_debug_stop(&self, wb: &mut WorkbenchState) -> Option<Result<Value, String>> {
        if let Ok(mut st) = self.inner.write() {
            if let Some(dap) = st.dap.take() {
                dap.disconnect();
            }
            st.active_session = false;
            st.active_line = None;
            st.call_stack.clear();
            st.variables.clear();
        }
        wb.is_debugging = false;
        wb.debug_toolbar_visible = false;
        wb.context_keys.set_bool("inDebugMode", false);
        wb.debug_console_lines
            .push("[Debug] Session terminated.".to_string());
        self.sync_editor_decorations(wb);
        Some(Ok(json!(true)))
    }

    fn handle_evaluate(
        &self,
        wb: &mut WorkbenchState,
        args: &Value,
    ) -> Option<Result<Value, String>> {
        let expr = args.as_str().unwrap_or("").trim().to_string();
        if expr.is_empty() {
            return Some(Ok(json!("")));
        }
        let result = if let Ok(st) = self.inner.read() {
            if let Some(dap) = &st.dap {
                let fid = st.call_stack.first().map(|f| f.id);
                dap.evaluate(&expr, fid)
                    .unwrap_or_else(|e| format!("[DAP error] {e}"))
            } else {
                Self::eval_local_expr(
                    &expr,
                    st.active_line.unwrap_or(0),
                    st.step_count,
                    st.breakpoints.values().map(BTreeSet::len).sum(),
                )
            }
        } else {
            String::new()
        };
        wb.debug_console_lines.push(format!("> {expr}"));
        wb.debug_console_lines.push(format!("  = {result}"));
        Some(Ok(json!(result)))
    }

    fn handle_set_watch_draft(&self, args: &Value) -> Option<Result<Value, String>> {
        if let Some(s) = args.as_str() {
            if let Ok(mut st) = self.inner.write() {
                st.watch_draft = s.to_string();
            }
        }
        Some(Ok(json!(true)))
    }

    fn handle_add_watch(&self) -> Option<Result<Value, String>> {
        if let Ok(mut st) = self.inner.write() {
            let expr = st.watch_draft.trim().to_string();
            if !expr.is_empty() {
                let val = Self::eval_local_expr(
                    &expr,
                    st.active_line.unwrap_or(0),
                    st.step_count,
                    st.breakpoints.values().map(BTreeSet::len).sum(),
                );
                st.watch_expressions.push((expr, val));
                st.watch_draft.clear();
            }
        }
        Some(Ok(json!(true)))
    }
}
