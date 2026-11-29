//! Internal Workspace Search & Replace Plugin (`strata.search`).
//!
//! Performs fast multi-file literal & regex search across `WorkspaceFs`, with case sensitivity,
//! regex mode, match preview snippets, click-to-jump `file:line:col`, and Workspace Replace All.

use std::sync::{Arc, RwLock};

use regex::RegexBuilder;
use serde_json::{json, Value};
use slate_plugin_api::{
    Capability, ContributedActivityContainer, ContributedCommand, ContributedView,
    NotificationLevel, PluginContributes, PluginManifest, PluginViewNode, StudioPlugin,
};
use slate_workbench::{FsEntryKind, WorkbenchActionHook, WorkbenchState, WorkspaceFs};

#[derive(Debug, Clone)]
pub struct WorkspaceSearchMatch {
    pub rel_path: String,
    pub line: usize,
    pub col: usize,
    pub preview: String,
}

#[derive(Default)]
struct SearchState {
    query: String,
    replacement: String,
    case_sensitive: bool,
    whole_word: bool,
    use_regex: bool,
    preserve_case: bool,
    replace_expanded: bool,
    details_expanded: bool,
    include_glob: String,
    exclude_glob: String,
    results: Vec<WorkspaceSearchMatch>,
    files_scanned: usize,
    error: Option<String>,
}

fn preserve_case_replace(matched: &str, replacement: &str) -> String {
    if matched.is_empty() || replacement.is_empty() {
        return replacement.to_string();
    }
    let all_upper = matched.chars().any(|c| c.is_alphabetic())
        && matched
            .chars()
            .filter(|c| c.is_alphabetic())
            .all(|c| c.is_uppercase());
    if all_upper {
        return replacement.to_uppercase();
    }
    let all_lower = matched.chars().any(|c| c.is_alphabetic())
        && matched
            .chars()
            .filter(|c| c.is_alphabetic())
            .all(|c| c.is_lowercase());
    if all_lower {
        return replacement.to_lowercase();
    }
    if matched
        .chars()
        .next()
        .is_some_and(|c| c.is_uppercase())
    {
        let mut chars = replacement.chars();
        if let Some(first) = chars.next() {
            return format!("{}{}", first.to_uppercase(), chars.as_str());
        }
    }
    replacement.to_string()
}

fn matches_glob_filter(rel_path: &str, filter: &str) -> bool {
    let trimmed = filter.trim();
    if trimmed.is_empty() {
        return true;
    }
    for part in trimmed.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let clean = part.trim_start_matches("**/").trim_start_matches('*');
        if clean.is_empty() || rel_path.contains(clean) || rel_path.ends_with(clean) {
            return true;
        }
    }
    false
}

/// Internal multi-file Workspace Search & Replace plugin.
pub struct SearchPlugin {
    inner: Arc<RwLock<SearchState>>,
}

impl SearchPlugin {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Arc::new(RwLock::new(SearchState::default())),
        })
    }

    pub fn run_search(&self, fs: &Arc<dyn WorkspaceFs>) -> usize {
        let (query, case_sensitive, whole_word, use_regex, include_glob, exclude_glob) = {
            let Ok(st) = self.inner.read() else {
                return 0;
            };
            (
                st.query.clone(),
                st.case_sensitive,
                st.whole_word,
                st.use_regex,
                st.include_glob.clone(),
                st.exclude_glob.clone(),
            )
        };

        if query.trim().is_empty() {
            if let Ok(mut st) = self.inner.write() {
                st.results.clear();
                st.files_scanned = 0;
                st.error = None;
            }
            return 0;
        }

        let base_pat = if use_regex {
            query.clone()
        } else {
            regex::escape(&query)
        };
        let pattern = if whole_word {
            format!(r"\b(?:{base_pat})\b")
        } else {
            base_pat
        };
        let compiled = RegexBuilder::new(&pattern)
            .case_insensitive(!case_sensitive)
            .build();
        let regex = match compiled {
            Ok(r) => r,
            Err(e) => {
                if let Ok(mut st) = self.inner.write() {
                    st.results.clear();
                    st.error = Some(format!("Regex error: {e}"));
                }
                return 0;
            }
        };

        let mut matches = Vec::new();
        let mut scanned = 0usize;
        Self::walk_and_search(
            fs,
            "",
            0,
            &regex,
            &include_glob,
            &exclude_glob,
            &mut matches,
            &mut scanned,
        );
        let count = matches.len();
        if let Ok(mut st) = self.inner.write() {
            st.results = matches;
            st.files_scanned = scanned;
            st.error = None;
        }
        count
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_and_search(
        fs: &Arc<dyn WorkspaceFs>,
        rel_dir: &str,
        depth: usize,
        re: &regex::Regex,
        include_glob: &str,
        exclude_glob: &str,
        out: &mut Vec<WorkspaceSearchMatch>,
        scanned: &mut usize,
    ) {
        if depth > 6 || out.len() >= 250 || *scanned >= 400 {
            return;
        }
        let Ok(entries) = fs.list_dir(rel_dir) else {
            return;
        };
        for entry in entries {
            if matches!(
                entry.name.as_str(),
                ".git" | "target" | "node_modules" | ".venv" | "dist"
            ) {
                continue;
            }
            if !exclude_glob.trim().is_empty() && matches_glob_filter(&entry.rel_path, exclude_glob) {
                continue;
            }
            if entry.kind == FsEntryKind::Directory {
                Self::walk_and_search(
                    fs,
                    &entry.rel_path,
                    depth + 1,
                    re,
                    include_glob,
                    exclude_glob,
                    out,
                    scanned,
                );
            } else if entry.size_bytes <= 512 * 1024 {
                if !include_glob.trim().is_empty()
                    && !matches_glob_filter(&entry.rel_path, include_glob)
                {
                    continue;
                }
                *scanned += 1;
                if let Ok(text) = fs.read_file(&entry.rel_path) {
                    for (line_idx, line) in text.lines().enumerate() {
                        if let Some(m) = re.find(line) {
                            let col = line[..m.start()].chars().count();
                            out.push(WorkspaceSearchMatch {
                                rel_path: entry.rel_path.clone(),
                                line: line_idx,
                                col,
                                preview: line.trim().chars().take(80).collect(),
                            });
                            if out.len() >= 250 {
                                return;
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn action_hook(self: &Arc<Self>) -> WorkbenchActionHook {
        let plugin = Arc::clone(self);
        Arc::new(move |wb: &mut WorkbenchState, cmd: &str, args: Value| -> Option<Result<Value, String>> {
            match cmd {
                "search.setQuery" => {
                    if let Some(q) = args.as_str() {
                        if let Ok(mut st) = plugin.inner.write() {
                            st.query = q.to_string();
                        }
                        let hits = plugin.run_search(&wb.workspace_fs);
                        return Some(Ok(json!(hits)));
                    }
                    Some(Ok(json!(0)))
                }
                "search.setReplacement" => {
                    if let Some(r) = args.as_str() {
                        if let Ok(mut st) = plugin.inner.write() {
                            st.replacement = r.to_string();
                        }
                    }
                    Some(Ok(json!(true)))
                }
                "search.setInclude" => {
                    if let Some(inc) = args.as_str() {
                        if let Ok(mut st) = plugin.inner.write() {
                            st.include_glob = inc.to_string();
                        }
                        let hits = plugin.run_search(&wb.workspace_fs);
                        return Some(Ok(json!(hits)));
                    }
                    Some(Ok(json!(0)))
                }
                "search.setExclude" => {
                    if let Some(exc) = args.as_str() {
                        if let Ok(mut st) = plugin.inner.write() {
                            st.exclude_glob = exc.to_string();
                        }
                        let hits = plugin.run_search(&wb.workspace_fs);
                        return Some(Ok(json!(hits)));
                    }
                    Some(Ok(json!(0)))
                }
                "search.toggleReplace" => {
                    if let Ok(mut st) = plugin.inner.write() {
                        st.replace_expanded = !st.replace_expanded;
                    }
                    Some(Ok(json!(true)))
                }
                "search.toggleDetails" => {
                    if let Ok(mut st) = plugin.inner.write() {
                        st.details_expanded = !st.details_expanded;
                    }
                    Some(Ok(json!(true)))
                }
                "search.toggleCase" => {
                    if let Ok(mut st) = plugin.inner.write() {
                        st.case_sensitive = !st.case_sensitive;
                    }
                    let hits = plugin.run_search(&wb.workspace_fs);
                    Some(Ok(json!(hits)))
                }
                "search.toggleWholeWord" => {
                    if let Ok(mut st) = plugin.inner.write() {
                        st.whole_word = !st.whole_word;
                    }
                    let hits = plugin.run_search(&wb.workspace_fs);
                    Some(Ok(json!(hits)))
                }
                "search.toggleRegex" => {
                    if let Ok(mut st) = plugin.inner.write() {
                        st.use_regex = !st.use_regex;
                    }
                    let hits = plugin.run_search(&wb.workspace_fs);
                    Some(Ok(json!(hits)))
                }
                "search.togglePreserveCase" => {
                    if let Ok(mut st) = plugin.inner.write() {
                        st.preserve_case = !st.preserve_case;
                    }
                    Some(Ok(json!(true)))
                }
                "search.run" => {
                    let hits = plugin.run_search(&wb.workspace_fs);
                    Some(Ok(json!(hits)))
                }
                "search.replaceAll" => {
                    let (query, replacement, case_sensitive, whole_word, use_regex, preserve_case, files) = {
                        let Ok(st) = plugin.inner.read() else {
                            return Some(Err("lock poisoned".into()));
                        };
                        let mut uniq: Vec<String> =
                            st.results.iter().map(|r| r.rel_path.clone()).collect();
                        uniq.sort();
                        uniq.dedup();
                        (
                            st.query.clone(),
                            st.replacement.clone(),
                            st.case_sensitive,
                            st.whole_word,
                            st.use_regex,
                            st.preserve_case,
                            uniq,
                        )
                    };
                    if query.is_empty() {
                        return Some(Ok(json!(0)));
                    }
                    let base = if use_regex {
                        query
                    } else {
                        regex::escape(&query)
                    };
                    let pat = if whole_word {
                        format!(r"\b(?:{base})\b")
                    } else {
                        base
                    };
                    let Ok(re) = RegexBuilder::new(&pat)
                        .case_insensitive(!case_sensitive)
                        .build()
                    else {
                        return Some(Err("Invalid regex".into()));
                    };
                    let mut changed_files = 0usize;
                    for fp in files {
                        if let Ok(old) = wb.workspace_fs.read_file(&fp) {
                            let new = if preserve_case {
                                re.replace_all(&old, |caps: &regex::Captures<'_>| {
                                    preserve_case_replace(
                                        caps.get(0).map(|m| m.as_str()).unwrap_or(""),
                                        &replacement,
                                    )
                                })
                                .to_string()
                            } else {
                                re.replace_all(&old, replacement.as_str()).to_string()
                            };
                            if new != old && wb.workspace_fs.write_file(&fp, &new).is_ok() {
                                changed_files += 1;
                            }
                        }
                    }
                    plugin.run_search(&wb.workspace_fs);
                    wb.notify(
                        NotificationLevel::Info,
                        format!("Replaced matches in {changed_files} file(s)"),
                        None,
                        "strata.search",
                    );
                    Some(Ok(json!(changed_files)))
                }
                _ => None,
            }
        })
    }
}

impl StudioPlugin for SearchPlugin {
    fn manifest(&self) -> PluginManifest {
        let mut m = PluginManifest::builtin(
            "strata.search",
            "Search",
            "Multi-file workspace search and replace with literal, whole-word, and regex modes.",
        );
        m.capabilities = vec![
            Capability::FsReadWorkspace,
            Capability::FsWriteWorkspace,
            Capability::SidebarViews,
            Capability::Commands,
        ];
        m.contributes = PluginContributes {
            activity_containers: vec![ContributedActivityContainer {
                id: "search".to_string(),
                title: "Search".to_string(),
                icon: "search".to_string(),
                order: 1,
            }],
            views: vec![ContributedView {
                id: "search.results".to_string(),
                container_id: "search".to_string(),
                title: "SEARCH IN FILES".to_string(),
                order: 0,
                when: None,
                default_collapsed: false,
            }],
            commands: vec![ContributedCommand {
                id: "search.run".into(),
                title: "Search Across Workspace".into(),
                category: Some("Search".into()),
                icon: Some("search".into()),
                when: None,
            }],
            ..PluginContributes::default()
        };
        m
    }

    fn render_view(&self, view_id: &str) -> Option<PluginViewNode> {
        if view_id != "search.results" {
            return None;
        }
        let st = self.inner.read().ok()?;
        let mut kids = vec![
            PluginViewNode::Input {
                id: "workspace-search-query".into(),
                placeholder: "Search".into(),
                value: st.query.clone(),
                change_command: Some("search.setQuery".into()),
                submit_command: Some("search.run".into()),
            },
            PluginViewNode::Row {
                gap: 4,
                padding: 0,
                children: vec![
                    PluginViewNode::Button {
                        label: String::new(),
                        codicon: Some(
                            if st.replace_expanded {
                                "chevron-down"
                            } else {
                                "chevron-right"
                            }
                            .into(),
                        ),
                        primary: false,
                        command: "search.toggleReplace".into(),
                        args: json!(null),
                        tooltip: Some("Toggle Replace".into()),
                    },
                    PluginViewNode::Button {
                        label: "Aa".into(),
                        codicon: None,
                        primary: st.case_sensitive,
                        command: "search.toggleCase".into(),
                        args: json!(null),
                        tooltip: Some("Match Case (Alt+C)".into()),
                    },
                    PluginViewNode::Button {
                        label: "ab".into(),
                        codicon: None,
                        primary: st.whole_word,
                        command: "search.toggleWholeWord".into(),
                        args: json!(null),
                        tooltip: Some("Match Whole Word (Alt+W)".into()),
                    },
                    PluginViewNode::Button {
                        label: ".*".into(),
                        codicon: None,
                        primary: st.use_regex,
                        command: "search.toggleRegex".into(),
                        args: json!(null),
                        tooltip: Some("Use Regular Expression (Alt+R)".into()),
                    },
                    PluginViewNode::Button {
                        label: String::new(),
                        codicon: Some("ellipsis".into()),
                        primary: st.details_expanded,
                        command: "search.toggleDetails".into(),
                        args: json!(null),
                        tooltip: Some("Toggle Search Details (files to include / exclude)".into()),
                    },
                ],
            },
        ];

        if st.replace_expanded {
            kids.push(PluginViewNode::Input {
                id: "workspace-search-replace".into(),
                placeholder: "Replace".into(),
                value: st.replacement.clone(),
                change_command: Some("search.setReplacement".into()),
                submit_command: Some("search.replaceAll".into()),
            });
            kids.push(PluginViewNode::Row {
                gap: 4,
                padding: 0,
                children: vec![
                    PluginViewNode::Button {
                        label: "AB".into(),
                        codicon: None,
                        primary: st.preserve_case,
                        command: "search.togglePreserveCase".into(),
                        args: json!(null),
                        tooltip: Some("Preserve Case (Alt+P)".into()),
                    },
                    PluginViewNode::Button {
                        label: "Replace All".into(),
                        codicon: None,
                        primary: false,
                        command: "search.replaceAll".into(),
                        args: json!(null),
                        tooltip: Some("Replace in all matching files".into()),
                    },
                ],
            });
        }

        if st.details_expanded {
            kids.push(PluginViewNode::Text {
                text: "files to include".into(),
                muted: true,
                mono: false,
                bold: false,
                color: None,
            });
            kids.push(PluginViewNode::Input {
                id: "workspace-search-include".into(),
                placeholder: "e.g. *.rs, src/".into(),
                value: st.include_glob.clone(),
                change_command: Some("search.setInclude".into()),
                submit_command: Some("search.run".into()),
            });
            kids.push(PluginViewNode::Text {
                text: "files to exclude".into(),
                muted: true,
                mono: false,
                bold: false,
                color: None,
            });
            kids.push(PluginViewNode::Input {
                id: "workspace-search-exclude".into(),
                placeholder: "e.g. target/, *.lock".into(),
                value: st.exclude_glob.clone(),
                change_command: Some("search.setExclude".into()),
                submit_command: Some("search.run".into()),
            });
        }

        if let Some(err) = &st.error {
            kids.push(PluginViewNode::Text {
                text: err.clone(),
                muted: false,
                mono: true,
                bold: false,
                color: Some("#f14c4c".into()),
            });
        } else if !st.query.trim().is_empty() {
            // Group matches by file path preserving deterministic order
            let mut grouped: Vec<(String, Vec<&WorkspaceSearchMatch>)> = Vec::new();
            for m in &st.results {
                if let Some((_, list)) = grouped.iter_mut().find(|(p, _)| p == &m.rel_path) {
                    list.push(m);
                } else {
                    grouped.push((m.rel_path.clone(), vec![m]));
                }
            }

            kids.push(PluginViewNode::Text {
                text: format!(
                    "{} result(s) in {} file(s) ({} scanned)",
                    st.results.len(),
                    grouped.len(),
                    st.files_scanned
                ),
                muted: true,
                mono: false,
                bold: false,
                color: None,
            });

            for (file_path, file_matches) in grouped.into_iter().take(40) {
                let file_name = file_path.rsplit('/').next().unwrap_or(&file_path).to_string();
                let dir_hint = file_path
                    .rsplit_once('/')
                    .map(|(d, _)| d.to_string());
                kids.push(PluginViewNode::TreeItem {
                    id: format!("search-file:{file_path}"),
                    label: file_name,
                    description: dir_hint,
                    codicon: None,
                    file_icon_path: Some(file_path.clone()),
                    is_dir: false,
                    depth: 0,
                    expandable: true,
                    expanded: true,
                    selected: false,
                    dimmed: false,
                    label_color: None,
                    badge: Some(file_matches.len().to_string()),
                    badge_color: Some("#3794ff".into()),
                    click_command: Some("workbench.openFile".into()),
                    click_args: json!(file_path),
                    actions: Vec::new(),
                });
                for (idx, m) in file_matches.into_iter().take(12).enumerate() {
                    kids.push(PluginViewNode::TreeItem {
                        id: format!("search-hit:{}:{idx}", m.rel_path),
                        label: m.preview.clone(),
                        description: None,
                        codicon: None,
                        file_icon_path: None,
                        is_dir: false,
                        depth: 1,
                        expandable: false,
                        expanded: false,
                        selected: false,
                        dimmed: false,
                        label_color: None,
                        badge: Some(format!(":{}", m.line + 1)),
                        badge_color: Some("#858585".into()),
                        click_command: Some("workbench.openFile".into()),
                        click_args: json!({ "path": m.rel_path, "line": m.line, "col": m.col }),
                        actions: Vec::new(),
                    });
                }
            }
        }

        Some(PluginViewNode::Column {
            gap: 6,
            padding: 8,
            children: kids,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_literal_regex_and_replace_all() {
        let tmp = std::env::temp_dir().join(format!("strata_search_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("a.rs"), "fn alpha_one() {}\nfn beta_two() {}\n").unwrap();

        let mut wb = WorkbenchState::new(&tmp);
        let search = SearchPlugin::new();
        wb.register_plugin(search.clone());
        wb.action_hooks.push(search.action_hook());

        // Regex search
        wb.execute_command("search.toggleRegex", Value::Null).unwrap();
        wb.execute_command("search.setQuery", json!("alpha_\\w+")).unwrap();
        let res = wb.execute_command("search.run", Value::Null).unwrap();
        assert_eq!(res, json!(1));

        // Literal replace-all
        wb.execute_command("search.toggleRegex", Value::Null).unwrap();
        wb.execute_command("search.setQuery", json!("alpha_one")).unwrap();
        wb.execute_command("search.setReplacement", json!("gamma_three")).unwrap();
        wb.execute_command("search.replaceAll", Value::Null).unwrap();
        let updated = std::fs::read_to_string(tmp.join("a.rs")).unwrap();
        assert!(updated.contains("gamma_three"));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
