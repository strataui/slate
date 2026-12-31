use std::io::Write;
use std::process::Command;

use slate_workbench::{CommandOutput, FsDirEntry, FsEntryKind, FsMetadata, WorkspaceFs};

/// [`WorkspaceFs`] implementation proxying file operations and shell execution into a live
/// Docker/Podman container via `docker exec`.
pub struct DockerContainerFs {
    container_id: String,
    container_name: String,
    workspace_dir: String,
    cli: String,
}

impl DockerContainerFs {
    pub fn new(container_id: String, container_name: String, workspace_dir: String) -> Self {
        Self {
            container_id,
            container_name,
            workspace_dir,
            cli: "docker".to_string(),
        }
    }

    fn resolve_remote(&self, rel: &str) -> String {
        let clean = rel.trim_start_matches('/');
        if clean.is_empty() {
            self.workspace_dir.clone()
        } else {
            format!("{}/{}", self.workspace_dir.trim_end_matches('/'), clean)
        }
    }

    fn exec_sh(&self, script: &str) -> Result<CommandOutput, String> {
        let out = Command::new(&self.cli)
            .args(["exec", &self.container_id, "sh", "-c", script])
            .output()
            .map_err(|e| format!("docker exec failed: {e}"))?;
        Ok(CommandOutput {
            stdout: String::from_utf8_lossy(&out.stdout).to_string(),
            stderr: String::from_utf8_lossy(&out.stderr).to_string(),
            exit_code: out.status.code().unwrap_or(-1),
        })
    }
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

impl WorkspaceFs for DockerContainerFs {
    fn is_remote(&self) -> bool {
        true
    }

    fn display_label(&self) -> String {
        format!("Container: {}", self.container_name)
    }

    fn root_path(&self) -> &str {
        &self.workspace_dir
    }

    fn list_dir(&self, rel_path: &str) -> Result<Vec<FsDirEntry>, String> {
        let dir = self.resolve_remote(rel_path);
        let cmd = format!(
            "cd {} && for f in * .*; do [ \"$f\" = \".\" ] || [ \"$f\" = \"..\" ] || [ ! -e \"$f\" ] && continue; if [ -d \"$f\" ]; then printf 'D\\t%s\\n' \"$f\"; else printf 'F\\t%s\\n' \"$f\"; fi; done",
            shell_quote(&dir)
        );
        let res = self.exec_sh(&cmd)?;
        let mut entries = Vec::new();
        for line in res.stdout.lines() {
            let Some((kind_tag, name)) = line.split_once('\t') else {
                continue;
            };
            let rel = if rel_path.is_empty() {
                name.to_string()
            } else {
                format!("{}/{}", rel_path.trim_end_matches('/'), name)
            };
            entries.push(FsDirEntry {
                name: name.to_string(),
                rel_path: rel,
                kind: if kind_tag == "D" {
                    FsEntryKind::Directory
                } else {
                    FsEntryKind::File
                },
                size_bytes: 0,
            });
        }
        entries.sort_by(|a, b| {
            let ak = matches!(a.kind, FsEntryKind::File);
            let bk = matches!(b.kind, FsEntryKind::File);
            ak.cmp(&bk)
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        Ok(entries)
    }

    fn read_file(&self, rel_path: &str) -> Result<String, String> {
        let p = self.resolve_remote(rel_path);
        let res = self.exec_sh(&format!("cat {}", shell_quote(&p)))?;
        if res.success() {
            Ok(res.stdout)
        } else {
            Err(res.stderr)
        }
    }

    fn write_file(&self, rel_path: &str, contents: &str) -> Result<(), String> {
        let p = self.resolve_remote(rel_path);
        let mut child = Command::new(&self.cli)
            .args([
                "exec",
                "-i",
                &self.container_id,
                "sh",
                "-c",
                &format!("cat > {}", shell_quote(&p)),
            ])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("docker exec write failed: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(contents.as_bytes())
                .map_err(|e| format!("write stdin failed: {e}"))?;
        }
        let st = child.wait().map_err(|e| e.to_string())?;
        if st.success() {
            Ok(())
        } else {
            Err("docker exec write exited non-zero".to_string())
        }
    }

    fn mkdir_all(&self, rel_path: &str) -> Result<(), String> {
        let p = self.resolve_remote(rel_path);
        let res = self.exec_sh(&format!("mkdir -p {}", shell_quote(&p)))?;
        if res.success() { Ok(()) } else { Err(res.stderr) }
    }

    fn delete(&self, rel_path: &str) -> Result<(), String> {
        let p = self.resolve_remote(rel_path);
        let res = self.exec_sh(&format!("rm -rf {}", shell_quote(&p)))?;
        if res.success() { Ok(()) } else { Err(res.stderr) }
    }

    fn rename(&self, from_rel: &str, to_rel: &str) -> Result<(), String> {
        let a = self.resolve_remote(from_rel);
        let b = self.resolve_remote(to_rel);
        let res = self.exec_sh(&format!("mv {} {}", shell_quote(&a), shell_quote(&b)))?;
        if res.success() { Ok(()) } else { Err(res.stderr) }
    }

    fn stat(&self, rel_path: &str) -> Result<FsMetadata, String> {
        let p = self.resolve_remote(rel_path);
        let res = self.exec_sh(&format!(
            "if [ -d {q} ]; then echo D; elif [ -f {q} ]; then echo F; else exit 1; fi",
            q = shell_quote(&p)
        ))?;
        if !res.success() {
            return Err(format!("Path not found in container: {p}"));
        }
        Ok(FsMetadata {
            kind: if res.stdout.trim() == "D" {
                FsEntryKind::Directory
            } else {
                FsEntryKind::File
            },
            size_bytes: 0,
            modified_epoch_secs: 0,
        })
    }

    fn run_command(&self, program: &str, args: &[&str]) -> Result<CommandOutput, String> {
        let mut full = vec!["exec", "-w", &self.workspace_dir, &self.container_id, program];
        full.extend_from_slice(args);
        let out = Command::new(&self.cli)
            .args(&full)
            .output()
            .map_err(|e| format!("docker exec `{program}` failed: {e}"))?;
        Ok(CommandOutput {
            stdout: String::from_utf8_lossy(&out.stdout).to_string(),
            stderr: String::from_utf8_lossy(&out.stderr).to_string(),
            exit_code: out.status.code().unwrap_or(-1),
        })
    }
}
