//! Central Reactive Workbench State (`WorkbenchState` & `WorkbenchHandle`).
//!
//! Coordinates all core services, multi-group split editor tabs, collapsible sidebars,
//! bottom panel tabs, command palette / menus / notifications overlays, and dynamic plugin
//! contributions — using exclusively the raw `strata-editor` microkernel.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use serde_json::{json, Value};
use strata_editor::{
    CodeEditorHandle, ColorProvider, HexColorProvider, LanguageId, LanguageRegistry, Position,
};
use strata_dom::Signal;
use slate_icons::FileIconTheme;
use slate_plugin_api::{
    ContributedActivityContainer, ContributedView, NotificationLevel, NotificationToast,
    PluginViewNode, ProblemEntry, ProblemSeverity, StatusBarItem, StudioPlugin,
};

use crate::commands::{CommandDescriptor, CommandService};
use crate::context_keys::ContextKeyService;
use crate::keybindings::{KeyDispatchOutcome, KeyStroke, KeybindingService};
use crate::menus::MenuEvalContext;
use crate::settings::{SettingScope, SettingsService};
use crate::terminal::{PtyTerminal, TerminalProfile};
use crate::themes::ThemeService;
use crate::workspace_fs::{LocalFs, WorkspaceFs};

/// Active bottom panel tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomPanelTab {
    Problems,
    Output,
    DebugConsole,
    Terminal,
    Ports,
}

impl BottomPanelTab {
    pub const fn title(self) -> &'static str {
        match self {
            Self::Problems => "PROBLEMS",
            Self::Output => "OUTPUT",
            Self::DebugConsole => "DEBUG CONSOLE",
            Self::Terminal => "TERMINAL",
            Self::Ports => "PORTS",
        }
    }
}

/// Forwarded port entry displayed in the Bottom Panel `PORTS` tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardedPort {
    pub port: u16,
    pub local_address: String,
    pub process: String,
    pub visibility: String,
    pub label: String,
}

/// Multi-group editor split layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorSplitMode {
    Single,
    Horizontal,
    Vertical,
}

/// Interactive drag-and-drop payload in the workbench layout manager.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutDragItem {
    PanelTab(BottomPanelTab),
    EditorTab { group_idx: usize, tab_idx: usize },
}

/// Interactive splitter sash currently being dragged to resize panels/groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeSash {
    PrimarySidebar,
    SecondarySidebar,
    BottomPanel,
    EditorGroupSplit(usize),
}

/// Interactive Command Palette / Quick Open / Picker mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteMode {
    Commands,
    QuickOpen,
    GoToSymbol,
    GoToSymbolWorkspace,
    GoToLine,
    ThemePicker,
    IconThemePicker,
    ProductIconThemePicker,
    LanguagePicker,
    SnippetsPicker,
    IndentationPicker,
    EncodingPicker,
    EolPicker,
    BranchPicker,
}

#[derive(Debug, Clone)]
pub struct CommandPaletteState {
    pub open: bool,
    pub mode: PaletteMode,
    pub query: String,
    pub selected: usize,
}

impl Default for CommandPaletteState {
    fn default() -> Self {
        Self {
            open: false,
            mode: PaletteMode::Commands,
            query: String::new(),
            selected: 0,
        }
    }
}

/// Context menu kind anchored at mouse pointer coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextMenuKind {
    Editor,
    Tab { group_idx: usize, tab_idx: usize },
    Explorer { rel_path: String, is_dir: bool },
}

/// Active right-click floating context menu state.
#[derive(Debug, Clone)]
pub struct ContextMenuState {
    pub x: f32,
    pub y: f32,
    pub kind: ContextMenuKind,
}

/// Floating modal window kind for modern Preferences (Settings, Shortcuts, Profiles).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FloatingModalKind {
    Settings {
        search: String,
        scope_workspace: bool,
        json_mode: bool,
        category_filter: Option<String>,
        filter_menu_open: bool,
        maximized: bool,
    },
    Keybindings {
        search: String,
        editing_command: Option<String>,
        draft_chord: String,
        record_keys: bool,
        sort_by_precedence: bool,
        maximized: bool,
    },
    Profiles {
        selected_profile: String,
        new_profile_name: String,
        maximized: bool,
    },
}

/// Line diff entry displayed by the built-in DiffViewer tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffLineKind {
    Context,
    Added,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub text: String,
}

/// Extension detail metadata shown when inspecting an extension in the Marketplace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionDetailViewData {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub description: String,
    pub readme: String,
    pub categories: Vec<String>,
    pub capabilities: Vec<String>,
    pub installed: bool,
    pub enabled: bool,
    pub downloads: u64,
}

/// Rich content hosted inside an editor tab.
#[derive(Clone)]
pub enum TabContent {
    Code {
        rel_path: String,
        handle: CodeEditorHandle,
        saved_revision: u64,
        eol: String,
        encoding: String,
    },
    Diff {
        title: String,
        rel_path: String,
        left_label: String,
        right_label: String,
        lines: Vec<DiffLine>,
        inline_mode: bool,
    },
    Settings {
        search: String,
        scope_workspace: bool,
        json_mode: bool,
        category_filter: Option<String>,
    },
    Keybindings {
        search: String,
        editing_command: Option<String>,
        draft_chord: String,
    },
    Profiles {
        selected_profile: String,
        new_profile_name: String,
    },
    Playground {
        handle: CodeEditorHandle,
    },
    ExtensionDetail(ExtensionDetailViewData),
    Welcome,
}

/// Single open tab inside an [`EditorGroup`].
#[derive(Clone)]
pub struct EditorTab {
    pub id: String,
    pub title: String,
    pub icon_path: Option<String>,
    pub content: TabContent,
}

impl EditorTab {
    pub fn is_dirty(&self) -> bool {
        match &self.content {
            TabContent::Code {
                handle,
                saved_revision,
                ..
            } => handle.with_editor(|ed| ed.edit_revision() != *saved_revision),
            _ => false,
        }
    }

    pub fn rel_path(&self) -> Option<&str> {
        match &self.content {
            TabContent::Code { rel_path, .. } | TabContent::Diff { rel_path, .. } => {
                Some(rel_path.as_str())
            }
            _ => None,
        }
    }
}

/// One editor group containing an ordered strip of tabs and an active tab index.
#[derive(Clone, Default)]
pub struct EditorGroup {
    pub tabs: Vec<EditorTab>,
    pub active_tab: usize,
}

impl EditorGroup {
    pub fn active(&self) -> Option<&EditorTab> {
        self.tabs.get(self.active_tab)
    }

    pub fn active_mut(&mut self) -> Option<&mut EditorTab> {
        self.tabs.get_mut(self.active_tab)
    }
}

/// Single live shell pane hosted inside a [`TerminalTabState`] (supporting split terminals).
#[derive(Clone)]
pub struct TerminalPaneState {
    pub id: String,
    pub title: String,
    pub profile_id: String,
    pub cwd: String,
    pub pty: Option<Arc<PtyTerminal>>,
}

impl std::fmt::Debug for TerminalPaneState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TerminalPaneState")
            .field("id", &self.id)
            .field("title", &self.title)
            .field("profile_id", &self.profile_id)
            .field("cwd", &self.cwd)
            .field("alive", &self.pty.as_ref().is_some_and(|p| p.is_alive()))
            .finish()
    }
}

/// Single integrated terminal tab (containing 1 or more side-by-side split PTY panes).
#[derive(Debug, Clone)]
pub struct TerminalTabState {
    pub id: String,
    pub title: String,
    pub profile_id: String,
    pub cwd: String,
    pub panes: Vec<TerminalPaneState>,
    pub active_pane: usize,
}

impl TerminalTabState {
    pub fn spawn(
        id: String,
        profile: &TerminalProfile,
        cwd: String,
        cols: u16,
        rows: u16,
    ) -> Self {
        let pty = PtyTerminal::spawn(profile, &cwd, cols, rows).ok().map(Arc::new);
        let pane = TerminalPaneState {
            id: format!("{id}-p1"),
            title: profile.label.clone(),
            profile_id: profile.id.clone(),
            cwd: cwd.clone(),
            pty,
        };
        Self {
            id,
            title: profile.label.clone(),
            profile_id: profile.id.clone(),
            cwd,
            panes: vec![pane],
            active_pane: 0,
        }
    }

    pub fn active_pane_ref(&self) -> Option<&TerminalPaneState> {
        self.panes
            .get(self.active_pane)
            .or_else(|| self.panes.first())
    }

    pub fn active_pty(&self) -> Option<Arc<PtyTerminal>> {
        self.active_pane_ref().and_then(|p| p.pty.clone())
    }
}

/// Callback invoked by external plugins to execute host-level commands that mutate workbench state.
pub type WorkbenchActionHook = Arc<dyn Fn(&mut WorkbenchState, &str, Value) -> Option<Result<Value, String>> + Send + Sync>;

/// Complete state of Slate's modular IDE workbench.
pub struct WorkbenchState {
    // Core Services
    pub commands: CommandService,
    pub context_keys: ContextKeyService,
    pub keybindings: KeybindingService,
    pub settings: SettingsService,
    pub themes: ThemeService,
    pub icon_theme: FileIconTheme,
    pub product_icon_theme: String,
    pub languages: LanguageRegistry,
    pub workspace_fs: Arc<dyn WorkspaceFs>,

    // Layout & Chrome
    pub window_title: String,
    pub window_width: f32,
    pub window_height: f32,
    pub window_maximized: bool,
    pub full_screen: bool,
    pub zen_mode: bool,
    pub centered_layout: bool,
    pub menu_bar_visible: bool,
    pub status_bar_visible: bool,
    pub primary_sidebar_visible: bool,
    pub primary_sidebar_right: bool,
    pub primary_sidebar_width: f32,
    pub secondary_sidebar_visible: bool,
    pub secondary_sidebar_width: f32,
    pub bottom_panel_visible: bool,
    pub bottom_panel_height: f32,
    pub bottom_panel_maximized: bool,
    pub activity_bar_position: String,
    pub panel_position: String,
    pub panel_alignment: String,
    pub tab_bar_mode: String,
    pub editor_actions_position: String,
    pub zoom_level: i32,
    pub active_activity_id: String,
    pub active_panel_tab: BottomPanelTab,
    pub panel_tab_order: Vec<BottomPanelTab>,
    pub secondary_panel_tabs: Vec<BottomPanelTab>,
    pub active_secondary_panel_tab: Option<BottomPanelTab>,
    pub collapsed_views: HashSet<String>,

    // Interactive Drag & Resize Layout Manager
    pub pending_drag: Option<(LayoutDragItem, f32, f32)>,
    pub active_drag: Option<LayoutDragItem>,
    pub active_sash: Option<(ResizeSash, f32, f32)>,
    pub editor_group_ratios: Vec<f32>,

    // Editor Preferences, Caret Blink & History
    pub caret_blink_visible: bool,
    pub last_caret_activity: Instant,
    pub auto_save: bool,
    pub column_selection_mode: bool,
    pub multi_cursor_ctrl_click: bool,
    pub clipboard_fallback: String,
    pub closed_tabs_history: Vec<String>,
    pub recent_files: Vec<String>,
    pub recent_folders: Vec<String>,
    pub last_edit_location: Option<(String, usize, usize)>,
    pub active_profile: String,
    pub profiles: Vec<String>,

    // Multi-Group Editors
    pub groups: Vec<EditorGroup>,
    pub active_group: usize,
    pub split_mode: EditorSplitMode,
    pub nav_history: Vec<String>,
    pub nav_index: usize,

    // Overlays, Menus & Modals
    pub open_menu: Option<String>,
    pub active_submenu_path: Vec<String>,
    pub gear_menu_open: bool,
    pub context_menu: Option<ContextMenuState>,
    pub customize_layout_open: bool,
    pub command_center_open: bool,
    pub floating_modal: Option<FloatingModalKind>,
    pub about_modal_open: bool,
    pub process_explorer_open: bool,
    pub report_issue_open: bool,
    pub settings_sync_open: bool,
    pub palette: CommandPaletteState,
    pub notifications_open: bool,
    pub notifications: Vec<NotificationToast>,
    next_notification_id: u64,

    // Plugin Contributions & Live Runtime Feeds
    pub activity_containers: Vec<ContributedActivityContainer>,
    pub views: Vec<ContributedView>,
    pub plugins: BTreeMap<String, Arc<dyn StudioPlugin>>,
    pub plugin_views_override: HashMap<String, PluginViewNode>,
    pub action_hooks: Vec<WorkbenchActionHook>,
    pub status_items: Vec<StatusBarItem>,
    pub problems: Vec<ProblemEntry>,
    pub output_channels: BTreeMap<String, Vec<String>>,
    pub active_output_channel: String,
    pub debug_console_lines: Vec<String>,
    pub debug_console_input: String,
    pub terminals: Vec<TerminalTabState>,
    pub active_terminal: usize,
    pub terminal_focused: bool,
    pub terminal_profile_menu_open: bool,
    pub next_terminal_id: usize,
    last_terminal_revs: Vec<u64>,
    pub forwarded_ports: Vec<ForwardedPort>,
    pub port_input_draft: String,
    pub is_debugging: bool,
    pub remote_authority_label: Option<String>,
    pub git_branch: Option<String>,
    pub git_blame_line: Option<String>,
    pub lsp_status: String,
    pub quick_open_files: Vec<String>,
    pub status_message: Option<String>,
    pub debug_toolbar_visible: bool,
}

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

    /// Registers an internal or dynamic plugin, mounting its Activity Bar containers,
    /// sidebar views, commands, and keybindings cleanly.
    pub fn register_plugin(&mut self, plugin: Arc<dyn StudioPlugin>) {
        let manifest = plugin.manifest();
        let plugin_id = manifest.id.clone();

        for container in &manifest.contributes.activity_containers {
            self.activity_containers.retain(|c| c.id != container.id);
            self.activity_containers.push(container.clone());
        }
        self.activity_containers.sort_by_key(|c| c.order);

        for view in &manifest.contributes.views {
            self.views.retain(|v| v.id != view.id);
            if view.default_collapsed {
                self.collapsed_views.insert(view.id.clone());
            }
            self.views.push(view.clone());
        }
        self.views.sort_by_key(|v| v.order);

        for cmd in &manifest.contributes.commands {
            let mut desc = CommandDescriptor::new(&cmd.id, &cmd.title).with_source(&plugin_id);
            if let Some(cat) = &cmd.category {
                desc = desc.with_category(cat);
            }
            if let Some(ic) = &cmd.icon {
                desc = desc.with_icon(ic);
            }
            if let Some(w) = &cmd.when {
                desc = desc.with_when(w);
            }
            let p_clone = Arc::clone(&plugin);
            let cmd_id = cmd.id.clone();
            self.commands.register(
                desc,
                Arc::new(move |args| p_clone.execute_command(&cmd_id, args)),
            );
        }

        for kb in &manifest.contributes.keybindings {
            self.keybindings.register_rule(
                crate::keybindings::KeybindingRule::new(
                    &kb.key,
                    &kb.command,
                    kb.when.as_deref(),
                    crate::keybindings::KeybindingLayer::Plugin,
                    &plugin_id,
                ),
            );
        }

        if let Err(err) = plugin.on_activate() {
            self.log_output("Plugin Host", &format!("[ERR] {plugin_id}: {err}"));
        } else {
            self.log_output(
                "Plugin Host",
                &format!("Activated plugin {} v{}", manifest.id, manifest.version),
            );
        }

        self.plugins.insert(plugin_id, plugin);
        self.refresh_plugin_feeds();
    }

    /// Unregisters a plugin and cleans up every contributed container, view, command, and keybinding.
    pub fn unregister_plugin(&mut self, plugin_id: &str) {
        if let Some(plugin) = self.plugins.remove(plugin_id) {
            plugin.on_deactivate();
            let manifest = plugin.manifest();
            for c in &manifest.contributes.activity_containers {
                self.activity_containers.retain(|x| x.id != c.id);
            }
            for v in &manifest.contributes.views {
                self.views.retain(|x| x.id != v.id);
            }
            self.commands.unregister_by_source(plugin_id);
            self.keybindings.unregister_by_source(plugin_id);
            self.settings.unregister_schemas_by_source(plugin_id);
            self.log_output("Plugin Host", &format!("Unloaded plugin {plugin_id}"));
            self.refresh_plugin_feeds();
        }
    }

    /// Pulls live problems & status bar items from all active plugins.
    pub fn refresh_plugin_feeds(&mut self) {
        let mut items = Vec::new();
        let mut probs = Vec::new();
        for plugin in self.plugins.values() {
            items.extend(plugin.status_bar_items());
            probs.extend(plugin.problems());
        }
        // Also collect syntax/LSP diagnostics from currently open code editor tabs.
        let plugin_probs = std::mem::take(&mut probs);
        for g in &self.groups {
            for tab in &g.tabs {
                if let TabContent::Code {
                    rel_path, handle, ..
                } = &tab.content
                {
                    handle.with_editor(|ed| {
                        for d in ed.diagnostics().iter() {
                            probs.push(ProblemEntry {
                                file_path: rel_path.clone(),
                                line: d.start.line,
                                col: d.start.col,
                                severity: match d.severity {
                                    strata_editor::DiagnosticSeverity::Error => {
                                        ProblemSeverity::Error
                                    }
                                    strata_editor::DiagnosticSeverity::Warning => {
                                        ProblemSeverity::Warning
                                    }
                                    strata_editor::DiagnosticSeverity::Info => {
                                        ProblemSeverity::Info
                                    }
                                    strata_editor::DiagnosticSeverity::Hint => {
                                        ProblemSeverity::Hint
                                    }
                                },
                                message: d.message.clone(),
                                source: d.source.clone().unwrap_or_else(|| "syntax".to_string()),
                                code: None,
                            });
                        }
                    });
                }
            }
        }
        // Merge plugin-reported problems, skipping ones an open editor tab already reports.
        let mut merged = probs;
        for pp in plugin_probs {
            let dup = merged.iter().any(|t| {
                t.line == pp.line
                    && t.col == pp.col
                    && t.message == pp.message
                    && (pp.file_path.ends_with(&t.file_path) || t.file_path.ends_with(&pp.file_path))
            });
            if !dup {
                merged.push(pp);
            }
        }
        self.status_items = items;
        self.problems = merged;
    }

    /// Appends a timestamped log line to an Output channel.
    pub fn log_output(&mut self, channel: &str, message: &str) {
        let lines = self
            .output_channels
            .entry(channel.to_string())
            .or_default();
        lines.push(message.to_string());
        if lines.len() > 500 {
            lines.drain(..100);
        }
    }

    /// Pushes a user-visible notification toast into the bell drawer.
    pub fn notify(&mut self, level: NotificationLevel, title: impl Into<String>, detail: Option<String>, source: &str) {
        let id = self.next_notification_id;
        self.next_notification_id += 1;
        let title_s = title.into();
        self.status_message = Some(title_s.clone());
        self.notifications.insert(
            0,
            NotificationToast {
                id,
                level,
                title: title_s,
                detail,
                source: source.to_string(),
            },
        );
        if self.notifications.len() > 30 {
            self.notifications.truncate(30);
        }
    }

    /// Scans the active workspace (bounded depth/count) to populate `Ctrl+P` Quick Open.
    pub fn refresh_quick_open_index(&mut self) {
        let mut files = Vec::new();
        self.collect_files_recursive("", 0, &mut files);
        self.quick_open_files = files;
    }

    fn collect_files_recursive(&self, rel_dir: &str, depth: usize, out: &mut Vec<String>) {
        if depth > 5 || out.len() >= 400 {
            return;
        }
        let Ok(entries) = self.workspace_fs.list_dir(rel_dir) else {
            return;
        };
        for entry in entries {
            if matches!(
                entry.name.as_str(),
                ".git" | "target" | "node_modules" | ".venv" | "dist"
            ) {
                continue;
            }
            if entry.kind == crate::workspace_fs::FsEntryKind::Directory {
                self.collect_files_recursive(&entry.rel_path, depth + 1, out);
            } else {
                out.push(entry.rel_path);
                if out.len() >= 400 {
                    break;
                }
            }
        }
    }

    /// Swaps the active `WorkspaceFs` (e.g. when attaching to or detaching from a Docker container).
    pub fn set_workspace_fs(&mut self, fs: Arc<dyn WorkspaceFs>, remote_label: Option<String>) {
        let label = fs.display_label();
        self.workspace_fs = fs;
        self.remote_authority_label = remote_label.clone();
        self.window_title = match &remote_label {
            Some(rem) => format!("{label} [{rem}] — Slate"),
            None => format!("{label} — Slate"),
        };
        if let Some(rem) = &remote_label {
            self.context_keys.set_string("remoteName", rem.clone());
        } else {
            self.context_keys.remove("remoteName");
        }
        self.refresh_quick_open_index();
        self.log_output(
            "Slate",
            &format!("Switched workspace backend to {}", self.workspace_fs.root_path()),
        );
    }

    /// Synchronizes editor-level preferences (auto-closing pairs, whitespace, control chars,
    /// column selection, multi-cursor modifier, tab size, insert spaces) onto a `CodeEditorHandle`.
    pub fn sync_editor_preferences(&self, handle: &CodeEditorHandle) {
        let ws = match self
            .settings
            .get_string("editor.renderWhitespace", None, "selection")
            .as_str()
        {
            "none" => strata_editor::RenderWhitespace::None,
            "boundary" => strata_editor::RenderWhitespace::Boundary,
            "trailing" => strata_editor::RenderWhitespace::Trailing,
            "all" => strata_editor::RenderWhitespace::All,
            _ => strata_editor::RenderWhitespace::Selection,
        };
        let render_ctrl = self
            .settings
            .get_bool("editor.renderControlCharacters", None, false);
        let tab_size = self.settings.get_i64("editor.tabSize", None, 4).clamp(1, 16) as usize;
        let insert_spaces = self.settings.get_bool("editor.insertSpaces", None, true);
        let auto_close = self
            .settings
            .get_string("editor.autoClosingBrackets", None, "languageDefined")
            != "never";
        let col_sel = self.column_selection_mode;
        let mc_mod = if self.multi_cursor_ctrl_click {
            strata_editor::MultiCursorModifier::CtrlCmd
        } else {
            strata_editor::MultiCursorModifier::Alt
        };

        handle.with_editor_mut(|ed| {
            ed.set_auto_closing_pairs(auto_close);
            ed.set_render_whitespace(ws);
            ed.set_render_control_chars(render_ctrl);
            ed.set_tab_size(tab_size);
            ed.set_insert_spaces(insert_spaces);
            ed.set_column_selection_mode(col_sel);
            ed.set_multi_cursor_modifier(mc_mod);
        });
    }

    /// Re-applies current editor preferences across all open code tabs.
    pub fn sync_all_editors_preferences(&self) {
        for g in &self.groups {
            for t in &g.tabs {
                match &t.content {
                    TabContent::Code { handle, .. } | TabContent::Playground { handle } => {
                        self.sync_editor_preferences(handle);
                    }
                    _ => {}
                }
            }
        }
    }

    /// Saves all dirty code tabs silently when `auto_save` is enabled. Returns `true` if any file was saved.
    pub fn auto_save_dirty_buffers(&mut self) -> bool {
        if !self.auto_save {
            return false;
        }
        let mut saved_any = false;
        for g_idx in 0..self.groups.len() {
            for t_idx in 0..self.groups[g_idx].tabs.len() {
                if let TabContent::Code {
                    rel_path,
                    handle,
                    saved_revision,
                    ..
                } = &mut self.groups[g_idx].tabs[t_idx].content
                {
                    if rel_path.starts_with("Untitled-") {
                        continue;
                    }
                    let rev = handle.with_editor(|ed| ed.edit_revision());
                    if rev != *saved_revision {
                        let text = handle.text();
                        if self.workspace_fs.write_file(rel_path, &text).is_ok() {
                            *saved_revision = rev;
                            saved_any = true;
                        }
                    }
                }
            }
        }
        saved_any
    }

    /// Reads text from the native system clipboard (with in-memory fallback).
    pub fn clipboard_read(&self) -> String {
        #[cfg(target_os = "linux")]
        if let Some(txt) = strata_platform::gtk_get_clipboard_text() {
            return txt;
        }
        self.clipboard_fallback.clone()
    }

    /// Writes text to the native system clipboard (and updates in-memory fallback).
    pub fn clipboard_write(&mut self, text: &str) {
        self.clipboard_fallback = text.to_string();
        #[cfg(target_os = "linux")]
        strata_platform::gtk_set_clipboard_text(text);
    }

    /// Builds a live [`MenuEvalContext`] snapshot for rendering dynamic checkmarks & disabled states.
    pub fn menu_eval_context(&self) -> MenuEvalContext {
        let active_ed = self.active_code_handle();
        let (has_selection, can_undo, can_redo) = active_ed
            .as_ref()
            .map(|h| {
                h.with_editor(|ed| {
                    (
                        ed.selected_char_count() > 0,
                        ed.can_undo(),
                        ed.can_redo(),
                    )
                })
            })
            .unwrap_or((false, false, false));

        let dirty_file_count = self
            .groups
            .iter()
            .flat_map(|g| g.tabs.iter())
            .filter(|t| t.is_dirty())
            .count();

        MenuEvalContext {
            has_active_editor: active_ed.is_some(),
            has_selection,
            can_undo,
            can_redo,
            dirty_file_count,
            auto_save: self.auto_save,
            column_selection: self.column_selection_mode,
            multi_cursor_ctrl_click: self.multi_cursor_ctrl_click,
            word_wrap: self.settings.get_string("editor.wordWrap", None, "off") == "on",
            minimap: self.settings.get_bool("editor.minimap.enabled", None, true),
            breadcrumbs: self.settings.get_bool("breadcrumbs.enabled", None, true),
            sticky_scroll: self
                .settings
                .get_bool("editor.stickyScroll.enabled", None, true),
            render_control_chars: self
                .settings
                .get_bool("editor.renderControlCharacters", None, false),
            render_whitespace: self
                .settings
                .get_string("editor.renderWhitespace", None, "selection"),
            menu_bar_visible: self.menu_bar_visible,
            primary_sidebar_visible: self.primary_sidebar_visible,
            primary_sidebar_right: self.primary_sidebar_right,
            secondary_sidebar_visible: self.secondary_sidebar_visible,
            status_bar_visible: self.status_bar_visible,
            panel_visible: self.bottom_panel_visible,
            activity_bar_position: self.activity_bar_position.clone(),
            panel_position: self.panel_position.clone(),
            panel_alignment: self.panel_alignment.clone(),
            tab_bar_mode: self.tab_bar_mode.clone(),
            editor_actions_position: self.editor_actions_position.clone(),
            full_screen: self.full_screen,
            zen_mode: self.zen_mode,
            centered_layout: self.centered_layout,
            is_debugging: self.is_debugging,
            can_go_back: self.nav_index > 0,
            can_go_forward: self.nav_index + 1 < self.nav_history.len(),
            has_closed_editors: !self.closed_tabs_history.is_empty(),
            group_count: self.groups.len(),
            recent_files: self.recent_files.clone(),
            recent_folders: self.recent_folders.clone(),
            workspace_name: self.workspace_fs.display_label(),
            active_profile: self.active_profile.clone(),
            profiles: self.profiles.clone(),
        }
    }

    /// Closes all transient dropdowns and context menus.
    pub fn dismiss_menus(&mut self) {
        self.open_menu = None;
        self.active_submenu_path.clear();
        self.gear_menu_open = false;
        self.context_menu = None;
        self.customize_layout_open = false;
        self.command_center_open = false;
        self.terminal_profile_menu_open = false;
    }

    /// Opens a workspace file in the active editor group using the raw `CodeEditorHandle`
    /// plus whatever decoupled [`LanguageRegistry`] syntax provider is registered for its language!
    pub fn open_file(&mut self, rel_path: &str) -> Result<(), String> {
        let normalized = rel_path.trim().trim_start_matches("./").to_string();
        let group_idx = self.active_group.min(self.groups.len().saturating_sub(1));

        // Reuse existing tab if already open in active group.
        if let Some(pos) = self.groups[group_idx]
            .tabs
            .iter()
            .position(|t| t.rel_path() == Some(normalized.as_str()))
        {
            self.groups[group_idx].active_tab = pos;
            self.sync_active_editor_context();
            return Ok(());
        }

        let content = self.workspace_fs.read_file(&normalized)?;
        self.open_loaded_file(normalized, content)
    }

    fn open_loaded_file(&mut self, key_path: String, content: String) -> Result<(), String> {
        let group_idx = self.active_group.min(self.groups.len().saturating_sub(1));
        if let Some(pos) = self.groups[group_idx]
            .tabs
            .iter()
            .position(|t| t.rel_path() == Some(key_path.as_str()))
        {
            self.groups[group_idx].active_tab = pos;
            self.sync_active_editor_context();
            return Ok(());
        }
        let eol = if content.contains("\r\n") {
            "CRLF".to_string()
        } else {
            "LF".to_string()
        };
        let normalized_text = content.replace("\r\n", "\n");

        let lang_id = self.languages.detect_language(&key_path);
        let lang_cfg = self.languages.config_for(&lang_id);
        let provider = self.languages.create_syntax_provider(&lang_id);

        let handle = CodeEditorHandle::with_provider(&normalized_text, lang_cfg, provider);
        let editor_theme = self.themes.active_theme().to_editor_theme();
        handle.set_theme(editor_theme);
        self.sync_editor_preferences(&handle);

        // Attach generic inline hex color swatches if enabled in settings.
        if self.settings.get_bool("editor.colorDecorators", None, true) {
            let color_provider = HexColorProvider;
            let swatches = handle.with_editor(|ed| {
                let mut found = Vec::new();
                for i in 0..ed.line_count() {
                    if let Some(line) = ed.buffer().line(i) {
                        found.extend(color_provider.provide_colors(i, line));
                    }
                }
                found
            });
            handle.with_decorations_mut(|d| d.set_color_swatches("hex-colors", swatches));
        }

        let saved_revision = handle.with_editor(|ed| ed.edit_revision());
        let title = std::path::Path::new(&key_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&key_path)
            .to_string();

        // Replace solitary Welcome tab cleanly when opening the first real file.
        let group = &mut self.groups[group_idx];
        if group.tabs.len() == 1 && matches!(group.tabs[0].content, TabContent::Welcome) {
            group.tabs.clear();
        }

        group.tabs.push(EditorTab {
            id: format!("file:{key_path}"),
            title,
            icon_path: Some(key_path.clone()),
            content: TabContent::Code {
                rel_path: key_path.clone(),
                handle,
                saved_revision,
                eol,
                encoding: "UTF-8".to_string(),
            },
        });
        group.active_tab = group.tabs.len() - 1;

        self.recent_files.retain(|p| p != &key_path);
        self.recent_files.insert(0, key_path.clone());
        if self.recent_files.len() > 20 {
            self.recent_files.truncate(20);
        }

        if self.nav_history.last().map(String::as_str) != Some(key_path.as_str()) {
            self.nav_history.push(key_path);
            self.nav_index = self.nav_history.len().saturating_sub(1);
        }

        self.sync_active_editor_context();
        self.refresh_plugin_feeds();
        Ok(())
    }

    /// Opens a file and jumps the primary cursor to 0-indexed `(line, col)`.
    pub fn open_file_at(&mut self, rel_path: &str, line: usize, col: usize) -> Result<(), String> {
        self.open_file(rel_path)?;
        self.jump_active_cursor(line, col);
        Ok(())
    }

    fn jump_active_cursor(&mut self, line: usize, col: usize) {
        if let Some(handle) = self.active_code_handle() {
            handle.with_editor_mut(|ed| {
                let clamped_line = line.min(ed.line_count().saturating_sub(1));
                let clamped_col = col.min(ed.buffer().line_len(clamped_line));
                ed.cursors_mut()
                    .set_single(Position::new(clamped_line, clamped_col));
                ed.ensure_cursor_visible();
            });
        }
    }

    /// Opens a file by filesystem path (workspace-relative if inside the workspace, or external
    /// read-only/source path such as standard library / dependency headers) and jumps to `(line, col)`.
    pub fn open_external_file_at(
        &mut self,
        abs_path: &std::path::Path,
        line: usize,
        col: usize,
    ) -> Result<(), String> {
        let root = std::path::Path::new(self.workspace_fs.root_path());
        if let Ok(rel) = abs_path.strip_prefix(root) {
            return self.open_file_at(&rel.to_string_lossy(), line, col);
        }
        let content = std::fs::read_to_string(abs_path)
            .map_err(|e| format!("Cannot open {}: {e}", abs_path.display()))?;
        self.open_loaded_file(abs_path.to_string_lossy().into_owned(), content)?;
        self.jump_active_cursor(line, col);
        Ok(())
    }

    /// Opens a Go-to-Definition [`strata_editor::SourceLocation`] (`file://...` URI).
    pub fn open_location(&mut self, loc: &strata_editor::SourceLocation) -> Result<(), String> {
        let raw = loc.uri.strip_prefix("file://").unwrap_or(&loc.uri);
        let decoded = decode_file_uri_path(raw);
        self.open_external_file_at(std::path::Path::new(&decoded), loc.line, loc.col)
    }

    /// Creates a new untitled code tab in the active group.
    pub fn new_untitled_file(&mut self) {
        let group_idx = self.active_group.min(self.groups.len().saturating_sub(1));
        let count = self.groups[group_idx].tabs.len() + 1;
        let title = format!("Untitled-{count}");
        let handle = CodeEditorHandle::new_raw("");
        handle.set_theme(self.themes.active_theme().to_editor_theme());
        self.sync_editor_preferences(&handle);
        let saved_revision = handle.with_editor(|ed| ed.edit_revision());
        let group = &mut self.groups[group_idx];
        group.tabs.push(EditorTab {
            id: format!("untitled:{count}"),
            title: title.clone(),
            icon_path: Some(title.clone()),
            content: TabContent::Code {
                rel_path: title,
                handle,
                saved_revision,
                eol: "LF".to_string(),
                encoding: "UTF-8".to_string(),
            },
        });
        group.active_tab = group.tabs.len() - 1;
        self.sync_active_editor_context();
    }

    /// Saves the currently active code editor tab to `workspace_fs`.
    pub fn save_active_file(&mut self) -> Result<(), String> {
        let group_idx = self.active_group.min(self.groups.len().saturating_sub(1));
        let Some(tab) = self.groups[group_idx].active_mut() else {
            return Ok(());
        };
        if let TabContent::Code {
            rel_path,
            handle,
            saved_revision,
            ..
        } = &mut tab.content
        {
            let text = handle.text();
            let rev = handle.with_editor(|ed| ed.edit_revision());
            self.workspace_fs.write_file(rel_path, &text)?;
            *saved_revision = rev;
            let saved_path = rel_path.clone();
            self.log_output("Slate", &format!("Saved {saved_path}"));
            self.notify(
                NotificationLevel::Info,
                format!("Saved {saved_path}"),
                None,
                "core",
            );
        }
        Ok(())
    }

    /// Opens or focuses the interactive Settings UI tab (docked in the editor area).
    pub fn open_settings_tab(&mut self, json_mode: bool) {
        self.floating_modal = None;
        let group = &mut self.groups[self.active_group];
        if let Some(pos) = group
            .tabs
            .iter()
            .position(|t| matches!(t.content, TabContent::Settings { .. }))
        {
            if let TabContent::Settings {
                json_mode: ref mut jm,
                ..
            } = group.tabs[pos].content
            {
                *jm = json_mode;
            }
            group.active_tab = pos;
            return;
        }
        group.tabs.push(EditorTab {
            id: "settings".to_string(),
            title: "Settings".to_string(),
            icon_path: Some("settings.json".to_string()),
            content: TabContent::Settings {
                search: String::new(),
                scope_workspace: false,
                json_mode,
                category_filter: None,
            },
        });
        group.active_tab = group.tabs.len() - 1;
    }

    /// Opens or focuses the interactive Keyboard Shortcuts editor tab.
    pub fn open_keybindings_tab(&mut self) {
        self.floating_modal = None;
        let group = &mut self.groups[self.active_group];
        if let Some(pos) = group
            .tabs
            .iter()
            .position(|t| matches!(t.content, TabContent::Keybindings { .. }))
        {
            group.active_tab = pos;
            return;
        }
        group.tabs.push(EditorTab {
            id: "keybindings".to_string(),
            title: "Keyboard Shortcuts".to_string(),
            icon_path: Some("keybindings.json".to_string()),
            content: TabContent::Keybindings {
                search: String::new(),
                editing_command: None,
                draft_chord: String::new(),
            },
        });
        group.active_tab = group.tabs.len() - 1;
    }

    /// Opens or focuses the Profiles editor tab.
    pub fn open_profiles_tab(&mut self) {
        self.floating_modal = None;
        let active_p = self.active_profile.clone();
        let group = &mut self.groups[self.active_group];
        if let Some(pos) = group
            .tabs
            .iter()
            .position(|t| matches!(t.content, TabContent::Profiles { .. }))
        {
            group.active_tab = pos;
            return;
        }
        group.tabs.push(EditorTab {
            id: "profiles".to_string(),
            title: "Profiles".to_string(),
            icon_path: None,
            content: TabContent::Profiles {
                selected_profile: active_p,
                new_profile_name: String::new(),
            },
        });
        group.active_tab = group.tabs.len() - 1;
    }

    /// Opens the Interactive Editor Playground tab with an embedded live `strata-editor` buffer!
    pub fn open_playground_tab(&mut self) {
        let group_idx = self.active_group.min(self.groups.len().saturating_sub(1));
        if let Some(pos) = self.groups[group_idx]
            .tabs
            .iter()
            .position(|t| matches!(t.content, TabContent::Playground { .. }))
        {
            self.groups[group_idx].active_tab = pos;
            self.sync_active_editor_context();
            return;
        }

        let sample = "// Welcome to the Slate Interactive Editor Playground!\n\
// Try these coding superpowers right here:\n\
//   1. Multi-cursor editing: Alt+Click on multiple lines, or select `metric` and press Ctrl+D\n\
//   2. Move / copy lines:    Alt+Up / Alt+Down, Ctrl+Shift+Alt+Down\n\
//   3. Line & block comment: Ctrl+/ (line) or Ctrl+Shift+A (block /* ... */)\n\
//   4. Smart brackets:       Type `(`, `[`, `{`, or `\"` around selected text\n\
//   5. Inline Find/Replace:  Ctrl+F or Ctrl+H (with Preserve Case AB)\n\n\
pub struct TelemetryFrame {\n\
    pub metric: f64,\n\
    pub accent_hex: &'static str,\n\
}\n\n\
pub fn process_metric(frame: &TelemetryFrame) -> f64 {\n\
    let metric = frame.metric * 2.0;\n\
    let _color = \"#0078d4\";\n\
    metric + 1.0\n\
}\n";
        let lang_id = LanguageId::new("rust");
        let cfg = self.languages.config_for(&lang_id);
        let prov = self.languages.create_syntax_provider(&lang_id);
        let handle = CodeEditorHandle::with_provider(sample, cfg, prov);
        handle.set_theme(self.themes.active_theme().to_editor_theme());
        self.sync_editor_preferences(&handle);

        let group = &mut self.groups[group_idx];
        group.tabs.push(EditorTab {
            id: "playground".to_string(),
            title: "Interactive Editor Playground".to_string(),
            icon_path: Some("playground.rs".to_string()),
            content: TabContent::Playground { handle },
        });
        group.active_tab = group.tabs.len() - 1;
        self.sync_active_editor_context();
    }

    /// Opens a side-by-side/inline Diff Viewer tab (used by `slate_plugin_git`).
    pub fn open_diff_tab(
        &mut self,
        title: String,
        rel_path: String,
        left_label: String,
        right_label: String,
        lines: Vec<DiffLine>,
    ) {
        let id = format!("diff:{rel_path}");
        let group = &mut self.groups[self.active_group];
        if let Some(pos) = group.tabs.iter().position(|t| t.id == id) {
            group.tabs[pos].content = TabContent::Diff {
                title,
                rel_path,
                left_label,
                right_label,
                lines,
                inline_mode: false,
            };
            group.active_tab = pos;
            return;
        }
        group.tabs.push(EditorTab {
            id,
            title: title.clone(),
            icon_path: Some(rel_path.clone()),
            content: TabContent::Diff {
                title,
                rel_path,
                left_label,
                right_label,
                lines,
                inline_mode: false,
            },
        });
        group.active_tab = group.tabs.len() - 1;
    }

    /// Opens an Extension Detail tab (used by `slate_plugin_marketplace`).
    pub fn open_extension_detail(&mut self, data: ExtensionDetailViewData) {
        let id = format!("ext:{}", data.id);
        let title = format!("Extension: {}", data.name);
        let group = &mut self.groups[self.active_group];
        if let Some(pos) = group.tabs.iter().position(|t| t.id == id) {
            group.tabs[pos].content = TabContent::ExtensionDetail(data);
            group.active_tab = pos;
            return;
        }
        group.tabs.push(EditorTab {
            id,
            title,
            icon_path: Some("extension.slx".to_string()),
            content: TabContent::ExtensionDetail(data),
        });
        group.active_tab = group.tabs.len() - 1;
    }

    /// Splits the active editor tab into a second side-by-side or stacked EditorGroup.
    pub fn split_editor(&mut self, mode: EditorSplitMode) {
        self.split_mode = mode;
        if self.groups.len() < 2 {
            let cloned_tab = self.groups[0].active().cloned().unwrap_or(EditorTab {
                id: "welcome-2".to_string(),
                title: "Welcome".to_string(),
                icon_path: None,
                content: TabContent::Welcome,
            });
            self.groups.push(EditorGroup {
                tabs: vec![cloned_tab],
                active_tab: 0,
            });
        }
        self.sync_group_ratios();
        self.active_group = 1;
    }

    /// Ensures `editor_group_ratios` matches `self.groups.len()` and sums to ~1.0.
    pub fn sync_group_ratios(&mut self) {
        let n = self.groups.len().max(1);
        if self.editor_group_ratios.len() != n {
            self.editor_group_ratios = vec![1.0 / n as f32; n];
        }
    }

    /// Closes a specific tab in `group_idx`, collapsing empty split groups automatically.
    pub fn close_tab(&mut self, group_idx: usize, tab_idx: usize) {
        if let Some(group) = self.groups.get_mut(group_idx) {
            if tab_idx < group.tabs.len() {
                let removed = group.tabs.remove(tab_idx);
                if let Some(path) = removed.rel_path() {
                    if !path.starts_with("Untitled-") {
                        self.closed_tabs_history.push(path.to_string());
                        if self.closed_tabs_history.len() > 20 {
                            self.closed_tabs_history.remove(0);
                        }
                    }
                }
                if group.active_tab >= group.tabs.len() && !group.tabs.is_empty() {
                    group.active_tab = group.tabs.len() - 1;
                }
            }
        }
        if self.groups.len() > 1 && self.groups[group_idx].tabs.is_empty() {
            self.groups.remove(group_idx);
            if self.groups.len() == 1 {
                self.split_mode = EditorSplitMode::Single;
            }
            self.active_group = self.active_group.min(self.groups.len().saturating_sub(1));
        } else if self.groups.len() == 1 && self.groups[0].tabs.is_empty() {
            self.groups[0].tabs.push(EditorTab {
                id: "welcome".to_string(),
                title: "Welcome".to_string(),
                icon_path: None,
                content: TabContent::Welcome,
            });
            self.groups[0].active_tab = 0;
        }
        self.sync_group_ratios();
        self.sync_active_editor_context();
    }

    /// Begins a deferred tab drag (promotes to visual `active_drag` after 6px pointer motion).
    pub fn begin_tab_drag(&mut self, item: LayoutDragItem, x: f32, y: f32) {
        self.pending_drag = Some((item, x, y));
    }

    /// Promotes `pending_drag` to `active_drag` once pointer motion exceeds 6px. Returns `true`
    /// when a repaint is needed.
    pub fn promote_pending_drag(&mut self, x: f32, y: f32) -> bool {
        if let Some((item, sx, sy)) = self.pending_drag {
            if (x - sx).hypot(y - sy) > 6.0 {
                self.pending_drag = None;
                self.active_drag = Some(item);
                return true;
            }
        }
        false
    }

    /// Starts dragging a resize sash between workbench panes or split editor groups.
    pub fn start_sash_drag(&mut self, sash: ResizeSash, x: f32, y: f32) {
        let (anchor, initial) = match sash {
            ResizeSash::PrimarySidebar => (x, self.primary_sidebar_width),
            ResizeSash::SecondarySidebar => (x, self.secondary_sidebar_width),
            ResizeSash::BottomPanel => {
                let is_vert = self.panel_position == "left" || self.panel_position == "right";
                (if is_vert { x } else { y }, self.bottom_panel_height)
            }
            ResizeSash::EditorGroupSplit(idx) => {
                self.sync_group_ratios();
                let anchor = if self.split_mode == EditorSplitMode::Vertical { y } else { x };
                (anchor, self.editor_group_ratios.get(idx).copied().unwrap_or(0.5))
            }
        };
        self.active_sash = Some((sash, anchor, initial));
    }

    /// Applies pointer movement during an active resize sash drag.
    pub fn apply_sash_drag(&mut self, x: f32, y: f32) -> bool {
        let Some((sash, start_coord, start_val)) = self.active_sash else {
            return false;
        };
        match sash {
            ResizeSash::PrimarySidebar => {
                let delta = if self.primary_sidebar_right {
                    start_coord - x
                } else {
                    x - start_coord
                };
                self.primary_sidebar_width = (start_val + delta).clamp(160.0, 600.0);
            }
            ResizeSash::SecondarySidebar => {
                let delta = if self.primary_sidebar_right {
                    x - start_coord
                } else {
                    start_coord - x
                };
                self.secondary_sidebar_width = (start_val + delta).clamp(160.0, 600.0);
            }
            ResizeSash::BottomPanel => {
                let max_h = (self.window_height - 140.0).max(200.0);
                let new_h = match self.panel_position.as_str() {
                    "top" => start_val + (y - start_coord),
                    "left" => start_val + (x - start_coord),
                    "right" => start_val + (start_coord - x),
                    _ => start_val + (start_coord - y),
                };
                self.bottom_panel_height = new_h.clamp(110.0, max_h);
                self.bottom_panel_maximized = false;
                self.resize_all_terminals();
            }
            ResizeSash::EditorGroupSplit(idx) => {
                self.sync_group_ratios();
                if idx + 1 < self.editor_group_ratios.len() {
                    let is_vert = self.split_mode == EditorSplitMode::Vertical;
                    let total_span = if is_vert {
                        (self.window_height - 200.0).max(240.0)
                    } else {
                        (self.window_width - self.primary_sidebar_width - 120.0).max(320.0)
                    };
                    let coord = if is_vert { y } else { x };
                    let pair_sum = self.editor_group_ratios[idx] + self.editor_group_ratios[idx + 1];
                    let delta_ratio = (coord - start_coord) / total_span;
                    let new_left = (start_val + delta_ratio).clamp(0.15, (pair_sum - 0.15).max(0.15));
                    self.editor_group_ratios[idx] = new_left;
                    self.editor_group_ratios[idx + 1] = (pair_sum - new_left).max(0.15);
                }
            }
        }
        true
    }

    /// Docks a bottom/side panel tab (e.g. `Ports`, `Problems`, `Terminal`) into the Secondary Sidebar.
    pub fn dock_panel_tab_to_secondary(&mut self, tab: BottomPanelTab) {
        self.panel_tab_order.retain(|&t| t != tab);
        if !self.secondary_panel_tabs.contains(&tab) {
            self.secondary_panel_tabs.push(tab);
        }
        self.active_secondary_panel_tab = Some(tab);
        self.secondary_sidebar_visible = true;
        if self.active_panel_tab == tab {
            if let Some(&next) = self.panel_tab_order.first() {
                self.active_panel_tab = next;
            }
        }
        if self.panel_tab_order.is_empty() {
            self.bottom_panel_visible = false;
        }
        self.resize_all_terminals();
    }

    /// Moves a panel tab back from the Secondary Sidebar into the main Panel.
    pub fn dock_panel_tab_to_panel(&mut self, tab: BottomPanelTab) {
        self.secondary_panel_tabs.retain(|&t| t != tab);
        if self.active_secondary_panel_tab == Some(tab) {
            self.active_secondary_panel_tab = self.secondary_panel_tabs.first().copied();
        }
        if !self.panel_tab_order.contains(&tab) {
            self.panel_tab_order.push(tab);
        }
        self.active_panel_tab = tab;
        self.bottom_panel_visible = true;
        self.resize_all_terminals();
    }

    /// Reorders `dragged` to the position of `target` inside the Panel tab strip.
    pub fn reorder_panel_tab(&mut self, dragged: BottomPanelTab, target: BottomPanelTab) {
        if dragged == target {
            return;
        }
        self.secondary_panel_tabs.retain(|&t| t != dragged);
        if self.active_secondary_panel_tab == Some(dragged) {
            self.active_secondary_panel_tab = self.secondary_panel_tabs.first().copied();
        }
        self.panel_tab_order.retain(|&t| t != dragged);
        if let Some(pos) = self.panel_tab_order.iter().position(|&t| t == target) {
            self.panel_tab_order.insert(pos, dragged);
        } else {
            self.panel_tab_order.push(dragged);
        }
        self.active_panel_tab = dragged;
        self.bottom_panel_visible = true;
    }

    /// Moves an editor tab from `(from_g, from_t)` to `to_g` (optionally at `insert_at`).
    pub fn move_editor_tab_to_group(
        &mut self,
        from_g: usize,
        from_t: usize,
        to_g: usize,
        insert_at: Option<usize>,
    ) {
        if from_g >= self.groups.len() || to_g >= self.groups.len() {
            return;
        }
        if from_t >= self.groups[from_g].tabs.len() {
            return;
        }
        let tab = self.groups[from_g].tabs.remove(from_t);
        if from_g == to_g {
            let dest = insert_at
                .map(|i| i.min(self.groups[to_g].tabs.len()))
                .unwrap_or(self.groups[to_g].tabs.len());
            self.groups[to_g].tabs.insert(dest, tab);
            self.groups[to_g].active_tab = dest;
            self.active_group = to_g;
            self.sync_active_editor_context();
            return;
        }
        if !self.groups[from_g].tabs.is_empty()
            && self.groups[from_g].active_tab >= self.groups[from_g].tabs.len()
        {
            self.groups[from_g].active_tab = self.groups[from_g].tabs.len() - 1;
        }
        let dest = insert_at
            .map(|i| i.min(self.groups[to_g].tabs.len()))
            .unwrap_or(self.groups[to_g].tabs.len());
        self.groups[to_g].tabs.insert(dest, tab);
        self.groups[to_g].active_tab = dest;

        let mut target_idx = to_g;
        if self.groups[from_g].tabs.is_empty() && self.groups.len() > 1 {
            self.groups.remove(from_g);
            if from_g < target_idx {
                target_idx -= 1;
            }
            if self.groups.len() == 1 {
                self.split_mode = EditorSplitMode::Single;
            }
        }
        self.active_group = target_idx.min(self.groups.len().saturating_sub(1));
        self.sync_group_ratios();
        self.sync_active_editor_context();
    }

    /// Splits or creates a new editor group in `mode` and moves `(from_g, from_t)` into it.
    pub fn split_and_move_editor_tab(
        &mut self,
        from_g: usize,
        from_t: usize,
        mode: EditorSplitMode,
    ) {
        if from_g >= self.groups.len() || from_t >= self.groups[from_g].tabs.len() {
            return;
        }
        self.split_mode = mode;
        if self.groups[from_g].tabs.len() == 1 && self.groups.len() > 1 {
            self.active_group = from_g;
            self.sync_group_ratios();
            return;
        }
        let tab = if self.groups[from_g].tabs.len() > 1 {
            let t = self.groups[from_g].tabs.remove(from_t);
            if self.groups[from_g].active_tab >= self.groups[from_g].tabs.len() {
                self.groups[from_g].active_tab = self.groups[from_g].tabs.len() - 1;
            }
            t
        } else {
            self.groups[from_g].tabs[from_t].clone()
        };
        self.groups.push(EditorGroup {
            tabs: vec![tab],
            active_tab: 0,
        });
        self.active_group = self.groups.len() - 1;
        self.sync_group_ratios();
        self.sync_active_editor_context();
    }

    /// Completes any active drag-and-drop or resize sash gesture cleanly.
    pub fn end_layout_interaction(&mut self) -> bool {
        let had = self.pending_drag.is_some()
            || self.active_drag.is_some()
            || self.active_sash.is_some();
        self.pending_drag = None;
        self.active_drag = None;
        self.active_sash = None;
        if had {
            self.resize_all_terminals();
        }
        had
    }

    /// Restores all sidebars, panels, docked tabs, and split ratios to defaults.
    pub fn reset_layout(&mut self) {
        self.menu_bar_visible = true;
        self.primary_sidebar_visible = true;
        self.primary_sidebar_right = false;
        self.primary_sidebar_width = 260.0;
        self.secondary_sidebar_visible = false;
        self.secondary_sidebar_width = 240.0;
        self.bottom_panel_visible = true;
        self.bottom_panel_height = 220.0;
        self.bottom_panel_maximized = false;
        self.activity_bar_position = "default".to_string();
        self.panel_position = "bottom".to_string();
        self.panel_alignment = "center".to_string();
        self.tab_bar_mode = "multiple".to_string();
        self.editor_actions_position = "tabBar".to_string();
        self.zen_mode = false;
        self.centered_layout = false;
        self.panel_tab_order = vec![
            BottomPanelTab::Problems,
            BottomPanelTab::Output,
            BottomPanelTab::DebugConsole,
            BottomPanelTab::Terminal,
            BottomPanelTab::Ports,
        ];
        self.secondary_panel_tabs.clear();
        self.active_secondary_panel_tab = None;
        self.pending_drag = None;
        self.active_drag = None;
        self.active_sash = None;
        self.sync_group_ratios();
        self.resize_all_terminals();
        self.sync_active_editor_context();
    }

    /// Returns the active [`CodeEditorHandle`] if the focused tab is a code buffer or playground.
    pub fn active_code_handle(&self) -> Option<CodeEditorHandle> {
        let group = self.groups.get(self.active_group)?;
        match &group.active()?.content {
            TabContent::Code { handle, .. } | TabContent::Playground { handle } => {
                Some(handle.clone())
            }
            _ => None,
        }
    }

    /// Returns the active file's workspace-relative path if a code buffer is open.
    pub fn active_file_path(&self) -> Option<String> {
        let group = self.groups.get(self.active_group)?;
        group.active()?.rel_path().map(str::to_string)
    }

    /// Synchronizes context keys (`editorTextFocus`, `editorLangId`, `sidebarVisible`, `panelVisible`, `inDebugMode`).
    pub fn sync_active_editor_context(&mut self) {
        self.context_keys
            .set_bool("sidebarVisible", self.primary_sidebar_visible);
        self.context_keys
            .set_bool("panelVisible", self.bottom_panel_visible);
        self.context_keys
            .set_bool("inDebugMode", self.is_debugging);

        if let Some(handle) = self.active_code_handle() {
            self.context_keys.set_bool("editorTextFocus", true);
            self.context_keys
                .set_string("editorLangId", handle.language_id().as_str());
        } else {
            self.context_keys.set_bool("editorTextFocus", false);
            self.context_keys.remove("editorLangId");
        }
    }

    /// Applies the currently selected workbench theme to every open code editor handle.
    pub fn apply_theme_to_editors(&mut self) {
        let editor_theme = self.themes.active_theme().to_editor_theme();
        for group in &self.groups {
            for tab in &group.tabs {
                if let TabContent::Code { handle, .. } = &tab.content {
                    handle.set_theme(editor_theme.clone());
                }
            }
        }
    }

    /// Switches the active color theme by name/ID and persists it into User settings.
    pub fn select_theme(&mut self, name_or_id: &str) -> bool {
        if self.themes.select_theme(name_or_id) {
            let active_name = self.themes.active_theme().name;
            self.settings.set(
                SettingScope::User,
                "workbench.colorTheme",
                json!(active_name),
            );
            self.apply_theme_to_editors();
            true
        } else {
            false
        }
    }

    /// Switches the language mode of the currently active code editor tab dynamically via `LanguageRegistry`.
    pub fn set_active_editor_language(&mut self, lang_id: &str) {
        if let Some(handle) = self.active_code_handle() {
            let lid = LanguageId::new(lang_id);
            let cfg = self.languages.config_for(&lid);
            let prov = self.languages.create_syntax_provider(&lid);
            handle.set_syntax_provider(cfg, prov);
            self.sync_active_editor_context();
        }
    }

    /// Computes the exact available vertical viewport height (in px) for a code editor group
    /// based on live window dimensions, chrome visibility, bottom panel height, split mode,
    /// tab bar, and breadcrumbs. Never caps at 440px when the window is larger or maximized!
    pub fn editor_viewport_height(&self, show_breadcrumbs: bool) -> f32 {
        let mut h = self.window_height.max(300.0);
        if !self.zen_mode && self.menu_bar_visible {
            h -= 38.0; // Title bar
        }
        if !self.zen_mode && self.status_bar_visible {
            h -= 22.0; // Status bar
        }
        if !self.zen_mode
            && self.bottom_panel_visible
            && (self.panel_position == "bottom" || self.panel_position == "top")
        {
            let panel_h = if self.bottom_panel_maximized {
                (self.window_height - 120.0).max(320.0)
            } else {
                self.bottom_panel_height
            };
            h -= panel_h;
        }
        if self.split_mode == EditorSplitMode::Vertical && self.groups.len() > 1 {
            h /= self.groups.len() as f32;
        }
        if self.tab_bar_mode != "hidden" {
            h -= 35.0; // Tab strip
        }
        if show_breadcrumbs {
            h -= 22.0; // Breadcrumbs bar
        }
        h.max(160.0)
    }

    /// Computes exact `(cols, rows)` for a terminal pane given current window/panel geometry
    /// and number of split panes side-by-side.
    pub fn terminal_grid_size(&self, split_panes: usize) -> (u16, u16) {
        let mut avail_w = self.window_width.max(640.0);
        if !self.zen_mode {
            if self.activity_bar_position == "default" {
                avail_w -= 48.0;
            }
            if self.primary_sidebar_visible {
                avail_w -= self.primary_sidebar_width;
            }
            if self.secondary_sidebar_visible {
                avail_w -= self.secondary_sidebar_width;
            }
        }
        if self.panel_position == "left" || self.panel_position == "right" {
            avail_w = 360.0;
        }
        // Subtract right-side terminal instance list (150px) + padding (24px)
        let term_area_w = (avail_w - 174.0).max(240.0);
        let pane_w = term_area_w / (split_panes.max(1) as f32);

        let panel_h = if self.panel_position == "left" || self.panel_position == "right" {
            (self.window_height - 96.0).max(200.0)
        } else if self.bottom_panel_maximized {
            (self.window_height - 120.0).max(320.0)
        } else {
            self.bottom_panel_height
        };
        // Subtract panel header (35px) + pane padding (12px) + top border/margin (6px)
        let term_area_h = (panel_h - 53.0).max(90.0);

        let font_size = self
            .settings
            .get_f64("terminal.integrated.fontSize", None, 13.0) as f32;
        let char_w = (font_size * 0.60).max(7.2);
        let row_h = (font_size * 1.38).max(17.0);

        let cols = (pane_w / char_w).floor().clamp(24.0, 300.0) as u16;
        let rows = (term_area_h / row_h).floor().clamp(4.0, 120.0) as u16;
        (cols, rows)
    }

    /// Updates tracked window size and immediately resizes all live PTY terminal grids.
    pub fn sync_window_size(&mut self, width: f32, height: f32) -> bool {
        let w = width.max(320.0);
        let h = height.max(240.0);
        if (self.window_width - w).abs() < 0.5 && (self.window_height - h).abs() < 0.5 {
            return false;
        }
        self.window_width = w;
        self.window_height = h;
        self.resize_all_terminals();
        true
    }

    /// Sends updated `TIOCSWINSZ` grid dimensions to every open PTY pane.
    pub fn resize_all_terminals(&self) {
        for tab in &self.terminals {
            let (cols, rows) = self.terminal_grid_size(tab.panes.len());
            for pane in &tab.panes {
                if let Some(pty) = &pane.pty {
                    pty.resize(cols, rows);
                }
            }
        }
    }

    /// Resets the cursor blink phase to solid visible immediately on typing, clicking, or moving.
    pub fn reset_caret_blink(&mut self) {
        self.last_caret_activity = Instant::now();
        self.caret_blink_visible = true;
    }

    /// Advances the 530ms cursor blink phase. Returns `true` only when visibility flips.
    pub fn tick_caret_blink(&mut self) -> bool {
        let mode = self
            .settings
            .get_string("editor.cursorBlinking", None, "blink");
        let term_blink = self
            .settings
            .get_bool("terminal.integrated.cursorBlinking", None, true);
        let should_blink = if self.terminal_focused {
            term_blink
        } else {
            mode != "solid"
        };
        if !should_blink {
            if !self.caret_blink_visible {
                self.caret_blink_visible = true;
                return true;
            }
            return false;
        }

        let elapsed_ms = self.last_caret_activity.elapsed().as_millis();
        // Keep cursor solid for the first 530ms after activity, then blink every 530ms.
        let desired_visible = (elapsed_ms / 530).is_multiple_of(2);
        if desired_visible != self.caret_blink_visible {
            self.caret_blink_visible = desired_visible;
            true
        } else {
            false
        }
    }

    /// Polls all live PTY terminals for new background reader output and dynamic OSC title changes.
    pub fn poll_terminals(&mut self) -> bool {
        let mut cur_revs = Vec::new();
        for tab in &mut self.terminals {
            for pane in &mut tab.panes {
                if let Some(pty) = &pane.pty {
                    cur_revs.push(pty.revision());
                    if let Some(osc_title) = pty.dynamic_title() {
                        if !osc_title.is_empty() {
                            pane.title = osc_title;
                        }
                    }
                } else {
                    cur_revs.push(0);
                }
            }
            if let Some(act) = tab.active_pane_ref() {
                if !act.title.is_empty() {
                    tab.title = act.title.clone();
                }
            }
        }
        if cur_revs != self.last_terminal_revs {
            self.last_terminal_revs = cur_revs;
            true
        } else {
            false
        }
    }

    /// Returns the currently active PTY terminal handle (if any).
    pub fn active_terminal_pty(&self) -> Option<Arc<PtyTerminal>> {
        self.terminals
            .get(self.active_terminal)
            .or_else(|| self.terminals.first())
            .and_then(TerminalTabState::active_pty)
    }

    /// Spawns a new interactive terminal tab using the requested shell profile (default: `bash`).
    pub fn spawn_terminal_with_profile(&mut self, profile_id: Option<&str>) {
        self.bottom_panel_visible = true;
        self.active_panel_tab = BottomPanelTab::Terminal;
        self.terminal_focused = true;
        self.terminal_profile_menu_open = false;
        let profile = match profile_id {
            Some(id) if !id.is_empty() => TerminalProfile::by_id(id),
            _ => TerminalProfile::default_profile(),
        };
        let id = format!("term-{}", self.next_terminal_id);
        self.next_terminal_id += 1;
        let cwd = self.workspace_fs.root_path().to_string();
        let (cols, rows) = self.terminal_grid_size(1);
        let tab = TerminalTabState::spawn(id, &profile, cwd, cols, rows);
        self.terminals.push(tab);
        self.active_terminal = self.terminals.len() - 1;
        self.reset_caret_blink();
    }

    /// Splits the active terminal tab side-by-side with a fresh live shell pane.
    pub fn split_active_terminal(&mut self) {
        self.bottom_panel_visible = true;
        self.active_panel_tab = BottomPanelTab::Terminal;
        self.terminal_focused = true;
        self.terminal_profile_menu_open = false;
        if self.terminals.is_empty() {
            self.spawn_terminal_with_profile(None);
            return;
        }
        let idx = self.active_terminal.min(self.terminals.len() - 1);
        let new_count = self.terminals[idx].panes.len() + 1;
        let (cols, rows) = self.terminal_grid_size(new_count);
        let profile_id = self.terminals[idx].profile_id.clone();
        let cwd = self.terminals[idx].cwd.clone();
        let profile = TerminalProfile::by_id(&profile_id);
        let pane_id = format!("{}-p{}", self.terminals[idx].id, self.next_terminal_id);
        self.next_terminal_id += 1;
        let pty = PtyTerminal::spawn(&profile, &cwd, cols, rows).ok().map(Arc::new);
        let tab = &mut self.terminals[idx];
        tab.panes.push(TerminalPaneState {
            id: pane_id,
            title: profile.label,
            profile_id: profile.id,
            cwd,
            pty,
        });
        tab.active_pane = tab.panes.len() - 1;
        self.resize_all_terminals();
        self.reset_caret_blink();
    }

    /// Kills a specific terminal pane (and removes the terminal tab if it was the last pane).
    pub fn kill_terminal_pane(&mut self, tab_idx: usize, pane_idx: usize) {
        if tab_idx >= self.terminals.len() {
            return;
        }
        let tab = &mut self.terminals[tab_idx];
        if pane_idx < tab.panes.len() {
            tab.panes.remove(pane_idx);
        }
        if tab.panes.is_empty() {
            self.terminals.remove(tab_idx);
            if self.terminals.is_empty() {
                self.active_terminal = 0;
                self.terminal_focused = false;
            } else {
                self.active_terminal = self.active_terminal.min(self.terminals.len() - 1);
            }
        } else {
            tab.active_pane = tab.active_pane.min(tab.panes.len() - 1);
        }
        self.resize_all_terminals();
    }

    /// Clears the active terminal's screen & scrollback buffer.
    pub fn clear_active_terminal(&mut self) {
        if let Some(pty) = self.active_terminal_pty() {
            pty.clear();
        }
    }

    /// Sends a command line directly into the active real bash PTY (spawning one if none exists).
    pub fn run_terminal_command(&mut self, command_line: &str) {
        let trimmed = command_line.trim();
        if trimmed.is_empty() {
            return;
        }
        if self.terminals.is_empty() {
            self.spawn_terminal_with_profile(None);
        }
        self.bottom_panel_visible = true;
        self.active_panel_tab = BottomPanelTab::Terminal;
        if let Some(pty) = self.active_terminal_pty() {
            if trimmed == "clear" {
                pty.clear();
            } else {
                let mut payload = trimmed.as_bytes().to_vec();
                payload.push(b'\r');
                pty.write_bytes(&payload);
            }
        }
    }

    /// Central command dispatcher for EVERY menu item, button, Command Palette action,
    /// keybinding shortcut, context menu item, and plugin callback in Slate!
    pub fn execute_command(&mut self, command_id: &str, args: Value) -> Result<Value, String> {
        self.dismiss_menus();

        // 1. Check registered workbench-level action hooks (from internal plugins needing WorkbenchState).
        let hooks = self.action_hooks.clone();
        for hook in hooks {
            if let Some(res) = hook(self, command_id, args.clone()) {
                self.sync_active_editor_context();
                self.refresh_plugin_feeds();
                return res;
            }
        }

        // 2. Built-in workbench & editor commands.
        match command_id {
            // --- CSD Native Window Controls & Zoom ---
            "window.minimize" => {
                #[cfg(target_os = "linux")]
                strata_platform::gtk_minimize();
                return Ok(json!(true));
            }
            "window.toggleMaximize" => {
                #[cfg(target_os = "linux")]
                {
                    let new_max = strata_platform::gtk_toggle_maximize();
                    self.window_maximized = new_max;
                }
                #[cfg(not(target_os = "linux"))]
                {
                    self.window_maximized = !self.window_maximized;
                }
                return Ok(json!(self.window_maximized));
            }
            "window.close" | "workbench.action.quit" => {
                #[cfg(target_os = "linux")]
                strata_platform::gtk_close();
                return Ok(json!(true));
            }
            "window.newWindow" => {
                self.notify(
                    NotificationLevel::Info,
                    "Opened new Slate workspace window request",
                    None,
                    "core",
                );
                return Ok(json!(true));
            }
            "window.zoomIn" => {
                self.zoom_level = (self.zoom_level + 1).min(5);
                let cur = self.settings.get_f64("editor.fontSize", None, 13.0);
                self.settings.set(
                    SettingScope::User,
                    "editor.fontSize",
                    json!((cur + 1.0).min(28.0)),
                );
                return Ok(json!(self.zoom_level));
            }
            "window.zoomOut" => {
                self.zoom_level = (self.zoom_level - 1).max(-4);
                let cur = self.settings.get_f64("editor.fontSize", None, 13.0);
                self.settings.set(
                    SettingScope::User,
                    "editor.fontSize",
                    json!((cur - 1.0).max(9.0)),
                );
                return Ok(json!(self.zoom_level));
            }
            "window.resetZoom" => {
                self.zoom_level = 0;
                self.settings
                    .set(SettingScope::User, "editor.fontSize", json!(13.0));
                return Ok(json!(0));
            }

            // --- Command Palette & Pickers ---
            "workbench.action.showCommands" | "workbench.action.openView" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::Commands,
                    query: String::new(),
                    selected: 0,
                };
                return Ok(json!(true));
            }
            "workbench.action.quickOpen" | "workbench.action.openRecent" => {
                self.refresh_quick_open_index();
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::QuickOpen,
                    query: String::new(),
                    selected: 0,
                };
                return Ok(json!(true));
            }
            "workbench.action.gotoLine" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::GoToLine,
                    query: String::new(),
                    selected: 0,
                };
                return Ok(json!(true));
            }
            "workbench.action.gotoSymbol" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::GoToSymbol,
                    query: String::new(),
                    selected: 0,
                };
                return Ok(json!(true));
            }
            "workbench.action.gotoSymbolWorkspace" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::GoToSymbolWorkspace,
                    query: String::new(),
                    selected: 0,
                };
                return Ok(json!(true));
            }
            "workbench.action.selectTheme" => {
                if let Some(theme_name) = args.as_str() {
                    self.select_theme(theme_name);
                } else {
                    self.palette = CommandPaletteState {
                        open: true,
                        mode: PaletteMode::ThemePicker,
                        query: String::new(),
                        selected: 0,
                    };
                }
                return Ok(json!(true));
            }
            "workbench.action.selectIconTheme" => {
                if let Some(id) = args.as_str() {
                    self.icon_theme = FileIconTheme::from_id(id);
                    self.settings
                        .set(SettingScope::User, "workbench.iconTheme", json!(id));
                } else {
                    self.palette = CommandPaletteState {
                        open: true,
                        mode: PaletteMode::IconThemePicker,
                        query: String::new(),
                        selected: 0,
                    };
                }
                return Ok(json!(true));
            }
            "workbench.action.selectProductIconTheme" => {
                if let Some(name) = args.as_str() {
                    self.product_icon_theme = name.to_string();
                    self.settings.set(
                        SettingScope::User,
                        "workbench.productIconTheme",
                        json!(name),
                    );
                } else {
                    self.palette = CommandPaletteState {
                        open: true,
                        mode: PaletteMode::ProductIconThemePicker,
                        query: String::new(),
                        selected: 0,
                    };
                }
                return Ok(json!(true));
            }
            "workbench.action.openSnippets" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::SnippetsPicker,
                    query: String::new(),
                    selected: 0,
                };
                return Ok(json!(true));
            }
            "editor.action.selectLanguage" => {
                if let Some(lang_id) = args.as_str() {
                    self.set_active_editor_language(lang_id);
                } else {
                    self.palette = CommandPaletteState {
                        open: true,
                        mode: PaletteMode::LanguagePicker,
                        query: String::new(),
                        selected: 0,
                    };
                }
                return Ok(json!(true));
            }
            "editor.action.changeIndentation" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::IndentationPicker,
                    query: String::new(),
                    selected: 0,
                };
                return Ok(json!(true));
            }
            "editor.action.changeEncoding" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::EncodingPicker,
                    query: String::new(),
                    selected: 0,
                };
                return Ok(json!(true));
            }
            "editor.action.changeEol" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::EolPicker,
                    query: String::new(),
                    selected: 0,
                };
                return Ok(json!(true));
            }
            "git.checkoutPicker" => {
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::BranchPicker,
                    query: String::new(),
                    selected: 0,
                };
                return Ok(json!(true));
            }

            // --- Preferences Modals & Docked Tabs ---
            "workbench.action.openSettings" => {
                if args.as_str() == Some("tab") {
                    self.open_settings_tab(false);
                } else {
                    self.floating_modal = Some(FloatingModalKind::Settings {
                        search: String::new(),
                        scope_workspace: false,
                        json_mode: false,
                        category_filter: None,
                        filter_menu_open: false,
                        maximized: false,
                    });
                }
                return Ok(json!(true));
            }
            "workbench.action.openSettingsJson" => {
                self.open_settings_tab(true);
                return Ok(json!(true));
            }
            "workbench.action.openKeybindings" => {
                if args.as_str() == Some("tab") {
                    self.open_keybindings_tab();
                } else {
                    self.floating_modal = Some(FloatingModalKind::Keybindings {
                        search: String::new(),
                        editing_command: None,
                        draft_chord: String::new(),
                        record_keys: false,
                        sort_by_precedence: false,
                        maximized: false,
                    });
                }
                return Ok(json!(true));
            }
            "workbench.action.openProfiles" => {
                if args.as_str() == Some("tab") {
                    self.open_profiles_tab();
                } else {
                    self.floating_modal = Some(FloatingModalKind::Profiles {
                        selected_profile: self.active_profile.clone(),
                        new_profile_name: String::new(),
                        maximized: false,
                    });
                }
                return Ok(json!(true));
            }
            "workbench.action.switchProfile" => {
                if let Some(name) = args.as_str() {
                    if !self.profiles.iter().any(|p| p == name) {
                        self.profiles.push(name.to_string());
                    }
                    self.active_profile = name.to_string();
                    self.notify(
                        NotificationLevel::Info,
                        format!("Switched to profile '{name}'"),
                        None,
                        "core",
                    );
                }
                return Ok(json!(true));
            }
            "workbench.action.settingsSync" => {
                self.settings_sync_open = !self.settings_sync_open;
                return Ok(json!(self.settings_sync_open));
            }

            // --- Help Modals & Views ---
            "workbench.action.openWelcome" => {
                let group = &mut self.groups[self.active_group];
                if let Some(pos) = group
                    .tabs
                    .iter()
                    .position(|t| matches!(t.content, TabContent::Welcome))
                {
                    group.active_tab = pos;
                } else {
                    group.tabs.push(EditorTab {
                        id: "welcome".to_string(),
                        title: "Welcome".to_string(),
                        icon_path: None,
                        content: TabContent::Welcome,
                    });
                    group.active_tab = group.tabs.len() - 1;
                }
                return Ok(json!(true));
            }
            "workbench.action.openPlayground" | "workbench.action.showInteractivePlayground" => {
                self.open_playground_tab();
                return Ok(json!(true));
            }
            "workbench.action.openProcessExplorer" => {
                self.process_explorer_open = true;
                return Ok(json!(true));
            }
            "workbench.action.showAboutDialog" => {
                self.about_modal_open = true;
                return Ok(json!(true));
            }
            "workbench.action.openReportIssue" => {
                self.report_issue_open = true;
                return Ok(json!(true));
            }
            "workbench.action.showReleaseNotes" => {
                self.notify(
                    NotificationLevel::Info,
                    "Slate v0.1.0 — TextMate 31-Language Engine, Multi-Cursor & WASM Extensions",
                    None,
                    "core",
                );
                return Ok(json!(true));
            }
            "workbench.action.checkUpdates" => {
                self.notify(
                    NotificationLevel::Info,
                    "Slate v0.1.0 is up to date.",
                    None,
                    "core",
                );
                return Ok(json!(true));
            }

            // --- Layout, Appearance & Editor Groups ---
            "workbench.action.customizeLayout" => {
                self.customize_layout_open = !self.customize_layout_open;
                return Ok(json!(self.customize_layout_open));
            }
            "workbench.action.resetLayout" => {
                self.reset_layout();
                return Ok(json!(true));
            }
            "workbench.action.toggleFullScreen" => {
                self.full_screen = !self.full_screen;
                #[cfg(target_os = "linux")]
                {
                    let new_max = strata_platform::gtk_toggle_maximize();
                    self.window_maximized = new_max;
                }
                return Ok(json!(self.full_screen));
            }
            "workbench.action.toggleZenMode" => {
                self.zen_mode = !self.zen_mode;
                if self.zen_mode {
                    self.primary_sidebar_visible = false;
                    self.secondary_sidebar_visible = false;
                    self.bottom_panel_visible = false;
                    self.status_bar_visible = false;
                    self.centered_layout = true;
                } else {
                    self.primary_sidebar_visible = true;
                    self.status_bar_visible = true;
                    self.centered_layout = false;
                }
                self.sync_active_editor_context();
                return Ok(json!(self.zen_mode));
            }
            "workbench.action.toggleCenteredLayout" => {
                self.centered_layout = !self.centered_layout;
                return Ok(json!(self.centered_layout));
            }
            "workbench.action.toggleMenuBar" => {
                self.menu_bar_visible = !self.menu_bar_visible;
                return Ok(json!(self.menu_bar_visible));
            }
            "workbench.action.toggleStatusbarVisibility" => {
                self.status_bar_visible = !self.status_bar_visible;
                return Ok(json!(self.status_bar_visible));
            }
            "workbench.action.toggleSidebarVisibility" => {
                self.primary_sidebar_visible = !self.primary_sidebar_visible;
                self.sync_active_editor_context();
                return Ok(json!(self.primary_sidebar_visible));
            }
            "workbench.action.toggleSidebarPosition" => {
                self.primary_sidebar_right = !self.primary_sidebar_right;
                return Ok(json!(self.primary_sidebar_right));
            }
            "workbench.action.toggleAuxiliaryBar" => {
                self.secondary_sidebar_visible = !self.secondary_sidebar_visible;
                return Ok(json!(self.secondary_sidebar_visible));
            }
            "workbench.action.togglePanel" => {
                self.bottom_panel_visible = !self.bottom_panel_visible;
                self.sync_active_editor_context();
                return Ok(json!(self.bottom_panel_visible));
            }
            "workbench.action.setActivityBarPosition" => {
                if let Some(pos) = args.as_str() {
                    self.activity_bar_position = pos.to_string();
                }
                return Ok(json!(self.activity_bar_position));
            }
            "workbench.action.setPanelPosition" => {
                if let Some(pos) = args.as_str() {
                    self.panel_position = pos.to_string();
                }
                return Ok(json!(self.panel_position));
            }
            "workbench.action.setPanelAlignment" => {
                if let Some(align) = args.as_str() {
                    self.panel_alignment = align.to_string();
                }
                return Ok(json!(self.panel_alignment));
            }
            "workbench.action.setTabBarMode" => {
                if let Some(mode) = args.as_str() {
                    self.tab_bar_mode = mode.to_string();
                }
                return Ok(json!(self.tab_bar_mode));
            }
            "workbench.action.setEditorActionsPosition" => {
                if let Some(pos) = args.as_str() {
                    self.editor_actions_position = pos.to_string();
                }
                return Ok(json!(self.editor_actions_position));
            }
            "workbench.action.splitEditorRight" | "workbench.action.splitEditorLeft" => {
                self.split_editor(EditorSplitMode::Horizontal);
                return Ok(json!(true));
            }
            "workbench.action.splitEditorDown" | "workbench.action.splitEditorUp" => {
                self.split_editor(EditorSplitMode::Vertical);
                return Ok(json!(true));
            }
            "workbench.action.editorLayoutSingle" => {
                self.groups.truncate(1);
                self.split_mode = EditorSplitMode::Single;
                self.active_group = 0;
                self.sync_group_ratios();
                return Ok(json!(true));
            }
            "workbench.action.editorLayoutTwoColumns" => {
                self.split_editor(EditorSplitMode::Horizontal);
                return Ok(json!(true));
            }
            "workbench.action.editorLayoutThreeColumns" => {
                self.split_mode = EditorSplitMode::Horizontal;
                while self.groups.len() < 3 {
                    let tab = self.groups[0].active().cloned().unwrap_or(EditorTab {
                        id: format!("welcome-{}", self.groups.len() + 1),
                        title: "Welcome".to_string(),
                        icon_path: None,
                        content: TabContent::Welcome,
                    });
                    self.groups.push(EditorGroup {
                        tabs: vec![tab],
                        active_tab: 0,
                    });
                }
                self.sync_group_ratios();
                return Ok(json!(true));
            }
            "workbench.action.editorLayoutTwoRows"
            | "workbench.action.editorLayoutThreeRows"
            | "workbench.action.editorLayoutGrid2x2" => {
                self.split_editor(EditorSplitMode::Vertical);
                return Ok(json!(true));
            }
            "workbench.action.flipEditorLayout" => {
                self.split_mode = match self.split_mode {
                    EditorSplitMode::Horizontal => EditorSplitMode::Vertical,
                    EditorSplitMode::Vertical => EditorSplitMode::Horizontal,
                    EditorSplitMode::Single => EditorSplitMode::Single,
                };
                return Ok(json!(true));
            }
            "workbench.action.focusGroup" => {
                if let Some(idx) = args.as_u64() {
                    let target = idx as usize;
                    if target < self.groups.len() {
                        self.active_group = target;
                        self.sync_active_editor_context();
                    }
                }
                return Ok(json!(self.active_group));
            }
            "workbench.action.focusNextGroup" => {
                if !self.groups.is_empty() {
                    self.active_group = (self.active_group + 1) % self.groups.len();
                    self.sync_active_editor_context();
                }
                return Ok(json!(self.active_group));
            }
            "workbench.action.focusPrevGroup" => {
                if !self.groups.is_empty() {
                    self.active_group = if self.active_group == 0 {
                        self.groups.len() - 1
                    } else {
                        self.active_group - 1
                    };
                    self.sync_active_editor_context();
                }
                return Ok(json!(self.active_group));
            }

            // --- Tab Lifecycle ---
            "workbench.action.closeActiveEditor" => {
                let g = self.active_group;
                let t = self.groups[g].active_tab;
                self.close_tab(g, t);
                return Ok(json!(true));
            }
            "workbench.action.closeTabAt" => {
                if let (Some(g), Some(t)) = (
                    args.get("group").and_then(Value::as_u64),
                    args.get("tab").and_then(Value::as_u64),
                ) {
                    self.close_tab(g as usize, t as usize);
                }
                return Ok(json!(true));
            }
            "workbench.action.closeOtherEditors" => {
                let g = args
                    .get("group")
                    .and_then(Value::as_u64)
                    .map(|v| v as usize)
                    .unwrap_or(self.active_group);
                let keep = args
                    .get("tab")
                    .and_then(Value::as_u64)
                    .map(|v| v as usize)
                    .unwrap_or_else(|| self.groups.get(g).map(|gr| gr.active_tab).unwrap_or(0));
                if let Some(group) = self.groups.get_mut(g) {
                    if keep < group.tabs.len() {
                        let kept = group.tabs[keep].clone();
                        group.tabs = vec![kept];
                        group.active_tab = 0;
                    }
                }
                self.sync_active_editor_context();
                return Ok(json!(true));
            }
            "workbench.action.closeRightEditors" => {
                let g = args
                    .get("group")
                    .and_then(Value::as_u64)
                    .map(|v| v as usize)
                    .unwrap_or(self.active_group);
                let idx = args
                    .get("tab")
                    .and_then(Value::as_u64)
                    .map(|v| v as usize)
                    .unwrap_or_else(|| self.groups.get(g).map(|gr| gr.active_tab).unwrap_or(0));
                if let Some(group) = self.groups.get_mut(g) {
                    if idx + 1 < group.tabs.len() {
                        group.tabs.truncate(idx + 1);
                        group.active_tab = group.active_tab.min(group.tabs.len().saturating_sub(1));
                    }
                }
                self.sync_active_editor_context();
                return Ok(json!(true));
            }
            "workbench.action.closeSavedEditors" => {
                let g = self.active_group;
                if let Some(group) = self.groups.get_mut(g) {
                    group.tabs.retain(|t| t.is_dirty());
                    if group.tabs.is_empty() {
                        group.tabs.push(EditorTab {
                            id: "welcome".to_string(),
                            title: "Welcome".to_string(),
                            icon_path: None,
                            content: TabContent::Welcome,
                        });
                    }
                    group.active_tab = 0;
                }
                self.sync_active_editor_context();
                return Ok(json!(true));
            }
            "workbench.action.closeAllEditors" => {
                self.groups = vec![EditorGroup {
                    tabs: vec![EditorTab {
                        id: "welcome".to_string(),
                        title: "Welcome".to_string(),
                        icon_path: None,
                        content: TabContent::Welcome,
                    }],
                    active_tab: 0,
                }];
                self.split_mode = EditorSplitMode::Single;
                self.active_group = 0;
                self.sync_active_editor_context();
                return Ok(json!(true));
            }
            "workbench.action.nextEditor" => {
                let g = &mut self.groups[self.active_group];
                if !g.tabs.is_empty() {
                    g.active_tab = (g.active_tab + 1) % g.tabs.len();
                }
                self.sync_active_editor_context();
                return Ok(json!(true));
            }
            "workbench.action.previousEditor" => {
                let g = &mut self.groups[self.active_group];
                if !g.tabs.is_empty() {
                    g.active_tab = if g.active_tab == 0 {
                        g.tabs.len() - 1
                    } else {
                        g.active_tab - 1
                    };
                }
                self.sync_active_editor_context();
                return Ok(json!(true));
            }

            // --- Sidebar & Bottom Panel Views ---
            "workbench.view.explorer" => {
                self.activate_sidebar("explorer");
                return Ok(json!(true));
            }
            "workbench.view.search" => {
                self.activate_sidebar("search");
                return Ok(json!(true));
            }
            "workbench.action.replaceInFiles" => {
                self.activate_sidebar("search");
                return Ok(json!(true));
            }
            "workbench.view.scm" => {
                self.activate_sidebar("scm");
                return Ok(json!(true));
            }
            "workbench.view.debug" => {
                self.activate_sidebar("debug");
                return Ok(json!(true));
            }
            "workbench.view.extensions" => {
                self.activate_sidebar("extensions");
                return Ok(json!(true));
            }
            "workbench.view.remote" => {
                self.activate_sidebar("remote");
                return Ok(json!(true));
            }
            "workbench.actions.view.problems" => {
                self.bottom_panel_visible = true;
                self.active_panel_tab = BottomPanelTab::Problems;
                return Ok(json!(true));
            }
            "workbench.action.output.toggleOutput" => {
                self.bottom_panel_visible = true;
                self.active_panel_tab = BottomPanelTab::Output;
                return Ok(json!(true));
            }
            "workbench.debug.action.toggleRepl" => {
                self.bottom_panel_visible = true;
                self.active_panel_tab = BottomPanelTab::DebugConsole;
                return Ok(json!(true));
            }
            "workbench.action.ports.focus" => {
                self.bottom_panel_visible = true;
                self.active_panel_tab = BottomPanelTab::Ports;
                return Ok(json!(true));
            }
            "workbench.action.terminal.toggleTerminal" => {
                if self.bottom_panel_visible && self.active_panel_tab == BottomPanelTab::Terminal {
                    self.bottom_panel_visible = false;
                    self.terminal_focused = false;
                } else {
                    self.bottom_panel_visible = true;
                    self.active_panel_tab = BottomPanelTab::Terminal;
                    if self.terminals.is_empty() {
                        self.spawn_terminal_with_profile(None);
                    } else {
                        self.terminal_focused = true;
                        self.resize_all_terminals();
                    }
                    self.reset_caret_blink();
                }
                self.sync_active_editor_context();
                return Ok(json!(true));
            }
            "workbench.action.terminal.new" => {
                let profile_id = args.as_str();
                self.spawn_terminal_with_profile(profile_id);
                return Ok(json!(true));
            }
            "workbench.action.terminal.split" => {
                self.split_active_terminal();
                return Ok(json!(true));
            }
            "workbench.action.terminal.kill" => {
                if !self.terminals.is_empty() {
                    let t_idx = self.active_terminal.min(self.terminals.len() - 1);
                    let p_idx = self.terminals[t_idx].active_pane;
                    self.kill_terminal_pane(t_idx, p_idx);
                }
                return Ok(json!(true));
            }
            "workbench.action.terminal.clear" => {
                self.clear_active_terminal();
                return Ok(json!(true));
            }
            "workbench.action.terminal.focus" => {
                self.bottom_panel_visible = true;
                self.active_panel_tab = BottomPanelTab::Terminal;
                if self.terminals.is_empty() {
                    self.spawn_terminal_with_profile(None);
                } else {
                    self.terminal_focused = true;
                }
                self.reset_caret_blink();
                return Ok(json!(true));
            }
            "workbench.action.terminal.runActiveFile" => {
                if let Some(p) = self.active_file_path() {
                    self.bottom_panel_visible = true;
                    self.active_panel_tab = BottomPanelTab::Terminal;
                    let cmd = if p.ends_with(".py") {
                        format!("python3 {p}")
                    } else if p.ends_with(".sh") {
                        format!("sh {p}")
                    } else if p.ends_with(".rs") {
                        "cargo check".to_string()
                    } else {
                        format!("cat {p}")
                    };
                    self.run_terminal_command(&cmd);
                }
                return Ok(json!(true));
            }
            "workbench.action.terminal.runSelectedText" => {
                if let Some(h) = self.active_code_handle() {
                    if let Some(sel) = h.with_editor(|ed| ed.copy_selection()) {
                        if !sel.trim().is_empty() {
                            self.bottom_panel_visible = true;
                            self.active_panel_tab = BottomPanelTab::Terminal;
                            self.run_terminal_command(sel.trim());
                        }
                    }
                }
                return Ok(json!(true));
            }
            "workbench.action.tasks.build" | "workbench.action.tasks.runTask" => {
                self.bottom_panel_visible = true;
                self.active_panel_tab = BottomPanelTab::Terminal;
                self.run_terminal_command("cargo check");
                return Ok(json!(true));
            }
            "workbench.action.tasks.configureTaskRunner" => {
                self.open_settings_tab(true);
                return Ok(json!(true));
            }

            // --- File Operations ---
            "workbench.openFile" => {
                if let Some(path) = args.as_str() {
                    self.open_file(path)?;
                    return Ok(json!(path));
                }
                if let Some(obj) = args.as_object() {
                    if let Some(path) = obj.get("path").and_then(Value::as_str) {
                        let line = obj.get("line").and_then(Value::as_u64).unwrap_or(0) as usize;
                        let col = obj.get("col").and_then(Value::as_u64).unwrap_or(0) as usize;
                        self.open_file_at(path, line, col)?;
                        return Ok(json!(path));
                    }
                }
                return Err(
                    "workbench.openFile expects path string or {path, line, col}".to_string(),
                );
            }
            "workbench.openFileToSide" => {
                if let Some(path) = args.as_str() {
                    self.split_editor(EditorSplitMode::Horizontal);
                    self.open_file(path)?;
                }
                return Ok(json!(true));
            }
            "file.newFile" | "file.newFilePicker" => {
                self.new_untitled_file();
                return Ok(json!(true));
            }
            "file.openFile" => {
                self.refresh_quick_open_index();
                self.palette = CommandPaletteState {
                    open: true,
                    mode: PaletteMode::QuickOpen,
                    query: String::new(),
                    selected: 0,
                };
                return Ok(json!(true));
            }
            "file.openFolder"
            | "file.openWorkspace"
            | "file.addFolderToWorkspace"
            | "file.saveWorkspaceAs"
            | "file.duplicateWorkspace"
            | "file.openRecentFolder"
            | "workbench.action.closeFolder" => {
                self.notify(
                    NotificationLevel::Info,
                    format!("Workspace action: {command_id}"),
                    Some(self.workspace_fs.root_path().to_string()),
                    "core",
                );
                return Ok(json!(true));
            }
            "file.reopenClosedEditor" => {
                if let Some(path) = self.closed_tabs_history.pop() {
                    let _ = self.open_file(&path);
                }
                return Ok(json!(true));
            }
            "file.clearRecent" => {
                self.recent_files.clear();
                self.recent_folders.clear();
                self.notify(
                    NotificationLevel::Info,
                    "Cleared recently opened history",
                    None,
                    "core",
                );
                return Ok(json!(true));
            }
            "file.save" | "file.saveAs" => {
                self.save_active_file()?;
                return Ok(json!(true));
            }
            "file.saveAll" => {
                for g_idx in 0..self.groups.len() {
                    for t_idx in 0..self.groups[g_idx].tabs.len() {
                        if let TabContent::Code {
                            rel_path,
                            handle,
                            saved_revision,
                            ..
                        } = &mut self.groups[g_idx].tabs[t_idx].content
                        {
                            let rev = handle.with_editor(|ed| ed.edit_revision());
                            if rev != *saved_revision {
                                let text = handle.text();
                                let _ = self.workspace_fs.write_file(rel_path, &text);
                                *saved_revision = rev;
                            }
                        }
                    }
                }
                self.notify(
                    NotificationLevel::Info,
                    "Saved all modified files",
                    None,
                    "core",
                );
                return Ok(json!(true));
            }
            "file.toggleAutoSave" => {
                self.auto_save = !self.auto_save;
                let mode = if self.auto_save { "afterDelay" } else { "off" };
                self.settings
                    .set(SettingScope::User, "files.autoSave", json!(mode));
                return Ok(json!(self.auto_save));
            }
            "file.revert" => {
                if let Some(path) = self.active_file_path() {
                    if let Ok(disk_text) = self.workspace_fs.read_file(&path) {
                        if let Some(h) = self.active_code_handle() {
                            h.with_editor_mut(|ed| ed.set_text(&disk_text.replace("\r\n", "\n")));
                        }
                        self.notify(
                            NotificationLevel::Info,
                            format!("Reverted {path} from disk"),
                            None,
                            "core",
                        );
                    }
                }
                return Ok(json!(true));
            }
            "file.copyPath" => {
                let rel = args
                    .as_str()
                    .map(str::to_string)
                    .or_else(|| self.active_file_path());
                if let Some(rel_p) = rel {
                    let full = format!("{}/{rel_p}", self.workspace_fs.root_path());
                    self.clipboard_write(&full);
                    self.notify(
                        NotificationLevel::Info,
                        format!("Copied path: {full}"),
                        None,
                        "core",
                    );
                }
                return Ok(json!(true));
            }
            "file.copyRelativePath" => {
                let rel = args
                    .as_str()
                    .map(str::to_string)
                    .or_else(|| self.active_file_path());
                if let Some(rel_p) = rel {
                    self.clipboard_write(&rel_p);
                    self.notify(
                        NotificationLevel::Info,
                        format!("Copied relative path: {rel_p}"),
                        None,
                        "core",
                    );
                }
                return Ok(json!(true));
            }

            // --- Edit & Coding Operations ---
            "editor.action.undo" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.undo();
                    });
                }
                return Ok(json!(true));
            }
            "editor.action.redo" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.redo();
                    });
                }
                return Ok(json!(true));
            }
            "editor.action.cut" => {
                if let Some(h) = self.active_code_handle() {
                    if let Some(txt) = h.with_editor_mut(|ed| ed.cut_selection()) {
                        if !txt.is_empty() {
                            self.clipboard_write(&txt);
                        }
                    }
                }
                return Ok(json!(true));
            }
            "editor.action.copy" => {
                if let Some(h) = self.active_code_handle() {
                    if let Some(txt) = h.with_editor(|ed| ed.copy_selection()) {
                        if !txt.is_empty() {
                            self.clipboard_write(&txt);
                        }
                    }
                }
                return Ok(json!(true));
            }
            "editor.action.paste" => {
                let clip = self.clipboard_read();
                if !clip.is_empty() {
                    if let Some(h) = self.active_code_handle() {
                        h.with_editor_mut(|ed| ed.paste_text(&clip));
                    }
                }
                return Ok(json!(true));
            }
            "editor.action.find" => {
                if let Some(h) = self.active_code_handle() {
                    h.open_find();
                }
                return Ok(json!(true));
            }
            "editor.action.replace" => {
                if let Some(h) = self.active_code_handle() {
                    h.open_replace();
                }
                return Ok(json!(true));
            }
            "editor.action.commentLine" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.toggle_line_comment());
                }
                return Ok(json!(true));
            }
            "editor.action.blockComment" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.toggle_block_comment());
                }
                return Ok(json!(true));
            }
            "editor.emmet.action.expandAbbreviation" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.expand_emmet_abbreviation();
                    });
                }
                return Ok(json!(true));
            }
            "editor.action.trimTrailingWhitespace" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.trim_trailing_whitespace();
                    });
                }
                return Ok(json!(true));
            }
            "editor.action.convertIndentToSpaces" => {
                self.settings
                    .set(SettingScope::User, "editor.insertSpaces", json!(true));
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.convert_indentation(true);
                    });
                }
                self.sync_all_editors_preferences();
                return Ok(json!(true));
            }
            "editor.action.convertIndentToTabs" => {
                self.settings
                    .set(SettingScope::User, "editor.insertSpaces", json!(false));
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.convert_indentation(false);
                    });
                }
                self.sync_all_editors_preferences();
                return Ok(json!(true));
            }

            // --- Selection & Multi-Cursor Operations ---
            "editor.action.selectAll" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.select_all());
                }
                return Ok(json!(true));
            }
            "editor.action.smartSelect.expand" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.expand_selection());
                }
                return Ok(json!(true));
            }
            "editor.action.smartSelect.shrink" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.shrink_selection());
                }
                return Ok(json!(true));
            }
            "editor.action.copyLinesUpAction" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.copy_line_up());
                }
                return Ok(json!(true));
            }
            "editor.action.copyLinesDownAction" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.copy_line_down());
                }
                return Ok(json!(true));
            }
            "editor.action.moveLinesUpAction" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.move_line_up());
                }
                return Ok(json!(true));
            }
            "editor.action.moveLinesDownAction" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.move_line_down());
                }
                return Ok(json!(true));
            }
            "editor.action.duplicateSelection" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.duplicate_selection());
                }
                return Ok(json!(true));
            }
            "editor.action.deleteLines" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.delete_line());
                }
                return Ok(json!(true));
            }
            "editor.action.insertLineAfter" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.insert_line_below());
                }
                return Ok(json!(true));
            }
            "editor.action.insertLineBefore" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.insert_line_above());
                }
                return Ok(json!(true));
            }
            "editor.action.insertCursorAbove" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.add_cursor_above());
                }
                return Ok(json!(true));
            }
            "editor.action.insertCursorBelow" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.add_cursor_below());
                }
                return Ok(json!(true));
            }
            "editor.action.insertCursorAtEndOfEachLineSelected" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| ed.add_cursors_to_line_ends());
                }
                return Ok(json!(true));
            }
            "editor.action.addSelectionToNextFindMatch" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.add_next_occurrence();
                    });
                }
                return Ok(json!(true));
            }
            "editor.action.addSelectionToPreviousFindMatch" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.add_previous_occurrence();
                    });
                }
                return Ok(json!(true));
            }
            "editor.action.selectHighlights" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.select_all_occurrences();
                    });
                }
                return Ok(json!(true));
            }
            "editor.action.toggleMultiCursorModifier" => {
                self.multi_cursor_ctrl_click = !self.multi_cursor_ctrl_click;
                self.settings.set(
                    SettingScope::User,
                    "editor.multiCursorModifier",
                    json!(if self.multi_cursor_ctrl_click {
                        "ctrlCmd"
                    } else {
                        "alt"
                    }),
                );
                self.sync_all_editors_preferences();
                return Ok(json!(self.multi_cursor_ctrl_click));
            }
            "editor.action.toggleColumnSelection" => {
                self.column_selection_mode = !self.column_selection_mode;
                self.sync_all_editors_preferences();
                return Ok(json!(self.column_selection_mode));
            }
            "editor.action.jumpToBracket" => {
                if let Some(h) = self.active_code_handle() {
                    h.with_editor_mut(|ed| {
                        ed.goto_matching_bracket();
                    });
                }
                return Ok(json!(true));
            }

            // --- Editor View Toggles ---
            "editor.action.toggleMinimap" => {
                let cur = self.settings.get_bool("editor.minimap.enabled", None, true);
                self.settings
                    .set(SettingScope::User, "editor.minimap.enabled", json!(!cur));
                return Ok(json!(!cur));
            }
            "editor.action.toggleBreadcrumbs" => {
                let cur = self.settings.get_bool("breadcrumbs.enabled", None, true);
                self.settings
                    .set(SettingScope::User, "breadcrumbs.enabled", json!(!cur));
                return Ok(json!(!cur));
            }
            "editor.action.toggleStickyScroll" => {
                let cur = self
                    .settings
                    .get_bool("editor.stickyScroll.enabled", None, true);
                self.settings.set(
                    SettingScope::User,
                    "editor.stickyScroll.enabled",
                    json!(!cur),
                );
                return Ok(json!(!cur));
            }
            "editor.action.toggleWordWrap" => {
                let cur = self.settings.get_string("editor.wordWrap", None, "off");
                let next = if cur == "on" { "off" } else { "on" };
                self.settings
                    .set(SettingScope::User, "editor.wordWrap", json!(next));
                return Ok(json!(next));
            }
            "editor.action.setRenderWhitespace" => {
                if let Some(mode) = args.as_str() {
                    self.settings
                        .set(SettingScope::User, "editor.renderWhitespace", json!(mode));
                    self.sync_all_editors_preferences();
                }
                return Ok(json!(true));
            }
            "editor.action.toggleRenderControlCharacters" => {
                let cur = self
                    .settings
                    .get_bool("editor.renderControlCharacters", None, false);
                self.settings.set(
                    SettingScope::User,
                    "editor.renderControlCharacters",
                    json!(!cur),
                );
                self.sync_all_editors_preferences();
                return Ok(json!(!cur));
            }

            // --- Navigation & Go ---
            "workbench.nav.back" => {
                if self.nav_index > 0 {
                    self.nav_index -= 1;
                    if let Some(p) = self.nav_history.get(self.nav_index).cloned() {
                        let _ = self.open_file(&p);
                    }
                }
                return Ok(json!(true));
            }
            "workbench.nav.forward" => {
                if self.nav_index + 1 < self.nav_history.len() {
                    self.nav_index += 1;
                    if let Some(p) = self.nav_history.get(self.nav_index).cloned() {
                        let _ = self.open_file(&p);
                    }
                }
                return Ok(json!(true));
            }
            "workbench.action.navigateToLastEditLocation" => {
                if let Some((path, line, col)) = self.last_edit_location.clone() {
                    let _ = self.open_file_at(&path, line, col);
                }
                return Ok(json!(true));
            }
            "editor.action.marker.next" | "editor.action.marker.prev" => {
                if let Some(prob) = self.problems.first().cloned() {
                    let _ = self.open_file_at(&prob.file_path, prob.line, prob.col);
                } else {
                    self.bottom_panel_visible = true;
                    self.active_panel_tab = BottomPanelTab::Problems;
                }
                return Ok(json!(true));
            }
            "editor.action.dirtydiff.next" | "editor.action.dirtydiff.previous" => {
                self.activate_sidebar("scm");
                return Ok(json!(true));
            }
            "editor.action.goToImplementation" | "editor.action.goToReferences" => {
                self.activate_sidebar("search");
                return Ok(json!(true));
            }
            "workbench.action.debug.run" => {
                self.bottom_panel_visible = true;
                self.active_panel_tab = BottomPanelTab::DebugConsole;
                self.debug_console_lines
                    .push("[Run] Running workspace target without debugger...".to_string());
                return Ok(json!(true));
            }
            "workbench.action.debug.restart" => {
                self.debug_console_lines
                    .push("[Debug] Restarted debug session.".to_string());
                return Ok(json!(true));
            }
            "editor.debug.action.conditionalBreakpoint" | "editor.debug.action.addLogPoint" => {
                self.activate_sidebar("debug");
                self.notify(
                    NotificationLevel::Info,
                    "Toggled breakpoint at active line",
                    None,
                    "debug",
                );
                return Ok(json!(true));
            }
            "workbench.debug.viewlet.action.enableAllBreakpoints"
            | "workbench.debug.viewlet.action.disableAllBreakpoints"
            | "workbench.debug.viewlet.action.removeAllBreakpoints" => {
                self.notify(
                    NotificationLevel::Info,
                    format!("Debug action executed: {command_id}"),
                    None,
                    "debug",
                );
                return Ok(json!(true));
            }
            _ => {}
        }

        // 3. Delegate to CommandService (registered by plugins / dynamic WASM modules).
        let res = self.commands.execute(command_id, args, &self.context_keys);
        self.refresh_plugin_feeds();
        res
    }

    pub fn activate_sidebar(&mut self, container_id: &str) {
        if self.active_activity_id == container_id && self.primary_sidebar_visible {
            return;
        }
        self.active_activity_id = container_id.to_string();
        self.primary_sidebar_visible = true;
        self.sync_active_editor_context();
    }

    pub fn toggle_activity_container(&mut self, container_id: &str) {
        if self.active_activity_id == container_id {
            self.primary_sidebar_visible = !self.primary_sidebar_visible;
        } else {
            self.active_activity_id = container_id.to_string();
            self.primary_sidebar_visible = true;
        }
        self.sync_active_editor_context();
    }

    /// Dispatches a global keystroke through `KeybindingService`; returns `true` if handled.
    pub fn handle_global_keystroke(&mut self, stroke: KeyStroke) -> bool {
        if stroke.key == "escape" {
            if self.palette.open {
                self.palette.open = false;
                return true;
            }
            if self.floating_modal.is_some() {
                self.floating_modal = None;
                return true;
            }
            if self.about_modal_open
                || self.process_explorer_open
                || self.report_issue_open
                || self.settings_sync_open
            {
                self.about_modal_open = false;
                self.process_explorer_open = false;
                self.report_issue_open = false;
                self.settings_sync_open = false;
                return true;
            }
            if self.open_menu.is_some()
                || self.gear_menu_open
                || self.context_menu.is_some()
                || self.customize_layout_open
                || self.command_center_open
            {
                self.dismiss_menus();
                return true;
            }
            if self.notifications_open {
                self.notifications_open = false;
                return true;
            }
        }

        // Record Keys mode inside the Floating Keyboard Shortcuts modal!
        if let Some(FloatingModalKind::Keybindings {
            record_keys: true,
            ref mut search,
            ref mut draft_chord,
            ref editing_command,
            ..
        }) = self.floating_modal
        {
            let formatted = stroke.format_display();
            if editing_command.is_some() {
                *draft_chord = formatted;
            } else {
                *search = format!("\"{formatted}\"");
            }
            return true;
        }

        // Do not intercept editor-scoped shortcuts when a modal/palette/inline-find input is active.
        let modal_open = self.palette.open
            || self.floating_modal.is_some()
            || self.about_modal_open
            || self.process_explorer_open
            || self.report_issue_open;
        if modal_open {
            self.context_keys.set_bool("editorTextFocus", false);
        } else {
            self.sync_active_editor_context();
        }

        match self.keybindings.dispatch(stroke, &self.context_keys) {
            KeyDispatchOutcome::Matched { command, args } => {
                self.status_message = None;
                let _ = self.execute_command(&command, args);
                true
            }
            KeyDispatchOutcome::PendingChord { prefix } => {
                self.status_message = Some(format!(
                    "({prefix}) was pressed. Waiting for second key of chord..."
                ));
                true
            }
            KeyDispatchOutcome::NoMatch => {
                if self
                    .status_message
                    .as_deref()
                    .is_some_and(|s| s.contains("Waiting for second key"))
                {
                    self.status_message = None;
                }
                false
            }
        }
    }

    /// Polls all registered plugins for background updates (LSP diagnostics, PTY output, Git status).
    pub fn poll_plugins(&mut self) -> bool {
        let mut dirty = false;
        let plugins: Vec<Arc<dyn StudioPlugin>> = self.plugins.values().cloned().collect();
        for p in plugins {
            if p.poll_background() {
                dirty = true;
            }
        }
        if dirty {
            self.refresh_plugin_feeds();
        }
        dirty
    }

    /// Counts `(errors, warnings)` across all active workspace problems.
    pub fn problem_counts(&self) -> (usize, usize) {
        let mut errors = 0;
        let mut warnings = 0;
        for p in &self.problems {
            match p.severity {
                ProblemSeverity::Error => errors += 1,
                ProblemSeverity::Warning => warnings += 1,
                _ => {}
            }
        }
        (errors, warnings)
    }

    /// Looks up rendered view tree for `view_id` from plugins or declarative overrides.
    pub fn render_plugin_view(&self, view_id: &str) -> Option<PluginViewNode> {
        if let Some(node) = self.plugin_views_override.get(view_id) {
            return Some(node.clone());
        }
        for plugin in self.plugins.values() {
            if let Some(node) = plugin.render_view(view_id) {
                return Some(node);
            }
        }
        None
    }

    /// Collects badge string for an Activity Bar container ID (e.g. Git changed file count).
    pub fn container_badge(&self, container_id: &str) -> Option<String> {
        for plugin in self.plugins.values() {
            let m = plugin.manifest();
            if m.contributes
                .activity_containers
                .iter()
                .any(|c| c.id == container_id)
            {
                if let Some(badge) = plugin.activity_badge() {
                    return Some(badge);
                }
            }
        }
        None
    }
}

/// Reactive shared handle to [`WorkbenchState`] driving fine-grained Strata UI repaints.
#[derive(Clone)]
pub struct WorkbenchHandle {
    inner: Rc<RefCell<WorkbenchState>>,
    revision: Signal<u64>,
}

impl WorkbenchHandle {
    pub fn new(state: WorkbenchState) -> Self {
        Self {
            inner: Rc::new(RefCell::new(state)),
            revision: Signal::new(0),
        }
    }

    pub fn version(&self) -> u64 {
        self.revision.get()
    }

    pub fn notify(&self) {
        let next = self.revision.get().wrapping_add(1);
        self.revision.set(next);
    }

    pub fn with<R>(&self, f: impl FnOnce(&WorkbenchState) -> R) -> R {
        let _ = self.revision.get();
        let guard = self.inner.borrow();
        f(&guard)
    }

    pub fn with_mut<R>(&self, f: impl FnOnce(&mut WorkbenchState) -> R) -> R {
        let result = {
            let mut guard = self.inner.borrow_mut();
            f(&mut guard)
        };
        self.notify();
        result
    }

    /// Executes a workbench command and triggers a reactive repaint.
    pub fn exec(&self, command_id: &str, args: Value) {
        self.with_mut(|wb| {
            let _ = wb.execute_command(command_id, args);
        });
    }
}

fn decode_file_uri_path(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(b) = u8::from_str_radix(hex, 16) {
                    out.push(b as char);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}
