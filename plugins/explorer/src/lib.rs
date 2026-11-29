//! Internal File Explorer Plugin (`strata.explorer`).
//!
//! Renders the real workspace file tree via `WorkspaceFs`, with expand/collapse folders,
//! colored file icons, `.gitignore` dimming, Git status badges (`M`, `U`, `A`, `D`, folder `•`),
//! and inline New File / New Folder / Delete / Refresh actions.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};

use serde_json::{json, Value};
use slate_plugin_api::{
    Capability, ContributedActivityContainer, ContributedCommand, ContributedView,
    PluginActionButton, PluginContributes, PluginManifest, PluginViewNode, StudioPlugin,
};
use slate_workbench::{FsEntryKind, WorkbenchActionHook, WorkbenchState, WorkspaceFs};

#[derive(Default)]
struct ExplorerInner {
    expanded_dirs: HashSet<String>,
    selected_path: Option<String>,
    git_badges: HashMap<String, String>,
    ignored_names: HashSet<String>,
    new_item_mode: Option<bool>, // Some(false) = new file, Some(true) = new folder
    new_item_draft: String,
    rename_target: Option<String>,
    rename_draft: String,
    workspace_label: String,
}

/// Internal File Explorer plugin powered purely by `WorkspaceFs`.
pub struct ExplorerPlugin {
    fs: Arc<RwLock<Arc<dyn WorkspaceFs>>>,
    inner: Arc<RwLock<ExplorerInner>>,
}

impl ExplorerPlugin {
    pub fn new(fs: Arc<dyn WorkspaceFs>) -> Arc<Self> {
        let mut inner = ExplorerInner {
            workspace_label: fs.display_label(),
            ..ExplorerInner::default()
        };
        inner.expanded_dirs.insert(String::new());
        // Pre-expand top-level `crates` and `apps` if present for instant VS Code ergonomics.
        for candidate in ["crates", "src", "apps"] {
            if fs.exists(candidate) {
                inner.expanded_dirs.insert(candidate.to_string());
            }
        }
        Self::load_gitignore(&fs, &mut inner.ignored_names);
        Arc::new(Self {
            fs: Arc::new(RwLock::new(fs)),
            inner: Arc::new(RwLock::new(inner)),
        })
    }

    /// Updates the underlying `WorkspaceFs` when attaching to or detaching from a Remote Container.
    pub fn set_fs(&self, fs: Arc<dyn WorkspaceFs>) {
        let label = fs.display_label();
        if let Ok(mut guard) = self.fs.write() {
            *guard = fs.clone();
        }
        if let Ok(mut inner) = self.inner.write() {
            inner.workspace_label = label;
            inner.expanded_dirs.clear();
            inner.expanded_dirs.insert(String::new());
            inner.ignored_names.clear();
            Self::load_gitignore(&fs, &mut inner.ignored_names);
        }
    }

    /// Updates per-file Git badges (`"M"`, `"U"`, `"A"`, `"D"`) pushed by `slate_plugin_git`.
    pub fn set_git_badges(&self, badges: HashMap<String, String>) {
        if let Ok(mut inner) = self.inner.write() {
            inner.git_badges = badges;
        }
    }

    fn load_gitignore(fs: &Arc<dyn WorkspaceFs>, ignored: &mut HashSet<String>) {
        for base in [".git", "target", "node_modules", ".DS_Store"] {
            ignored.insert(base.to_string());
        }
        if let Ok(content) = fs.read_file(".gitignore") {
            for line in content.lines() {
                let t = line.trim().trim_matches('/');
                if !t.is_empty() && !t.starts_with('#') {
                    ignored.insert(t.to_string());
                }
            }
        }
    }

    fn parent_prefix(args: &Value, wb: &WorkbenchState) -> String {
        let Some(p) = args.as_str() else {
            return String::new();
        };
        if p.is_empty() {
            return String::new();
        }
        // If `p` is an existing directory, create inside it; otherwise in its parent folder.
        if wb.workspace_fs.list_dir(p).is_ok() {
            format!("{p}/")
        } else if let Some((parent, _)) = p.rsplit_once('/') {
            format!("{parent}/")
        } else {
            String::new()
        }
    }

    /// Returns a [`WorkbenchActionHook`] handling Explorer commands that interact with [`WorkbenchState`].
    pub fn action_hook(self: &Arc<Self>) -> WorkbenchActionHook {
        let plugin = Arc::clone(self);
        Arc::new(move |wb: &mut WorkbenchState, cmd: &str, args: Value| -> Option<Result<Value, String>> {
            match cmd {
                "explorer.toggleDir" => {
                    let dir = args.as_str()?.to_string();
                    if let Ok(mut inner) = plugin.inner.write() {
                        if !inner.expanded_dirs.remove(&dir) {
                            inner.expanded_dirs.insert(dir.clone());
                        }
                        inner.selected_path = Some(dir);
                    }
                    Some(Ok(json!(true)))
                }
                "explorer.openFile" => {
                    let path = args.as_str()?.to_string();
                    if let Ok(mut inner) = plugin.inner.write() {
                        inner.selected_path = Some(path.clone());
                    }
                    Some(wb.open_file(&path).map(|_| json!(path)))
                }
                "explorer.startNewFile" | "explorer.newFile" => {
                    let prefix = Self::parent_prefix(&args, wb);
                    if let Ok(mut inner) = plugin.inner.write() {
                        inner.rename_target = None;
                        inner.new_item_mode = Some(false);
                        inner.new_item_draft = prefix;
                    }
                    Some(Ok(json!(true)))
                }
                "explorer.startNewFolder" | "explorer.newFolder" => {
                    let prefix = Self::parent_prefix(&args, wb);
                    if let Ok(mut inner) = plugin.inner.write() {
                        inner.rename_target = None;
                        inner.new_item_mode = Some(true);
                        inner.new_item_draft = prefix;
                    }
                    Some(Ok(json!(true)))
                }
                "explorer.updateDraft" => {
                    if let Some(s) = args.as_str() {
                        if let Ok(mut inner) = plugin.inner.write() {
                            inner.new_item_draft = s.to_string();
                        }
                    }
                    Some(Ok(json!(true)))
                }
                "explorer.commitNewItem" => {
                    let (mode, draft) = {
                        let Ok(mut inner) = plugin.inner.write() else {
                            return Some(Err("lock poisoned".into()));
                        };
                        let m = inner.new_item_mode.take();
                        let d = std::mem::take(&mut inner.new_item_draft);
                        (m, d.trim().to_string())
                    };
                    if let Some(is_dir) = mode {
                        if !draft.is_empty() {
                            let res = if is_dir {
                                wb.workspace_fs.mkdir_all(&draft)
                            } else {
                                wb.workspace_fs
                                    .write_file(&draft, "")
                                    .and_then(|_| wb.open_file(&draft))
                            };
                            wb.refresh_quick_open_index();
                            return Some(res.map(|_| json!(draft)));
                        }
                    }
                    Some(Ok(json!(false)))
                }
                "explorer.rename" => {
                    let target = args
                        .as_str()
                        .map(str::to_string)
                        .or_else(|| plugin.inner.read().ok()?.selected_path.clone());
                    if let Some(t) = target {
                        if let Ok(mut inner) = plugin.inner.write() {
                            inner.new_item_mode = None;
                            inner.rename_target = Some(t.clone());
                            inner.rename_draft = t;
                        }
                    }
                    Some(Ok(json!(true)))
                }
                "explorer.updateRenameDraft" => {
                    if let Some(s) = args.as_str() {
                        if let Ok(mut inner) = plugin.inner.write() {
                            inner.rename_draft = s.to_string();
                        }
                    }
                    Some(Ok(json!(true)))
                }
                "explorer.commitRename" => {
                    let (old, new_path) = {
                        let Ok(mut inner) = plugin.inner.write() else {
                            return Some(Err("lock poisoned".into()));
                        };
                        let old = inner.rename_target.take();
                        let np = std::mem::take(&mut inner.rename_draft).trim().to_string();
                        (old, np)
                    };
                    if let Some(old_p) = old {
                        if !new_path.is_empty() && new_path != old_p {
                            let res = wb.workspace_fs.rename(&old_p, &new_path);
                            wb.refresh_quick_open_index();
                            return Some(res.map(|_| json!(new_path)));
                        }
                    }
                    Some(Ok(json!(false)))
                }
                "explorer.deletePath" | "explorer.delete" => {
                    let path = args.as_str()?.to_string();
                    let res = wb.workspace_fs.delete(&path);
                    wb.refresh_quick_open_index();
                    Some(res.map(|_| json!(true)))
                }
                "explorer.collapseAll" => {
                    if let Ok(mut inner) = plugin.inner.write() {
                        inner.expanded_dirs.clear();
                        inner.expanded_dirs.insert(String::new());
                    }
                    Some(Ok(json!(true)))
                }
                "explorer.refresh" => {
                    plugin.set_fs(Arc::clone(&wb.workspace_fs));
                    wb.refresh_quick_open_index();
                    Some(Ok(json!(true)))
                }
                _ => None,
            }
        })
    }

    fn build_tree_rows(
        &self,
        fs: &Arc<dyn WorkspaceFs>,
        inner: &ExplorerInner,
        rel_dir: &str,
        depth: u8,
        out: &mut Vec<PluginViewNode>,
    ) {
        if depth > 6 || out.len() > 260 {
            return;
        }
        let Ok(entries) = fs.list_dir(rel_dir) else {
            return;
        };
        for entry in entries {
            if entry.name == ".git" {
                continue;
            }
            let is_dir = entry.kind == FsEntryKind::Directory;
            let expanded = is_dir && inner.expanded_dirs.contains(&entry.rel_path);
            let dimmed = inner.ignored_names.contains(&entry.name);
            let selected = inner.selected_path.as_deref() == Some(entry.rel_path.as_str());

            let (badge, badge_color, label_color) = if let Some(st) = inner.git_badges.get(&entry.rel_path) {
                let col = match st.as_str() {
                    "U" | "A" => "#73c991",
                    "D" => "#c74e39",
                    _ => "#e2c08d",
                };
                (Some(st.clone()), Some(col.to_string()), Some(col.to_string()))
            } else if is_dir {
                let prefix = format!("{}/", entry.rel_path);
                let has_dirty_child = inner.git_badges.keys().any(|k| k.starts_with(&prefix));
                if has_dirty_child {
                    (Some("●".to_string()), Some("#e2c08d".to_string()), None)
                } else {
                    (None, None, None)
                }
            } else {
                (None, None, None)
            };

            let (click_cmd, click_args) = if is_dir {
                (Some("explorer.toggleDir".to_string()), json!(entry.rel_path))
            } else {
                (Some("explorer.openFile".to_string()), json!(entry.rel_path))
            };

            out.push(PluginViewNode::TreeItem {
                id: format!("fs:{}", entry.rel_path),
                label: entry.name,
                description: None,
                codicon: None,
                file_icon_path: Some(entry.rel_path.clone()),
                is_dir,
                depth,
                expandable: is_dir,
                expanded,
                selected,
                dimmed,
                label_color,
                badge,
                badge_color,
                click_command: click_cmd,
                click_args,
                actions: Vec::new(),
            });

            if expanded {
                self.build_tree_rows(fs, inner, &entry.rel_path, depth + 1, out);
            }
        }
    }
}

impl StudioPlugin for ExplorerPlugin {
    fn manifest(&self) -> PluginManifest {
        let mut m = PluginManifest::builtin(
            "strata.explorer",
            "Explorer",
            "Workspace file explorer with file icons, git badges, and file operations.",
        );
        m.capabilities = vec![
            Capability::FsReadWorkspace,
            Capability::FsWriteWorkspace,
            Capability::SidebarViews,
            Capability::Commands,
        ];
        m.contributes = PluginContributes {
            activity_containers: vec![ContributedActivityContainer {
                id: "explorer".to_string(),
                title: "Explorer".to_string(),
                icon: "files".to_string(),
                order: 0,
            }],
            views: vec![ContributedView {
                id: "explorer.files".to_string(),
                container_id: "explorer".to_string(),
                title: "WORKSPACE".to_string(),
                order: 0,
                when: None,
                default_collapsed: false,
            }],
            commands: vec![
                ContributedCommand {
                    id: "explorer.refresh".into(),
                    title: "Refresh Explorer".into(),
                    category: Some("File".into()),
                    icon: Some("refresh".into()),
                    when: None,
                },
                ContributedCommand {
                    id: "explorer.collapseAll".into(),
                    title: "Collapse Folders in Explorer".into(),
                    category: Some("File".into()),
                    icon: Some("collapse-all".into()),
                    when: None,
                },
            ],
            ..PluginContributes::default()
        };
        m
    }

    fn render_view(&self, view_id: &str) -> Option<PluginViewNode> {
        if view_id != "explorer.files" {
            return None;
        }
        let fs = self.fs.read().ok()?.clone();
        let inner = self.inner.read().ok()?;

        let mut rows = vec![PluginViewNode::Row {
            gap: 2,
            padding: 4,
            children: vec![
                PluginViewNode::Text {
                    text: inner.workspace_label.to_ascii_uppercase(),
                    muted: false,
                    mono: false,
                    bold: true,
                    color: None,
                },
                PluginViewNode::Button {
                    label: String::new(),
                    codicon: Some("new-file".into()),
                    primary: false,
                    command: "explorer.startNewFile".into(),
                    args: json!(null),
                    tooltip: Some("New File...".into()),
                },
                PluginViewNode::Button {
                    label: String::new(),
                    codicon: Some("new-folder".into()),
                    primary: false,
                    command: "explorer.startNewFolder".into(),
                    args: json!(null),
                    tooltip: Some("New Folder...".into()),
                },
                PluginViewNode::Button {
                    label: String::new(),
                    codicon: Some("refresh".into()),
                    primary: false,
                    command: "explorer.refresh".into(),
                    args: json!(null),
                    tooltip: Some("Refresh Explorer".into()),
                },
                PluginViewNode::Button {
                    label: String::new(),
                    codicon: Some("collapse-all".into()),
                    primary: false,
                    command: "explorer.collapseAll".into(),
                    args: json!(null),
                    tooltip: Some("Collapse Folders in Explorer".into()),
                },
            ],
        }];

        if let Some(is_dir) = inner.new_item_mode {
            rows.push(PluginViewNode::Row {
                gap: 4,
                padding: 4,
                children: vec![PluginViewNode::Input {
                    id: "explorer-new-item-input".into(),
                    placeholder: if is_dir {
                        "New folder path (Enter)...".into()
                    } else {
                        "New file path (Enter)...".into()
                    },
                    value: inner.new_item_draft.clone(),
                    change_command: Some("explorer.updateDraft".into()),
                    submit_command: Some("explorer.commitNewItem".into()),
                }],
            });
        }

        if let Some(target) = &inner.rename_target {
            rows.push(PluginViewNode::Row {
                gap: 4,
                padding: 4,
                children: vec![PluginViewNode::Input {
                    id: "explorer-rename-input".into(),
                    placeholder: format!("Rename {target} (Enter)..."),
                    value: inner.rename_draft.clone(),
                    change_command: Some("explorer.updateRenameDraft".into()),
                    submit_command: Some("explorer.commitRename".into()),
                }],
            });
        }

        let _ = PluginActionButton::new("refresh", "Refresh", "explorer.refresh", json!(null));
        self.build_tree_rows(&fs, &inner, "", 0, &mut rows);

        Some(PluginViewNode::Column {
            gap: 0,
            padding: 0,
            children: rows,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explorer_lists_and_creates_files() {
        let tmp = std::env::temp_dir().join(format!("strata_explorer_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("src")).unwrap();
        std::fs::write(tmp.join("src/main.rs"), "fn main() {}\n").unwrap();

        let mut wb = WorkbenchState::new(&tmp);
        let explorer = ExplorerPlugin::new(wb.workspace_fs.clone());
        wb.register_plugin(explorer.clone());
        wb.action_hooks.push(explorer.action_hook());

        // Verify tree renders root items
        let view = explorer.render_view("explorer.files").expect("tree view");
        let json_str = serde_json::to_string(&view).unwrap();
        assert!(json_str.contains("src"));

        // Create a new file via Explorer command
        wb.execute_command("explorer.startNewFile", Value::Null).unwrap();
        wb.execute_command("explorer.updateDraft", json!("hello.txt")).unwrap();
        wb.execute_command("explorer.commitNewItem", Value::Null).unwrap();
        assert!(tmp.join("hello.txt").exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
