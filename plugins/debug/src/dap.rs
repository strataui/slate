use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

#[derive(Debug, Clone)]
pub struct DebugStackFrame {
    pub id: i64,
    pub name: String,
    pub file: String,
    pub line: usize, // 0-based
}

#[derive(Debug, Clone)]
pub struct DebugVariable {
    pub name: String,
    pub value: String,
    pub var_type: String,
}

#[derive(Debug, Clone)]
pub struct DapEvent {
    pub event: String,
    pub body: Value,
}

/// Real JSON-RPC 2.0 `Content-Length` stdio Debug Adapter Protocol (DAP) client.
pub struct DapClient {
    stdin: Arc<Mutex<ChildStdin>>,
    child: Mutex<Child>,
    next_seq: AtomicI64,
    pending: Arc<Mutex<HashMap<i64, Sender<Value>>>>,
    events_rx: Mutex<Receiver<DapEvent>>,
}

impl DapClient {
    /// Spawns a Debug Adapter process speaking DAP over stdin/stdout.
    pub fn spawn(program: &str, args: &[String], cwd: &str) -> Result<Self, String> {
        let mut child = Command::new(program)
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to spawn DAP adapter `{program}`: {e}"))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "DAP child stdin missing".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "DAP child stdout missing".to_string())?;

        let pending: Arc<Mutex<HashMap<i64, Sender<Value>>>> = Arc::new(Mutex::new(HashMap::new()));
        let (ev_tx, ev_rx) = mpsc::channel();

        spawn_reader_thread(stdout, Arc::clone(&pending), ev_tx);

        Ok(Self {
            stdin: Arc::new(Mutex::new(stdin)),
            child: Mutex::new(child),
            next_seq: AtomicI64::new(1),
            pending,
            events_rx: Mutex::new(ev_rx),
        })
    }

    /// Sends a DAP request and waits up to `timeout` for its matching response.
    pub fn request(
        &self,
        command: &str,
        arguments: Value,
        timeout: Duration,
    ) -> Result<Value, String> {
        let seq = self.next_seq.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        self.pending
            .lock()
            .map_err(|_| "DAP pending lock poisoned".to_string())?
            .insert(seq, tx);

        let payload = json!({
            "seq": seq,
            "type": "request",
            "command": command,
            "arguments": arguments,
        });
        let body = payload.to_string();
        let frame = format!("Content-Length: {}\r\n\r\n{}", body.len(), body);
        {
            let mut stdin = self
                .stdin
                .lock()
                .map_err(|_| "DAP stdin lock poisoned".to_string())?;
            stdin
                .write_all(frame.as_bytes())
                .and_then(|_| stdin.flush())
                .map_err(|e| format!("DAP write failed: {e}"))?;
        }

        let resp = rx
            .recv_timeout(timeout)
            .map_err(|_| format!("DAP request `{command}` timed out"))?;
        if resp.get("success").and_then(Value::as_bool) == Some(false) {
            let msg = resp
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("DAP error");
            return Err(msg.to_string());
        }
        Ok(resp.get("body").cloned().unwrap_or(Value::Null))
    }

    /// Performs the standard DAP `initialize` handshake.
    pub fn initialize(&self, adapter_id: &str) -> Result<Value, String> {
        self.request(
            "initialize",
            json!({
                "clientID": "slate",
                "clientName": "Slate",
                "adapterID": adapter_id,
                "linesStartAt1": true,
                "columnsStartAt1": true,
                "pathFormat": "path",
            }),
            Duration::from_secs(3),
        )
    }

    pub fn set_breakpoints(&self, source_path: &str, lines_1based: &[usize]) -> Result<Value, String> {
        let bps: Vec<Value> = lines_1based.iter().map(|l| json!({ "line": l })).collect();
        self.request(
            "setBreakpoints",
            json!({
                "source": { "path": source_path },
                "breakpoints": bps,
            }),
            Duration::from_secs(3),
        )
    }

    pub fn stack_trace(&self, thread_id: i64) -> Result<Vec<DebugStackFrame>, String> {
        let body = self.request(
            "stackTrace",
            json!({ "threadId": thread_id, "startFrame": 0, "levels": 20 }),
            Duration::from_secs(3),
        )?;
        let mut out = Vec::new();
        if let Some(arr) = body.get("stackFrames").and_then(Value::as_array) {
            for f in arr {
                out.push(DebugStackFrame {
                    id: f.get("id").and_then(Value::as_i64).unwrap_or(0),
                    name: f
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("<frame>")
                        .to_string(),
                    file: f
                        .get("source")
                        .and_then(|s| s.get("path").or_else(|| s.get("name")))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    line: f
                        .get("line")
                        .and_then(Value::as_u64)
                        .unwrap_or(1)
                        .saturating_sub(1) as usize,
                });
            }
        }
        Ok(out)
    }

    pub fn variables(&self, variables_reference: i64) -> Result<Vec<DebugVariable>, String> {
        let body = self.request(
            "variables",
            json!({ "variablesReference": variables_reference }),
            Duration::from_secs(3),
        )?;
        let mut out = Vec::new();
        if let Some(arr) = body.get("variables").and_then(Value::as_array) {
            for v in arr {
                out.push(DebugVariable {
                    name: v.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                    value: v.get("value").and_then(Value::as_str).unwrap_or("").to_string(),
                    var_type: v.get("type").and_then(Value::as_str).unwrap_or("").to_string(),
                });
            }
        }
        Ok(out)
    }

    pub fn evaluate(&self, expression: &str, frame_id: Option<i64>) -> Result<String, String> {
        let mut args = json!({ "expression": expression, "context": "repl" });
        if let Some(fid) = frame_id {
            args["frameId"] = json!(fid);
        }
        let body = self.request("evaluate", args, Duration::from_secs(3))?;
        Ok(body
            .get("result")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string())
    }

    pub fn drain_events(&self) -> Vec<DapEvent> {
        let mut out = Vec::new();
        if let Ok(rx) = self.events_rx.lock() {
            while let Ok(ev) = rx.try_recv() {
                out.push(ev);
            }
        }
        out
    }

    pub fn disconnect(&self) {
        let _ = self.request("disconnect", json!({ "terminateDebuggee": true }), Duration::from_millis(500));
        if let Ok(mut ch) = self.child.lock() {
            let _ = ch.kill();
            let _ = ch.wait();
        }
    }
}

impl Drop for DapClient {
    fn drop(&mut self) {
        if let Ok(mut ch) = self.child.lock() {
            let _ = ch.kill();
            let _ = ch.wait();
        }
    }
}

fn spawn_reader_thread(
    stdout: ChildStdout,
    pending: Arc<Mutex<HashMap<i64, Sender<Value>>>>,
    ev_tx: Sender<DapEvent>,
) {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            let mut content_len: usize = 0;
            loop {
                let mut header = String::new();
                match reader.read_line(&mut header) {
                    Ok(0) | Err(_) => return,
                    Ok(_) => {
                        let h = header.trim();
                        if h.is_empty() {
                            break;
                        }
                        if let Some(rest) = h
                            .strip_prefix("Content-Length:")
                            .or_else(|| h.strip_prefix("content-length:"))
                        {
                            content_len = rest.trim().parse().unwrap_or(0);
                        }
                    }
                }
            }
            if content_len == 0 {
                continue;
            }
            let mut buf = vec![0u8; content_len];
            if std::io::Read::read_exact(&mut reader, &mut buf).is_err() {
                return;
            }
            let Ok(msg) = serde_json::from_slice::<Value>(&buf) else {
                continue;
            };
            match msg.get("type").and_then(Value::as_str) {
                Some("response") => {
                    if let Some(req_seq) = msg.get("request_seq").and_then(Value::as_i64) {
                        if let Ok(mut map) = pending.lock() {
                            if let Some(tx) = map.remove(&req_seq) {
                                let _ = tx.send(msg);
                            }
                        }
                    }
                }
                Some("event") => {
                    let ev_name = msg
                        .get("event")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let body = msg.get("body").cloned().unwrap_or(Value::Null);
                    let _ = ev_tx.send(DapEvent {
                        event: ev_name,
                        body,
                    });
                }
                _ => {}
            }
        }
    });
}
