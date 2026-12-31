//! Integrated terminal sizing, polling, spawning, splitting, killing, and caret blink timing.

use std::sync::Arc;
use std::time::Instant;

use crate::terminal::{PtyTerminal, TerminalProfile};

use super::{BottomPanelTab, TerminalPaneState, TerminalTabState, WorkbenchState};

impl WorkbenchState {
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
}
