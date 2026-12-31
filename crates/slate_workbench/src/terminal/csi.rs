//! CSI, SGR, and OSC escape sequence execution for [`TerminalEmulator`].

use super::{CellStyle, TermCell, TermColor, TerminalEmulator};

impl TerminalEmulator {
    fn parse_csi_nums(s: &str) -> Vec<usize> {
        if s.is_empty() {
            return Vec::new();
        }
        s.split(';')
            .map(|p| p.parse::<usize>().unwrap_or(0))
            .collect()
    }

    pub(super) fn execute_csi(&mut self, raw_params: &str, final_ch: char, replies: &mut Vec<u8>) {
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
            'J' => self.erase_in_display(p_raw(0)),
            'K' => self.erase_in_line(p_raw(0)),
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
                self.set_private_modes(&nums, final_ch == 'h');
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

    fn erase_in_display(&mut self, mode: usize) {
        let blank = TermCell {
            ch: ' ',
            style: CellStyle {
                bg: self.cur_style.bg,
                ..CellStyle::default()
            },
        };
        match mode {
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

    fn erase_in_line(&mut self, mode: usize) {
        let blank = TermCell {
            ch: ' ',
            style: CellStyle {
                bg: self.cur_style.bg,
                ..CellStyle::default()
            },
        };
        let row = &mut self.grid[self.cursor_row];
        match mode {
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

    fn set_private_modes(&mut self, nums: &[usize], enable: bool) {
        for &mode in nums {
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

    pub(super) fn execute_osc(&mut self, osc: &str) {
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
}
