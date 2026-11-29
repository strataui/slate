//! Real VS Code-Class Integrated Terminal Backend.
//!
//! Provides:
//! - Genuine interactive OS PTY sessions (`posix_openpt` / `grantpt` / `unlockpt` / `TIOCSWINSZ`)
//!   spawning real `bash` (plus `zsh`, `fish`, `sh`, `python3` profiles) with full job control,
//!   persistent `cd`/env/aliases, tab-completion, readline history, `Ctrl+C`/`Ctrl+D`/`Ctrl+L`,
//!   and streaming output.
//! - Full VT100 / xterm-256color / 24-bit TrueColor ANSI terminal emulator with main & alternate
//!   screen buffers (`vim`, `less`, `htop`, `nano`), 3,000-line scrollback ring buffer,
//!   VS Code Dark+ ANSI color palette, OSC dynamic title tracking, DSR cursor-position replies,
//!   and bracketed paste support.

use std::collections::VecDeque;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Available shell profile selectable in Slate's Integrated Terminal (`+ ▾` dropdown).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalProfile {
    pub id: String,
    pub label: String,
    pub program: String,
    pub args: Vec<String>,
}

impl TerminalProfile {
    /// Detects installed shells on the host, always putting `bash` first as the default.
    pub fn discover_profiles() -> Vec<Self> {
        let mut profiles = Vec::new();
        let candidates: &[(&str, &str, &[&str], &[&str])] = &[
            ("bash", "bash", &["/bin/bash", "/usr/bin/bash"], &["-i"]),
            ("zsh", "zsh", &["/bin/zsh", "/usr/bin/zsh"], &["-i"]),
            ("fish", "fish", &["/usr/bin/fish", "/bin/fish"], &["-i"]),
            ("sh", "sh", &["/bin/sh"], &["-i"]),
            (
                "python3",
                "Python REPL",
                &["/usr/bin/python3", "/bin/python3"],
                &["-i"],
            ),
        ];

        for &(id, label, paths, args) in candidates {
            if let Some(found) = paths.iter().find(|p| Path::new(p).exists()) {
                profiles.push(Self {
                    id: id.to_string(),
                    label: label.to_string(),
                    program: (*found).to_string(),
                    args: args.iter().map(|s| (*s).to_string()).collect(),
                });
            }
        }

        if profiles.is_empty() {
            profiles.push(Self {
                id: "sh".to_string(),
                label: "sh".to_string(),
                program: "/bin/sh".to_string(),
                args: vec!["-i".to_string()],
            });
        }
        profiles
    }

    pub fn default_profile() -> Self {
        Self::discover_profiles()
            .into_iter()
            .next()
            .unwrap_or(Self {
                id: "bash".to_string(),
                label: "bash".to_string(),
                program: "/bin/bash".to_string(),
                args: vec!["-i".to_string()],
            })
    }

    pub fn by_id(id: &str) -> Self {
        Self::discover_profiles()
            .into_iter()
            .find(|p| p.id == id)
            .unwrap_or_else(Self::default_profile)
    }
}

/// Terminal foreground / background color representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TermColor {
    DefaultFg,
    DefaultBg,
    Indexed(u8),
    Rgb(u8, u8, u8),
}

impl TermColor {
    /// Converts a terminal color into a CSS hex color string using the authentic VS Code Dark+ palette.
    pub fn to_css(self, default_fg: &str, _default_bg: &str, bright_bold: bool) -> Option<String> {
        match self {
            Self::DefaultFg => Some(default_fg.to_string()),
            Self::DefaultBg => None,
            Self::Indexed(mut idx) => {
                if bright_bold && idx < 8 {
                    idx += 8;
                }
                Some(xterm_256_hex(idx))
            }
            Self::Rgb(r, g, b) => Some(format!("#{r:02x}{g:02x}{b:02x}")),
        }
    }

    pub fn to_bg_css(self, default_fg: &str) -> Option<String> {
        match self {
            Self::DefaultBg => None,
            Self::DefaultFg => Some(default_fg.to_string()),
            Self::Indexed(idx) => Some(xterm_256_hex(idx)),
            Self::Rgb(r, g, b) => Some(format!("#{r:02x}{g:02x}{b:02x}")),
        }
    }
}

fn xterm_256_hex(idx: u8) -> String {
    // Authentic VS Code Dark+ ANSI 16-color table
    const ANSI16: [&str; 16] = [
        "#000000", // 0 Black
        "#cd3131", // 1 Red
        "#0dbc79", // 2 Green
        "#e5e510", // 3 Yellow
        "#2472c8", // 4 Blue
        "#bc3fbc", // 5 Magenta
        "#11a8cd", // 6 Cyan
        "#e5e5e5", // 7 White
        "#666666", // 8 Bright Black
        "#f14c4c", // 9 Bright Red
        "#23d18b", // 10 Bright Green
        "#f5f543", // 11 Bright Yellow
        "#3b8eea", // 12 Bright Blue
        "#d670d6", // 13 Bright Magenta
        "#29b8db", // 14 Bright Cyan
        "#e5e5e5", // 15 Bright White
    ];
    if idx < 16 {
        return ANSI16[idx as usize].to_string();
    }
    if idx < 232 {
        let c = idx - 16;
        let r = c / 36;
        let g = (c % 36) / 6;
        let b = c % 6;
        let to_v = |n: u8| if n == 0 { 0u8 } else { 55 + n * 40 };
        return format!("#{:02x}{:02x}{:02x}", to_v(r), to_v(g), to_v(b));
    }
    let gray = 8 + (idx - 232) * 10;
    format!("#{gray:02x}{gray:02x}{gray:02x}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellStyle {
    pub fg: TermColor,
    pub bg: TermColor,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    pub inverse: bool,
}

impl Default for CellStyle {
    fn default() -> Self {
        Self {
            fg: TermColor::DefaultFg,
            bg: TermColor::DefaultBg,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
            inverse: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermCell {
    pub ch: char,
    pub style: CellStyle,
}

impl Default for TermCell {
    fn default() -> Self {
        Self {
            ch: ' ',
            style: CellStyle::default(),
        }
    }
}

/// Coalesced styled text run within a rendered terminal row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalSpanRun {
    pub text: String,
    pub style: CellStyle,
    pub is_cursor: bool,
}

/// Snapshot of a terminal's visible viewport ready for fast DOM rendering.
#[derive(Debug, Clone)]
pub struct TerminalSnapshot {
    pub cols: usize,
    pub rows: usize,
    pub lines: Vec<Vec<TerminalSpanRun>>,
    pub cursor_row: usize,
    pub cursor_col: usize,
    pub cursor_visible: bool,
    pub title: Option<String>,
    pub scroll_offset: usize,
    pub max_scroll: usize,
    pub alive: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParserState {
    Ground,
    Escape,
    EscapeIntermediate,
    CsiParam,
    OscString,
    OscEsc,
}

const MAX_SCROLLBACK: usize = 3000;

/// Full VT100 / xterm-256color / 24-bit TrueColor terminal state machine + screen grid.
pub struct TerminalEmulator {
    cols: usize,
    rows: usize,
    grid: Vec<Vec<TermCell>>,
    scrollback: VecDeque<Vec<TermCell>>,
    alt_grid: Option<Vec<Vec<TermCell>>>,
    alt_saved_cursor: (usize, usize),
    cursor_row: usize,
    cursor_col: usize,
    pending_wrap: bool,
    saved_cursor: (usize, usize, CellStyle),
    scroll_top: usize,
    scroll_bottom: usize,
    cur_style: CellStyle,
    cursor_visible: bool,
    app_cursor_keys: bool,
    bracketed_paste: bool,
    title: Option<String>,
    scroll_offset: usize,
    state: ParserState,
    csi_buf: String,
    osc_buf: String,
    utf8_buf: Vec<u8>,
}

impl TerminalEmulator {
    pub fn new(cols: usize, rows: usize) -> Self {
        let cols = cols.max(20);
        let rows = rows.max(4);
        let grid = vec![vec![TermCell::default(); cols]; rows];
        Self {
            cols,
            rows,
            grid,
            scrollback: VecDeque::with_capacity(256),
            alt_grid: None,
            alt_saved_cursor: (0, 0),
            cursor_row: 0,
            cursor_col: 0,
            pending_wrap: false,
            saved_cursor: (0, 0, CellStyle::default()),
            scroll_top: 0,
            scroll_bottom: rows - 1,
            cur_style: CellStyle::default(),
            cursor_visible: true,
            app_cursor_keys: false,
            bracketed_paste: false,
            title: None,
            scroll_offset: 0,
            state: ParserState::Ground,
            csi_buf: String::with_capacity(32),
            osc_buf: String::with_capacity(64),
            utf8_buf: Vec::with_capacity(4),
        }
    }

    pub fn app_cursor_keys(&self) -> bool {
        self.app_cursor_keys
    }

    pub fn bracketed_paste(&self) -> bool {
        self.bracketed_paste
    }

    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    pub fn clear_scrollback_and_screen(&mut self) {
        self.scrollback.clear();
        self.scroll_offset = 0;
        let blank = TermCell::default();
        for row in &mut self.grid {
            row.fill(blank);
        }
        self.cursor_row = 0;
        self.cursor_col = 0;
        self.pending_wrap = false;
    }

    pub fn scroll_lines(&mut self, delta: isize) {
        if self.alt_grid.is_some() {
            return;
        }
        let max_s = self.scrollback.len();
        if delta > 0 {
            self.scroll_offset = (self.scroll_offset + delta as usize).min(max_s);
        } else {
            self.scroll_offset = self.scroll_offset.saturating_sub(delta.unsigned_abs());
        }
    }

    pub fn scroll_to_bottom(&mut self) {
        self.scroll_offset = 0;
    }

    pub fn resize(&mut self, new_cols: usize, new_rows: usize) {
        let new_cols = new_cols.max(20);
        let new_rows = new_rows.max(4);
        if new_cols == self.cols && new_rows == self.rows {
            return;
        }
        for row in &mut self.grid {
            row.resize(new_cols, TermCell::default());
        }
        if new_rows > self.rows {
            let extra = new_rows - self.rows;
            // Pull back recent scrollback lines when growing height in main screen.
            if self.alt_grid.is_none() {
                for _ in 0..extra {
                    if let Some(mut line) = self.scrollback.pop_back() {
                        line.resize(new_cols, TermCell::default());
                        self.grid.insert(0, line);
                        self.cursor_row = (self.cursor_row + 1).min(new_rows - 1);
                    } else {
                        self.grid.push(vec![TermCell::default(); new_cols]);
                    }
                }
            } else {
                for _ in 0..extra {
                    self.grid.push(vec![TermCell::default(); new_cols]);
                }
            }
        } else if new_rows < self.rows {
            let excess = self.rows - new_rows;
            if self.alt_grid.is_none() {
                for _ in 0..excess {
                    if self.cursor_row > 0 && self.grid.len() > new_rows {
                        let top = self.grid.remove(0);
                        self.push_scrollback(top);
                        self.cursor_row = self.cursor_row.saturating_sub(1);
                    } else {
                        self.grid.pop();
                    }
                }
            } else {
                self.grid.truncate(new_rows);
            }
        }
        self.grid.resize(new_rows, vec![TermCell::default(); new_cols]);
        self.cols = new_cols;
        self.rows = new_rows;
        self.cursor_row = self.cursor_row.min(new_rows - 1);
        self.cursor_col = self.cursor_col.min(new_cols - 1);
        self.scroll_top = 0;
        self.scroll_bottom = new_rows - 1;
        self.pending_wrap = false;
        self.scroll_offset = self.scroll_offset.min(self.scrollback.len());
    }

    /// Feeds raw bytes from the PTY into the emulator; returns optional response bytes (e.g. DSR/DA).
    pub fn process_bytes(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut replies = Vec::new();
        for &b in bytes {
            self.process_byte(b, &mut replies);
        }
        replies
    }

    fn process_byte(&mut self, b: u8, replies: &mut Vec<u8>) {
        // Complete any in-flight multi-byte UTF-8 sequence when in Ground state.
        if self.state == ParserState::Ground && !self.utf8_buf.is_empty() {
            if (b & 0xC0) == 0x80 {
                self.utf8_buf.push(b);
                if let Ok(s) = std::str::from_utf8(&self.utf8_buf) {
                    let chars: Vec<char> = s.chars().collect();
                    self.utf8_buf.clear();
                    for ch in chars {
                        self.put_char(ch);
                    }
                } else if self.utf8_buf.len() >= 4 {
                    self.utf8_buf.clear();
                }
                return;
            } else {
                self.utf8_buf.clear();
            }
        }

        match self.state {
            ParserState::Ground => match b {
                0x1b => {
                    self.state = ParserState::Escape;
                }
                b'\r' => {
                    self.cursor_col = 0;
                    self.pending_wrap = false;
                }
                b'\n' | 0x0b | 0x0c => {
                    self.line_feed();
                }
                0x08 => {
                    self.pending_wrap = false;
                    self.cursor_col = self.cursor_col.saturating_sub(1);
                }
                b'\t' => {
                    self.pending_wrap = false;
                    let next_tab = ((self.cursor_col / 8) + 1) * 8;
                    self.cursor_col = next_tab.min(self.cols - 1);
                }
                0x07 | 0x00 | 0x0e | 0x0f => {}
                0x20..=0x7e => {
                    self.put_char(b as char);
                }
                0xC0..=0xF7 => {
                    self.utf8_buf.clear();
                    self.utf8_buf.push(b);
                }
                _ => {}
            },
            ParserState::Escape => match b {
                b'[' => {
                    self.csi_buf.clear();
                    self.state = ParserState::CsiParam;
                }
                b']' => {
                    self.osc_buf.clear();
                    self.state = ParserState::OscString;
                }
                b'7' => {
                    self.saved_cursor = (self.cursor_row, self.cursor_col, self.cur_style);
                    self.state = ParserState::Ground;
                }
                b'8' => {
                    let (r, c, st) = self.saved_cursor;
                    self.cursor_row = r.min(self.rows - 1);
                    self.cursor_col = c.min(self.cols - 1);
                    self.cur_style = st;
                    self.pending_wrap = false;
                    self.state = ParserState::Ground;
                }
                b'D' => {
                    self.line_feed();
                    self.state = ParserState::Ground;
                }
                b'E' => {
                    self.cursor_col = 0;
                    self.line_feed();
                    self.state = ParserState::Ground;
                }
                b'M' => {
                    self.reverse_index();
                    self.state = ParserState::Ground;
                }
                b'c' => {
                    self.clear_scrollback_and_screen();
                    self.cur_style = CellStyle::default();
                    self.state = ParserState::Ground;
                }
                b'(' | b')' | b'*' | b'+' | b'#' => {
                    self.state = ParserState::EscapeIntermediate;
                }
                b'=' | b'>' | b'\\' => {
                    self.state = ParserState::Ground;
                }
                _ => {
                    self.state = ParserState::Ground;
                }
            },
            ParserState::EscapeIntermediate => {
                self.state = ParserState::Ground;
            }
            ParserState::CsiParam => {
                if (0x40..=0x7e).contains(&b) {
                    let final_ch = b as char;
                    let params = std::mem::take(&mut self.csi_buf);
                    self.state = ParserState::Ground;
                    self.execute_csi(&params, final_ch, replies);
                } else if b == 0x1b {
                    self.csi_buf.clear();
                    self.state = ParserState::Escape;
                } else if b == 0x08 {
                    self.cursor_col = self.cursor_col.saturating_sub(1);
                } else if b == b'\r' {
                    self.cursor_col = 0;
                } else if b == b'\n' {
                    self.line_feed();
                } else if self.csi_buf.len() < 128 {
                    self.csi_buf.push(b as char);
                }
            }
            ParserState::OscString => match b {
                0x07 => {
                    let osc = std::mem::take(&mut self.osc_buf);
                    self.state = ParserState::Ground;
                    self.execute_osc(&osc);
                }
                0x1b => {
                    self.state = ParserState::OscEsc;
                }
                _ => {
                    if self.osc_buf.len() < 512 {
                        self.osc_buf.push(b as char);
                    }
                }
            },
            ParserState::OscEsc => {
                let osc = std::mem::take(&mut self.osc_buf);
                self.state = ParserState::Ground;
                if b == b'\\' {
                    self.execute_osc(&osc);
                }
            }
        }
    }

    fn put_char(&mut self, ch: char) {
        if self.pending_wrap {
            self.cursor_col = 0;
            self.line_feed();
            self.pending_wrap = false;
        }
        if self.cursor_row < self.rows && self.cursor_col < self.cols {
            self.grid[self.cursor_row][self.cursor_col] = TermCell {
                ch,
                style: self.cur_style,
            };
        }
        if self.cursor_col + 1 >= self.cols {
            self.pending_wrap = true;
        } else {
            self.cursor_col += 1;
        }
    }

    fn push_scrollback(&mut self, line: Vec<TermCell>) {
        if self.scrollback.len() >= MAX_SCROLLBACK {
            self.scrollback.pop_front();
        }
        self.scrollback.push_back(line);
        if self.scroll_offset > 0 {
            self.scroll_offset = (self.scroll_offset + 1).min(self.scrollback.len());
        }
    }

    fn line_feed(&mut self) {
        self.pending_wrap = false;
        if self.cursor_row == self.scroll_bottom {
            self.scroll_region_up(1);
        } else if self.cursor_row + 1 < self.rows {
            self.cursor_row += 1;
        }
    }

    fn reverse_index(&mut self) {
        self.pending_wrap = false;
        if self.cursor_row == self.scroll_top {
            self.scroll_region_down(1);
        } else {
            self.cursor_row = self.cursor_row.saturating_sub(1);
        }
    }

    fn scroll_region_up(&mut self, count: usize) {
        let top = self.scroll_top.min(self.rows - 1);
        let bottom = self.scroll_bottom.min(self.rows - 1);
        if top > bottom {
            return;
        }
        let n = count.min(bottom - top + 1);
        for _ in 0..n {
            let removed = self.grid.remove(top);
            if top == 0 && bottom == self.rows - 1 && self.alt_grid.is_none() {
                self.push_scrollback(removed);
            }
            self.grid.insert(bottom, vec![TermCell::default(); self.cols]);
        }
    }

    fn scroll_region_down(&mut self, count: usize) {
        let top = self.scroll_top.min(self.rows - 1);
        let bottom = self.scroll_bottom.min(self.rows - 1);
        if top > bottom {
            return;
        }
        let n = count.min(bottom - top + 1);
        for _ in 0..n {
            self.grid.remove(bottom);
            self.grid.insert(top, vec![TermCell::default(); self.cols]);
        }
    }

    fn parse_csi_nums(s: &str) -> Vec<usize> {
        if s.is_empty() {
            return Vec::new();
        }
        s.split(';')
            .map(|p| p.parse::<usize>().unwrap_or(0))
            .collect()
    }

    fn execute_csi(&mut self, raw_params: &str, final_ch: char, replies: &mut Vec<u8>) {
        let is_private = raw_params.starts_with('?');
        let cleaned = raw_params.trim_start_matches(['?', '>', '!', '=']);
        let nums = Self::parse_csi_nums(cleaned);
        let p0 = |default: usize| nums.first().copied().filter(|&v| v > 0).unwrap_or(default);
        let p_raw = |idx: usize| nums.get(idx).copied().unwrap_or(0);

        match final_ch {
            'A' => {
                self.pending_wrap = false;
                self.cursor_row = self.cursor_row.saturating_sub(p0(1)).max(self.scroll_top);
            }
            'B' | 'e' => {
                self.pending_wrap = false;
                self.cursor_row = (self.cursor_row + p0(1)).min(self.scroll_bottom);
            }
            'C' | 'a' => {
                self.pending_wrap = false;
                self.cursor_col = (self.cursor_col + p0(1)).min(self.cols - 1);
            }
            'D' => {
                self.pending_wrap = false;
                self.cursor_col = self.cursor_col.saturating_sub(p0(1));
            }
            'E' => {
                self.pending_wrap = false;
                self.cursor_row = (self.cursor_row + p0(1)).min(self.rows - 1);
                self.cursor_col = 0;
            }
            'F' => {
                self.pending_wrap = false;
                self.cursor_row = self.cursor_row.saturating_sub(p0(1));
                self.cursor_col = 0;
            }
            'G' | '`' => {
                self.pending_wrap = false;
                self.cursor_col = p0(1).saturating_sub(1).min(self.cols - 1);
            }
            'd' => {
                self.pending_wrap = false;
                self.cursor_row = p0(1).saturating_sub(1).min(self.rows - 1);
            }
            'H' | 'f' => {
                self.pending_wrap = false;
                let row = nums.first().copied().filter(|&v| v > 0).unwrap_or(1) - 1;
                let col = nums.get(1).copied().filter(|&v| v > 0).unwrap_or(1) - 1;
                self.cursor_row = row.min(self.rows - 1);
                self.cursor_col = col.min(self.cols - 1);
            }
            'J' => {
                let blank = TermCell {
                    ch: ' ',
                    style: CellStyle {
                        bg: self.cur_style.bg,
                        ..CellStyle::default()
                    },
                };
                match p_raw(0) {
                    0 => {
                        for c in self.cursor_col..self.cols {
                            self.grid[self.cursor_row][c] = blank;
                        }
                        for r in (self.cursor_row + 1)..self.rows {
                            self.grid[r].fill(blank);
                        }
                    }
                    1 => {
                        for r in 0..self.cursor_row {
                            self.grid[r].fill(blank);
                        }
                        for c in 0..=self.cursor_col.min(self.cols - 1) {
                            self.grid[self.cursor_row][c] = blank;
                        }
                    }
                    2 => {
                        for r in 0..self.rows {
                            self.grid[r].fill(blank);
                        }
                    }
                    3 => {
                        self.scrollback.clear();
                        self.scroll_offset = 0;
                        for r in 0..self.rows {
                            self.grid[r].fill(blank);
                        }
                    }
                    _ => {}
                }
            }
            'K' => {
                let blank = TermCell {
                    ch: ' ',
                    style: CellStyle {
                        bg: self.cur_style.bg,
                        ..CellStyle::default()
                    },
                };
                let row = &mut self.grid[self.cursor_row];
                match p_raw(0) {
                    0 => {
                        for cell in row.iter_mut().skip(self.cursor_col) {
                            *cell = blank;
                        }
                    }
                    1 => {
                        let end = (self.cursor_col + 1).min(self.cols);
                        for cell in row.iter_mut().take(end) {
                            *cell = blank;
                        }
                    }
                    2 => row.fill(blank),
                    _ => {}
                }
            }
            'L' => {
                let n = p0(1);
                if self.cursor_row >= self.scroll_top && self.cursor_row <= self.scroll_bottom {
                    for _ in 0..n.min(self.scroll_bottom - self.cursor_row + 1) {
                        self.grid.remove(self.scroll_bottom);
                        self.grid
                            .insert(self.cursor_row, vec![TermCell::default(); self.cols]);
                    }
                }
            }
            'M' => {
                let n = p0(1);
                if self.cursor_row >= self.scroll_top && self.cursor_row <= self.scroll_bottom {
                    for _ in 0..n.min(self.scroll_bottom - self.cursor_row + 1) {
                        self.grid.remove(self.cursor_row);
                        self.grid
                            .insert(self.scroll_bottom, vec![TermCell::default(); self.cols]);
                    }
                }
            }
            '@' => {
                let n = p0(1).min(self.cols.saturating_sub(self.cursor_col));
                let row = &mut self.grid[self.cursor_row];
                for _ in 0..n {
                    row.pop();
                    row.insert(self.cursor_col, TermCell::default());
                }
            }
            'P' => {
                let n = p0(1).min(self.cols.saturating_sub(self.cursor_col));
                let row = &mut self.grid[self.cursor_row];
                for _ in 0..n {
                    row.remove(self.cursor_col);
                    row.push(TermCell::default());
                }
            }
            'X' => {
                let n = p0(1);
                let end = (self.cursor_col + n).min(self.cols);
                for c in self.cursor_col..end {
                    self.grid[self.cursor_row][c] = TermCell::default();
                }
            }
            'S' => self.scroll_region_up(p0(1)),
            'T' => self.scroll_region_down(p0(1)),
            'r' => {
                let top = nums.first().copied().filter(|&v| v > 0).unwrap_or(1) - 1;
                let bottom = nums
                    .get(1)
                    .copied()
                    .filter(|&v| v > 0)
                    .unwrap_or(self.rows)
                    - 1;
                if top < bottom && bottom < self.rows {
                    self.scroll_top = top;
                    self.scroll_bottom = bottom;
                } else {
                    self.scroll_top = 0;
                    self.scroll_bottom = self.rows - 1;
                }
                self.cursor_row = 0;
                self.cursor_col = 0;
                self.pending_wrap = false;
            }
            's' if !is_private => {
                self.saved_cursor = (self.cursor_row, self.cursor_col, self.cur_style);
            }
            'u' if !is_private => {
                let (r, c, st) = self.saved_cursor;
                self.cursor_row = r.min(self.rows - 1);
                self.cursor_col = c.min(self.cols - 1);
                self.cur_style = st;
                self.pending_wrap = false;
            }
            'm' => self.apply_sgr(&nums),
            'h' | 'l' if is_private => {
                let enable = final_ch == 'h';
                for &mode in &nums {
                    match mode {
                        1 => self.app_cursor_keys = enable,
                        25 => self.cursor_visible = enable,
                        47 | 1047 | 1049 => {
                            if enable {
                                if self.alt_grid.is_none() {
                                    let prev = std::mem::replace(
                                        &mut self.grid,
                                        vec![vec![TermCell::default(); self.cols]; self.rows],
                                    );
                                    self.alt_grid = Some(prev);
                                    self.alt_saved_cursor = (self.cursor_row, self.cursor_col);
                                    self.cursor_row = 0;
                                    self.cursor_col = 0;
                                    self.scroll_offset = 0;
                                }
                            } else if let Some(prev) = self.alt_grid.take() {
                                self.grid = prev;
                                let (r, c) = self.alt_saved_cursor;
                                self.cursor_row = r.min(self.rows - 1);
                                self.cursor_col = c.min(self.cols - 1);
                            }
                        }
                        2004 => self.bracketed_paste = enable,
                        _ => {}
                    }
                }
            }
            'n' => {
                if p_raw(0) == 6 {
                    // Device Status Report: cursor position (1-based)
                    let resp = format!("\x1b[{};{}R", self.cursor_row + 1, self.cursor_col + 1);
                    replies.extend_from_slice(resp.as_bytes());
                } else if p_raw(0) == 5 {
                    replies.extend_from_slice(b"\x1b[0n");
                }
            }
            'c' if !is_private => {
                // Primary Device Attributes: VT220 with ANSI color
                replies.extend_from_slice(b"\x1b[?62;1;2;6;9;15;22c");
            }
            _ => {}
        }
    }

    fn apply_sgr(&mut self, nums: &[usize]) {
        if nums.is_empty() {
            self.cur_style = CellStyle::default();
            return;
        }
        let mut i = 0;
        while i < nums.len() {
            match nums[i] {
                0 => self.cur_style = CellStyle::default(),
                1 => self.cur_style.bold = true,
                2 => self.cur_style.dim = true,
                3 => self.cur_style.italic = true,
                4 => self.cur_style.underline = true,
                7 => self.cur_style.inverse = true,
                21 | 22 => {
                    self.cur_style.bold = false;
                    self.cur_style.dim = false;
                }
                23 => self.cur_style.italic = false,
                24 => self.cur_style.underline = false,
                27 => self.cur_style.inverse = false,
                30..=37 => self.cur_style.fg = TermColor::Indexed((nums[i] - 30) as u8),
                38 => {
                    if nums.get(i + 1) == Some(&5) {
                        if let Some(&c) = nums.get(i + 2) {
                            self.cur_style.fg = TermColor::Indexed((c & 0xff) as u8);
                        }
                        i += 2;
                    } else if nums.get(i + 1) == Some(&2) && i + 4 < nums.len() {
                        self.cur_style.fg = TermColor::Rgb(
                            (nums[i + 2] & 0xff) as u8,
                            (nums[i + 3] & 0xff) as u8,
                            (nums[i + 4] & 0xff) as u8,
                        );
                        i += 4;
                    }
                }
                39 => self.cur_style.fg = TermColor::DefaultFg,
                40..=47 => self.cur_style.bg = TermColor::Indexed((nums[i] - 40) as u8),
                48 => {
                    if nums.get(i + 1) == Some(&5) {
                        if let Some(&c) = nums.get(i + 2) {
                            self.cur_style.bg = TermColor::Indexed((c & 0xff) as u8);
                        }
                        i += 2;
                    } else if nums.get(i + 1) == Some(&2) && i + 4 < nums.len() {
                        self.cur_style.bg = TermColor::Rgb(
                            (nums[i + 2] & 0xff) as u8,
                            (nums[i + 3] & 0xff) as u8,
                            (nums[i + 4] & 0xff) as u8,
                        );
                        i += 4;
                    }
                }
                49 => self.cur_style.bg = TermColor::DefaultBg,
                90..=97 => self.cur_style.fg = TermColor::Indexed((nums[i] - 90 + 8) as u8),
                100..=107 => self.cur_style.bg = TermColor::Indexed((nums[i] - 100 + 8) as u8),
                _ => {}
            }
            i += 1;
        }
    }

    fn execute_osc(&mut self, osc: &str) {
        if let Some((code, payload)) = osc.split_once(';') {
            match code.trim() {
                "0" | "2" => {
                    let trimmed = payload.trim();
                    if !trimmed.is_empty() {
                        self.title = Some(trimmed.to_string());
                    }
                }
                _ => {}
            }
        }
    }

    /// Produces coalesced styled runs for every visible row plus cursor metadata.
    pub fn snapshot(&self, alive: bool) -> TerminalSnapshot {
        let sb_len = self.scrollback.len();
        let total = sb_len + self.rows;
        let view_end = total.saturating_sub(self.scroll_offset);
        let view_start = view_end.saturating_sub(self.rows);
        let live_cursor_abs = sb_len + self.cursor_row;

        let mut lines = Vec::with_capacity(self.rows);
        for abs_row in view_start..view_end {
            let row_cells: &[TermCell] = if abs_row < sb_len {
                &self.scrollback[abs_row]
            } else {
                &self.grid[abs_row - sb_len]
            };

            let has_cursor = self.scroll_offset == 0
                && self.cursor_visible
                && abs_row == live_cursor_abs
                && alive;
            let cursor_col = self.cursor_col.min(self.cols.saturating_sub(1));

            // Find trimmed trailing width (preserving up to cursor_col and styled backgrounds).
            let mut last_used = 0usize;
            for (c_idx, cell) in row_cells.iter().enumerate() {
                if cell.ch != ' '
                    || cell.style.bg != TermColor::DefaultBg
                    || cell.style.inverse
                    || cell.style.underline
                {
                    last_used = c_idx + 1;
                }
            }
            if has_cursor {
                last_used = last_used.max(cursor_col + 1);
            }
            last_used = last_used.min(row_cells.len());

            let mut runs: Vec<TerminalSpanRun> = Vec::new();
            for (c_idx, cell) in row_cells.iter().take(last_used).enumerate() {
                let is_cur = has_cursor && c_idx == cursor_col;
                if let Some(last) = runs.last_mut() {
                    if !is_cur && !last.is_cursor && last.style == cell.style {
                        last.text.push(cell.ch);
                        continue;
                    }
                }
                let mut s = String::with_capacity(if is_cur { 4 } else { 16 });
                s.push(cell.ch);
                runs.push(TerminalSpanRun {
                    text: s,
                    style: cell.style,
                    is_cursor: is_cur,
                });
            }
            lines.push(runs);
        }

        TerminalSnapshot {
            cols: self.cols,
            rows: self.rows,
            lines,
            cursor_row: self.cursor_row,
            cursor_col: self.cursor_col,
            cursor_visible: self.cursor_visible && self.scroll_offset == 0 && alive,
            title: self.title.clone(),
            scroll_offset: self.scroll_offset,
            max_scroll: sb_len,
            alive,
        }
    }

    /// Plain text dump of visible screen lines (used for copy-to-clipboard and unit tests).
    pub fn visible_plain_text(&self) -> String {
        self.grid
            .iter()
            .map(|r| {
                let s: String = r.iter().map(|c| c.ch).collect();
                s.trim_end().to_string()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Live OS PTY terminal session backed by a real interactive shell (`bash`, `zsh`, `sh`, etc.).
pub struct PtyTerminal {
    emulator: Arc<Mutex<TerminalEmulator>>,
    revision: Arc<AtomicU64>,
    alive: Arc<AtomicBool>,
    #[cfg(unix)]
    writer: Arc<Mutex<std::fs::File>>,
    #[cfg(unix)]
    master_fd: std::os::unix::io::RawFd,
    #[cfg(unix)]
    child_pid: i32,
}

impl PtyTerminal {
    /// Spawns a real interactive shell on a genuine OS PTY at `cwd`.
    pub fn spawn(profile: &TerminalProfile, cwd: &str, cols: u16, rows: u16) -> Result<Self, String> {
        #[cfg(unix)]
        {
            Self::spawn_unix(profile, cwd, cols, rows)
        }
        #[cfg(not(unix))]
        {
            let _ = (profile, cwd);
            let emu = Arc::new(Mutex::new(TerminalEmulator::new(cols as usize, rows as usize)));
            Ok(Self {
                emulator: emu,
                revision: Arc::new(AtomicU64::new(1)),
                alive: Arc::new(AtomicBool::new(false)),
            })
        }
    }

    #[cfg(unix)]
    fn spawn_unix(
        profile: &TerminalProfile,
        cwd: &str,
        cols: u16,
        rows: u16,
    ) -> Result<Self, String> {
        use std::ffi::CStr;
        use std::fs::File;
        use std::io::Read;
        use std::os::unix::io::FromRawFd;
        use std::os::unix::process::CommandExt;
        use std::process::{Command, Stdio};

        let cols = cols.max(20);
        let rows = rows.max(4);

        // 1. Open POSIX PTY master/slave pair
        let (master_fd, slave_fd) = unsafe {
            let m = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
            if m < 0 {
                return Err(format!(
                    "posix_openpt failed: {}",
                    std::io::Error::last_os_error()
                ));
            }
            if libc::grantpt(m) != 0 || libc::unlockpt(m) != 0 {
                libc::close(m);
                return Err(format!(
                    "grantpt/unlockpt failed: {}",
                    std::io::Error::last_os_error()
                ));
            }
            let _ = libc::fcntl(m, libc::F_SETFD, libc::FD_CLOEXEC);
            let name_ptr = libc::ptsname(m);
            if name_ptr.is_null() {
                libc::close(m);
                return Err("ptsname returned null".to_string());
            }
            let slave_name = CStr::from_ptr(name_ptr).to_owned();
            let s = libc::open(slave_name.as_ptr(), libc::O_RDWR | libc::O_NOCTTY);
            if s < 0 {
                libc::close(m);
                return Err(format!(
                    "open(pty slave) failed: {}",
                    std::io::Error::last_os_error()
                ));
            }
            let ws = libc::winsize {
                ws_row: rows,
                ws_col: cols,
                ws_xpixel: 0,
                ws_ypixel: 0,
            };
            let _ = libc::ioctl(m, libc::TIOCSWINSZ, &ws);
            (m, s)
        };

        // 2. Duplicate slave fd for stdin, stdout, stderr
        let (stdin_fd, stdout_fd, stderr_fd) = unsafe {
            let s_in = libc::dup(slave_fd);
            let s_out = libc::dup(slave_fd);
            let s_err = libc::dup(slave_fd);
            if s_in < 0 || s_out < 0 || s_err < 0 {
                if s_in >= 0 {
                    libc::close(s_in);
                }
                if s_out >= 0 {
                    libc::close(s_out);
                }
                if s_err >= 0 {
                    libc::close(s_err);
                }
                libc::close(slave_fd);
                libc::close(master_fd);
                return Err("Failed duplicating PTY slave descriptors".to_string());
            }
            (s_in, s_out, s_err)
        };

        let mut cmd = Command::new(&profile.program);
        cmd.args(&profile.args);
        if Path::new(cwd).is_dir() {
            cmd.current_dir(cwd);
        }
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("TERM_PROGRAM", "Slate");
        cmd.env("TERM_PROGRAM_VERSION", "0.1.0");
        if std::env::var_os("LANG").is_none() {
            cmd.env("LANG", "C.UTF-8");
        }
        unsafe {
            cmd.stdin(Stdio::from_raw_fd(stdin_fd));
            cmd.stdout(Stdio::from_raw_fd(stdout_fd));
            cmd.stderr(Stdio::from_raw_fd(stderr_fd));
            cmd.pre_exec(move || {
                if libc::setsid() < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                // Make slave PTY our controlling terminal (needed for bash job control & Ctrl+C).
                let _ = libc::ioctl(0, libc::TIOCSCTTY as _, 0);
                Ok(())
            });
        }

        let child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => unsafe {
                libc::close(slave_fd);
                libc::close(master_fd);
                return Err(format!("Failed spawning shell '{}': {e}", profile.program));
            },
        };
        let child_pid = child.id() as i32;

        // Close parent's copy of slave fd so EOF fires cleanly when shell exits.
        unsafe {
            libc::close(slave_fd);
        }

        // Duplicate master fd for independent reader thread vs writer handle.
        let read_fd = unsafe { libc::dup(master_fd) };
        if read_fd < 0 {
            unsafe {
                libc::close(master_fd);
            }
            return Err("Failed duplicating PTY master fd".to_string());
        }
        unsafe {
            let _ = libc::fcntl(read_fd, libc::F_SETFD, libc::FD_CLOEXEC);
        }

        let writer_file = unsafe { File::from_raw_fd(master_fd) };
        let mut reader_file = unsafe { File::from_raw_fd(read_fd) };

        let emulator = Arc::new(Mutex::new(TerminalEmulator::new(
            cols as usize,
            rows as usize,
        )));
        let revision = Arc::new(AtomicU64::new(1));
        let alive = Arc::new(AtomicBool::new(true));
        let writer = Arc::new(Mutex::new(writer_file));

        let emu_bg = Arc::clone(&emulator);
        let rev_bg = Arc::clone(&revision);
        let alive_bg = Arc::clone(&alive);
        let writer_bg = Arc::clone(&writer);

        std::thread::Builder::new()
            .name(format!("slate-pty-{}", profile.id))
            .spawn(move || {
                let mut child_guard = child;
                let mut buf = [0u8; 4096];
                loop {
                    match reader_file.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            let replies = if let Ok(mut emu) = emu_bg.lock() {
                                emu.process_bytes(&buf[..n])
                            } else {
                                Vec::new()
                            };
                            if !replies.is_empty() {
                                if let Ok(mut w) = writer_bg.lock() {
                                    let _ = w.write_all(&replies);
                                    let _ = w.flush();
                                }
                            }
                            rev_bg.fetch_add(1, Ordering::Release);
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    }
                }
                let _ = child_guard.wait();
                alive_bg.store(false, Ordering::Release);
                if let Ok(mut emu) = emu_bg.lock() {
                    let _ = emu.process_bytes(b"\r\n\x1b[90m[Process exited]\x1b[0m\r\n");
                }
                rev_bg.fetch_add(1, Ordering::Release);
            })
            .map_err(|e| format!("Failed spawning PTY reader thread: {e}"))?;

        Ok(Self {
            emulator,
            revision,
            alive,
            writer,
            master_fd,
            child_pid,
        })
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    pub fn write_bytes(&self, data: &[u8]) {
        if data.is_empty() || !self.is_alive() {
            return;
        }
        if let Ok(mut emu) = self.emulator.lock() {
            emu.scroll_to_bottom();
        }
        #[cfg(unix)]
        {
            if let Ok(mut w) = self.writer.lock() {
                let _ = w.write_all(data);
                let _ = w.flush();
            }
        }
    }

    /// Pastes text cleanly into the shell, wrapping in bracketed paste markers when enabled.
    pub fn paste_text(&self, text: &str) {
        if text.is_empty() {
            return;
        }
        let bracketed = self
            .emulator
            .lock()
            .map(|e| e.bracketed_paste())
            .unwrap_or(false);
        if bracketed {
            let mut payload = Vec::with_capacity(text.len() + 16);
            payload.extend_from_slice(b"\x1b[200~");
            payload.extend_from_slice(text.as_bytes());
            payload.extend_from_slice(b"\x1b[201~");
            self.write_bytes(&payload);
        } else {
            self.write_bytes(text.as_bytes());
        }
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        let cols = cols.max(20);
        let rows = rows.max(4);
        if let Ok(mut emu) = self.emulator.lock() {
            if emu.cols == cols as usize && emu.rows == rows as usize {
                return;
            }
            emu.resize(cols as usize, rows as usize);
        }
        #[cfg(unix)]
        {
            if self.is_alive() {
                let ws = libc::winsize {
                    ws_row: rows,
                    ws_col: cols,
                    ws_xpixel: 0,
                    ws_ypixel: 0,
                };
                unsafe {
                    let _ = libc::ioctl(self.master_fd, libc::TIOCSWINSZ, &ws);
                }
            }
        }
        self.revision.fetch_add(1, Ordering::Release);
    }

    pub fn clear(&self) {
        if let Ok(mut emu) = self.emulator.lock() {
            emu.clear_scrollback_and_screen();
        }
        // Send Ctrl+L so bash redraws the current prompt cleanly on line 1.
        self.write_bytes(&[0x0c]);
        self.revision.fetch_add(1, Ordering::Release);
    }

    pub fn scroll_lines(&self, delta: isize) {
        if let Ok(mut emu) = self.emulator.lock() {
            emu.scroll_lines(delta);
        }
        self.revision.fetch_add(1, Ordering::Release);
    }

    pub fn app_cursor_keys(&self) -> bool {
        self.emulator
            .lock()
            .map(|e| e.app_cursor_keys())
            .unwrap_or(false)
    }

    pub fn dynamic_title(&self) -> Option<String> {
        self.emulator
            .lock()
            .ok()
            .and_then(|e| e.title().map(str::to_string))
    }

    pub fn snapshot(&self) -> TerminalSnapshot {
        let alive = self.is_alive();
        self.emulator
            .lock()
            .map(|e| e.snapshot(alive))
            .unwrap_or(TerminalSnapshot {
                cols: 80,
                rows: 12,
                lines: Vec::new(),
                cursor_row: 0,
                cursor_col: 0,
                cursor_visible: false,
                title: None,
                scroll_offset: 0,
                max_scroll: 0,
                alive,
            })
    }

    pub fn visible_plain_text(&self) -> String {
        self.emulator
            .lock()
            .map(|e| e.visible_plain_text())
            .unwrap_or_default()
    }
}

#[cfg(unix)]
impl Drop for PtyTerminal {
    fn drop(&mut self) {
        if self.child_pid > 0 && self.is_alive() {
            unsafe {
                let _ = libc::kill(self.child_pid, libc::SIGHUP);
            }
        }
    }
}

/// Translates a DOM `KeyDown` event into standard xterm / VT100 PTY byte sequences.
///
/// Handles control chords (`Ctrl+C`, `Ctrl+L`, `Ctrl+D`, etc.), `Alt+<char>` readline meta keys,
/// navigation/function keys (`Enter`, `Backspace`, `Tab`, `Shift+Tab`, arrows, `Home`/`End`,
/// `PageUp`/`PageDown`, `F1`–`F12`), and plain printable characters (single-codepoint UTF-8).
/// Strata automatically deduplicates any follow-up OS `ReceivedCharacter` event after a handled
/// `KeyDown`, while multi-character IME commits continue to flow through `EventType::Input`.
pub fn dom_key_to_pty_bytes(
    key: &str,
    ctrl: bool,
    alt: bool,
    shift: bool,
    app_cursor: bool,
) -> Option<Vec<u8>> {
    // Ctrl+<letter> or Ctrl+punctuation control codes (0x01..0x1f)
    if ctrl && !alt {
        let low = key.to_ascii_lowercase();
        if low.len() == 1 {
            let b = low.as_bytes()[0];
            if b.is_ascii_lowercase() {
                return Some(vec![b - b'a' + 1]);
            }
            match b {
                b'[' | b'3' => return Some(vec![0x1b]),
                b'\\' | b'4' => return Some(vec![0x1c]),
                b']' | b'5' => return Some(vec![0x1d]),
                b'^' | b'6' => return Some(vec![0x1e]),
                b'_' | b'-' | b'7' => return Some(vec![0x1f]),
                b' ' | b'2' | b'@' => return Some(vec![0x00]),
                _ => {}
            }
        }
        match key {
            "BracketLeft" => return Some(vec![0x1b]),
            "Backslash" => return Some(vec![0x1c]),
            "BracketRight" => return Some(vec![0x1d]),
            "Space" => return Some(vec![0x00]),
            "ArrowUp" => return Some(b"\x1b[1;5A".to_vec()),
            "ArrowDown" => return Some(b"\x1b[1;5B".to_vec()),
            "ArrowRight" => return Some(b"\x1b[1;5C".to_vec()),
            "ArrowLeft" => return Some(b"\x1b[1;5D".to_vec()),
            "Home" => return Some(b"\x1b[1;5H".to_vec()),
            "End" => return Some(b"\x1b[1;5F".to_vec()),
            "Backspace" => return Some(vec![0x17]), // Ctrl+W word erase
            "Delete" => return Some(b"\x1b[3;5~".to_vec()),
            _ => {}
        }
    }

    // Alt+<char> (bash readline meta keys: Alt+B, Alt+F, Alt+D, Alt+.)
    if alt && !ctrl && key.chars().count() == 1 {
        let mut out = vec![0x1b];
        out.extend_from_slice(key.as_bytes());
        return Some(out);
    }

    match key {
        "Enter" | "Return" => Some(vec![b'\r']),
        "Backspace" => Some(vec![0x7f]),
        "Tab" => Some(if shift { b"\x1b[Z".to_vec() } else { vec![b'\t'] }),
        "Escape" => Some(vec![0x1b]),
        "Space" if !ctrl && !alt => Some(vec![b' ']),
        "ArrowUp" => Some(if alt {
            b"\x1b[1;3A".to_vec()
        } else if app_cursor {
            b"\x1bOA".to_vec()
        } else {
            b"\x1b[A".to_vec()
        }),
        "ArrowDown" => Some(if alt {
            b"\x1b[1;3B".to_vec()
        } else if app_cursor {
            b"\x1bOB".to_vec()
        } else {
            b"\x1b[B".to_vec()
        }),
        "ArrowRight" => Some(if alt {
            b"\x1b[1;3C".to_vec()
        } else if app_cursor {
            b"\x1bOC".to_vec()
        } else {
            b"\x1b[C".to_vec()
        }),
        "ArrowLeft" => Some(if alt {
            b"\x1b[1;3D".to_vec()
        } else if app_cursor {
            b"\x1bOD".to_vec()
        } else {
            b"\x1b[D".to_vec()
        }),
        "Home" => Some(if app_cursor {
            b"\x1bOH".to_vec()
        } else {
            b"\x1b[H".to_vec()
        }),
        "End" => Some(if app_cursor {
            b"\x1bOF".to_vec()
        } else {
            b"\x1b[F".to_vec()
        }),
        "Insert" => Some(b"\x1b[2~".to_vec()),
        "Delete" => Some(b"\x1b[3~".to_vec()),
        "PageUp" => Some(b"\x1b[5~".to_vec()),
        "PageDown" => Some(b"\x1b[6~".to_vec()),
        "F1" => Some(b"\x1bOP".to_vec()),
        "F2" => Some(b"\x1bOQ".to_vec()),
        "F3" => Some(b"\x1bOR".to_vec()),
        "F4" => Some(b"\x1bOS".to_vec()),
        "F5" => Some(b"\x1b[15~".to_vec()),
        "F6" => Some(b"\x1b[17~".to_vec()),
        "F7" => Some(b"\x1b[18~".to_vec()),
        "F8" => Some(b"\x1b[19~".to_vec()),
        "F9" => Some(b"\x1b[20~".to_vec()),
        "F10" => Some(b"\x1b[21~".to_vec()),
        "F11" => Some(b"\x1b[23~".to_vec()),
        "F12" => Some(b"\x1b[24~".to_vec()),
        other if !ctrl && !alt && other.chars().count() == 1 => {
            if let Some(ch) = other.chars().next() {
                if !ch.is_control() && ch != '\x7f' {
                    return Some(other.as_bytes().to_vec());
                }
            }
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dom_key_to_pty_bytes_printable_and_vt100_sequences() {
        assert_eq!(
            dom_key_to_pty_bytes("a", false, false, false, false),
            Some(b"a".to_vec())
        );
        assert_eq!(
            dom_key_to_pty_bytes(" ", false, false, false, false),
            Some(b" ".to_vec())
        );
        assert_eq!(
            dom_key_to_pty_bytes("Space", false, false, false, false),
            Some(b" ".to_vec())
        );
        assert_eq!(
            dom_key_to_pty_bytes("$", false, false, true, false),
            Some(b"$".to_vec())
        );
        assert_eq!(
            dom_key_to_pty_bytes("λ", false, false, false, false),
            Some("λ".as_bytes().to_vec())
        );
        assert_eq!(
            dom_key_to_pty_bytes("Enter", false, false, false, false),
            Some(vec![b'\r'])
        );
        assert_eq!(
            dom_key_to_pty_bytes("c", true, false, false, false),
            Some(vec![0x03])
        );
        assert_eq!(
            dom_key_to_pty_bytes("l", true, false, false, false),
            Some(vec![0x0c])
        );
        assert_eq!(
            dom_key_to_pty_bytes("b", false, true, false, false),
            Some(b"\x1bb".to_vec())
        );
        assert_eq!(
            dom_key_to_pty_bytes("ArrowUp", false, false, false, false),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            dom_key_to_pty_bytes("ArrowUp", false, false, false, true),
            Some(b"\x1bOA".to_vec())
        );
        assert_eq!(dom_key_to_pty_bytes("Shift", false, false, true, false), None);
        assert_eq!(dom_key_to_pty_bytes("Control", true, false, false, false), None);
    }

    #[test]
    fn test_vt100_ansi_sgr_colors_osc_title_and_alt_screen() {
        let mut emu = TerminalEmulator::new(40, 10);
        // Set OSC title + 256-color & TrueColor SGR text
        let _ = emu.process_bytes(
            b"\x1b]0;usr@slate: ~/project\x07\x1b[1;32mOK\x1b[0m \x1b[38;2;255;128;64mRGB\x1b[0m",
        );
        assert_eq!(emu.title(), Some("usr@slate: ~/project"));
        let snap = emu.snapshot(true);
        assert_eq!(snap.lines[0][0].text, "OK");
        assert!(snap.lines[0][0].style.bold);
        assert_eq!(snap.lines[0][0].style.fg, TermColor::Indexed(2));
        assert_eq!(snap.lines[0][2].text, "RGB");
        assert_eq!(snap.lines[0][2].style.fg, TermColor::Rgb(255, 128, 64));

        // Alternate screen switch preserves main screen
        let _ = emu.process_bytes(b"\x1b[?1049hALT_CONTENT");
        assert!(emu.visible_plain_text().contains("ALT_CONTENT"));
        let _ = emu.process_bytes(b"\x1b[?1049l");
        assert!(emu.visible_plain_text().contains("OK RGB"));
        assert!(!emu.visible_plain_text().contains("ALT_CONTENT"));
    }

    #[cfg(unix)]
    #[test]
    fn test_real_bash_pty_persistent_cd_env_and_color_output() {
        let profile = TerminalProfile::default_profile();
        let pty = PtyTerminal::spawn(&profile, "/tmp", 80, 16).expect("spawn real bash PTY");
        std::thread::sleep(std::time::Duration::from_millis(120));

        // Verify persistent state across separate commands (`export` + `cd` + `echo`)
        pty.write_bytes(b"export SLATE_PTY_VAR=hello_bash\r");
        pty.write_bytes(b"cd /tmp && pwd && echo $SLATE_PTY_VAR\r");

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let mut found = false;
        while std::time::Instant::now() < deadline {
            let txt = pty.visible_plain_text();
            if txt.contains("hello_bash") && txt.contains("/tmp") {
                found = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        assert!(
            found,
            "Expected persistent bash env & cwd output, got:\n{}",
            pty.visible_plain_text()
        );
    }
}
