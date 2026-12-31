//! Sidebar activation, global keystroke dispatch, plugin polling, and view queries.

use std::sync::Arc;

use slate_plugin_api::{PluginViewNode, ProblemSeverity, StudioPlugin};

use crate::keybindings::{KeyDispatchOutcome, KeyStroke};

use super::{FloatingModalKind, WorkbenchState};

impl WorkbenchState {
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
