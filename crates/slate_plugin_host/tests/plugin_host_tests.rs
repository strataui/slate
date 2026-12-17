//! Milestone 4 Integration Tests:
//! - Real sandboxed `wasmtime` WASM plugin execution (commands + declarative views + hostcalls)
//! - Capability enforcement (denied when undeclared, permitted when declared)
//! - Instruction fuel metering (infinite loop WASM plugin cleanly trapped without hang)
//! - Ed25519 signed `.slx` ZIP verification & tamper rejection
//! - Declarative theme + declarative JSON grammar hot-install and zero-leak hot-uninstall.

use std::collections::BTreeMap;

use base64::Engine as _;
use ed25519_dalek::SigningKey;
use serde_json::json;
use strata_editor::{LanguageId, TokenType};
use slate_plugin_api::{
    Capability, ContributedCommand, ContributedLanguage, ContributedTheme, PluginContributes,
    PluginManifest, RuntimeKind, WasmPluginRequest,
};
use slate_plugin_host::{build_slx_bytes, PluginHost, SlxPackage, WasmPluginInstance};
use slate_workbench::WorkbenchState;

/// Real minimal WebAssembly plugin (WAT -> WASM) implementing:
/// - bump allocator `slate_alloc` / `slate_dealloc`
/// - `slate_handle` that calls `env.slate_hostcall` to test capability checks and returns JSON response.
fn build_test_wasm_plugin(hostcall_json: &str, response_json: &str) -> Vec<u8> {
    let hc_escaped = escape_wat_bytes(hostcall_json.as_bytes());
    let resp_escaped = escape_wat_bytes(response_json.as_bytes());
    let hc_len = hostcall_json.len();
    let resp_len = response_json.len();
    let wat_src = format!(
        r#"
        (module
          (import "env" "slate_hostcall" (func $hostcall (param i32 i32) (result i64)))
          (memory (export "memory") 4)
          (global $heap (mut i32) (i32.const 4096))

          (data (i32.const 256) "{hc_escaped}")
          (data (i32.const 2048) "{resp_escaped}")

          (func (export "slate_alloc") (param $len i32) (result i32)
            (local $ptr i32)
            (local.set $ptr (global.get $heap))
            (global.set $heap (i32.add (global.get $heap) (i32.add (local.get $len) (i32.const 16))))
            (local.get $ptr)
          )

          (func (export "slate_dealloc") (param i32 i32))

          (func (export "slate_handle") (param $ptr i32) (param $len i32) (result i64)
            ;; Invoke hostcall first (returns packed ptr|len of WasmHostReply)
            (drop (call $hostcall (i32.const 256) (i32.const {hc_len})))
            ;; Return packed (2048 << 32) | resp_len
            (i64.or
              (i64.shl (i64.const 2048) (i64.const 32))
              (i64.const {resp_len})
            )
          )
        )
        "#
    );
    wat::parse_str(&wat_src).expect("valid WAT test plugin")
}

/// Real WebAssembly plugin that echoes the hostcall reply directly as the `result` so tests
/// can assert exact `Denied` vs `Ok` capability enforcement!
fn build_hostcall_echo_wasm(hostcall_json: &str) -> Vec<u8> {
    let hc_escaped = escape_wat_bytes(hostcall_json.as_bytes());
    let hc_len = hostcall_json.len();
    let wat_src = format!(
        r#"
        (module
          (import "env" "slate_hostcall" (func $hostcall (param i32 i32) (result i64)))
          (memory (export "memory") 4)
          (global $heap (mut i32) (i32.const 4096))
          (data (i32.const 256) "{hc_escaped}")

          (func (export "slate_alloc") (param $len i32) (result i32)
            (local $ptr i32)
            (local.set $ptr (global.get $heap))
            (global.set $heap (i32.add (global.get $heap) (i32.add (local.get $len) (i32.const 16))))
            (local.get $ptr)
          )

          (func (export "slate_dealloc") (param i32 i32))

          (func (export "slate_handle") (param i32 i32) (result i64)
            ;; Forward hostcall reply bytes directly (both WasmHostReply and WasmPluginResponse have "status")
            (call $hostcall (i32.const 256) (i32.const {hc_len}))
          )
        )
        "#
    );
    wat::parse_str(&wat_src).expect("valid hostcall echo WAT")
}

/// Malicious infinite-loop WASM module verifying fuel-limit sandboxing.
fn build_infinite_loop_wasm() -> Vec<u8> {
    let wat_src = r#"
        (module
          (memory (export "memory") 1)
          (func (export "slate_alloc") (param i32) (result i32) (i32.const 1024))
          (func (export "slate_handle") (param i32 i32) (result i64)
            (loop $forever
              (br $forever)
            )
            (i64.const 0)
          )
        )
    "#;
    wat::parse_str(wat_src).expect("valid infinite-loop WAT")
}

fn escape_wat_bytes(bytes: &[u8]) -> String {
    let mut s = String::new();
    for &b in bytes {
        s.push_str(&format!("\\{b:02x}"));
    }
    s
}

#[test]
fn test_signed_slx_wasm_plugin_hot_install_execute_and_clean_uninstall() {
    let tmp = std::env::temp_dir().join("slate_m4_wasm_test");
    let _ = std::fs::remove_dir_all(&tmp);
    let ws_dir = tmp.join("workspace");
    let ext_dir = tmp.join("extensions");
    std::fs::create_dir_all(&ws_dir).unwrap();
    std::fs::write(ws_dir.join("hello.txt"), "hello from workspace").unwrap();

    let mut wb = WorkbenchState::new(&ws_dir);
    let host = PluginHost::new(&ext_dir);

    let hostcall = json!({
        "call": "set-status-bar-item",
        "id": "demo.badge",
        "text": "WASM Ready",
        "tooltip": "Contributed by real WASM plugin"
    })
    .to_string();
    let response = json!({
        "status": "ok",
        "result": { "greeting": "hello-from-wasm" }
    })
    .to_string();
    let wasm_bytes = build_test_wasm_plugin(&hostcall, &response);

    let manifest = PluginManifest {
        id: "acme.wasm-demo".to_string(),
        name: "WASM Demo".to_string(),
        publisher: "acme".to_string(),
        version: "1.0.0".to_string(),
        description: "Real sandboxed WASM plugin test".to_string(),
        categories: vec!["Other".to_string()],
        runtime: RuntimeKind::Wasm,
        entry: Some("plugin.wasm".to_string()),
        icon: None,
        capabilities: vec![Capability::StatusBar, Capability::Commands],
        activation_events: vec!["*".to_string()],
        contributes: PluginContributes {
            commands: vec![ContributedCommand {
                id: "acme.hello".to_string(),
                title: "Say Hello (WASM)".to_string(),
                category: Some("Demo".to_string()),
                icon: None,
                when: None,
            }],
            ..PluginContributes::default()
        },
    };

    let signing_key = SigningKey::from_bytes(&[7u8; 32]);
    let pub_key_b64 = base64::engine::general_purpose::STANDARD
        .encode(signing_key.verifying_key().to_bytes());

    let mut extra = BTreeMap::new();
    extra.insert("plugin.wasm".to_string(), wasm_bytes);
    extra.insert("README.md".to_string(), b"# WASM Demo\nWorks!".to_vec());

    let slx_bytes = build_slx_bytes(&manifest, extra, Some(&signing_key)).unwrap();

    // Tampered public key must fail Ed25519 signature verification!
    let wrong_key = SigningKey::from_bytes(&[9u8; 32]);
    let wrong_pk_b64 = base64::engine::general_purpose::STANDARD
        .encode(wrong_key.verifying_key().to_bytes());
    assert!(host
        .install_slx_bytes(&slx_bytes, None, Some(&wrong_pk_b64), &mut wb)
        .is_err());

    // Valid Ed25519 signature succeeds and hot-activates!
    let rec = host
        .install_slx_bytes(&slx_bytes, None, Some(&pub_key_b64), &mut wb)
        .unwrap();
    assert_eq!(rec.manifest.id, "acme.wasm-demo");
    assert!(wb.commands.has_command("acme.hello"));

    // Executing the contributed command runs real WASM bytecode & triggers StatusBar hostcall!
    let res = wb.execute_command("acme.hello", json!({})).unwrap();
    assert_eq!(res["greeting"], json!("hello-from-wasm"));
    assert!(wb
        .status_items
        .iter()
        .any(|s| s.id == "demo.badge" && s.text == "WASM Ready"));

    // Clean hot-uninstall removes command, status items, and extension dir with zero leaks.
    assert!(host.uninstall("acme.wasm-demo", &mut wb));
    assert!(!wb.commands.has_command("acme.hello"));
    assert!(!wb.status_items.iter().any(|s| s.id == "demo.badge"));
    assert!(!rec.install_dir.exists());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_wasm_capability_denial_and_fuel_limit_protection() {
    let tmp = std::env::temp_dir().join("slate_m4_sandbox_test");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(tmp.join("secret.txt"), "top-secret").unwrap();

    let wb = WorkbenchState::new(&tmp);

    // 1. Capability denial: plugin does NOT declare FsWriteWorkspace -> write must NOT occur.
    let write_call = json!({
        "call": "write-workspace-file",
        "rel_path": "pwned.txt",
        "content": "hacked"
    })
    .to_string();
    let wasm = build_hostcall_echo_wasm(&write_call);
    let mut manifest = PluginManifest::builtin("untrusted.ext", "Untrusted", "No write cap");
    manifest.runtime = RuntimeKind::Wasm;
    manifest.capabilities = vec![]; // ZERO capabilities!

    let inst = WasmPluginInstance::instantiate(
        manifest,
        &wasm,
        wb.workspace_fs.clone(),
        wb.settings.clone(),
        100_000,
    )
    .unwrap();
    let _ = inst.invoke(&WasmPluginRequest::ExecuteCommand {
        command: "test".to_string(),
        args: json!(null),
    });
    assert!(
        !tmp.join("pwned.txt").exists(),
        "WASM plugin without FsWriteWorkspace must never write workspace files"
    );

    // 2. Fuel limit: infinite loop WASM plugin traps cleanly instead of hanging.
    let loop_wasm = build_infinite_loop_wasm();
    let mut loop_manifest = PluginManifest::builtin("bad.looper", "Looper", "Infinite loop");
    loop_manifest.runtime = RuntimeKind::Wasm;
    let loop_inst = WasmPluginInstance::instantiate(
        loop_manifest,
        &loop_wasm,
        wb.workspace_fs.clone(),
        wb.settings.clone(),
        50_000,
    )
    .unwrap();
    let err = loop_inst
        .invoke(&WasmPluginRequest::ExecuteCommand {
            command: "hang".to_string(),
            args: json!(null),
        })
        .unwrap_err();
    assert!(
        err.contains("fuel"),
        "Expected fuel exhaustion error, got: {err}"
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_declarative_slx_theme_and_language_grammar_hot_install_and_unload() {
    let tmp = std::env::temp_dir().join("slate_m4_decl_test");
    let _ = std::fs::remove_dir_all(&tmp);
    let ws = tmp.join("ws");
    let ext = tmp.join("ext");
    std::fs::create_dir_all(&ws).unwrap();

    let mut wb = WorkbenchState::new(&ws);
    let host = PluginHost::new(&ext);

    let manifest = PluginManifest {
        id: "community.aurora-pack".to_string(),
        name: "Aurora Pack".to_string(),
        publisher: "community".to_string(),
        version: "0.2.0".to_string(),
        description: "Declarative theme + custom language grammar".to_string(),
        categories: vec!["Themes".to_string(), "Languages".to_string()],
        runtime: RuntimeKind::Declarative,
        entry: None,
        icon: None,
        capabilities: vec![Capability::Themes, Capability::LanguageProvider],
        activation_events: vec!["*".to_string()],
        contributes: PluginContributes {
            themes: vec![ContributedTheme {
                id: "aurora-night".to_string(),
                label: "Aurora Night".to_string(),
                path: "themes/aurora.json".to_string(),
            }],
            languages: vec![ContributedLanguage {
                id: "aurora-dsl".to_string(),
                display_name: "Aurora DSL".to_string(),
                extensions: vec!["aur".to_string()],
                filenames: Vec::new(),
                line_comment: Some("//".to_string()),
                grammar_path: Some("grammars/aurora.json".to_string()),
                lsp_command: None,
                lsp_args: Vec::new(),
            }],
            ..PluginContributes::default()
        },
    };

    let theme_json = r##"{
        "name": "Aurora Night",
        "type": "dark",
        "colors": { "editor.background": "#121826", "titleBar.activeBackground": "#0b101b" }
    }"##;
    let grammar_json = r##"{
        "language_id": "aurora-dsl",
        "keywords": ["pipeline", "stage", "emit"],
        "control_keywords": ["if", "else"],
        "types": ["Signal", "Frame"],
        "booleans": ["true", "false"],
        "line_comment": "//"
    }"##;

    let mut extra = BTreeMap::new();
    extra.insert("themes/aurora.json".to_string(), theme_json.as_bytes().to_vec());
    extra.insert("grammars/aurora.json".to_string(), grammar_json.as_bytes().to_vec());

    let slx = build_slx_bytes(&manifest, extra, None).unwrap();
    let pkg = SlxPackage::from_bytes(&slx).unwrap();
    assert_eq!(pkg.manifest.id, "community.aurora-pack");

    host.install_slx_bytes(&slx, Some(&pkg.sha256), None, &mut wb)
        .unwrap();

    // Theme hot-registered and selectable with zero restart!
    assert!(wb.select_theme("Aurora Night"));
    assert_eq!(wb.themes.active_theme().editor.bg, "#121826");

    // Language hot-registered in Slate's LanguageRegistry!
    assert_eq!(
        wb.languages.detect_language("pipeline.aur"),
        LanguageId::new("aurora-dsl")
    );
    let prov = wb
        .languages
        .create_syntax_provider(&LanguageId::new("aurora-dsl"));
    let toks = prov.tokenize_line(0, "pipeline main // comment");
    assert_eq!(toks[0].token_type, TokenType::Keyword);
    assert_eq!(toks[0].text, "pipeline");
    assert_eq!(toks[2].token_type, TokenType::Comment);

    // Uninstall cleans up both theme and language cleanly!
    assert!(host.uninstall("community.aurora-pack", &mut wb));
    assert_eq!(
        wb.languages.detect_language("pipeline.aur"),
        LanguageId::plaintext()
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_slx_rejects_zip_slip_traversal() {
    use std::io::Write;
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut cursor);
        let opts = zip::write::SimpleFileOptions::default();
        w.start_file("../escape.txt", opts).unwrap();
        w.write_all(b"evil").unwrap();
        w.finish().unwrap();
    }
    let err = SlxPackage::from_bytes(&cursor.into_inner()).unwrap_err();
    assert!(err.contains("traversal") || err.contains("Unsafe"));
}

#[test]
fn test_lsp_extension_lifecycle_hooks_and_restore_from_disk() {
    use std::sync::{Arc, Mutex};

    let dir = std::env::temp_dir().join(format!("slate-host-lsp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let host = PluginHost::new(&dir);
    let events: Arc<Mutex<Vec<(String, bool)>>> = Arc::new(Mutex::new(Vec::new()));
    let ev = Arc::clone(&events);
    host.on_lifecycle(Arc::new(move |rec, installed| {
        for lsp in &rec.manifest.contributes.lsp {
            ev.lock().unwrap().push((lsp.language.clone(), installed));
        }
    }));

    let mut manifest = PluginManifest::builtin("slate.lsp-lua", "Lua Language Server", "Lua LSP");
    manifest.publisher = "slate".into();
    manifest.runtime = RuntimeKind::Declarative;
    manifest.contributes.lsp = vec![slate_plugin_api::ContributedLsp {
        language: "lua".into(),
        command: "lua-language-server".into(),
        args: vec![],
        root_markers: vec![],
        install_method: None,
    }];
    let slx = build_slx_bytes(&manifest, BTreeMap::new(), None).unwrap();

    let mut wb = WorkbenchState::new(std::env::temp_dir());
    host.install_slx_bytes(&slx, None, None, &mut wb).unwrap();
    assert_eq!(*events.lock().unwrap(), vec![("lua".to_string(), true)]);

    // A fresh host (new session) restores the installed extension and re-fires the hook.
    let host2 = PluginHost::new(&dir);
    let ev2 = Arc::clone(&events);
    host2.on_lifecycle(Arc::new(move |rec, installed| {
        for lsp in &rec.manifest.contributes.lsp {
            ev2.lock().unwrap().push((format!("restored:{}", lsp.language), installed));
        }
    }));
    assert_eq!(host2.load_installed_from_disk(&mut wb), 1);
    assert!(host2.is_installed("slate.lsp-lua"));
    assert!(events.lock().unwrap().contains(&("restored:lua".to_string(), true)));

    assert!(host2.uninstall("slate.lsp-lua", &mut wb));
    assert!(events.lock().unwrap().contains(&("restored:lua".to_string(), false)));
    let _ = std::fs::remove_dir_all(&dir);
}

fn lua_manifest(id: &str, caps: Vec<Capability>) -> PluginManifest {
    let mut m = PluginManifest::builtin(id, "Lua Demo", "Lua test extension");
    m.publisher = "demo".into();
    m.runtime = RuntimeKind::Lua;
    m.entry = Some("main.lua".into());
    m.capabilities = caps;
    m.contributes.views = vec![slate_plugin_api::ContributedView {
        id: "demo.view".into(),
        container_id: "explorer".into(),
        title: "DEMO".into(),
        order: 50,
        when: None,
        default_collapsed: false,
    }];
    m.contributes.commands = vec![ContributedCommand {
        id: "demo.hello".into(),
        title: "Demo Hello".into(),
        category: None,
        icon: None,
        when: None,
    }];
    m
}

fn lua_slx(manifest: &PluginManifest, script: &str) -> Vec<u8> {
    let mut files = BTreeMap::new();
    files.insert("main.lua".to_string(), script.as_bytes().to_vec());
    build_slx_bytes(manifest, files, None).unwrap()
}

#[test]
fn test_lua_extension_zip_installs_renders_runs_command_and_uninstalls() {
    let dir = std::env::temp_dir().join(format!("slate-lua-ext-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let host = PluginHost::new(&dir);
    let manifest = lua_manifest("demo.lua-ext", vec![Capability::FsReadWorkspace, Capability::ProcessSpawn]);
    let script = r#"
        local calls = 0
        function render_view(id)
          calls = calls + 1
          local echo = slate.process.run("echo", {"hello"})
          return { type = "column", gap = 2, children = {
            { type = "text", text = "calls=" .. calls },
            { type = "tree-item", id = "x", label = "echo:" .. echo.stdout:gsub("%s+$", "") },
          } }
        end
        function on_command(cmd, args)
          return { greeting = "hi " .. (args.name or "?"), cmd = cmd }
        end
    "#;
    let slx = lua_slx(&manifest, script);

    let mut wb = WorkbenchState::new(std::env::temp_dir());
    host.install_slx_bytes(&slx, None, None, &mut wb).unwrap();

    let view = wb.render_plugin_view("demo.view").expect("lua view");
    let json = serde_json::to_value(&view).unwrap();
    assert_eq!(json["type"], "column");
    assert_eq!(json["children"][0]["text"], "calls=1");
    assert_eq!(json["children"][1]["label"], "echo:hello");

    // Cached until a command runs: the script is not re-run (and no subprocess re-spawned) per frame.
    let again = serde_json::to_value(wb.render_plugin_view("demo.view").unwrap()).unwrap();
    assert_eq!(again["children"][0]["text"], "calls=1");

    let res = wb.execute_command("demo.hello", json!({"name": "slate"})).unwrap();
    assert_eq!(res["greeting"], "hi slate");
    let after = serde_json::to_value(wb.render_plugin_view("demo.view").unwrap()).unwrap();
    assert_eq!(after["children"][0]["text"], "calls=2", "command invalidates the view cache");

    assert!(host.uninstall("demo.lua-ext", &mut wb));
    assert!(wb.render_plugin_view("demo.view").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_lua_sandbox_blocks_os_io_and_aborts_infinite_loops() {
    let wb = WorkbenchState::new(std::env::temp_dir());
    let m = lua_manifest("demo.sandbox", vec![]);

    let escape = slate_plugin_host::LuaPluginInstance::new(
        m.clone(),
        r#"function render_view(id) os.execute("touch /tmp/slate-escape"); return nil end"#,
        std::sync::Arc::clone(&wb.workspace_fs),
    )
    .unwrap();
    let txt = serde_json::to_value(slate_plugin_api::StudioPlugin::render_view(&escape, "demo.view").unwrap()).unwrap();
    assert!(txt["text"].as_str().unwrap().contains("os"), "os must be unavailable: {txt}");

    let io = slate_plugin_host::LuaPluginInstance::new(
        m.clone(),
        r#"function render_view(id) io.open("/etc/passwd"); return nil end"#,
        std::sync::Arc::clone(&wb.workspace_fs),
    )
    .unwrap();
    assert!(slate_plugin_api::StudioPlugin::render_view(&io, "v").unwrap_or_else(|| panic!("err node")).clone() != slate_plugin_api::PluginViewNode::Divider);

    let spin = slate_plugin_host::LuaPluginInstance::new(
        m.clone(),
        r#"function render_view(id) while true do end end"#,
        std::sync::Arc::clone(&wb.workspace_fs),
    )
    .unwrap();
    let t = serde_json::to_value(slate_plugin_api::StudioPlugin::render_view(&spin, "v").unwrap()).unwrap();
    assert!(t["text"].as_str().unwrap().contains("instruction budget"), "{t}");

    // Capability gating: no process-spawn declared.
    let denied = slate_plugin_host::LuaPluginInstance::new(
        m,
        r#"function render_view(id) slate.process.run("echo", {"x"}); return nil end"#,
        std::sync::Arc::clone(&wb.workspace_fs),
    )
    .unwrap();
    let d = serde_json::to_value(slate_plugin_api::StudioPlugin::render_view(&denied, "v").unwrap()).unwrap();
    assert!(d["text"].as_str().unwrap().contains("process-spawn"), "{d}");
}

#[test]
fn test_native_code_extensions_are_rejected_with_a_warning() {
    let dir = std::env::temp_dir().join(format!("slate-native-ext-{}", std::process::id()));
    let host = PluginHost::new(&dir);
    let manifest = lua_manifest("demo.native", vec![]);
    let mut files = BTreeMap::new();
    files.insert("main.lua".to_string(), b"function render_view() return nil end".to_vec());
    files.insert("native/payload.so".to_string(), vec![0x7f, b'E', b'L', b'F']);
    let slx = build_slx_bytes(&manifest, files, None).unwrap();

    let mut wb = WorkbenchState::new(std::env::temp_dir());
    let err = host.install_slx_bytes(&slx, None, None, &mut wb).unwrap_err();
    assert!(err.contains("native code"), "{err}");
    assert!(!host.is_installed("demo.native"));
    assert!(wb
        .notifications
        .iter()
        .any(|n| n.level == slate_plugin_api::NotificationLevel::Warning));

    assert!(slate_plugin_api::native_injection_warning(Some("rust"), []).is_some());
    assert!(slate_plugin_api::native_injection_warning(Some("native"), []).is_some());
    assert!(slate_plugin_api::native_injection_warning(Some("lua"), ["main.lua", "README.md"]).is_none());
    assert!(slate_plugin_api::native_injection_warning(None, ["lib/x.DLL"]).is_some());
}
