//! Unified Workspace Filesystem & Process Abstraction (`WorkspaceFs`).
//!
//! All internal plugins (Explorer, Search, Git Source Control, Terminal, LSP, Run & Debug)
//! operate through [`WorkspaceFs`] so attaching to a Remote Docker/Podman container or SSH
//! host transparently swaps the backend without duplicating any UI or plugin logic.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

/// Entry kind returned by [`WorkspaceFs::list_dir`] and [`WorkspaceFs::stat`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FsEntryKind {
    File,
    Directory,
    Symlink,
}

/// Basic metadata for a workspace file or directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FsMetadata {
    pub kind: FsEntryKind,
    pub size_bytes: u64,
    pub modified_epoch_secs: u64,
}

/// Directory listing item returned by [`WorkspaceFs::list_dir`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FsDirEntry {
    pub name: String,
    pub rel_path: String,
    pub kind: FsEntryKind,
    pub size_bytes: u64,
}

/// Captured stdout/stderr and exit status from running a command in the workspace environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl CommandOutput {
    pub fn success(&self) -> bool {
        self.exit_code == 0
    }
}

/// Abstract workspace filesystem and command runner implemented by [`LocalFs`] and
/// remote container/SSH providers (`slate_plugin_remote`).
pub trait WorkspaceFs: Send + Sync {
    /// Absolute root path of the open workspace (host path or container path).
    fn root_path(&self) -> &str;

    /// Display label shown in Explorer root header and Status Bar remote pill.
    fn display_label(&self) -> String;

    /// Returns `true` if backed by a remote container or SSH host rather than local disk.
    fn is_remote(&self) -> bool {
        false
    }

    /// Reads raw UTF-8 file contents at `rel_path` (relative to workspace root, or absolute inside root).
    fn read_file(&self, rel_path: &str) -> Result<String, String>;

    /// Writes UTF-8 content to `rel_path`, creating parent directories as needed.
    fn write_file(&self, rel_path: &str, content: &str) -> Result<(), String>;

    /// Lists direct children of `rel_dir` (`""` or `"."` for workspace root), sorted dirs-first.
    fn list_dir(&self, rel_dir: &str) -> Result<Vec<FsDirEntry>, String>;

    /// Creates a directory (and any missing parents).
    fn mkdir_all(&self, rel_path: &str) -> Result<(), String>;

    /// Renames/moves a file or directory.
    fn rename(&self, from_rel: &str, to_rel: &str) -> Result<(), String>;

    /// Deletes a file or directory recursively.
    fn delete(&self, rel_path: &str) -> Result<(), String>;

    /// Returns metadata for `rel_path`.
    fn stat(&self, rel_path: &str) -> Result<FsMetadata, String>;

    /// Checks whether `rel_path` exists.
    fn exists(&self, rel_path: &str) -> bool {
        self.stat(rel_path).is_ok()
    }

    /// Runs a command inside the workspace root (local OS process or `docker exec`).
    fn run_command(&self, program: &str, args: &[&str]) -> Result<CommandOutput, String>;
}

/// Standard local OS filesystem backend.
#[derive(Debug, Clone)]
pub struct LocalFs {
    root: PathBuf,
    root_str: String,
}

impl LocalFs {
    pub fn new(root: impl AsRef<Path>) -> Self {
        let canonical = std::fs::canonicalize(root.as_ref())
            .unwrap_or_else(|_| root.as_ref().to_path_buf());
        let root_str = canonical.to_string_lossy().to_string();
        Self {
            root: canonical,
            root_str,
        }
    }

    fn resolve_path(&self, rel_path: &str) -> Result<PathBuf, String> {
        let trimmed = rel_path.trim().trim_start_matches('/');
        if trimmed.is_empty() || trimmed == "." {
            return Ok(self.root.clone());
        }
        let candidate = if Path::new(rel_path).is_absolute() {
            PathBuf::from(rel_path)
        } else {
            self.root.join(trimmed)
        };
        // Reject parent-traversal escape attempts when using relative paths.
        if !Path::new(rel_path).is_absolute() {
            for comp in Path::new(trimmed).components() {
                if matches!(comp, std::path::Component::ParentDir) {
                    return Err(format!("Path traversal rejected: '{rel_path}'"));
                }
            }
        }
        Ok(candidate)
    }
}

impl WorkspaceFs for LocalFs {
    fn root_path(&self) -> &str {
        &self.root_str
    }

    fn display_label(&self) -> String {
        self.root
            .file_name()
            .and_then(|s| s.to_str())
            .map(str::to_string)
            .unwrap_or_else(|| self.root_str.clone())
    }

    fn read_file(&self, rel_path: &str) -> Result<String, String> {
        let full = self.resolve_path(rel_path)?;
        std::fs::read_to_string(&full).map_err(|e| format!("read '{}': {e}", full.display()))
    }

    fn write_file(&self, rel_path: &str, content: &str) -> Result<(), String> {
        let full = self.resolve_path(rel_path)?;
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&full, content).map_err(|e| format!("write '{}': {e}", full.display()))
    }

    fn list_dir(&self, rel_dir: &str) -> Result<Vec<FsDirEntry>, String> {
        let full = self.resolve_path(rel_dir)?;
        let rd = std::fs::read_dir(&full)
            .map_err(|e| format!("list_dir '{}': {e}", full.display()))?;
        let mut entries = Vec::new();
        let prefix = rel_dir.trim().trim_matches('/');
        for item in rd.flatten() {
            let name = item.file_name().to_string_lossy().to_string();
            let meta = item.metadata();
            let (kind, size_bytes) = match meta {
                Ok(m) => {
                    let k = if m.is_dir() {
                        FsEntryKind::Directory
                    } else if m.file_type().is_symlink() {
                        FsEntryKind::Symlink
                    } else {
                        FsEntryKind::File
                    };
                    (k, m.len())
                }
                Err(_) => (FsEntryKind::File, 0),
            };
            let rel_path = if prefix.is_empty() || prefix == "." {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            entries.push(FsDirEntry {
                name,
                rel_path,
                kind,
                size_bytes,
            });
        }

        // VS Code sorting: directories first, then alphabetical case-insensitive.
        entries.sort_by(|a, b| {
            let a_dir = a.kind == FsEntryKind::Directory;
            let b_dir = b.kind == FsEntryKind::Directory;
            b_dir
                .cmp(&a_dir)
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        Ok(entries)
    }

    fn mkdir_all(&self, rel_path: &str) -> Result<(), String> {
        let full = self.resolve_path(rel_path)?;
        std::fs::create_dir_all(&full).map_err(|e| e.to_string())
    }

    fn rename(&self, from_rel: &str, to_rel: &str) -> Result<(), String> {
        let from = self.resolve_path(from_rel)?;
        let to = self.resolve_path(to_rel)?;
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::rename(from, to).map_err(|e| e.to_string())
    }

    fn delete(&self, rel_path: &str) -> Result<(), String> {
        let full = self.resolve_path(rel_path)?;
        if full == self.root {
            return Err("Refusing to delete workspace root".to_string());
        }
        if full.is_dir() {
            std::fs::remove_dir_all(&full).map_err(|e| e.to_string())
        } else {
            std::fs::remove_file(&full).map_err(|e| e.to_string())
        }
    }

    fn stat(&self, rel_path: &str) -> Result<FsMetadata, String> {
        let full = self.resolve_path(rel_path)?;
        let meta = std::fs::metadata(&full).map_err(|e| e.to_string())?;
        let kind = if meta.is_dir() {
            FsEntryKind::Directory
        } else if meta.file_type().is_symlink() {
            FsEntryKind::Symlink
        } else {
            FsEntryKind::File
        };
        let modified_epoch_secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Ok(FsMetadata {
            kind,
            size_bytes: meta.len(),
            modified_epoch_secs,
        })
    }

    fn run_command(&self, program: &str, args: &[&str]) -> Result<CommandOutput, String> {
        let output = Command::new(program)
            .args(args)
            .current_dir(&self.root)
            .output()
            .map_err(|e| format!("spawn '{program}': {e}"))?;
        Ok(CommandOutput {
            exit_code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        })
    }
}
