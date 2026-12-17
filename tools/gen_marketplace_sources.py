#!/usr/bin/env python3
"""Generates the installable marketplace extension sources under `marketplace/`.
LSP extensions only install + enable a language server; themes package the built-in theme JSON."""
import json, os, shutil

ROOT = os.path.join(os.path.dirname(__file__), "..")
MKT = os.path.join(ROOT, "marketplace")

# (id suffix, display, [(language, command, args, root_markers)], install_method, description)
LSP = [
    ("rust", "Rust (rust-analyzer)", [("rust", "rust-analyzer", [], ["Cargo.toml"])], "managed", "Full Rust IntelliSense, diagnostics, hover and go-to-definition."),
    ("python", "Python (Pyright)", [("python", "pyright-langserver", ["--stdio"], ["pyproject.toml", "setup.py"])], "managed", "Python type checking, completions and diagnostics."),
    ("typescript", "TypeScript & JavaScript", [("typescript", "typescript-language-server", ["--stdio"], ["tsconfig.json", "package.json"]), ("javascript", "typescript-language-server", ["--stdio"], ["package.json"])], "managed", "TypeScript and JavaScript language intelligence."),
    ("cpp", "C & C++ (clangd)", [("cpp", "clangd", [], ["compile_commands.json", "CMakeLists.txt"]), ("c", "clangd", [], ["compile_commands.json", "Makefile"])], "managed", "C and C++ completions, diagnostics and navigation."),
    ("go", "Go (gopls)", [("go", "gopls", [], ["go.mod"])], "go:golang.org/x/tools/gopls", "Official Go language server."),
    ("zig", "Zig (zls)", [("zig", "zls", [], ["build.zig"])], None, "Zig language server. Requires `zls` on your PATH."),
    ("lua", "Lua (lua-language-server)", [("lua", "lua-language-server", [], [".luarc.json"])], None, "Lua language server. Requires `lua-language-server` on your PATH."),
    ("csharp", "C# (csharp-ls)", [("csharp", "csharp-ls", [], ["*.sln", "*.csproj"])], "dotnet:csharp-ls", "C# language server installed as a .NET tool."),
    ("java", "Java (jdtls)", [("java", "jdtls", [], ["pom.xml", "build.gradle"])], None, "Eclipse JDT language server. Requires `jdtls` on your PATH."),
    ("nix", "Nix (nil)", [("nix", "nil", [], ["flake.nix"])], None, "Nix language server. Requires `nil` on your PATH."),
    ("strata", "Strata DSL", [("strata-dsl", "strata-lsp", [], ["Cargo.toml"])], "cargo:strata-lsp", "Language server for Strata RSX / DSL files."),
    ("web", "JSON & CSS (Biome)", [("json", "biome", ["lsp-proxy"], []), ("css", "biome", ["lsp-proxy"], [])], "npm:@biomejs/biome", "JSON and CSS diagnostics and formatting via Biome."),
    ("yaml", "YAML", [("yaml", "yaml-language-server", ["--stdio"], [])], "npm:yaml-language-server", "YAML schema validation and completions."),
    ("shell", "Shell (bash-language-server)", [("shellscript", "bash-language-server", ["start"], [])], "npm:bash-language-server", "Bash and shell script intelligence."),
    ("toml", "TOML (taplo)", [("toml", "taplo", ["lsp", "stdio"], ["Cargo.toml"])], "cargo:taplo-cli", "TOML validation and formatting."),
]

def write(path, obj=None, text=None):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        if obj is not None:
            json.dump(obj, f, indent=2); f.write("\n")
        else:
            f.write(text)


# Lua workbench extensions: (dir, id suffix, display, description, container, views, commands, capabilities)
TOOLS = [
    ("containers", "containers", "Containers", "Browse and manage containers, images, networks, volumes and registries.",
     {"id": "containers", "title": "Containers", "icon": "container", "order": 6},
     [("containers.containers", "CONTAINERS"), ("containers.images", "IMAGES"), ("containers.networks", "NETWORKS"), ("containers.volumes", "VOLUMES"), ("containers.registries", "REGISTRIES")],
     [("containers.refresh", "Containers: Refresh"), ("containers.start", "Containers: Start"), ("containers.stop", "Containers: Stop"), ("containers.restart", "Containers: Restart"), ("containers.remove", "Containers: Remove"), ("containers.removeImage", "Containers: Remove Image"), ("containers.removeVolume", "Containers: Remove Volume")],
     ["process-spawn", "fs-read-outside-workspace", "sidebar-views", "commands"]),
    ("python-env", "python-env", "Python Environments", "Python projects, virtual environments and environment managers (venv, Conda, PyEnv, Pipenv, Poetry).",
     {"id": "python", "title": "Python", "icon": "python", "order": 7},
     [("python.projects", "PYTHON PROJECTS"), ("python.envs", "ENVIRONMENT MANAGERS")],
     [("python.refresh", "Python: Refresh Environments")],
     ["fs-read-workspace", "process-spawn", "sidebar-views", "commands"]),
    ("cpp-tools", "cpp-tools", "C/C++ and CMake Tools", "CMake project outline with configure, build and clean tasks.",
     {"id": "cpp", "title": "C/C++", "icon": "cpp-tools", "order": 8},
     [("cpp.outline", "PROJECT OUTLINE"), ("cpp.tasks", "BUILD TASKS")],
     [("cpp.refresh", "CMake: Refresh"), ("cpp.configure", "CMake: Configure"), ("cpp.build", "CMake: Build"), ("cpp.clean", "CMake: Clean")],
     ["fs-read-workspace", "process-spawn", "sidebar-views", "commands"]),
    ("remote-explorer", "remote-explorer", "Remote Explorer", "Dev containers, SSH targets from ~/.ssh/config and dev volumes.",
     {"id": "remote", "title": "Remote Explorer", "icon": "remote-explorer", "order": 5},
     [("remote.containers", "DEV CONTAINERS"), ("remote.ssh", "SSH TARGETS"), ("remote.volumes", "DEV VOLUMES")],
     [("remote.refresh", "Remote Explorer: Refresh")],
     ["process-spawn", "fs-read-outside-workspace", "sidebar-views", "commands"]),
    ("todo-tree", "todo-tree", "TODO Tree", "Lists TODO, FIXME, HACK and XXX comments across the workspace.",
     {"id": "todo", "title": "TODO Tree", "icon": "list-tree", "order": 9},
     [("todo.items", "ANNOTATIONS")],
     [("todo.refresh", "TODO Tree: Refresh")],
     ["fs-read-workspace", "sidebar-views", "commands"]),
    ("word-counter", "word-counter", "Word and Line Counter", "Workspace word, line and character totals under Explorer.",
     None,
     [("wordcount.summary", "WORD COUNT")],
     [("wordcount.refresh", "Word Count: Recount")],
     ["fs-read-workspace", "sidebar-views", "commands"]),
]

def gen_tools():
    for d, suffix, name, desc, container, views, commands, caps in TOOLS:
        cid = container["id"] if container else "explorer"
        contributes = {
            "views": [{"id": v, "container_id": cid, "title": t, "order": 60 + i} for i, (v, t) in enumerate(views)],
            "commands": [{"id": c, "title": t, "category": name} for c, t in commands],
        }
        if container:
            contributes["activity_containers"] = [container]
        manifest = {
            "id": f"slate.{suffix}", "name": name, "publisher": "slate", "version": "1.0.0", "description": desc,
            "categories": ["Tools"], "runtime": "lua", "entry": "main.lua", "capabilities": caps,
            "activation_events": ["*"], "contributes": contributes,
        }
        base = os.path.join(MKT, "tools", d)
        write(os.path.join(base, "manifest.json"), manifest)
        if not os.path.exists(os.path.join(base, "README.md")):
            write(os.path.join(base, "README.md"), text=f"# {name}\n\n{desc}\n\nThis extension is a sandboxed Lua script. It declares the capabilities it needs ({', '.join(caps)}) and cannot touch anything else.\n")

def gen_icon_themes():
    src = os.path.join(ROOT, "extensions", "icon-themes")
    for tid in sorted(os.listdir(src)):
        pkg = json.load(open(os.path.join(src, tid, "package.json")))
        it = pkg["contributes"]["iconThemes"][0]
        fname = os.path.basename(it["path"])
        manifest = {
            "id": f"slate.icons-{tid}", "name": pkg["displayName"] + " File Icons", "publisher": "slate", "version": "1.0.0",
            "description": pkg.get("description", "File icon theme."), "categories": ["Icon Themes"], "runtime": "declarative",
            "capabilities": ["themes"], "activation_events": ["*"],
            "contributes": {"icon_themes": [{"id": it["id"], "label": it["label"], "path": f"icon-themes/{fname}"}]},
        }
        d = os.path.join(MKT, "icon-themes", f"icons-{tid}")
        write(os.path.join(d, "manifest.json"), manifest)
        os.makedirs(os.path.join(d, "icon-themes"), exist_ok=True)
        shutil.copy(os.path.join(src, tid, fname), os.path.join(d, "icon-themes", fname))
        write(os.path.join(d, "README.md"), text=f"# {pkg['displayName']} File Icons\n\nInstalling activates this file icon theme; uninstalling restores the default.\n")

def main():
    for sub in ("lsp", "themes", "icon-themes"):
        shutil.rmtree(os.path.join(MKT, sub), ignore_errors=True)
    for suffix, name, specs, method, desc in LSP:
        ext_id = f"slate.lsp-{suffix}"
        manifest = {
            "id": ext_id, "name": f"{name} Language Server", "publisher": "slate", "version": "1.0.0",
            "description": desc, "categories": ["Language Servers"], "runtime": "declarative",
            "capabilities": ["process-spawn", "language-provider"], "activation_events": ["*"],
            "contributes": {"lsp": [
                {"language": l, "command": c, "args": a, "root_markers": r, **({"install_method": method} if method else {})}
                for (l, c, a, r) in specs]},
        }
        d = os.path.join(MKT, "lsp", f"lsp-{suffix}")
        write(os.path.join(d, "manifest.json"), manifest)
        how = {"managed": "Slate downloads and manages the server for you.", None: "Install the server binary yourself and make sure it is on your PATH."}.get(method, f"Slate installs the server automatically (`{method}`).")
        write(os.path.join(d, "README.md"), text=f"# {name} Language Server\n\n{desc}\n\n{how}\n\nInstalling this extension installs and enables the language server. Uninstalling it shuts the server down. Syntax highlighting and syntax errors work without it.\n")

    themes = os.path.join(ROOT, "extensions", "themes")
    for tid in sorted(os.listdir(themes)):
        pkg = json.load(open(os.path.join(themes, tid, "package.json")))
        th = pkg["contributes"]["themes"][0]
        rel = th["path"].lstrip("./")
        manifest = {
            "id": f"slate.theme-{tid}", "name": pkg["displayName"], "publisher": "slate", "version": "1.0.0",
            "description": f"{pkg['displayName']} color theme for Slate.", "categories": ["Themes"], "runtime": "declarative",
            "capabilities": ["themes"], "activation_events": ["*"],
            "contributes": {"themes": [{"id": th["id"], "label": th["label"], "path": rel}]},
        }
        d = os.path.join(MKT, "themes", f"theme-{tid}")
        write(os.path.join(d, "manifest.json"), manifest)
        os.makedirs(os.path.join(d, os.path.dirname(rel)), exist_ok=True)
        shutil.copy(os.path.join(themes, tid, rel), os.path.join(d, rel))
        write(os.path.join(d, "README.md"), text=f"# {pkg['displayName']}\n\nA Slate color theme following the unified syntax color rulebook.\n")
    gen_tools()
    gen_icon_themes()
    print("marketplace sources generated")

if __name__ == "__main__":
    main()
