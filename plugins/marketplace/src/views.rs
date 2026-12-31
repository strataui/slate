use serde_json::json;
use slate_plugin_api::{
    Capability, ContributedActivityContainer, ContributedCommand, ContributedView,
    PluginContributes, PluginManifest, PluginViewNode, StudioPlugin,
};

use super::catalog::{CatalogExtension, CATEGORIES};
use super::plugin::{MarketplacePlugin, MarketplaceState};

/// Short badge describing what an extension is (`LSP`, `THEME`, `ICONS`, `LUA`, `WASM`).
fn kind_badge(ext: &CatalogExtension) -> String {
    let has = |c: &str| ext.categories.iter().any(|x| x.eq_ignore_ascii_case(c));
    if has("Language Servers") {
        "LSP".into()
    } else if has("Themes") {
        "THEME".into()
    } else if has("Icon Themes") {
        "ICONS".into()
    } else if ext.runtime == "lua" {
        "LUA".into()
    } else if ext.runtime == "wasm" {
        "WASM".into()
    } else {
        format!("v{}", ext.latest_version)
    }
}

/// Distinct icon badge for an extension card: `(monogram, codicon, background)`.
pub fn extension_icon_style(
    id: &str,
    categories: &[String],
    _runtime: &str,
) -> (Option<String>, Option<String>, &'static str) {
    let id = id.to_ascii_lowercase();
    let has = |c: &str| categories.iter().any(|x| x.eq_ignore_ascii_case(c));
    let mono = |m: &str, bg: &'static str| (Some(m.to_string()), None, bg);
    let icon = |i: &str, bg: &'static str| (None, Some(i.to_string()), bg);
    let table: [(&[&str], &str, &'static str); 15] = [
        (&["rust"], "RS", "#ce422b"),
        (&["python"], "PY", "#3776ab"),
        (&["cmake"], "CM", "#064f8c"),
        (&["cpp", "clang", "c-c"], "C++", "#9b4f96"),
        (&["typescript", "-web", "-ts"], "TS", "#3178c6"),
        (&["-go", "golang", "gopls"], "GO", "#00add8"),
        (&["java"], "JV", "#e76f00"),
        (&["kotlin"], "KT", "#7f52ff"),
        (&["swift"], "SW", "#f05138"),
        (&["zig"], "ZG", "#f7a41d"),
        (&["lua"], "LU", "#2c2d72"),
        (&["bash", "shell"], "SH", "#4eaa25"),
        (&["json", "yaml", "toml"], "{ }", "#cbcb41"),
        (&["markdown"], "MD", "#519aba"),
        (&["sql"], "SQL", "#e38c00"),
    ];
    if id.contains("container") || id.contains("docker") {
        return icon("container", "#2496ed");
    }
    if id.contains("remote") {
        return icon("remote-explorer", "#007acc");
    }
    for (keys, m, bg) in table {
        if keys.iter().any(|k| id.contains(k)) {
            return mono(m, bg);
        }
    }
    if has("Themes") {
        icon("sparkle", "#8b5cf6")
    } else if has("Icon Themes") {
        icon("package", "#0ea5e9")
    } else {
        icon("extensions", "#16a34a")
    }
}

/// Compact download count (`1.2K`, `3.4M`); `None` when zero.
pub fn format_downloads(n: u64) -> Option<String> {
    match n {
        0 => None,
        1..=999 => Some(n.to_string()),
        1_000..=999_999 => Some(format!("{:.1}K", n as f64 / 1_000.0)),
        _ => Some(format!("{:.1}M", n as f64 / 1_000_000.0)),
    }
}

/// Builds the rich 3-line extension card for a catalog entry.
pub fn build_extension_card(ext: &CatalogExtension, installed: bool) -> PluginViewNode {
    build_extension_card_with_state(ext, installed, false)
}

fn build_extension_card_with_state(
    ext: &CatalogExtension,
    installed: bool,
    installing: bool,
) -> PluginViewNode {
    let (mono, icon, bg) = extension_icon_style(&ext.id, &ext.categories, &ext.runtime);
    PluginViewNode::ExtensionCard {
        id: ext.id.clone(),
        name: ext.name.clone(),
        description: ext.description.clone(),
        publisher: ext.publisher.clone(),
        verified: ext.publisher.eq_ignore_ascii_case("slate"),
        meta: Some(if ext.latest_version.is_empty() {
            kind_badge(ext)
        } else {
            format!("v{}", ext.latest_version)
        }),
        downloads: if installed { None } else { format_downloads(ext.downloads) },
        icon_monogram: mono,
        icon_codicon: icon,
        icon_bg: Some(bg.to_string()),
        installed,
        installing,
        click_command: Some("marketplace.openDetail".into()),
        click_args: json!(ext.id),
        action_command: Some(if installed {
            "marketplace.uninstall".into()
        } else {
            "marketplace.install".into()
        }),
        action_args: json!(ext.id),
        action_tooltip: Some(if installed {
            "Uninstall Extension".into()
        } else if installing {
            "Installing Extension...".into()
        } else {
            "Install Extension".into()
        }),
    }
}

fn muted_text(t: String, color: Option<String>) -> PluginViewNode {
    PluginViewNode::Text {
        text: t,
        muted: true,
        mono: false,
        bold: false,
        color,
    }
}

impl StudioPlugin for MarketplacePlugin {
    fn manifest(&self) -> PluginManifest {
        let mut m = PluginManifest::builtin(
            "strata.marketplace",
            "Extensions Marketplace",
            "Browse, search, cryptographically verify, and hot-install .slx extensions from the online Slate Marketplace.",
        );
        m.capabilities = vec![
            Capability::NetworkHttp,
            Capability::SidebarViews,
            Capability::Commands,
        ];
        m.contributes = PluginContributes {
            activity_containers: vec![ContributedActivityContainer {
                id: "extensions".into(),
                title: "Extensions".into(),
                icon: "extensions".into(),
                order: 4,
            }],
            views: vec![
                ContributedView {
                    id: "extensions.installed".into(),
                    container_id: "extensions".into(),
                    title: "INSTALLED".into(),
                    order: 0,
                    when: None,
                    default_collapsed: false,
                },
                ContributedView {
                    id: "extensions.recommended".into(),
                    container_id: "extensions".into(),
                    title: "RECOMMENDED".into(),
                    order: 1,
                    when: None,
                    default_collapsed: false,
                },
            ],
            commands: vec![ContributedCommand {
                id: "marketplace.refresh".into(),
                title: "Refresh Extensions Marketplace".into(),
                category: Some("Extensions".into()),
                icon: Some("refresh".into()),
                when: None,
            }],
            ..PluginContributes::default()
        };
        m
    }

    fn render_view(&self, view_id: &str) -> Option<PluginViewNode> {
        let st = self.inner.read().ok()?;
        match view_id {
            "extensions.header" => Some(render_header_view(&st)),
            "extensions.search_results" => self.render_search_results_view(&st),
            "extensions.installed" => Some(self.render_installed_view(&st)),
            "extensions.recommended" | "extensions.marketplace" => {
                Some(self.render_recommended_view(&st))
            }
            _ => None,
        }
    }
}

fn render_header_view(st: &MarketplaceState) -> PluginViewNode {
    let filters_on = st.filters_open || !st.category.eq_ignore_ascii_case("All");
    let mut kids = vec![PluginViewNode::SearchInput {
        id: "marketplace-search-input".into(),
        placeholder: "Search Extensions in Marketplace".into(),
        value: st.query.clone(),
        filter_active: filters_on,
        change_command: Some("marketplace.setQuery".into()),
        submit_command: Some("marketplace.refresh".into()),
        clear_command: Some("marketplace.clearSearch".into()),
        filter_command: Some("marketplace.toggleFilters".into()),
    }];
    if filters_on {
        kids.push(PluginViewNode::Row {
            gap: 4,
            padding: 0,
            children: CATEGORIES
                .into_iter()
                .map(|cat| PluginViewNode::Button {
                    label: match cat {
                        "Language Servers" => "LSPs".into(),
                        "Icon Themes" => "Icons".into(),
                        other => other.into(),
                    },
                    codicon: None,
                    primary: st.category.eq_ignore_ascii_case(cat),
                    command: "marketplace.setCategory".into(),
                    args: json!(cat),
                    tooltip: Some(format!("Filter by {cat}")),
                })
                .collect(),
        });
    }
    PluginViewNode::Column {
        gap: 4,
        padding: 0,
        children: kids,
    }
}

impl MarketplacePlugin {
    fn render_search_results_view(&self, st: &MarketplaceState) -> Option<PluginViewNode> {
        if st.query.trim().is_empty() && st.category.eq_ignore_ascii_case("All") {
            return None;
        }
        let mut kids = Vec::new();
        if st.loading && st.index.extensions.is_empty() {
            kids.push(muted_text(
                "Loading extensions from the online Marketplace...".into(),
                None,
            ));
        } else if let Some(err) = &st.last_error {
            if st.index.extensions.is_empty() {
                kids.push(muted_text(format!("Offline: {err}"), Some("#cca700".into())));
            }
        }
        if st.catalog.is_empty() && kids.is_empty() {
            kids.push(muted_text("No extensions found.".into(), None));
        }
        for ext in &st.catalog {
            kids.push(build_extension_card_with_state(
                ext,
                self.host.is_installed(&ext.id),
                st.installing.contains(&ext.id),
            ));
        }
        Some(PluginViewNode::Column {
            gap: 0,
            padding: 0,
            children: kids,
        })
    }

    fn render_installed_view(&self, st: &MarketplaceState) -> PluginViewNode {
        let installed = self.host.list_installed();
        if installed.is_empty() {
            return PluginViewNode::Column {
                gap: 0,
                padding: 8,
                children: vec![muted_text("No extensions installed.".into(), None)],
            };
        }
        let kids = installed
            .into_iter()
            .map(|rec| {
                let m = &rec.manifest;
                let cat = st.index.extensions.iter().find(|e| e.id == m.id);
                let categories: Vec<String> = cat
                    .map(|e| e.categories.clone())
                    .unwrap_or_else(|| m.categories.clone());
                let (mono, icon, bg) = extension_icon_style(
                    &m.id,
                    &categories,
                    &format!("{:?}", m.runtime).to_ascii_lowercase(),
                );
                PluginViewNode::ExtensionCard {
                    id: m.id.clone(),
                    name: m.name.clone(),
                    description: cat
                        .map(|e| e.description.clone())
                        .unwrap_or_else(|| m.description.clone()),
                    publisher: m.publisher.clone(),
                    verified: m.publisher.eq_ignore_ascii_case("slate"),
                    meta: Some(format!("v{}", m.version)),
                    downloads: None,
                    icon_monogram: mono,
                    icon_codicon: icon,
                    icon_bg: Some(bg.to_string()),
                    installed: true,
                    installing: false,
                    click_command: Some("marketplace.openDetail".into()),
                    click_args: json!(m.id),
                    action_command: Some("marketplace.uninstall".into()),
                    action_args: json!(m.id),
                    action_tooltip: Some("Uninstall Extension".into()),
                }
            })
            .collect();
        PluginViewNode::Column {
            gap: 0,
            padding: 0,
            children: kids,
        }
    }

    fn render_recommended_view(&self, st: &MarketplaceState) -> PluginViewNode {
        if st.loading && st.index.extensions.is_empty() {
            return PluginViewNode::Column {
                gap: 0,
                padding: 8,
                children: vec![muted_text(
                    "Loading extensions from the online Marketplace...".into(),
                    None,
                )],
            };
        }
        if let (Some(err), true) = (&st.last_error, st.index.extensions.is_empty()) {
            return PluginViewNode::Column {
                gap: 0,
                padding: 8,
                children: vec![muted_text(format!("Offline: {err}"), Some("#cca700".into()))],
            };
        }
        let kids = st
            .index
            .extensions
            .iter()
            .filter(|e| !self.host.is_installed(&e.id))
            .map(|e| {
                build_extension_card_with_state(e, false, st.installing.contains(&e.id))
            })
            .collect();
        PluginViewNode::Column {
            gap: 0,
            padding: 0,
            children: kids,
        }
    }
}
