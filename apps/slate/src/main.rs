//! Slate — Modular native IDE Composition Root.
//!
//! Launches the full native CSD desktop workbench powered by the raw **Slate** microkernel
//! (`strata-editor`, `default-features = false`), **PluginHost** (signed `.slx` + fuel-limited
//! `wasmtime` sandbox), and 8 decoupled modular internal plugins:
//! - `slate_plugin_explorer` (Workspace Tree, File Icons, Git Badges, CRUD)
//! - `slate_plugin_search` (Multi-File Literal & Regex Search / Replace)
//! - `slate_plugin_git` (Source Control, Stage/Commit/Diff/Branches/Stash/Blame/Timeline)
//! - `slate_plugin_outline_timeline` (Document Symbols Outline & Rust Dependencies)
//! - `slate_plugin_languages` (Decoupled Language Packs, IntelliSense, Hover, Formatters)
//! - `slate_plugin_lsp` (JSON-RPC 2.0 Stdio Language Server Protocol Client)
//! - `slate_plugin_debug` (JSON-RPC 2.0 DAP Client, Breakpoints, Call Stack, Variables, REPL)
//! - `slate_plugin_marketplace` (Online HTTPS Marketplace)

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use slate_plugin_debug::DebugPlugin;
use slate_plugin_explorer::ExplorerPlugin;
use slate_plugin_git::GitPlugin;
use slate_plugin_languages::BuiltinLanguagesPlugin;
use slate_plugin_lsp::LspPlugin;
use slate_plugin_marketplace::MarketplacePlugin;
use slate_plugin_outline_timeline::OutlineAndDepsPlugin;
use slate_plugin_search::SearchPlugin;
use serde_json::json;
use strata::{launch_with_frame, FrameOutcome};
use strata_dom::{Attribute, NodeBlueprint};
use strata_platform::{KeyCode, PlatformEvent, WindowConfig, WindowDecoration};
use slate_plugin_host::PluginHost;
use slate_workbench::{
    render_workbench_view, KeyStroke, SettingScope, WorkbenchHandle, WorkbenchState,
};

fn flatten_bp<'a>(bp: &'a NodeBlueprint, out: &mut Vec<&'a NodeBlueprint>) {
    let mut stack = vec![bp];
    while let Some(cur) = stack.pop() {
        if let NodeBlueprint::Fragment(children) = cur {
            for c in children.iter().rev() {
                stack.push(c);
            }
        } else {
            out.push(cur);
        }
    }
}

fn find_blueprint_path_by_attr(
    root: &NodeBlueprint,
    attr_key: &str,
    attr_val: &str,
) -> Option<Vec<usize>> {
    fn walk(
        node: &NodeBlueprint,
        attr_key: &str,
        attr_val: &str,
        path: &mut Vec<usize>,
    ) -> bool {
        if let NodeBlueprint::Element {
            attributes,
            children,
            ..
        } = node
        {
            for attr in attributes {
                if let Attribute::Property { key, value } = attr {
                    if key == attr_key && value == attr_val {
                        return true;
                    }
                }
            }
            let mut flat = Vec::new();
            for c in children {
                flatten_bp(c, &mut flat);
            }
            for (idx, child) in flat.into_iter().enumerate() {
                path.push(idx);
                if walk(child, attr_key, attr_val, path) {
                    return true;
                }
                path.pop();
            }
        } else if let NodeBlueprint::Fragment(children) = node {
            let mut flat = Vec::new();
            for c in children {
                flatten_bp(c, &mut flat);
            }
            for (idx, child) in flat.into_iter().enumerate() {
                path.push(idx);
                if walk(child, attr_key, attr_val, path) {
                    return true;
                }
                path.pop();
            }
        }
        false
    }
    let mut path = Vec::new();
    if walk(root, attr_key, attr_val, &mut path) {
        Some(path)
    } else {
        None
    }
}

fn keycode_to_name(code: KeyCode) -> Option<String> {
    match code {
        KeyCode::KeyA => Some("a".into()),
        KeyCode::KeyB => Some("b".into()),
        KeyCode::KeyC => Some("c".into()),
        KeyCode::KeyD => Some("d".into()),
        KeyCode::KeyE => Some("e".into()),
        KeyCode::KeyF => Some("f".into()),
        KeyCode::KeyG => Some("g".into()),
        KeyCode::KeyH => Some("h".into()),
        KeyCode::KeyI => Some("i".into()),
        KeyCode::KeyJ => Some("j".into()),
        KeyCode::KeyK => Some("k".into()),
        KeyCode::KeyL => Some("l".into()),
        KeyCode::KeyM => Some("m".into()),
        KeyCode::KeyN => Some("n".into()),
        KeyCode::KeyO => Some("o".into()),
        KeyCode::KeyP => Some("p".into()),
        KeyCode::KeyQ => Some("q".into()),
        KeyCode::KeyR => Some("r".into()),
        KeyCode::KeyS => Some("s".into()),
        KeyCode::KeyT => Some("t".into()),
        KeyCode::KeyU => Some("u".into()),
        KeyCode::KeyV => Some("v".into()),
        KeyCode::KeyW => Some("w".into()),
        KeyCode::KeyX => Some("x".into()),
        KeyCode::KeyY => Some("y".into()),
        KeyCode::KeyZ => Some("z".into()),
        KeyCode::Digit0 => Some("0".into()),
        KeyCode::Digit1 => Some("1".into()),
        KeyCode::Digit2 => Some("2".into()),
        KeyCode::Digit3 => Some("3".into()),
        KeyCode::Digit4 => Some("4".into()),
        KeyCode::Digit5 => Some("5".into()),
        KeyCode::Digit6 => Some("6".into()),
        KeyCode::Digit7 => Some("7".into()),
        KeyCode::Digit8 => Some("8".into()),
        KeyCode::Digit9 => Some("9".into()),
        KeyCode::F1 => Some("f1".into()),
        KeyCode::F2 => Some("f2".into()),
        KeyCode::F3 => Some("f3".into()),
        KeyCode::F4 => Some("f4".into()),
        KeyCode::F5 => Some("f5".into()),
        KeyCode::F6 => Some("f6".into()),
        KeyCode::F7 => Some("f7".into()),
        KeyCode::F8 => Some("f8".into()),
        KeyCode::F9 => Some("f9".into()),
        KeyCode::F10 => Some("f10".into()),
        KeyCode::F11 => Some("f11".into()),
        KeyCode::F12 => Some("f12".into()),
        KeyCode::Escape => Some("escape".into()),
        KeyCode::Enter => Some("enter".into()),
        KeyCode::Tab => Some("tab".into()),
        KeyCode::Space => Some("space".into()),
        KeyCode::Backspace => Some("backspace".into()),
        KeyCode::Delete => Some("delete".into()),
        KeyCode::Home => Some("home".into()),
        KeyCode::End => Some("end".into()),
        KeyCode::PageUp => Some("pageup".into()),
        KeyCode::PageDown => Some("pagedown".into()),
        KeyCode::ArrowUp => Some("up".into()),
        KeyCode::ArrowDown => Some("down".into()),
        KeyCode::ArrowLeft => Some("left".into()),
        KeyCode::ArrowRight => Some("right".into()),
        KeyCode::Minus => Some("minus".into()),
        KeyCode::Equals => Some("equal".into()),
        KeyCode::BracketLeft => Some("bracketleft".into()),
        KeyCode::BracketRight => Some("bracketright".into()),
        KeyCode::Semicolon => Some("semicolon".into()),
        KeyCode::Quote => Some("quote".into()),
        KeyCode::Comma => Some("comma".into()),
        KeyCode::Period => Some("period".into()),
        KeyCode::Slash => Some("slash".into()),
        KeyCode::Backslash => Some("backslash".into()),
        KeyCode::Backquote => Some("backquote".into()),
        _ => None,
    }
}

fn default_extensions_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("STRATA_EXTENSIONS_DIR") {
        if !custom.trim().is_empty() {
            return PathBuf::from(custom);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".slate/extensions");
    }
    std::env::temp_dir().join("slate-extensions")
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut workspace_dir = None;
    let mut initial_file: Option<String> = None;

    while let Some(arg) = args.next() {
        if arg == "--open" {
            initial_file = args.next();
        } else if workspace_dir.is_none() {
            workspace_dir = Some(PathBuf::from(arg));
        }
    }

    let workspace_dir = workspace_dir
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    // The Marketplace is online-only (HTTPS); there is no local registry, even in dev builds.
    let registry_url = slate_plugin_marketplace::DEFAULT_MARKETPLACE_URL.to_string();

    let mut state = WorkbenchState::new(&workspace_dir);
    state.settings.set(
        SettingScope::User,
        "extensions.registryUrl",
        json!(registry_url.clone()),
    );

    // 1. Register modular language packs into raw Slate's LanguageRegistry.
    let _languages = BuiltinLanguagesPlugin::register_all(&mut state);

    // 2. Register Explorer plugin (driven by WorkspaceFs).
    let explorer = ExplorerPlugin::new(state.workspace_fs.clone());
    state.register_plugin(explorer.clone());
    state.action_hooks.push(explorer.action_hook());

    // 3. Register Multi-File Search & Replace plugin.
    let search = SearchPlugin::new();
    state.register_plugin(search.clone());
    state.action_hooks.push(search.action_hook());

    // 4. Register Git Source Control plugin (pushing file badges into Explorer).
    let git = GitPlugin::new();
    let explorer_for_git = explorer.clone();
    state.register_plugin(git.clone());
    state.action_hooks.push(git.action_hook(Arc::new(move |badges| {
        explorer_for_git.set_git_badges(badges);
    })));

    // 5. Register Outline Symbols & Rust Dependencies plugin.
    let outline = OutlineAndDepsPlugin::new();
    state.register_plugin(outline.clone());

    // 6. Register the Language Server Protocol client. It starts with ZERO servers: a language
    //    server only exists once its LSP extension is installed from the online Marketplace
    //    (installing downloads + enables the server, uninstalling shuts it down).
    let lsp = LspPlugin::new();
    state.register_plugin(lsp.clone());

    // 7. Register Run & Debug plugin (DAP + breakpoints + tasks + Debug Console REPL).
    let debug = DebugPlugin::new(&state);
    state.register_plugin(debug.clone());
    state.action_hooks.push(debug.action_hook());

    // Remote Explorer is an installable extension (`slate.remote-explorer`), not a core tab.

    // 9. Register Extensions Marketplace plugin wired to PluginHost (wasmtime .slx).
    let plugin_host = PluginHost::new(default_extensions_dir());
    {
        let lsp_install = lsp.clone();
        let langs_for_lsp = state.languages.clone();
        plugin_host.on_lifecycle(Arc::new(move |rec, installed| {
            for spec in &rec.manifest.contributes.lsp {
                if installed {
                    lsp_install.install_and_enable_extension_lsp(spec);
                    lsp_install.register_providers_for(&langs_for_lsp, &spec.language);
                } else {
                    lsp_install.unregister_server_config(&spec.language);
                }
            }
        }));
    }
    let restored = plugin_host.load_installed_from_disk(&mut state);
    for srv in lsp.registered_servers() {
        lsp.register_providers_for(&state.languages, &srv.language_id);
    }
    if restored > 0 {
        state.log_output("Plugin Host", &format!("Restored {restored} installed extension(s)"));
    }
    let marketplace = MarketplacePlugin::new(plugin_host, registry_url);
    state.register_plugin(marketplace.clone());
    state.action_hooks.push(marketplace.action_hook());

    // Open initial source file (explicit `--open <path>`, or `apps/slate/src/main.rs`)
    // so syntax, color swatches, Sticky Scroll, Minimap, Breadcrumbs, Outline, and Git are live!
    if let Some(ref rel) = initial_file {
        let _ = state.open_file(rel);
    } else if state.workspace_fs.exists("apps/slate/src/main.rs") {
        let _ = state.open_file("apps/slate/src/main.rs");
    } else if state.workspace_fs.exists("crates/strata_editor/src/theme.rs") {
        let _ = state.open_file("crates/strata_editor/src/theme.rs");
    }

    // Perform initial Git, Outline, and Debug sync.
    let initial_badges = git.sync_workbench(&mut state);
    explorer.set_git_badges(initial_badges);
    outline.refresh_from_workbench(&state);
    debug.sync_editor_decorations(&state);
    state.refresh_plugin_feeds();

    let title = state.window_title.clone();
    let workbench = WorkbenchHandle::new(state);

    let config = WindowConfig {
        title,
        width: 1440,
        height: 900,
        decoration: WindowDecoration::ClientSideDecorations,
        ..WindowConfig::default()
    };

    let wb_render = workbench.clone();
    let wb_events = workbench.clone();
    let wb_frame = workbench.clone();
    let marketplace_frame = marketplace.clone();
    let lsp_frame = lsp.clone();
    let sync_pending: RefCell<Option<Instant>> = RefCell::new(None);
    let lsp_tick: RefCell<u32> = RefCell::new(0);

    // Track last active file, edit revision, and primary cursor so Outline/Git/Debug decorations
    // stay live and caret blink resets immediately to solid ON whenever the user moves or edits!
    let last_sync_sig: RefCell<(Option<String>, u64)> = RefCell::new((None, 0));
    let last_cursor_sig: RefCell<(Option<String>, u64, usize, usize)> =
        RefCell::new((None, 0, 0, 0));
    let last_term_focus_sig: RefCell<Option<String>> = RefCell::new(None);
    let auto_save_ticks: RefCell<u32> = RefCell::new(0);

    launch_with_frame(
        move || render_workbench_view(&wb_render),
        config,
        move |event, _runtime| match event {
            PlatformEvent::WindowResized { width, height } => {
                wb_events.with_mut(|st| {
                    st.sync_window_size(*width as f32, *height as f32);
                });
                false
            }
            PlatformEvent::WindowMaximized(is_max) => {
                wb_events.with_mut(|st| {
                    st.window_maximized = *is_max;
                });
                false
            }
            PlatformEvent::KeyDown { key, modifiers } => {
                // Any keypress immediately resets cursor blink phase to solid visible!
                wb_events.with_mut(|st| st.reset_caret_blink());

                // When the integrated PTY terminal is focused, pass shell control shortcuts
                // (`Ctrl+C`, `Ctrl+D`, `Ctrl+L`, `Ctrl+R`, `Ctrl+Z`, `Ctrl+A/E/W/U`, `Alt+*`, `Escape`)
                // straight to the live bash PTY while still preserving workbench palette/panel/terminal chords!
                let term_focused = wb_events.with(|st| {
                    st.terminal_focused
                        && st.bottom_panel_visible
                        && st.active_panel_tab == slate_workbench::BottomPanelTab::Terminal
                });
                if term_focused {
                    let is_workbench_override = (modifiers.ctrl
                        && modifiers.shift
                        && matches!(key, KeyCode::KeyP | KeyCode::Backquote | KeyCode::Digit5))
                        || (modifiers.ctrl
                            && !modifiers.shift
                            && !modifiers.alt
                            && matches!(key, KeyCode::Backquote | KeyCode::KeyJ | KeyCode::KeyB));
                    if !is_workbench_override {
                        return false;
                    }
                }

                let has_shortcut_mod = modifiers.ctrl
                    || modifiers.alt
                    || modifiers.meta
                    || matches!(
                        key,
                        KeyCode::F1
                            | KeyCode::F5
                            | KeyCode::F8
                            | KeyCode::F9
                            | KeyCode::F10
                            | KeyCode::F11
                            | KeyCode::F12
                            | KeyCode::Escape
                    );
                if has_shortcut_mod {
                    if let Some(key_name) = keycode_to_name(*key) {
                        let stroke = KeyStroke::new(
                            modifiers.ctrl,
                            modifiers.shift,
                            modifiers.alt,
                            modifiers.meta,
                            &key_name,
                        );
                        return wb_events.with_mut(|st| st.handle_global_keystroke(stroke));
                    }
                }
                false
            }
            _ => false,
        },
        Some(Duration::from_millis(33)),
        move |frame_info, runtime| {
            let mut dirty = false;

            // 1. Always keep WorkbenchState window dimensions synced with actual OS surface size
            //    (covers initial maximize, WM resize, HiDPI changes, etc.)!
            if frame_info.viewport_width > 0.0 && frame_info.viewport_height > 0.0 {
                let resized = wb_frame.with_mut(|st| {
                    st.sync_window_size(frame_info.viewport_width, frame_info.viewport_height)
                });
                if resized {
                    dirty = true;
                }
            }

            // 1b. Drain background Marketplace catalog refreshes and async .slx downloads.
            if wb_frame.with_mut(|st| marketplace_frame.poll_completed_installs(st)) {
                dirty = true;
            }

            // 2. Sync Outline / Git / Debug decorations when active file or edit revision changes,
            //    and reset cursor blink immediately whenever the editor cursor moves.
            let (cur_sig, cur_cursor_sig) = wb_frame.with(|st| {
                let path = st.active_file_path();
                let (rev, line, col) = st
                    .active_code_handle()
                    .map(|h| {
                        h.with_editor(|ed| {
                            let pos = ed.cursors().primary().focus;
                            (ed.edit_revision(), pos.line, pos.col)
                        })
                    })
                    .unwrap_or((0, 0, 0));
                ((path.clone(), rev), (path, rev, line, col))
            });

            if *last_cursor_sig.borrow() != cur_cursor_sig {
                *last_cursor_sig.borrow_mut() = cur_cursor_sig;
                wb_frame.with_mut(|st| st.reset_caret_blink());
            }

            if *last_sync_sig.borrow() != cur_sig {
                *last_sync_sig.borrow_mut() = cur_sig;
                // Debounce heavy Git/Outline refresh so typing never spawns work per keystroke.
                *sync_pending.borrow_mut() = Some(Instant::now());
            }
            let sync_due = sync_pending
                .borrow()
                .is_some_and(|t| t.elapsed() >= Duration::from_millis(250));
            if sync_due {
                *sync_pending.borrow_mut() = None;
                wb_frame.with_mut(|st| {
                    outline.refresh_from_workbench(st);
                    let badges = git.sync_workbench(st);
                    explorer.set_git_badges(badges);
                    debug.sync_editor_decorations(st);
                    st.refresh_plugin_feeds();
                });
                dirty = true;
            }

            // 3. Poll live background PTY shells for streaming output & OSC title updates.
            if wb_frame.with_mut(|st| st.poll_terminals()) {
                dirty = true;
            }

            // 3b. Automatically move Strata DOM focus to the active terminal pane whenever a
            //     terminal is opened, split, switched, or toggled via Ctrl+` (so typing works
            //     immediately without requiring a separate click inside the terminal canvas).
            let desired_term_pane: Option<String> = wb_frame.with(|st| {
                let modal_open = st.palette.open
                    || st.floating_modal.is_some()
                    || st.about_modal_open
                    || st.process_explorer_open
                    || st.report_issue_open
                    || st.settings_sync_open
                    || st.customize_layout_open
                    || st.command_center_open;
                if !modal_open
                    && st.terminal_focused
                    && st.bottom_panel_visible
                    && st.active_panel_tab == slate_workbench::BottomPanelTab::Terminal
                {
                    st.terminals
                        .get(st.active_terminal)
                        .and_then(|tab| tab.panes.get(tab.active_pane))
                        .map(|p| p.id.clone())
                } else {
                    None
                }
            });
            if *last_term_focus_sig.borrow() != desired_term_pane {
                if let Some(ref pane_id) = desired_term_pane {
                    if let Some(path) = find_blueprint_path_by_attr(
                        &runtime.root_blueprint,
                        "data-terminal-pane",
                        pane_id,
                    ) {
                        runtime.active_focus = None;
                        runtime.set_focus_path(Some(path));
                        *last_term_focus_sig.borrow_mut() = desired_term_pane;
                    }
                } else {
                    *last_term_focus_sig.borrow_mut() = None;
                }
            }

            // 4. Advance 530ms cursor blink phase (repaints ONLY on visibility flip!).
            if wb_frame.with_mut(|st| st.tick_caret_blink()) {
                dirty = true;
            }

            // 5. Tick Auto Save roughly once per second (~30 * 33ms) when enabled.
            let mut ticks = auto_save_ticks.borrow_mut();
            *ticks = ticks.wrapping_add(1);
            if (*ticks).is_multiple_of(30) {
                let saved = wb_frame.with_mut(|st| st.auto_save_dirty_buffers());
                if saved {
                    dirty = true;
                }
            }

            // 5b. Language server sync: document open/change, diagnostics, status label.
            //     Runs ~every 200ms; every call is non-blocking (servers start in the background).
            {
                let mut t = lsp_tick.borrow_mut();
                *t = t.wrapping_add(1);
                if (*t).is_multiple_of(6) && wb_frame.with_mut(|st| lsp_frame.sync_workbench(st)) {
                    dirty = true;
                }
            }

            let plugin_dirty = wb_frame.with_mut(|st| st.poll_plugins());
            if dirty || plugin_dirty {
                FrameOutcome::Dirty
            } else {
                FrameOutcome::Unchanged
            }
        },
    )
}
