use std::time::Duration;

use serde_json::{json, Value};
use slate_workbench::WorkbenchState;

use super::*;

#[test]
fn real_stdio_mock_dap_roundtrip() {
    let mock_dap = r#"
import sys, json

def send(obj):
    raw = json.dumps(obj).encode('utf-8')
    sys.stdout.buffer.write(f"Content-Length: {len(raw)}\r\n\r\n".encode('ascii') + raw)
    sys.stdout.buffer.flush()

seq = 1
while True:
    hdrs = {}
    while True:
        line = sys.stdin.buffer.readline()
        if not line:
            sys.exit(0)
        s = line.decode('ascii').strip()
        if not s:
            break
        k, v = s.split(':', 1)
        hdrs[k.lower()] = v.strip()
    n = int(hdrs.get('content-length', '0'))
    body = sys.stdin.buffer.read(n)
    req = json.loads(body.decode('utf-8'))
    cmd = req.get('command')
    rseq = req.get('seq')
    if cmd == 'initialize':
        send({"seq": seq, "type": "response", "request_seq": rseq, "success": True, "command": cmd, "body": {"supportsConfigurationDoneRequest": True}})
        seq += 1
    elif cmd == 'setBreakpoints':
        bps = [{"verified": True, "line": b["line"]} for b in req["arguments"].get("breakpoints", [])]
        send({"seq": seq, "type": "response", "request_seq": rseq, "success": True, "command": cmd, "body": {"breakpoints": bps}})
        seq += 1
        send({"seq": seq, "type": "event", "event": "stopped", "body": {"reason": "breakpoint", "threadId": 1}})
        seq += 1
    elif cmd == 'stackTrace':
        send({"seq": seq, "type": "response", "request_seq": rseq, "success": True, "command": cmd, "body": {"stackFrames": [{"id": 10, "name": "compute", "source": {"path": "src/main.rs"}, "line": 42, "column": 1}]}})
        seq += 1
    elif cmd == 'variables':
        send({"seq": seq, "type": "response", "request_seq": rseq, "success": True, "command": cmd, "body": {"variables": [{"name": "count", "value": "99", "type": "usize"}]}})
        seq += 1
    elif cmd == 'evaluate':
        send({"seq": seq, "type": "response", "request_seq": rseq, "success": True, "command": cmd, "body": {"result": "198"}})
        seq += 1
    elif cmd == 'disconnect':
        send({"seq": seq, "type": "response", "request_seq": rseq, "success": True, "command": cmd, "body": {}})
        sys.exit(0)
"#;

    let client = DapClient::spawn(
        "python3",
        &["-u".to_string(), "-c".to_string(), mock_dap.to_string()],
        "/tmp",
    )
    .expect("spawn mock DAP");

    let caps = client.initialize("mock-dap").expect("initialize");
    assert_eq!(caps["supportsConfigurationDoneRequest"], json!(true));

    let bp_resp = client.set_breakpoints("src/main.rs", &[42]).expect("setBreakpoints");
    assert_eq!(bp_resp["breakpoints"][0]["verified"], json!(true));

    let frames = client.stack_trace(1).expect("stackTrace");
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].name, "compute");
    assert_eq!(frames[0].line, 41);

    let vars = client.variables(1).expect("variables");
    assert_eq!(vars[0].name, "count");
    assert_eq!(vars[0].value, "99");

    let eval = client.evaluate("count * 2", Some(10)).expect("evaluate");
    assert_eq!(eval, "198");

    std::thread::sleep(Duration::from_millis(50));
    let events = client.drain_events();
    assert!(events.iter().any(|e| e.event == "stopped"));

    client.disconnect();
}

#[test]
fn debug_plugin_breakpoints_session_and_eval() {
    let tmp = std::env::temp_dir().join("strata_debug_plugin_test");
    let _ = std::fs::create_dir_all(&tmp);
    std::fs::write(tmp.join("demo.rs"), "fn main() {\n    let x = 42;\n    println!(\"{x}\");\n}\n").unwrap();

    let mut wb = WorkbenchState::new(&tmp);
    let dbg = DebugPlugin::new(&wb);
    wb.register_plugin(dbg.clone());
    wb.action_hooks.push(dbg.action_hook());

    wb.open_file("demo.rs").unwrap();
    wb.execute_command("editor.debug.action.toggleBreakpoint", json!({ "path": "demo.rs", "line": 1 })).unwrap();
    wb.execute_command("workbench.action.debug.start", Value::Null).unwrap();
    assert!(wb.is_debugging);
    assert!(wb.debug_toolbar_visible);

    let eval = wb.execute_command("debug.evaluate", json!("21 + 21")).unwrap();
    assert_eq!(eval, json!("42"));

    wb.execute_command("workbench.action.debug.stepOver", Value::Null).unwrap();
    wb.execute_command("workbench.action.debug.stop", Value::Null).unwrap();
    assert!(!wb.is_debugging);
}
