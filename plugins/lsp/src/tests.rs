use std::time::Duration;

use strata_editor::DiagnosticSeverity;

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

mod extension_lifecycle_tests {
    use std::sync::Arc;

    use slate_plugin_api::ContributedLsp;

    use super::super::LspPlugin;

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
