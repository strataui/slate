//! Central Reactive Workbench State (`WorkbenchState` & `WorkbenchHandle`).
//!
//! Coordinates all core services, multi-group split editor tabs, collapsible sidebars,
//! bottom panel tabs, command palette / menus / notifications overlays, and dynamic plugin
//! contributions — using exclusively the raw `strata-editor` microkernel.

mod commands;
mod commands_editor;
mod editors;
mod init;
mod interaction;
mod layout;
mod services;
mod terminals;
mod types;

pub use types::*;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use serde_json::Value;
use strata_dom::Signal;
use strata_editor::LanguageRegistry;
use slate_icons::FileIconTheme;
use slate_plugin_api::{
    ContributedActivityContainer, ContributedView, NotificationToast, PluginViewNode,
    ProblemEntry, StatusBarItem, StudioPlugin,
};

use crate::commands::CommandService;
use crate::context_keys::ContextKeyService;
use crate::keybindings::KeybindingService;
use crate::settings::SettingsService;
use crate::themes::ThemeService;
use crate::workspace_fs::WorkspaceFs;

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
    pub(super) next_notification_id: u64,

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
    pub(super) last_terminal_revs: Vec<u64>,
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
