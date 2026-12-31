//! Native interactive OS PTY session wrapper (`PtyTerminal`).

#[cfg(unix)]
use std::io::Write;
#[cfg(unix)]
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use super::{TerminalEmulator, TerminalProfile, TerminalSnapshot};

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
        use std::fs::File;
        use std::io::Read;
        use std::os::unix::io::FromRawFd;
        use std::os::unix::process::CommandExt;
        use std::process::{Command, Stdio};

        let cols = cols.max(20);
        let rows = rows.max(4);

        // 1. Open POSIX PTY master/slave pair
        let (master_fd, slave_fd) = open_pty_pair(cols, rows)?;

        // 2. Duplicate slave fd for stdin, stdout, stderr
        let (stdin_fd, stdout_fd, stderr_fd) = dup_slave_stdio(master_fd, slave_fd)?;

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

#[cfg(unix)]
fn open_pty_pair(
    cols: u16,
    rows: u16,
) -> Result<(std::os::unix::io::RawFd, std::os::unix::io::RawFd), String> {
    use std::ffi::CStr;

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
    Ok((master_fd, slave_fd))
}

#[cfg(unix)]
fn dup_slave_stdio(
    master_fd: std::os::unix::io::RawFd,
    slave_fd: std::os::unix::io::RawFd,
) -> Result<(std::os::unix::io::RawFd, std::os::unix::io::RawFd, std::os::unix::io::RawFd), String> {
    let fds = unsafe {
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
    Ok(fds)
}
