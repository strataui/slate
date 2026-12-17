//! Smoke-tests every shipped Lua extension in `marketplace/tools` against a sample workspace:
//! each contributed view must render without a Lua or view-schema error.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::json;
use slate_plugin_api::{PluginManifest, StudioPlugin};
use slate_plugin_host::LuaPluginInstance;
use slate_workbench::WorkbenchState;

fn tools_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../marketplace/tools")
}

fn sample_workspace() -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("slate-ext-smoke-{}-{}", std::process::id(), n));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".venv")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join(".venv/pyvenv.cfg"), "home = /usr/bin\nversion = 3.12.1\n").unwrap();
    std::fs::write(dir.join("pyproject.toml"), "[project]\nname = \"demo\"\n").unwrap();
    std::fs::write(
        dir.join("CMakeLists.txt"),
        "cmake_minimum_required(VERSION 3.20)\nproject(Demo)\nfind_package(Threads)\nadd_executable(app src/main.cpp)\nadd_library(core STATIC src/core.cpp)\n",
    )
    .unwrap();
    std::fs::write(dir.join("src/main.cpp"), "// TODO: wire up\nint main() { return 0; } // FIXME later\n").unwrap();
    std::fs::write(dir.join("src/core.cpp"), "int core() { return 1; }\n").unwrap();
    dir
}

fn load(name: &str, wb: &WorkbenchState) -> LuaPluginInstance {
    let dir = tools_dir().join(name);
    let manifest: PluginManifest =
        serde_json::from_str(&std::fs::read_to_string(dir.join("manifest.json")).unwrap()).unwrap();
    let src = std::fs::read_to_string(dir.join("main.lua")).unwrap();
    LuaPluginInstance::new(manifest, &src, Arc::clone(&wb.workspace_fs))
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn every_lua_extension_renders_all_of_its_views_without_errors() {
    let wb = WorkbenchState::new(sample_workspace());
    let mut checked = 0;
    for entry in std::fs::read_dir(tools_dir()).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let ext = load(&name, &wb);
        let manifest = ext.manifest();
        assert!(!manifest.contributes.views.is_empty(), "{name} contributes no views");
        for v in &manifest.contributes.views {
            let node = ext
                .render_view(&v.id)
                .unwrap_or_else(|| panic!("{name}: view {} returned nothing", v.id));
            let text = serde_json::to_string(&node).unwrap();
            assert!(
                !text.contains("Invalid view returned") && !text.contains("stack traceback") && !text.contains("runtime error"),
                "{name}: view {} produced an error: {text}",
                v.id
            );
            checked += 1;
        }
    }
    assert!(checked >= 14, "expected all extension views to be checked, got {checked}");
}

#[test]
fn todo_tree_python_and_cpp_find_real_workspace_data() {
    let wb = WorkbenchState::new(sample_workspace());

    let todo = serde_json::to_string(&load("todo-tree", &wb).render_view("todo.items").unwrap()).unwrap();
    assert!(todo.contains("src/main.cpp") && todo.contains("TODO") && todo.contains("FIXME"), "{todo}");

    let py = serde_json::to_string(&load("python-env", &wb).render_view("python.projects").unwrap()).unwrap();
    assert!(py.contains("pyproject.toml") && py.contains(".venv"), "{py}");

    let cpp = serde_json::to_string(&load("cpp-tools", &wb).render_view("cpp.outline").unwrap()).unwrap();
    assert!(cpp.contains("Demo") && cpp.contains("app") && cpp.contains("core") && cpp.contains("Threads"), "{cpp}");

    let wc = serde_json::to_string(&load("word-counter", &wb).render_view("wordcount.summary").unwrap()).unwrap();
    assert!(wc.contains("Words") && wc.contains(".cpp"), "{wc}");
}

#[test]
fn containers_extension_reports_missing_docker_cleanly_or_lists_data() {
    let wb = WorkbenchState::new(sample_workspace());
    let ext = load("containers", &wb);
    let v = serde_json::to_value(ext.render_view("containers.containers").unwrap()).unwrap();
    assert!(v["type"] == "column" || v["type"] == "empty-state", "{v}");
    assert!(ext.execute_command("containers.refresh", json!(null)).is_ok());
    assert!(ext.execute_command("containers.start", json!(null)).is_err(), "missing id must error");
}
