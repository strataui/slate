//! Explorer Bottom Drawers Plugin (`strata.outline-deps`):
//! - `OUTLINE` (`explorer.outline`): live document symbol tree (functions, structs, enums, traits, impls, classes)
//! - `RUST DEPENDENCIES` (`explorer.dependencies`): parses workspace `Cargo.toml` crates & versions
//!   matching the exact VS Code Rust Explorer layout!

use std::sync::{Arc, RwLock};

use serde_json::json;
use slate_plugin_api::{
    Capability, ContributedView, PluginContributes, PluginManifest, PluginViewNode, StudioPlugin,
};
use slate_workbench::{WorkbenchState, WorkspaceFs};

#[derive(Debug, Clone)]
pub struct OutlineSymbolItem {
    pub name: String,
    pub kind_icon: &'static str,
    pub line: usize,
    pub file_path: String,
}

#[derive(Debug, Clone)]
pub struct CargoDependencyItem {
    pub name: String,
    pub version: String,
}

#[derive(Default)]
struct OutlineDepsState {
    symbols: Vec<OutlineSymbolItem>,
    dependencies: Vec<CargoDependencyItem>,
}

/// Contributes the collapsible `OUTLINE` and `RUST DEPENDENCIES` views in the Explorer sidebar.
pub struct OutlineAndDepsPlugin {
    inner: Arc<RwLock<OutlineDepsState>>,
}

impl OutlineAndDepsPlugin {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Arc::new(RwLock::new(OutlineDepsState::default())),
        })
    }

    /// Scans the active editor buffer for top-level structural symbols (driven by the active
    /// language extension's `DocumentSymbolProvider` across all 31+ languages!) and parses `Cargo.toml` deps.
    pub fn refresh_from_workbench(&self, wb: &WorkbenchState) {
        let mut syms = Vec::new();
        if let (Some(path), Some(handle)) = (wb.active_file_path(), wb.active_code_handle()) {
            let lang_id = handle.language_id();
            let text = handle.text();
            let provided = wb.languages.provide_symbols(&lang_id, &text);
            if !provided.is_empty() {
                for s in provided {
                    let icon = match s.kind {
                        strata_editor::SymbolKind::Struct => "symbol-struct",
                        strata_editor::SymbolKind::Class => "symbol-class",
                        strata_editor::SymbolKind::Enum => "symbol-enum",
                        strata_editor::SymbolKind::Interface | strata_editor::SymbolKind::Trait => {
                            "symbol-interface"
                        }
                        strata_editor::SymbolKind::Module | strata_editor::SymbolKind::File => {
                            "symbol-module"
                        }
                        strata_editor::SymbolKind::Constant => "symbol-constant",
                        strata_editor::SymbolKind::Variable => "symbol-variable",
                        strata_editor::SymbolKind::Field | strata_editor::SymbolKind::Property => {
                            "symbol-property"
                        }
                        strata_editor::SymbolKind::Method => "symbol-method",
                        _ => "symbol-function",
                    };
                    syms.push(OutlineSymbolItem {
                        name: s.name,
                        kind_icon: icon,
                        line: s.start_line,
                        file_path: path.clone(),
                    });
                }
            } else {
                for (idx, line) in text.lines().enumerate() {
                    let t = line.trim();
                    if let Some((icon, name)) = extract_symbol_signature(t) {
                        syms.push(OutlineSymbolItem {
                            name,
                            kind_icon: icon,
                            line: idx,
                            file_path: path.clone(),
                        });
                    }
                }
            }
        }

        let deps = Self::parse_cargo_dependencies(&wb.workspace_fs);
        if let Ok(mut st) = self.inner.write() {
            st.symbols = syms;
            st.dependencies = deps;
        }
    }

    fn parse_cargo_dependencies(fs: &Arc<dyn WorkspaceFs>) -> Vec<CargoDependencyItem> {
        let Ok(content) = fs.read_file("Cargo.toml") else {
            return Vec::new();
        };
        let mut deps = Vec::new();
        let mut in_deps = false;
        for line in content.lines() {
            let t = line.trim();
            if t.starts_with('[') {
                in_deps = t == "[dependencies]"
                    || t == "[workspace.dependencies]"
                    || t == "[dev-dependencies]";
                continue;
            }
            if !in_deps || t.is_empty() || t.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = t.split_once('=') {
                let name = k.trim().to_string();
                let raw_v = v.trim();
                let ver = if raw_v.starts_with('"') {
                    raw_v.trim_matches('"').to_string()
                } else if let Some(idx) = raw_v.find("version") {
                    raw_v[idx..]
                        .split('"')
                        .nth(1)
                        .unwrap_or("workspace")
                        .to_string()
                } else if raw_v.contains("path") {
                    "local".to_string()
                } else {
                    raw_v.chars().take(18).collect()
                };
                deps.push(CargoDependencyItem { name, version: ver });
            }
        }
        deps
    }
}

fn extract_symbol_signature(trimmed: &str) -> Option<(&'static str, String)> {
    let stripped = trimmed
        .strip_prefix("pub(crate) ")
        .or_else(|| trimmed.strip_prefix("pub(super) "))
        .or_else(|| trimmed.strip_prefix("pub "))
        .unwrap_or(trimmed);
    let stripped = stripped
        .strip_prefix("async ")
        .or_else(|| stripped.strip_prefix("unsafe "))
        .or_else(|| stripped.strip_prefix("export "))
        .unwrap_or(stripped);

    let (icon, rest) = if let Some(r) = stripped.strip_prefix("fn ") {
        ("symbol-function", r)
    } else if let Some(r) = stripped.strip_prefix("func ") {
        ("symbol-function", r)
    } else if let Some(r) = stripped.strip_prefix("def ") {
        ("symbol-function", r)
    } else if let Some(r) = stripped.strip_prefix("function ") {
        ("symbol-function", r)
    } else if let Some(r) = stripped.strip_prefix("struct ") {
        ("symbol-struct", r)
    } else if let Some(r) = stripped.strip_prefix("class ") {
        ("symbol-class", r)
    } else if let Some(r) = stripped.strip_prefix("enum ") {
        ("symbol-enum", r)
    } else if let Some(r) = stripped.strip_prefix("trait ") {
        ("symbol-interface", r)
    } else if let Some(r) = stripped.strip_prefix("interface ") {
        ("symbol-interface", r)
    } else if let Some(r) = stripped.strip_prefix("impl ") {
        ("symbol-class", r)
    } else {
        let r = stripped.strip_prefix("mod ")?;
        ("symbol-module", r)
    };

    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '<' | '>'))
        .collect();
    if name.is_empty() {
        None
    } else {
        Some((icon, name))
    }
}

impl StudioPlugin for OutlineAndDepsPlugin {
    fn manifest(&self) -> PluginManifest {
        let mut m = PluginManifest::builtin(
            "strata.outline-deps",
            "Outline & Cargo Dependencies",
            "Document symbol outline and Rust workspace Cargo dependency explorer.",
        );
        m.capabilities = vec![Capability::FsReadWorkspace, Capability::SidebarViews];
        m.contributes = PluginContributes {
            views: vec![
                ContributedView {
                    id: "explorer.outline".to_string(),
                    container_id: "explorer".to_string(),
                    title: "OUTLINE".to_string(),
                    order: 1,
                    when: None,
                    default_collapsed: true,
                },
                ContributedView {
                    id: "explorer.dependencies".to_string(),
                    container_id: "explorer".to_string(),
                    title: "RUST DEPENDENCIES".to_string(),
                    order: 3,
                    when: None,
                    default_collapsed: true,
                },
            ],
            ..PluginContributes::default()
        };
        m
    }

    fn render_view(&self, view_id: &str) -> Option<PluginViewNode> {
        let st = self.inner.read().ok()?;
        match view_id {
            "explorer.outline" => {
                if st.symbols.is_empty() {
                    return Some(PluginViewNode::Text {
                        text: "Open a source file to inspect outline symbols.".into(),
                        muted: true,
                        mono: false,
                        bold: false,
                        color: None,
                    });
                }
                let kids = st
                    .symbols
                    .iter()
                    .enumerate()
                    .map(|(i, s)| PluginViewNode::TreeItem {
                        id: format!("outline:{i}:{}", s.name),
                        label: s.name.clone(),
                        description: None,
                        codicon: Some(s.kind_icon.to_string()),
                        file_icon_path: None,
                        is_dir: false,
                        depth: 0,
                        expandable: false,
                        expanded: false,
                        selected: false,
                        dimmed: false,
                        label_color: None,
                        badge: Some(format!(":{}", s.line + 1)),
                        badge_color: Some("#858585".into()),
                        click_command: Some("workbench.openFile".into()),
                        click_args: json!({ "path": s.file_path, "line": s.line, "col": 0 }),
                        actions: Vec::new(),
                    })
                    .collect();
                Some(PluginViewNode::Column {
                    gap: 0,
                    padding: 2,
                    children: kids,
                })
            }
            "explorer.dependencies" => {
                if st.dependencies.is_empty() {
                    return Some(PluginViewNode::Text {
                        text: "No Cargo.toml dependencies in workspace root.".into(),
                        muted: true,
                        mono: false,
                        bold: false,
                        color: None,
                    });
                }
                let kids = st
                    .dependencies
                    .iter()
                    .map(|d| PluginViewNode::TreeItem {
                        id: format!("dep:{}", d.name),
                        label: d.name.clone(),
                        description: None,
                        codicon: Some("package".into()),
                        file_icon_path: None,
                        is_dir: false,
                        depth: 0,
                        expandable: false,
                        expanded: false,
                        selected: false,
                        dimmed: false,
                        label_color: None,
                        badge: Some(d.version.clone()),
                        badge_color: Some("#858585".into()),
                        click_command: Some("workbench.openFile".into()),
                        click_args: json!("Cargo.toml"),
                        actions: Vec::new(),
                    })
                    .collect();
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
    fn outline_extracts_symbols_and_cargo_dependencies() {
        let tmp = std::env::temp_dir().join(format!("strata_outline_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(
            tmp.join("Cargo.toml"),
            "[package]\nname = \"demo\"\n[dependencies]\nserde = \"1.0\"\nregex = { version = \"1.11\" }\n",
        )
        .unwrap();
        std::fs::write(
            tmp.join("lib.rs"),
            "pub struct Engine {}\nimpl Engine {\n    pub fn run(&self) {}\n}\n",
        )
        .unwrap();

        let mut wb = WorkbenchState::new(&tmp);
        let plugin = OutlineAndDepsPlugin::new();
        wb.register_plugin(plugin.clone());
        wb.open_file("lib.rs").unwrap();
        plugin.refresh_from_workbench(&wb);

        let outline = serde_json::to_string(&plugin.render_view("explorer.outline").unwrap()).unwrap();
        assert!(outline.contains("Engine"));
        assert!(outline.contains("run"));

        let deps = serde_json::to_string(&plugin.render_view("explorer.dependencies").unwrap()).unwrap();
        assert!(deps.contains("serde"));
        assert!(deps.contains("regex"));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
