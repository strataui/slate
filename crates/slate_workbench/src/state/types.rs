//! Shared workbench state data types, tab models, and overlay descriptors.

use std::sync::Arc;

use serde_json::Value;
use strata_editor::CodeEditorHandle;

use crate::terminal::{PtyTerminal, TerminalProfile};

use super::WorkbenchState;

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
