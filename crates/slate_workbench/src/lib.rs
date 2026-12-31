//! Slate Workbench: Core IDE Services & Modular Shell.
//!
//! Built strictly on top of the raw **Slate** (`strata-editor`, `default-features = false`)
//! microkernel — zero hardcoded language grammars or proprietary dependencies.

pub mod commands;
pub mod context_keys;
pub mod keybindings;
pub mod menus;
pub mod settings;
pub mod state;
pub mod terminal;
pub mod themes;
pub mod ui;
pub mod workspace_fs;

pub use commands::{CommandDescriptor, CommandHandler, CommandResult, CommandService};
pub use context_keys::{ContextKeyService, ContextValue, WhenExpr};
pub use keybindings::{
    KeyChord, KeyDispatchOutcome, KeyStroke, KeybindingConflict, KeybindingLayer, KeybindingRule,
    KeybindingService,
};
pub use menus::{MenuEntry, MenuEvalContext, MenuRegistry};
pub use settings::{SettingSchema, SettingScope, SettingType, SettingsService};
pub use state::{
    BottomPanelTab, CommandPaletteState, ContextMenuKind, ContextMenuState, DiffLine, DiffLineKind,
    EditorGroup, EditorSplitMode, EditorTab, ExtensionDetailViewData, FloatingModalKind,
    ForwardedPort, LayoutDragItem, PaletteMode, ResizeSash, TabContent, TerminalPaneState,
    TerminalTabState, WorkbenchActionHook, WorkbenchHandle, WorkbenchState,
};
pub use terminal::{
    CellStyle, PtyTerminal, TermColor, TerminalEmulator, TerminalProfile, TerminalSnapshot,
    TerminalSpanRun,
};
pub use themes::{ThemeKind, ThemeService, WorkbenchTheme};
pub use ui::{render_workbench, render_workbench_view};
pub use workspace_fs::{CommandOutput, FsDirEntry, FsEntryKind, FsMetadata, LocalFs, WorkspaceFs};

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::*;

    #[test]
    fn test_context_keys_and_when_expression_parser() {
        let ctx = ContextKeyService::new();
        ctx.set_bool("editorTextFocus", true);
        ctx.set_string("editorLangId", "rust");
        ctx.set(
            "supportedLangs",
            ContextValue::StringList(vec!["rust".into(), "go".into(), "ts".into()]),
        );

        assert!(ctx.evaluate(""));
        assert!(ctx.evaluate("editorTextFocus"));
        assert!(!ctx.evaluate("!editorTextFocus"));
        assert!(ctx.evaluate("editorTextFocus && editorLangId == 'rust'"));
        assert!(!ctx.evaluate("editorTextFocus && editorLangId == 'python'"));
        assert!(ctx.evaluate("editorLangId != 'python' && !inDebugMode"));
        assert!(ctx.evaluate("(inDebugMode || editorLangId == 'rust') && editorLangId in supportedLangs"));
        assert!(!ctx.evaluate("editorTextFocus && inDebugMode"));
    }

    #[test]
    fn test_command_service_preconditions_fuzzy_search_and_source_disposal() {
        let ctx = ContextKeyService::new();
        let cmds = CommandService::new();

        cmds.register(
            CommandDescriptor::new("git.commit", "Commit Staged Changes")
                .with_category("Git")
                .with_when("gitOpenRepo")
                .with_source("plugin.git"),
            Arc::new(|args| Ok(json!({ "committed": args }))),
        );
        cmds.register(
            CommandDescriptor::new("workbench.action.openSettings", "Open Settings (UI)")
                .with_category("Preferences"),
            Arc::new(|_| Ok(json!(true))),
        );

        // Precondition fails when gitOpenRepo is unset.
        assert!(cmds.execute("git.commit", json!("init"), &ctx).is_err());

        // Succeeds once context key is active.
        ctx.set_bool("gitOpenRepo", true);
        let res = cmds.execute("git.commit", json!("init"), &ctx).unwrap();
        assert_eq!(res["committed"], json!("init"));

        // Fuzzy search ranks matching command first.
        let found = cmds.search("git comm");
        assert!(!found.is_empty());
        assert_eq!(found[0].id, "git.commit");

        // Unload plugin cleans up all its commands.
        assert_eq!(cmds.unregister_by_source("plugin.git"), 1);
        assert!(!cmds.has_command("git.commit"));
        assert!(cmds.has_command("workbench.action.openSettings"));
    }

    #[test]
    fn test_keybinding_multichord_cascade_removals_and_conflicts() {
        let ctx = ContextKeyService::new();
        let kb = KeybindingService::with_default_bindings();

        // Single-stroke match.
        let out = kb.dispatch(KeyStroke::parse("Ctrl+Shift+P").unwrap(), &ctx);
        assert_eq!(
            out,
            KeyDispatchOutcome::Matched {
                command: "workbench.action.showCommands".to_string(),
                args: json!(null),
            }
        );

        // Multi-chord `Ctrl+K Ctrl+S` -> PendingChord then Matched.
        let step1 = kb.dispatch(KeyStroke::parse("Ctrl+K").unwrap(), &ctx);
        assert!(matches!(step1, KeyDispatchOutcome::PendingChord { .. }));
        assert_eq!(kb.pending_chord_label().as_deref(), Some("Ctrl+K"));

        let step2 = kb.dispatch(KeyStroke::parse("Ctrl+S").unwrap(), &ctx);
        assert_eq!(
            step2,
            KeyDispatchOutcome::Matched {
                command: "workbench.action.openKeybindings".to_string(),
                args: json!(null),
            }
        );
        assert_eq!(kb.pending_chord_label(), None);

        // Context-guarded binding (`F9` requires `editorTextFocus`).
        assert_eq!(
            kb.dispatch(KeyStroke::parse("F9").unwrap(), &ctx),
            KeyDispatchOutcome::NoMatch
        );
        ctx.set_bool("editorTextFocus", true);
        assert_eq!(
            kb.dispatch(KeyStroke::parse("F9").unwrap(), &ctx),
            KeyDispatchOutcome::Matched {
                command: "editor.debug.action.toggleBreakpoint".to_string(),
                args: json!(null),
            }
        );

        // User removal (`-command`) + custom override via JSON.
        let user_json = r#"[
            { "key": "Ctrl+B", "command": "-workbench.action.toggleSidebarVisibility" },
            { "key": "Ctrl+Alt+S", "command": "workbench.action.toggleSidebarVisibility" }
        ]"#;
        assert_eq!(kb.load_user_json(user_json).unwrap(), 2);
        assert_eq!(
            kb.dispatch(KeyStroke::parse("Ctrl+B").unwrap(), &ctx),
            KeyDispatchOutcome::NoMatch
        );
        assert_eq!(
            kb.dispatch(KeyStroke::parse("Ctrl+Alt+S").unwrap(), &ctx),
            KeyDispatchOutcome::Matched {
                command: "workbench.action.toggleSidebarVisibility".to_string(),
                args: json!(null),
            }
        );

        // Conflict detection catches duplicate chord for different commands.
        kb.register_rule(KeybindingRule::new(
            "Ctrl+Alt+S",
            "custom.plugin.action",
            None,
            KeybindingLayer::User,
            "plugin.test",
        ));
        let conflicts = kb.detect_conflicts();
        assert!(conflicts.iter().any(|c| c.chord == "Ctrl+Alt+S"));
    }

    #[test]
    fn test_settings_four_tier_cascade_and_atomic_persistence() {
        let settings = SettingsService::with_core_schemas();

        // Tier 1: Default schema.
        assert_eq!(settings.get_i64("editor.tabSize", None, 0), 4);

        // Tier 2: User override.
        settings.set(SettingScope::User, "editor.tabSize", json!(2));
        assert_eq!(settings.get_i64("editor.tabSize", None, 0), 2);

        // Tier 3: Workspace override wins over User.
        settings.set(SettingScope::Workspace, "editor.tabSize", json!(8));
        assert_eq!(settings.get_i64("editor.tabSize", None, 0), 8);

        // Tier 4: Language override wins over Workspace.
        settings.set(
            SettingScope::Language("rust".to_string()),
            "editor.tabSize",
            json!(4),
        );
        assert_eq!(settings.get_i64("editor.tabSize", Some("rust"), 0), 4);
        assert_eq!(settings.get_i64("editor.tabSize", Some("python"), 0), 8);

        // Atomic JSON round-trip to temp file.
        let tmp_dir = std::env::temp_dir().join("slate_settings_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let file = tmp_dir.join("settings.json");
        settings.save_file(false, &file).unwrap();

        let reloaded = SettingsService::with_core_schemas();
        assert!(reloaded.load_file(false, &file).unwrap() >= 2);
        assert_eq!(reloaded.get_i64("editor.tabSize", None, 0), 2);
        assert_eq!(reloaded.get_i64("editor.tabSize", Some("rust"), 0), 4);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_theme_service_builtin_and_standard_json_import() {
        let themes = ThemeService::with_builtin_themes();
        assert_eq!(themes.active_theme().name, "Modern Dark+");
        assert_eq!(
            themes.active_theme().color("editor.background", ""),
            "#1f1f1f"
        );
        assert!(themes
            .active_theme()
            .to_css_variables()
            .contains("--studio-titleBar-activeBackground: #181818;"));

        assert!(themes.select_theme("Daylight Light"));
        assert_eq!(themes.active_theme().kind, ThemeKind::Light);
        assert_eq!(themes.active_theme().to_editor_theme().bg, "#ffffff");

        let custom_json = r##"{
            "name": "Solar Midnight",
            "type": "dark",
            "colors": {
                "editor.background": "#10141c",
                "titleBar.activeBackground": "#090c12"
            },
            "tokenColors": [
                { "scope": "keyword", "settings": { "foreground": "#ff79c6" } }
            ]
        }"##;
        let imported = WorkbenchTheme::from_theme_json(custom_json).unwrap();
        assert_eq!(imported.editor.bg, "#10141c");
        assert_eq!(imported.editor.tok_keyword, "#ff79c6");
        themes.register_theme(imported);
        assert!(themes.select_theme("Solar Midnight"));
        assert_eq!(themes.active_theme().color("titleBar.activeBackground", ""), "#090c12");
    }

    #[test]
    fn test_local_workspace_fs_crud_and_command_exec() {
        let tmp = std::env::temp_dir().join("slate_localfs_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let fs = LocalFs::new(&tmp);
        fs.mkdir_all("src/sub").unwrap();
        fs.write_file("src/main.rs", "fn main() {}\n").unwrap();
        fs.write_file("Cargo.toml", "[package]\nname = \"demo\"\n").unwrap();

        let entries = fs.list_dir("").unwrap();
        // Directories sorted before files.
        assert_eq!(entries[0].name, "src");
        assert_eq!(entries[0].kind, FsEntryKind::Directory);
        assert_eq!(entries[1].name, "Cargo.toml");

        assert_eq!(fs.read_file("src/main.rs").unwrap(), "fn main() {}\n");
        fs.rename("src/main.rs", "src/lib.rs").unwrap();
        assert!(!fs.exists("src/main.rs"));
        assert!(fs.exists("src/lib.rs"));

        // Traversal blocked.
        assert!(fs.read_file("../etc/passwd").is_err());

        // Local command execution.
        let out = fs.run_command("echo", &["slate"]).unwrap();
        assert!(out.success());
        assert_eq!(out.stdout.trim(), "slate");

        fs.delete("src/lib.rs").unwrap();
        assert!(!fs.exists("src/lib.rs"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_layout_manager_sash_drag_dock_and_split() {
        let tmp = std::env::temp_dir().join("slate_layout_mgr_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("a.rs"), "fn a() {}\n").unwrap();
        std::fs::write(tmp.join("b.rs"), "fn b() {}\n").unwrap();

        let mut wb = WorkbenchState::new(&tmp);

        // 1. Sash resizing & clamping
        wb.start_sash_drag(ResizeSash::PrimarySidebar, 260.0, 200.0);
        assert!(wb.apply_sash_drag(100.0, 200.0));
        assert_eq!(wb.primary_sidebar_width, 160.0);
        assert!(wb.apply_sash_drag(1200.0, 200.0));
        assert_eq!(wb.primary_sidebar_width, 600.0);
        assert!(wb.end_layout_interaction());

        wb.start_sash_drag(ResizeSash::BottomPanel, 400.0, 680.0);
        assert!(wb.apply_sash_drag(400.0, 2000.0));
        assert_eq!(wb.bottom_panel_height, 110.0);
        assert!(wb.end_layout_interaction());

        // 2. Docking PORTS into Secondary Sidebar and back to Panel
        wb.dock_panel_tab_to_secondary(BottomPanelTab::Ports);
        assert!(wb.secondary_sidebar_visible);
        assert_eq!(wb.active_secondary_panel_tab, Some(BottomPanelTab::Ports));
        assert!(!wb.panel_tab_order.contains(&BottomPanelTab::Ports));
        wb.dock_panel_tab_to_panel(BottomPanelTab::Ports);
        assert!(wb.panel_tab_order.contains(&BottomPanelTab::Ports));
        assert!(!wb.secondary_panel_tabs.contains(&BottomPanelTab::Ports));

        // 3. Reordering panel tabs
        wb.reorder_panel_tab(BottomPanelTab::Ports, BottomPanelTab::Problems);
        assert_eq!(wb.panel_tab_order[0], BottomPanelTab::Ports);

        // 4. Drag-splitting editor tabs and resizing split ratio
        wb.open_file("a.rs").unwrap();
        wb.open_file("b.rs").unwrap();
        assert_eq!(wb.groups.len(), 1);
        let tab_idx = wb.groups[0].active_tab;
        wb.split_and_move_editor_tab(0, tab_idx, EditorSplitMode::Horizontal);
        assert_eq!(wb.groups.len(), 2);
        assert_eq!(wb.split_mode, EditorSplitMode::Horizontal);
        assert_eq!(wb.editor_group_ratios.len(), 2);

        wb.start_sash_drag(ResizeSash::EditorGroupSplit(0), 600.0, 300.0);
        assert!(wb.apply_sash_drag(700.0, 300.0));
        assert!(wb.editor_group_ratios[0] > 0.5);
        assert!(wb.end_layout_interaction());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
