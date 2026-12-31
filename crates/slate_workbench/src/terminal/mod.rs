//! Real native Integrated Terminal Backend.
//!
//! Provides:
//! - Genuine interactive OS PTY sessions (`posix_openpt` / `grantpt` / `unlockpt` / `TIOCSWINSZ`)
//!   spawning real `bash` (plus `zsh`, `fish`, `sh`, `python3` profiles) with full job control,
//!   persistent `cd`/env/aliases, tab-completion, readline history, `Ctrl+C`/`Ctrl+D`/`Ctrl+L`,
//!   and streaming output.
//! - Full VT100 / xterm-256color / 24-bit TrueColor ANSI terminal emulator with main & alternate
//!   screen buffers (`vim`, `less`, `htop`, `nano`), 3,000-line scrollback ring buffer,
//!   Dark+ ANSI color palette, OSC dynamic title tracking, DSR cursor-position replies,
//!   and bracketed paste support.

mod csi;
mod emulator;
mod key_encoding;
mod pty;
#[cfg(test)]
mod tests;

pub use emulator::TerminalEmulator;
pub use key_encoding::dom_key_to_pty_bytes;
pub use pty::PtyTerminal;

use std::path::Path;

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
    /// Converts a terminal color into a CSS hex color string using the authentic Dark+ palette.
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
    // Authentic Dark+ ANSI 16-color table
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

