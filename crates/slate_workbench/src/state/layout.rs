//! Drag-and-drop tab docking, resize sashes, layout resets, theme/language application, and geometry.

use serde_json::json;
use strata_editor::{CodeEditorHandle, LanguageId};

use crate::settings::SettingScope;

use super::{
    BottomPanelTab, EditorGroup, EditorSplitMode, LayoutDragItem, ResizeSash, TabContent,
    WorkbenchState,
};

impl WorkbenchState {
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
}
