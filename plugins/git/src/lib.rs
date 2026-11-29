//! Internal Source Control (Git) Plugin (`strata.git`).
//!
//! Full Git workflow routed cleanly through `WorkspaceFs::run_command("git", ...)`:
//! - Status (`git status --porcelain=v1 -b`) -> Staged Changes, Changes, Untracked
//! - Stage (`git add`), Unstage (`git reset HEAD`), Discard (`git checkout --`), Commit (`git commit -m`)
//! - Branch switcher & creator (`git branch`, `git checkout`)
//! - Stash list / push / pop
//! - Diff Viewer tab (`git diff HEAD -- <file>` parsed into red/green hunks)
//! - Gutter Diff Markers (`GitAdded` / `GitModified` / `GitDeleted`) pushed into open Slate buffers
//! - Inline Status Bar Git Blame (`git log -n 1 --format=...`) and Explorer `TIMELINE` commit history!

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use serde_json::{json, Value};
use strata_editor::{GutterMarker, GutterMarkerKind};
use slate_plugin_api::{
    Capability, ContributedActivityContainer, ContributedCommand, ContributedView,
    NotificationLevel, PluginActionButton, PluginContributes, PluginManifest, PluginViewNode,
    StudioPlugin,
};
use slate_workbench::{DiffLine, DiffLineKind, WorkbenchActionHook, WorkbenchState, WorkspaceFs};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitFileEntry {
    pub path: String,
    pub index_status: char,
    pub worktree_status: char,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCommitEntry {
    pub hash: String,
    pub author: String,
    pub relative_time: String,
    pub subject: String,
}

#[derive(Default)]
struct GitState {
    is_repo: bool,
    branch: String,
    staged: Vec<GitFileEntry>,
    unstaged: Vec<GitFileEntry>,
    branches: Vec<String>,
    stashes: Vec<String>,
    recent_commits: Vec<GitCommitEntry>,
    commit_message: String,
    new_branch_draft: String,
}

/// Internal Source Control (Git) plugin.
pub struct GitPlugin {
    inner: Arc<RwLock<GitState>>,
}

impl GitPlugin {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Arc::new(RwLock::new(GitState::default())),
        })
    }

    /// Refreshes live Git repository state via `WorkspaceFs::run_command("git", ...)`.
    pub fn refresh(&self, fs: &Arc<dyn WorkspaceFs>) -> HashMap<String, String> {
        let mut badges = HashMap::new();
        let Ok(out) = fs.run_command("git", &["status", "--porcelain=v1", "-b"]) else {
            if let Ok(mut st) = self.inner.write() {
                st.is_repo = false;
            }
            return badges;
        };
        if !out.success() {
            if let Ok(mut st) = self.inner.write() {
                st.is_repo = false;
            }
            return badges;
        }

        let mut branch = "HEAD".to_string();
        let mut staged = Vec::new();
        let mut unstaged = Vec::new();

        for line in out.stdout.lines() {
            if let Some(rest) = line.strip_prefix("## ") {
                let clean = rest
                    .strip_prefix("No commits yet on ")
                    .or_else(|| rest.strip_prefix("Initial commit on "))
                    .unwrap_or(rest);
                branch = clean
                    .split("...")
                    .next()
                    .unwrap_or(clean)
                    .trim()
                    .to_string();
                continue;
            }
            if line.len() < 4 {
                continue;
            }
            let bytes = line.as_bytes();
            let idx = bytes[0] as char;
            let wt = bytes[1] as char;
            let raw_path = line[3..].trim();
            let path = raw_path
                .split(" -> ")
                .last()
                .unwrap_or(raw_path)
                .trim_matches('"')
                .to_string();

            if idx == '?' && wt == '?' {
                badges.insert(path.clone(), "U".to_string());
                unstaged.push(GitFileEntry {
                    path,
                    index_status: '?',
                    worktree_status: '?',
                });
                continue;
            }

            if idx != ' ' && idx != '?' {
                badges.insert(path.clone(), idx.to_string());
                staged.push(GitFileEntry {
                    path: path.clone(),
                    index_status: idx,
                    worktree_status: wt,
                });
            }
            if wt != ' ' {
                badges.insert(path.clone(), wt.to_string());
                unstaged.push(GitFileEntry {
                    path,
                    index_status: idx,
                    worktree_status: wt,
                });
            }
        }

        let branches = fs
            .run_command("git", &["branch", "--format=%(refname:short)"])
            .ok()
            .filter(|o| o.success())
            .map(|o| {
                o.stdout
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        let stashes = fs
            .run_command("git", &["stash", "list", "-n", "10"])
            .ok()
            .filter(|o| o.success())
            .map(|o| o.stdout.lines().map(str::to_string).collect())
            .unwrap_or_default();

        let recent_commits = fs
            .run_command(
                "git",
                &["log", "-n", "15", "--pretty=format:%h\t%an\t%cr\t%s"],
            )
            .ok()
            .filter(|o| o.success())
            .map(|o| {
                o.stdout
                    .lines()
                    .filter_map(|l| {
                        let mut parts = l.splitn(4, '\t');
                        Some(GitCommitEntry {
                            hash: parts.next()?.to_string(),
                            author: parts.next()?.to_string(),
                            relative_time: parts.next()?.to_string(),
                            subject: parts.next()?.to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        if let Ok(mut st) = self.inner.write() {
            st.is_repo = true;
            st.branch = branch;
            st.staged = staged;
            st.unstaged = unstaged;
            st.branches = branches;
            st.stashes = stashes;
            st.recent_commits = recent_commits;
        }
        badges
    }

    pub fn active_branch(&self) -> Option<String> {
        let st = self.inner.read().ok()?;
        st.is_repo.then(|| st.branch.clone())
    }

    pub fn last_commit_summary(&self) -> Option<String> {
        let st = self.inner.read().ok()?;
        let c = st.recent_commits.first()?;
        Some(format!("{} ({})", c.author, c.relative_time))
    }

    /// Computes unified diff lines and gutter diff markers for `rel_path` against `HEAD`.
    pub fn diff_file(
        fs: &Arc<dyn WorkspaceFs>,
        rel_path: &str,
    ) -> (Vec<DiffLine>, Vec<GutterMarker>) {
        let mut diff_lines = Vec::new();
        let mut markers = Vec::new();

        let Ok(out) = fs.run_command("git", &["diff", "-U3", "HEAD", "--", rel_path]) else {
            return (diff_lines, markers);
        };
        let raw = if out.stdout.trim().is_empty() {
            // Possibly an untracked file: show all lines as added.
            if let Ok(text) = fs.read_file(rel_path) {
                for (i, line) in text.lines().enumerate() {
                    diff_lines.push(DiffLine {
                        kind: DiffLineKind::Added,
                        old_line: None,
                        new_line: Some(i + 1),
                        text: line.to_string(),
                    });
                    markers.push(GutterMarker {
                        line: i,
                        kind: GutterMarkerKind::GitAdded,
                        tooltip: Some("Untracked / Added".into()),
                    });
                }
            }
            return (diff_lines, markers);
        } else {
            out.stdout
        };

        let mut old_ln = 0usize;
        let mut new_ln = 0usize;
        for line in raw.lines() {
            if line.starts_with("diff ")
                || line.starts_with("index ")
                || line.starts_with("--- ")
                || line.starts_with("+++ ")
            {
                continue;
            }
            if let Some(hdr) = line.strip_prefix("@@ ") {
                // Parse `@@ -a,b +c,d @@`
                let parts: Vec<&str> = hdr.split_whitespace().collect();
                if let Some(o) = parts.first().and_then(|s| s.strip_prefix('-')) {
                    old_ln = o
                        .split(',')
                        .next()
                        .and_then(|n| n.parse().ok())
                        .unwrap_or(1);
                }
                if let Some(n) = parts.get(1).and_then(|s| s.strip_prefix('+')) {
                    new_ln = n
                        .split(',')
                        .next()
                        .and_then(|n| n.parse().ok())
                        .unwrap_or(1);
                }
                continue;
            }

            if let Some(added) = line.strip_prefix('+') {
                diff_lines.push(DiffLine {
                    kind: DiffLineKind::Added,
                    old_line: None,
                    new_line: Some(new_ln),
                    text: added.to_string(),
                });
                if new_ln > 0 {
                    markers.push(GutterMarker {
                        line: new_ln - 1,
                        kind: GutterMarkerKind::GitAdded,
                        tooltip: Some("Git: Added line".into()),
                    });
                }
                new_ln += 1;
            } else if let Some(removed) = line.strip_prefix('-') {
                diff_lines.push(DiffLine {
                    kind: DiffLineKind::Removed,
                    old_line: Some(old_ln),
                    new_line: None,
                    text: removed.to_string(),
                });
                if new_ln > 0 {
                    markers.push(GutterMarker {
                        line: new_ln.saturating_sub(1),
                        kind: GutterMarkerKind::GitDeleted,
                        tooltip: Some("Git: Deleted lines".into()),
                    });
                }
                old_ln += 1;
            } else {
                let ctx = line.strip_prefix(' ').unwrap_or(line);
                diff_lines.push(DiffLine {
                    kind: DiffLineKind::Context,
                    old_line: Some(old_ln),
                    new_line: Some(new_ln),
                    text: ctx.to_string(),
                });
                old_ln += 1;
                new_ln += 1;
            }
        }

        (diff_lines, markers)
    }

    /// Synchronizes branch, blame, and active editor gutter diff markers onto [`WorkbenchState`].
    pub fn sync_workbench(&self, wb: &mut WorkbenchState) -> HashMap<String, String> {
        let badges = self.refresh(&wb.workspace_fs);
        wb.git_branch = self.active_branch();
        wb.git_blame_line = self.last_commit_summary();
        wb.context_keys
            .set_bool("gitOpenRepo", wb.git_branch.is_some());

        if let (Some(path), Some(ed_h)) = (wb.active_file_path(), wb.active_code_handle()) {
            let (_, markers) = Self::diff_file(&wb.workspace_fs, &path);
            ed_h.with_decorations_mut(|d| d.set_gutter_markers("git", markers));
        }
        badges
    }

    /// Returns a [`WorkbenchActionHook`] handling all Git Source Control commands.
    pub fn action_hook(
        self: &Arc<Self>,
        on_badges: Arc<dyn Fn(HashMap<String, String>) + Send + Sync>,
    ) -> WorkbenchActionHook {
        let plugin = Arc::clone(self);
        Arc::new(move |wb: &mut WorkbenchState, cmd: &str, args: Value| -> Option<Result<Value, String>> {
            match cmd {
                "git.refresh" => {
                    let badges = plugin.sync_workbench(wb);
                    on_badges(badges);
                    Some(Ok(json!(true)))
                }
                "git.setCommitMessage" => {
                    if let Some(s) = args.as_str() {
                        if let Ok(mut st) = plugin.inner.write() {
                            st.commit_message = s.to_string();
                        }
                    }
                    Some(Ok(json!(true)))
                }
                "git.stage" => {
                    let path = args.as_str()?.to_string();
                    let res = wb.workspace_fs.run_command("git", &["add", "--", &path]);
                    let badges = plugin.sync_workbench(wb);
                    on_badges(badges);
                    Some(res.map(|_| json!(true)))
                }
                "git.unstage" => {
                    let path = args.as_str()?.to_string();
                    let res = wb
                        .workspace_fs
                        .run_command("git", &["reset", "HEAD", "--", &path]);
                    let badges = plugin.sync_workbench(wb);
                    on_badges(badges);
                    Some(res.map(|_| json!(true)))
                }
                "git.stageAll" => {
                    let res = wb.workspace_fs.run_command("git", &["add", "-A"]);
                    let badges = plugin.sync_workbench(wb);
                    on_badges(badges);
                    Some(res.map(|_| json!(true)))
                }
                "git.discard" => {
                    let path = args.as_str()?.to_string();
                    let res = wb
                        .workspace_fs
                        .run_command("git", &["checkout", "--", &path]);
                    let badges = plugin.sync_workbench(wb);
                    on_badges(badges);
                    Some(res.map(|_| json!(true)))
                }
                "git.commit" => {
                    let msg = plugin
                        .inner
                        .read()
                        .ok()
                        .map(|s| s.commit_message.trim().to_string())
                        .unwrap_or_default();
                    if msg.is_empty() {
                        wb.notify(
                            NotificationLevel::Warning,
                            "Enter a commit message first",
                            None,
                            "strata.git",
                        );
                        return Some(Err("Empty commit message".into()));
                    }
                    let res = wb.workspace_fs.run_command("git", &["commit", "-m", &msg]);
                    match res {
                        Ok(out) if out.success() => {
                            if let Ok(mut st) = plugin.inner.write() {
                                st.commit_message.clear();
                            }
                            let badges = plugin.sync_workbench(wb);
                            on_badges(badges);
                            wb.log_output("Git", &format!("Committed: {msg}"));
                            wb.notify(
                                NotificationLevel::Info,
                                format!("Committed: {msg}"),
                                None,
                                "strata.git",
                            );
                            Some(Ok(json!(true)))
                        }
                        Ok(out) => {
                            let err = out.stderr.trim().to_string();
                            wb.notify(NotificationLevel::Error, "Git commit failed", Some(err.clone()), "strata.git");
                            Some(Err(err))
                        }
                        Err(e) => Some(Err(e)),
                    }
                }
                "git.openDiff" => {
                    let path = args.as_str()?.to_string();
                    let (lines, _) = Self::diff_file(&wb.workspace_fs, &path);
                    wb.open_diff_tab(
                        format!("{path} (Working Tree)"),
                        path,
                        "HEAD".to_string(),
                        "Working Tree".to_string(),
                        lines,
                    );
                    Some(Ok(json!(true)))
                }
                "git.checkoutBranch" => {
                    let branch = args.as_str()?.to_string();
                    let res = wb.workspace_fs.run_command("git", &["checkout", &branch]);
                    let badges = plugin.sync_workbench(wb);
                    on_badges(badges);
                    Some(res.map(|_| json!(branch)))
                }
                "git.setNewBranchDraft" => {
                    if let Some(s) = args.as_str() {
                        if let Ok(mut st) = plugin.inner.write() {
                            st.new_branch_draft = s.to_string();
                        }
                    }
                    Some(Ok(json!(true)))
                }
                "git.createBranch" => {
                    let name = plugin
                        .inner
                        .read()
                        .ok()
                        .map(|s| s.new_branch_draft.trim().to_string())
                        .unwrap_or_default();
                    if name.is_empty() {
                        return Some(Ok(json!(false)));
                    }
                    let res = wb.workspace_fs.run_command("git", &["checkout", "-b", &name]);
                    if let Ok(mut st) = plugin.inner.write() {
                        st.new_branch_draft.clear();
                    }
                    let badges = plugin.sync_workbench(wb);
                    on_badges(badges);
                    Some(res.map(|_| json!(name)))
                }
                "git.stashPush" => {
                    let res = wb.workspace_fs.run_command("git", &["stash", "push"]);
                    let badges = plugin.sync_workbench(wb);
                    on_badges(badges);
                    Some(res.map(|_| json!(true)))
                }
                "git.stashPop" => {
                    let res = wb.workspace_fs.run_command("git", &["stash", "pop"]);
                    let badges = plugin.sync_workbench(wb);
                    on_badges(badges);
                    Some(res.map(|_| json!(true)))
                }
                _ => None,
            }
        })
    }
}

impl StudioPlugin for GitPlugin {
    fn manifest(&self) -> PluginManifest {
        let mut m = PluginManifest::builtin(
            "strata.git",
            "Source Control",
            "Git status, staging, commits, branches, stashes, blame, diff viewer, and timeline.",
        );
        m.capabilities = vec![
            Capability::FsReadWorkspace,
            Capability::ProcessSpawn,
            Capability::EditorDecorations,
            Capability::SidebarViews,
            Capability::StatusBar,
            Capability::Commands,
        ];
        m.contributes = PluginContributes {
            activity_containers: vec![ContributedActivityContainer {
                id: "scm".to_string(),
                title: "Source Control".to_string(),
                icon: "source-control".to_string(),
                order: 2,
            }],
            views: vec![
                ContributedView {
                    id: "scm.changes".to_string(),
                    container_id: "scm".to_string(),
                    title: "CHANGES".to_string(),
                    order: 0,
                    when: None,
                    default_collapsed: false,
                },
                ContributedView {
                    id: "scm.graph".to_string(),
                    container_id: "scm".to_string(),
                    title: "GRAPH".to_string(),
                    order: 1,
                    when: None,
                    default_collapsed: false,
                },
                ContributedView {
                    id: "scm.branches".to_string(),
                    container_id: "scm".to_string(),
                    title: "BRANCHES & STASHES".to_string(),
                    order: 2,
                    when: None,
                    default_collapsed: true,
                },
                ContributedView {
                    id: "explorer.timeline".to_string(),
                    container_id: "explorer".to_string(),
                    title: "TIMELINE".to_string(),
                    order: 2,
                    when: None,
                    default_collapsed: true,
                },
            ],
            commands: vec![
                ContributedCommand {
                    id: "git.refresh".into(),
                    title: "Refresh Status".into(),
                    category: Some("Git".into()),
                    icon: Some("refresh".into()),
                    when: None,
                },
                ContributedCommand {
                    id: "git.stageAll".into(),
                    title: "Stage All Changes".into(),
                    category: Some("Git".into()),
                    icon: Some("add".into()),
                    when: None,
                },
                ContributedCommand {
                    id: "git.commit".into(),
                    title: "Commit Staged Changes".into(),
                    category: Some("Git".into()),
                    icon: Some("check".into()),
                    when: None,
                },
            ],
            ..PluginContributes::default()
        };
        m
    }

    fn activity_badge(&self) -> Option<String> {
        let st = self.inner.read().ok()?;
        let total = st.staged.len() + st.unstaged.len();
        (total > 0).then(|| total.to_string())
    }

    fn render_view(&self, view_id: &str) -> Option<PluginViewNode> {
        let st = self.inner.read().ok()?;
        match view_id {
            "scm.changes" => {
                if !st.is_repo {
                    return Some(PluginViewNode::EmptyState {
                        title: "No Git Repository Detected".into(),
                        subtitle: Some("Open a folder containing a .git directory.".into()),
                        action_label: Some("Refresh".into()),
                        action_command: Some("git.refresh".into()),
                    });
                }

                let mut kids = vec![
                    PluginViewNode::Input {
                        id: "git-commit-message".into(),
                        placeholder: format!("Message (branch: {})", st.branch),
                        value: st.commit_message.clone(),
                        change_command: Some("git.setCommitMessage".into()),
                        submit_command: Some("git.commit".into()),
                    },
                    PluginViewNode::Row {
                        gap: 6,
                        padding: 0,
                        children: vec![
                            PluginViewNode::Button {
                                label: "Commit".into(),
                                codicon: Some("check".into()),
                                primary: true,
                                command: "git.commit".into(),
                                args: json!(null),
                                tooltip: Some("Commit staged changes".into()),
                            },
                            PluginViewNode::Button {
                                label: "Stage".into(),
                                codicon: Some("add".into()),
                                primary: false,
                                command: "git.stageAll".into(),
                                args: json!(null),
                                tooltip: Some("Stage all working tree changes".into()),
                            },
                            PluginViewNode::Button {
                                label: "Sync".into(),
                                codicon: Some("refresh".into()),
                                primary: false,
                                command: "git.refresh".into(),
                                args: json!(null),
                                tooltip: Some("Refresh Git status".into()),
                            },
                        ],
                    },
                ];

                if !st.staged.is_empty() {
                    kids.push(PluginViewNode::Text {
                        text: format!("STAGED CHANGES ({})", st.staged.len()),
                        muted: true,
                        mono: false,
                        bold: true,
                        color: None,
                    });
                    for f in &st.staged {
                        kids.push(PluginViewNode::TreeItem {
                            id: format!("git-staged:{}", f.path),
                            label: f.path.clone(),
                            description: None,
                            codicon: None,
                            file_icon_path: Some(f.path.clone()),
                            is_dir: false,
                            depth: 0,
                            expandable: false,
                            expanded: false,
                            selected: false,
                            dimmed: false,
                            label_color: Some("#73c991".into()),
                            badge: Some(f.index_status.to_string()),
                            badge_color: Some("#73c991".into()),
                            click_command: Some("git.openDiff".into()),
                            click_args: json!(f.path),
                            actions: vec![PluginActionButton::new(
                                "remove",
                                "Unstage",
                                "git.unstage",
                                json!(f.path),
                            )],
                        });
                    }
                }

                kids.push(PluginViewNode::Text {
                    text: format!("CHANGES ({})", st.unstaged.len()),
                    muted: true,
                    mono: false,
                    bold: true,
                    color: None,
                });
                if st.unstaged.is_empty() && st.staged.is_empty() {
                    kids.push(PluginViewNode::Text {
                        text: "Working tree clean.".into(),
                        muted: true,
                        mono: false,
                        bold: false,
                        color: None,
                    });
                } else {
                    for f in &st.unstaged {
                        let code = if f.worktree_status == '?' {
                            "U".to_string()
                        } else {
                            f.worktree_status.to_string()
                        };
                        let col = if code == "U" { "#73c991" } else { "#e2c08d" };
                        kids.push(PluginViewNode::TreeItem {
                            id: format!("git-wt:{}", f.path),
                            label: f.path.clone(),
                            description: None,
                            codicon: None,
                            file_icon_path: Some(f.path.clone()),
                            is_dir: false,
                            depth: 0,
                            expandable: false,
                            expanded: false,
                            selected: false,
                            dimmed: false,
                            label_color: Some(col.into()),
                            badge: Some(code),
                            badge_color: Some(col.into()),
                            click_command: Some("git.openDiff".into()),
                            click_args: json!(f.path),
                            actions: vec![
                                PluginActionButton::new(
                                    "diff",
                                    "Open Diff",
                                    "git.openDiff",
                                    json!(f.path),
                                ),
                                PluginActionButton::new(
                                    "discard",
                                    "Discard Changes",
                                    "git.discard",
                                    json!(f.path),
                                ),
                                PluginActionButton::new(
                                    "add",
                                    "Stage File",
                                    "git.stage",
                                    json!(f.path),
                                ),
                            ],
                        });
                    }
                }

                Some(PluginViewNode::Column {
                    gap: 6,
                    padding: 8,
                    children: kids,
                })
            }
            "scm.graph" => {
                if !st.is_repo || st.recent_commits.is_empty() {
                    return Some(PluginViewNode::Text {
                        text: "No commits in repository graph yet.".into(),
                        muted: true,
                        mono: false,
                        bold: false,
                        color: None,
                    });
                }
                let mut kids = Vec::new();
                for (idx, c) in st.recent_commits.iter().take(12).enumerate() {
                    let is_head = idx == 0;
                    let rail = if is_head { "●" } else { "│ ●" };
                    let badge = if is_head && !st.branch.is_empty() {
                        Some(st.branch.clone())
                    } else {
                        Some(c.hash.clone())
                    };
                    let badge_color = if is_head {
                        Some("#3794ff".into())
                    } else {
                        Some("#858585".into())
                    };
                    kids.push(PluginViewNode::TreeItem {
                        id: format!("git-graph:{}", c.hash),
                        label: format!("{rail}  {}", c.subject),
                        description: Some(format!("{} · {}", c.author, c.relative_time)),
                        codicon: None,
                        file_icon_path: None,
                        is_dir: false,
                        depth: 0,
                        expandable: false,
                        expanded: false,
                        selected: is_head,
                        dimmed: false,
                        label_color: if is_head {
                            Some("#ffffff".into())
                        } else {
                            None
                        },
                        badge,
                        badge_color,
                        click_command: None,
                        click_args: Value::Null,
                        actions: Vec::new(),
                    });
                }
                Some(PluginViewNode::Column {
                    gap: 1,
                    padding: 4,
                    children: kids,
                })
            }
            "scm.branches" => {
                let mut kids = vec![
                    PluginViewNode::Row {
                        gap: 4,
                        padding: 0,
                        children: vec![
                            PluginViewNode::Input {
                                id: "git-new-branch".into(),
                                placeholder: "New branch name...".into(),
                                value: st.new_branch_draft.clone(),
                                change_command: Some("git.setNewBranchDraft".into()),
                                submit_command: Some("git.createBranch".into()),
                            },
                            PluginViewNode::Button {
                                label: "+".into(),
                                codicon: None,
                                primary: false,
                                command: "git.createBranch".into(),
                                args: json!(null),
                                tooltip: Some("Create & checkout branch".into()),
                            },
                        ],
                    },
                    PluginViewNode::Row {
                        gap: 6,
                        padding: 0,
                        children: vec![
                            PluginViewNode::Button {
                                label: "Stash".into(),
                                codicon: None,
                                primary: false,
                                command: "git.stashPush".into(),
                                args: json!(null),
                                tooltip: Some("Stash changes".into()),
                            },
                            PluginViewNode::Button {
                                label: "Pop Stash".into(),
                                codicon: None,
                                primary: false,
                                command: "git.stashPop".into(),
                                args: json!(null),
                                tooltip: Some("Pop latest stash".into()),
                            },
                        ],
                    },
                ];

                for br in &st.branches {
                    let is_cur = *br == st.branch;
                    kids.push(PluginViewNode::TreeItem {
                        id: format!("git-branch:{br}"),
                        label: br.clone(),
                        description: if is_cur { Some("current".into()) } else { None },
                        codicon: Some("git-branch".into()),
                        file_icon_path: None,
                        is_dir: false,
                        depth: 0,
                        expandable: false,
                        expanded: false,
                        selected: is_cur,
                        dimmed: false,
                        label_color: None,
                        badge: if is_cur { Some("✓".into()) } else { None },
                        badge_color: Some("#73c991".into()),
                        click_command: Some("git.checkoutBranch".into()),
                        click_args: json!(br),
                        actions: Vec::new(),
                    });
                }

                for (i, stash) in st.stashes.iter().enumerate() {
                    kids.push(PluginViewNode::TreeItem {
                        id: format!("git-stash:{i}"),
                        label: stash.clone(),
                        description: None,
                        codicon: Some("archive".into()),
                        file_icon_path: None,
                        is_dir: false,
                        depth: 0,
                        expandable: false,
                        expanded: false,
                        selected: false,
                        dimmed: false,
                        label_color: None,
                        badge: None,
                        badge_color: None,
                        click_command: None,
                        click_args: Value::Null,
                        actions: Vec::new(),
                    });
                }

                Some(PluginViewNode::Column {
                    gap: 4,
                    padding: 8,
                    children: kids,
                })
            }
            "explorer.timeline" => {
                let mut kids = Vec::new();
                for c in &st.recent_commits {
                    kids.push(PluginViewNode::TreeItem {
                        id: format!("commit:{}", c.hash),
                        label: c.subject.clone(),
                        description: Some(format!("{} · {}", c.author, c.relative_time)),
                        codicon: Some("git-commit".into()),
                        file_icon_path: None,
                        is_dir: false,
                        depth: 0,
                        expandable: false,
                        expanded: false,
                        selected: false,
                        dimmed: false,
                        label_color: None,
                        badge: Some(c.hash.clone()),
                        badge_color: Some("#858585".into()),
                        click_command: None,
                        click_args: Value::Null,
                        actions: Vec::new(),
                    });
                }
                if kids.is_empty() {
                    kids.push(PluginViewNode::Text {
                        text: "No git history available.".into(),
                        muted: true,
                        mono: false,
                        bold: false,
                        color: None,
                    });
                }
                Some(PluginViewNode::Column {
                    gap: 0,
                    padding: 2,
                    children: kids,
                })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_git_repo_status_stage_commit_diff_and_branch() {
        let tmp = std::env::temp_dir().join(format!("strata_git_plugin_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let mut wb = WorkbenchState::new(&tmp);
        wb.workspace_fs.run_command("git", &["init", "-b", "main"]).unwrap();
        wb.workspace_fs.run_command("git", &["config", "user.email", "test@strata.dev"]).unwrap();
        wb.workspace_fs.run_command("git", &["config", "user.name", "Strata Tester"]).unwrap();

        std::fs::write(tmp.join("app.rs"), "fn main() {\n    println!(\"v1\");\n}\n").unwrap();

        let git = GitPlugin::new();
        wb.register_plugin(git.clone());
        wb.action_hooks.push(git.action_hook(Arc::new(|_| {})));

        let badges = git.sync_workbench(&mut wb);
        assert_eq!(badges.get("app.rs").map(String::as_str), Some("U"));
        assert_eq!(wb.git_branch.as_deref(), Some("main"));

        // Stage and commit
        wb.execute_command("git.stage", json!("app.rs")).unwrap();
        wb.execute_command("git.setCommitMessage", json!("Initial commit")).unwrap();
        wb.execute_command("git.commit", Value::Null).unwrap();

        // Modify file and open diff tab
        std::fs::write(tmp.join("app.rs"), "fn main() {\n    println!(\"v2\");\n}\n").unwrap();
        let badges2 = git.sync_workbench(&mut wb);
        assert_eq!(badges2.get("app.rs").map(String::as_str), Some("M"));
        assert_eq!(git.activity_badge().as_deref(), Some("1"));

        wb.execute_command("git.openDiff", json!("app.rs")).unwrap();
        let has_diff = wb.groups[wb.active_group]
            .tabs
            .iter()
            .any(|t| matches!(t.content, slate_workbench::TabContent::Diff { .. }));
        assert!(has_diff);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
