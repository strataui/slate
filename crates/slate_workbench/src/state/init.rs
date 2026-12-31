//! Workbench initialization and built-in command descriptor registration.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use serde_json::json;
use strata_editor::LanguageRegistry;
use slate_icons::FileIconTheme;

use crate::commands::{CommandDescriptor, CommandService};
use crate::context_keys::ContextKeyService;
use crate::keybindings::KeybindingService;
use crate::settings::SettingsService;
use crate::terminal::TerminalProfile;
use crate::themes::ThemeService;
use crate::workspace_fs::{LocalFs, WorkspaceFs};

use super::{
    BottomPanelTab, CommandPaletteState, EditorGroup, EditorSplitMode, EditorTab, ForwardedPort,
    TabContent, TerminalTabState, WorkbenchState,
};

impl WorkbenchState {
    /// Constructs a new workbench rooted at `workspace_dir` with core services, defaults,
    /// and an initial Welcome tab (zero hardcoded language grammars!).
    pub fn new(workspace_dir: impl AsRef<std::path::Path>) -> Self {
        let fs: Arc<dyn WorkspaceFs> = Arc::new(LocalFs::new(workspace_dir));
        let workspace_label = fs.display_label();
        let root_path = fs.root_path().to_string();

        let commands = CommandService::new();
        let context_keys = ContextKeyService::new();
        context_keys.set_bool("sidebarVisible", true);
        context_keys.set_bool("panelVisible", true);
        context_keys.set_bool("inDebugMode", false);
        context_keys.set_bool("editorTextFocus", false);

        let keybindings = KeybindingService::with_default_bindings();
        let settings = SettingsService::with_core_schemas();
        let themes = ThemeService::with_builtin_themes();
        let icon_theme_id = settings.get_string("workbench.iconTheme", None, "seti");
        let icon_theme = FileIconTheme::from_id(&icon_theme_id);
        let languages = LanguageRegistry::new();

        let mut output_channels = BTreeMap::new();
        output_channels.insert(
            "Slate".to_string(),
            vec![
                format!("[Studio] Opened workspace: {root_path}"),
                "[Studio] Slate microkernel initialized (zero built-in grammars; language plugins ready)".to_string(),
            ],
        );
        output_channels.insert("Language Server".to_string(), Vec::new());
        output_channels.insert("Git".to_string(), Vec::new());
        output_channels.insert("Plugin Host".to_string(), Vec::new());

        let default_profile = TerminalProfile::default_profile();
        let initial_terminal =
            TerminalTabState::spawn("term-1".to_string(), &default_profile, root_path.clone(), 110, 12);

        let mut welcome_group = EditorGroup::default();
        welcome_group.tabs.push(EditorTab {
            id: "welcome".to_string(),
            title: "Welcome".to_string(),
            icon_path: None,
            content: TabContent::Welcome,
        });

        let mut state = Self {
            commands,
            context_keys,
            keybindings,
            settings,
            themes,
            icon_theme,
            product_icon_theme: "Default".to_string(),
            languages,
            workspace_fs: fs,
            window_title: format!("{workspace_label} — Slate"),
            window_width: 1440.0,
            window_height: 900.0,
            window_maximized: false,
            full_screen: false,
            zen_mode: false,
            centered_layout: false,
            menu_bar_visible: true,
            status_bar_visible: true,
            primary_sidebar_visible: true,
            primary_sidebar_right: false,
            primary_sidebar_width: 260.0,
            secondary_sidebar_visible: false,
            secondary_sidebar_width: 240.0,
            bottom_panel_visible: true,
            bottom_panel_height: 220.0,
            bottom_panel_maximized: false,
            activity_bar_position: "default".to_string(),
            panel_position: "bottom".to_string(),
            panel_alignment: "center".to_string(),
            tab_bar_mode: "multiple".to_string(),
            editor_actions_position: "tabBar".to_string(),
            zoom_level: 0,
            active_activity_id: "explorer".to_string(),
            active_panel_tab: BottomPanelTab::Terminal,
            panel_tab_order: vec![
                BottomPanelTab::Problems,
                BottomPanelTab::Output,
                BottomPanelTab::DebugConsole,
                BottomPanelTab::Terminal,
                BottomPanelTab::Ports,
            ],
            secondary_panel_tabs: Vec::new(),
            active_secondary_panel_tab: None,
            collapsed_views: HashSet::new(),
            pending_drag: None,
            active_drag: None,
            active_sash: None,
            editor_group_ratios: vec![1.0],
            caret_blink_visible: true,
            last_caret_activity: Instant::now(),
            auto_save: false,
            column_selection_mode: false,
            multi_cursor_ctrl_click: false,
            clipboard_fallback: String::new(),
            closed_tabs_history: Vec::new(),
            recent_files: Vec::new(),
            recent_folders: vec![root_path],
            last_edit_location: None,
            active_profile: "Default".to_string(),
            profiles: vec!["Default".to_string()],
            groups: vec![welcome_group],
            active_group: 0,
            split_mode: EditorSplitMode::Single,
            nav_history: Vec::new(),
            nav_index: 0,
            open_menu: None,
            active_submenu_path: Vec::new(),
            gear_menu_open: false,
            context_menu: None,
            customize_layout_open: false,
            command_center_open: false,
            floating_modal: None,
            about_modal_open: false,
            process_explorer_open: false,
            report_issue_open: false,
            settings_sync_open: false,
            palette: CommandPaletteState::default(),
            notifications_open: false,
            notifications: Vec::new(),
            next_notification_id: 1,
            activity_containers: Vec::new(),
            views: Vec::new(),
            plugins: BTreeMap::new(),
            plugin_views_override: HashMap::new(),
            action_hooks: Vec::new(),
            status_items: Vec::new(),
            problems: Vec::new(),
            output_channels,
            active_output_channel: "Slate".to_string(),
            debug_console_lines: vec![
                "Debug Console ready. Start a debug session (F5) or type an expression.".to_string(),
            ],
            debug_console_input: String::new(),
            terminals: vec![initial_terminal],
            active_terminal: 0,
            terminal_focused: false,
            terminal_profile_menu_open: false,
            next_terminal_id: 2,
            last_terminal_revs: Vec::new(),
            forwarded_ports: vec![ForwardedPort {
                port: 8080,
                local_address: "127.0.0.1:8080".to_string(),
                process: "registry-server".to_string(),
                visibility: "Private".to_string(),
                label: "Slate Registry".to_string(),
            }],
            port_input_draft: String::new(),
            is_debugging: false,
            remote_authority_label: None,
            git_branch: None,
            git_blame_line: None,
            lsp_status: "LSP: Idle".to_string(),
            quick_open_files: Vec::new(),
            status_message: None,
            debug_toolbar_visible: false,
        };

        state.register_core_command_descriptors();
        state.refresh_quick_open_index();
        state
    }

    /// Registers core workbench command metadata in [`CommandService`] so the Command Palette
    /// and Keybindings Editor can discover and search every built-in action.
    fn register_core_command_descriptors(&mut self) {
        let builtins: &[(&str, &str, &str)] = &[
            ("workbench.action.showCommands", "Show All Commands", "View"),
            ("workbench.action.quickOpen", "Go to File...", "Go"),
            ("workbench.action.gotoLine", "Go to Line/Column...", "Go"),
            ("workbench.action.gotoSymbol", "Go to Symbol in Editor...", "Go"),
            ("workbench.action.gotoSymbolWorkspace", "Go to Symbol in Workspace...", "Go"),
            ("workbench.action.selectTheme", "Color Theme", "Preferences"),
            ("workbench.action.selectIconTheme", "File Icon Theme", "Preferences"),
            ("workbench.action.selectProductIconTheme", "Product Icon Theme", "Preferences"),
            ("workbench.action.openSettings", "Open Settings (UI)", "Preferences"),
            ("workbench.action.openSettingsJson", "Open Settings (JSON)", "Preferences"),
            ("workbench.action.openKeybindings", "Open Keyboard Shortcuts", "Preferences"),
            ("workbench.action.openProfiles", "Profiles: Manage Profiles", "Preferences"),
            ("workbench.action.openSnippets", "Configure Snippets", "Preferences"),
            ("workbench.action.settingsSync", "Backup and Sync Settings...", "Preferences"),
            ("workbench.action.customizeLayout", "Customize Layout...", "View"),
            ("workbench.action.resetLayout", "Reset Layout", "View"),
            ("workbench.action.toggleFullScreen", "Toggle Full Screen", "View"),
            ("workbench.action.toggleZenMode", "Toggle Zen Mode", "View"),
            ("workbench.action.toggleCenteredLayout", "Toggle Centered Layout", "View"),
            ("workbench.action.toggleMenuBar", "Toggle Menu Bar", "View"),
            ("workbench.action.toggleStatusbarVisibility", "Toggle Status Bar Visibility", "View"),
            ("workbench.action.toggleSidebarVisibility", "Toggle Primary Side Bar", "View"),
            ("workbench.action.toggleSidebarPosition", "Toggle Primary Side Bar Position", "View"),
            ("workbench.action.toggleAuxiliaryBar", "Toggle Secondary Side Bar", "View"),
            ("workbench.action.togglePanel", "Toggle Bottom Panel", "View"),
            ("workbench.action.splitEditorRight", "Split Editor Right", "View"),
            ("workbench.action.splitEditorDown", "Split Editor Down", "View"),
            ("workbench.action.splitEditorLeft", "Split Editor Left", "View"),
            ("workbench.action.splitEditorUp", "Split Editor Up", "View"),
            ("workbench.action.editorLayoutSingle", "Single Column Editor Layout", "View"),
            ("workbench.action.editorLayoutTwoColumns", "Two Columns Editor Layout", "View"),
            ("workbench.action.editorLayoutThreeColumns", "Three Columns Editor Layout", "View"),
            ("workbench.action.editorLayoutTwoRows", "Two Rows Editor Layout", "View"),
            ("workbench.action.editorLayoutGrid2x2", "Grid (2x2) Editor Layout", "View"),
            ("workbench.action.flipEditorLayout", "Flip Editor Layout", "View"),
            ("workbench.action.closeActiveEditor", "Close Active Editor", "File"),
            ("workbench.action.closeOtherEditors", "Close Other Editors", "File"),
            ("workbench.action.closeAllEditors", "Close All Editors", "File"),
            ("workbench.action.nextEditor", "Next Editor Tab", "View"),
            ("workbench.action.previousEditor", "Previous Editor Tab", "View"),
            ("workbench.view.explorer", "Show Explorer", "View"),
            ("workbench.view.search", "Show Search", "View"),
            ("workbench.view.scm", "Show Source Control", "View"),
            ("workbench.view.debug", "Show Run and Debug", "View"),
            ("workbench.view.extensions", "Show Extensions", "View"),
            ("workbench.view.remote", "Show Remote Explorer", "View"),
            ("workbench.actions.view.problems", "Show Problems Panel", "View"),
            ("workbench.action.output.toggleOutput", "Show Output Panel", "View"),
            ("workbench.debug.action.toggleRepl", "Show Debug Console", "View"),
            ("workbench.action.terminal.toggleTerminal", "Toggle Integrated Terminal", "Terminal"),
            ("workbench.action.terminal.new", "Create New Terminal", "Terminal"),
            ("workbench.action.terminal.split", "Split Terminal", "Terminal"),
            ("workbench.action.ports.focus", "Show Ports Panel", "View"),
            ("file.newFile", "New Untitled Text File", "File"),
            ("file.openFile", "Open File...", "File"),
            ("file.openFolder", "Open Folder...", "File"),
            ("file.reopenClosedEditor", "Reopen Closed Editor", "File"),
            ("file.save", "Save", "File"),
            ("file.saveAs", "Save As...", "File"),
            ("file.saveAll", "Save All", "File"),
            ("file.toggleAutoSave", "Toggle Auto Save", "File"),
            ("file.revert", "Revert File", "File"),
            ("file.copyPath", "Copy Path of Active File", "File"),
            ("file.copyRelativePath", "Copy Relative Path of Active File", "File"),
            ("editor.action.undo", "Undo", "Edit"),
            ("editor.action.redo", "Redo", "Edit"),
            ("editor.action.cut", "Cut", "Edit"),
            ("editor.action.copy", "Copy", "Edit"),
            ("editor.action.paste", "Paste", "Edit"),
            ("editor.action.find", "Find", "Edit"),
            ("editor.action.replace", "Replace", "Edit"),
            ("editor.action.commentLine", "Toggle Line Comment", "Edit"),
            ("editor.action.blockComment", "Toggle Block Comment", "Edit"),
            ("editor.emmet.action.expandAbbreviation", "Emmet: Expand Abbreviation", "Edit"),
            ("editor.action.formatDocument", "Format Document", "Editor"),
            ("editor.action.selectAll", "Select All", "Selection"),
            ("editor.action.smartSelect.expand", "Expand Selection", "Selection"),
            ("editor.action.smartSelect.shrink", "Shrink Selection", "Selection"),
            ("editor.action.copyLinesUpAction", "Copy Line Up", "Selection"),
            ("editor.action.copyLinesDownAction", "Copy Line Down", "Selection"),
            ("editor.action.moveLinesUpAction", "Move Line Up", "Selection"),
            ("editor.action.moveLinesDownAction", "Move Line Down", "Selection"),
            ("editor.action.duplicateSelection", "Duplicate Selection", "Selection"),
            ("editor.action.deleteLines", "Delete Line", "Selection"),
            ("editor.action.insertCursorAbove", "Add Cursor Above", "Selection"),
            ("editor.action.insertCursorBelow", "Add Cursor Below", "Selection"),
            ("editor.action.insertCursorAtEndOfEachLineSelected", "Add Cursors to Line Ends", "Selection"),
            ("editor.action.addSelectionToNextFindMatch", "Add Selection To Next Find Match", "Selection"),
            ("editor.action.addSelectionToPreviousFindMatch", "Add Selection To Previous Find Match", "Selection"),
            ("editor.action.selectHighlights", "Select All Occurrences of Find Match", "Selection"),
            ("editor.action.toggleMultiCursorModifier", "Toggle Multi-Cursor Modifier", "Selection"),
            ("editor.action.toggleColumnSelection", "Toggle Column Selection Mode", "Selection"),
            ("editor.action.jumpToBracket", "Go to Bracket", "Go"),
            ("editor.action.trimTrailingWhitespace", "Trim Trailing Whitespace", "Edit"),
            ("editor.action.selectLanguage", "Change Language Mode", "Editor"),
            ("editor.action.toggleMinimap", "Toggle Minimap", "View"),
            ("editor.action.toggleBreadcrumbs", "Toggle Breadcrumbs", "View"),
            ("editor.action.toggleStickyScroll", "Toggle Sticky Scroll", "View"),
            ("editor.action.toggleWordWrap", "Toggle Word Wrap", "View"),
            ("editor.action.toggleRenderControlCharacters", "Toggle Render Control Characters", "View"),
            ("window.zoomIn", "Zoom In", "View"),
            ("window.zoomOut", "Zoom Out", "View"),
            ("window.resetZoom", "Reset Zoom", "View"),
            ("window.minimize", "Minimize Window", "Window"),
            ("window.toggleMaximize", "Maximize / Restore Window", "Window"),
            ("window.close", "Close Window", "Window"),
            ("workbench.action.openWelcome", "Welcome", "Help"),
            ("workbench.action.openPlayground", "Interactive Editor Playground", "Help"),
            ("workbench.action.openProcessExplorer", "Open Process Explorer", "Help"),
            ("workbench.action.showAboutDialog", "About Slate", "Help"),
            ("workbench.action.openReportIssue", "Report Issue", "Help"),
        ];

        for &(id, title, cat) in builtins {
            self.commands.register(
                CommandDescriptor::new(id, title).with_category(cat),
                Arc::new(|_| Ok(json!(true))),
            );
        }
    }
}
