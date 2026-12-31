//! Extensions Marketplace Plugin (`strata.marketplace`).
//!
//! Talks to the online Slate Marketplace over HTTPS only (static `index.json` + signed `.slx`
//! bundles on a free CDN). There is no local registry, even in development builds:
//! - Fetches `GET /index.json` in the background and filters/searches it client-side
//! - Opens rich Extension Detail tabs (`README.md`, capabilities, version)
//! - Downloads signed `.slx` bundles from each entry's `download_url`
//! - Verifies SHA-256 + Ed25519 against the signing key pinned in this binary and hot-activates
//!   language servers, themes and tools live via [`PluginHost`] with ZERO restart!

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use slate_plugin_api::{
    Capability, ContributedActivityContainer, ContributedCommand, ContributedView,
    NotificationLevel, PluginContributes, PluginManifest, PluginViewNode,
    StudioPlugin,
};
use slate_plugin_host::PluginHost;
use slate_workbench::{
    ExtensionDetailViewData, TabContent, WorkbenchActionHook, WorkbenchState,
};

/// Production online Marketplace (static index served over HTTPS, free Cloudflare Pages CDN).
/// There is deliberately no local-registry mode, even in development builds.
pub const DEFAULT_MARKETPLACE_URL: &str = "https://marketplace.slate.larvance.com";

/// Ed25519 public key (base64) that every published `.slx` must be signed with. Pinned in the
/// binary so a compromised mirror cannot swap in a different signing key.
pub const PINNED_PUBLIC_KEY_B64: &str = "mRgugDFxQdqt74bBxRM4EbXNk2DoSMbZ4M4RIjquiys=";

/// Marketplace filter categories shown in the sidebar.
pub const CATEGORIES: [&str; 6] = [
    "All",
    "Language Servers",
    "Themes",
    "Languages",
    "Icon Themes",
    "Tools",
];

/// Catalog entry from the online `index.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogExtension {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub description: String,
    #[serde(default)]
    pub runtime: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub latest_version: String,
    #[serde(default)]
    pub readme: String,
    #[serde(default)]
    pub sha256: String,
    /// Absolute URL, or a path relative to the marketplace base URL.
    #[serde(default)]
    pub download_url: String,
}

/// Parsed online marketplace index.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MarketplaceIndex {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub public_key_b64: String,
    #[serde(default)]
    pub extensions: Vec<CatalogExtension>,
}

impl MarketplaceIndex {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes).map_err(|e| format!("Invalid marketplace index: {e}"))
    }

    /// Client-side search + category filter (instant; no network).
    pub fn filter(&self, query: &str, category: &str) -> Vec<CatalogExtension> {
        let q = query.trim().to_ascii_lowercase();
        let all = category.trim().is_empty() || category.eq_ignore_ascii_case("all");
        self.extensions
            .iter()
            .filter(|e| {
                all || e
                    .categories
                    .iter()
                    .any(|c| c.eq_ignore_ascii_case(category.trim()))
            })
            .filter(|e| {
                q.is_empty()
                    || e.name.to_ascii_lowercase().contains(&q)
                    || e.id.to_ascii_lowercase().contains(&q)
                    || e.publisher.to_ascii_lowercase().contains(&q)
                    || e.description.to_ascii_lowercase().contains(&q)
            })
            .cloned()
            .collect()
    }
}

/// HTTPS-only client for the online Marketplace (TLS via rustls, follows redirects).
#[derive(Debug, Clone)]
pub struct RegistryHttpClient {
    base_url: String,
}

/// Raw HTTP response tuple `(status_code, headers_lowercase, body_bytes)`.
pub type HttpRawResponse = (u16, HashMap<String, String>, Vec<u8>);

impl RegistryHttpClient {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Rejects anything that is not a public `https://` URL (no http, no localhost).
    pub fn validate_url(url: &str) -> Result<(), String> {
        let rest = url
            .strip_prefix("https://")
            .ok_or_else(|| format!("Marketplace requires HTTPS (got {url})"))?;
        let host = rest
            .split(['/', ':', '?'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if host.is_empty()
            || host == "localhost"
            || host.starts_with("127.")
            || host == "[::1]"
            || host.ends_with(".localhost")
        {
            return Err(format!("Local marketplace hosts are not allowed ({host})"));
        }
        Ok(())
    }

    fn absolute(&self, path_or_url: &str) -> String {
        if path_or_url.starts_with("https://") || path_or_url.starts_with("http://") {
            path_or_url.to_string()
        } else {
            format!("{}/{}", self.base_url, path_or_url.trim_start_matches('/'))
        }
    }

    /// HTTPS GET returning `(status, lowercase headers, body)`.
    pub fn get_raw(&self, path_or_url: &str) -> Result<HttpRawResponse, String> {
        let url = self.absolute(path_or_url);
        Self::validate_url(&url)?;
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(8))
            .timeout(Duration::from_secs(60))
            .user_agent("slate/0.1")
            .build();
        let resp = match agent.get(&url).call() {
            Ok(r) => r,
            Err(ureq::Error::Status(_, r)) => r,
            Err(e) => return Err(format!("Cannot reach marketplace at {url}: {e}")),
        };
        let status = resp.status();
        let mut headers = HashMap::new();
        for name in resp.headers_names() {
            if let Some(v) = resp.header(&name) {
                headers.insert(name.to_ascii_lowercase(), v.to_string());
            }
        }
        let mut body = Vec::new();
        resp.into_reader()
            .take(64 * 1024 * 1024)
            .read_to_end(&mut body)
            .map_err(|e| format!("HTTPS read failed: {e}"))?;
        Ok((status, headers, body))
    }

    /// Fetches and parses `index.json` from the online marketplace.
    pub fn fetch_index(&self) -> Result<MarketplaceIndex, String> {
        let (status, _, body) = self.get_raw("/index.json")?;
        if status != 200 {
            return Err(format!("GET /index.json returned HTTP {status}"));
        }
        MarketplaceIndex::parse(&body)
    }

    /// Downloads a `.slx` bundle from the catalog entry's `download_url`.
    pub fn download_slx(&self, ext: &CatalogExtension) -> Result<Vec<u8>, String> {
        if ext.download_url.is_empty() {
            return Err(format!("{} has no download URL", ext.id));
        }
        let (status, _, body) = self.get_raw(&ext.download_url)?;
        if status != 200 {
            return Err(format!("Download {}@{} returned HTTP {status}", ext.id, ext.latest_version));
        }
        Ok(body)
    }
}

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

/// Picks the verification key: the pinned key when set, otherwise the index key.
pub fn effective_public_key<'a>(index_key: &'a str) -> Result<&'a str, String> {
    if !PINNED_PUBLIC_KEY_B64.starts_with("__") {
        if !index_key.is_empty() && index_key != PINNED_PUBLIC_KEY_B64 {
            return Err("Marketplace signing key does not match the key pinned in Slate".into());
        }
        return Ok(PINNED_PUBLIC_KEY_B64);
    }
    if index_key.is_empty() {
        return Err("Marketplace index is missing its signing key".into());
    }
    Ok(index_key)
}

struct MarketplaceState {
    registry_url: String,
    query: String,
    category: String,
    filters_open: bool,
    index: MarketplaceIndex,
    catalog: Vec<CatalogExtension>,
    loading: bool,
    last_error: Option<String>,
    installing: HashSet<String>,
    completed_installs: Vec<(CatalogExtension, String, Result<Vec<u8>, String>)>,
    needs_feed_refresh: bool,
}

/// Internal Extensions Marketplace plugin (`strata.marketplace`).
pub struct MarketplacePlugin {
    host: PluginHost,
    inner: Arc<RwLock<MarketplaceState>>,
}

impl MarketplacePlugin {
    /// Creates the plugin and starts loading the online index on a background thread, so
    /// startup never blocks on network I/O.
    pub fn new(host: PluginHost, registry_url: impl Into<String>) -> Arc<Self> {
        let p = Self::new_offline(host, registry_url);
        p.refresh_catalog();
        p
    }

    /// Creates the plugin without fetching (used by tests and until the first refresh).
    pub fn new_offline(host: PluginHost, registry_url: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            host,
            inner: Arc::new(RwLock::new(MarketplaceState {
                registry_url: registry_url.into(),
                query: String::new(),
                category: "All".to_string(),
                filters_open: false,
                index: MarketplaceIndex::default(),
                catalog: Vec::new(),
                loading: false,
                last_error: None,
                installing: HashSet::new(),
                completed_installs: Vec::new(),
                needs_feed_refresh: false,
            })),
        })
    }

    pub fn plugin_host(&self) -> &PluginHost {
        &self.host
    }

    /// Replaces the cached index and re-applies the active search/category filter.
    pub fn set_index(&self, index: MarketplaceIndex) {
        if let Ok(mut st) = self.inner.write() {
            st.catalog = index.filter(&st.query, &st.category);
            st.index = index;
            st.last_error = None;
            st.loading = false;
        }
    }

    fn apply_filter(&self) {
        if let Ok(mut st) = self.inner.write() {
            st.catalog = st.index.filter(&st.query, &st.category);
        }
    }

    /// Fetches the online `index.json` in the background (non-blocking).
    pub fn refresh_catalog(&self) {
        let url = {
            let Ok(mut st) = self.inner.write() else { return };
            if st.loading {
                return;
            }
            st.loading = true;
            st.registry_url.clone()
        };
        let inner = Arc::clone(&self.inner);
        std::thread::spawn(move || {
            let result = RegistryHttpClient::new(&url).fetch_index();
            if let Ok(mut st) = inner.write() {
                st.loading = false;
                match result {
                    Ok(index) => {
                        st.catalog = index.filter(&st.query, &st.category);
                        st.index = index;
                        st.last_error = None;
                    }
                    Err(e) => st.last_error = Some(e),
                }
                st.needs_feed_refresh = true;
            }
        });
    }

    /// Drains background catalog refreshes and extension package downloads on the UI thread,
    /// activating verified `.slx` packages live without blocking on network I/O.
    /// Returns `true` when workbench UI state changed and needs a redraw.
    pub fn poll_completed_installs(&self, wb: &mut WorkbenchState) -> bool {
        let has_work = self
            .inner
            .read()
            .ok()
            .is_some_and(|st| st.needs_feed_refresh || !st.completed_installs.is_empty());
        if !has_work {
            return false;
        }
        let (completed, mut dirty) = {
            let Ok(mut st) = self.inner.write() else {
                return false;
            };
            let dirty = st.needs_feed_refresh;
            st.needs_feed_refresh = false;
            let completed = std::mem::take(&mut st.completed_installs);
            (completed, dirty)
        };
        for (ext, pubkey, res) in completed {
            dirty = true;
            match res {
                Ok(slx_bytes) => {
                    let expected_sha = (!ext.sha256.is_empty()).then_some(ext.sha256.as_str());
                    match self
                        .host
                        .install_slx_bytes(&slx_bytes, expected_sha, Some(pubkey.as_str()), wb)
                    {
                        Ok(rec) => {
                            self.update_detail_tabs_installed(wb, &ext.id, true);
                            wb.notify(
                                NotificationLevel::Info,
                                format!(
                                    "Installed {} v{}",
                                    rec.manifest.name, rec.manifest.version
                                ),
                                Some("Extension hot-activated live with zero restart.".into()),
                                "strata.marketplace",
                            );
                        }
                        Err(e) => {
                            wb.notify(
                                NotificationLevel::Error,
                                format!("Failed to install {}: {e}", ext.name),
                                Some(e),
                                "strata.marketplace",
                            );
                        }
                    }
                }
                Err(e) => {
                    wb.notify(
                        NotificationLevel::Error,
                        format!("Failed downloading {}", ext.name),
                        Some(e),
                        "strata.marketplace",
                    );
                }
            }
        }
        if dirty {
            wb.refresh_plugin_feeds();
        }
        dirty
    }

    fn update_detail_tabs_installed(&self, wb: &mut WorkbenchState, ext_id: &str, installed: bool) {
        for g in &mut wb.groups {
            for tab in &mut g.tabs {
                if let TabContent::ExtensionDetail(ref mut d) = tab.content {
                    if d.id == ext_id {
                        d.installed = installed;
                        d.enabled = installed;
                    }
                }
            }
        }
    }

    pub fn action_hook(self: &Arc<Self>) -> WorkbenchActionHook {
        let plugin = Arc::clone(self);
        Arc::new(move |wb: &mut WorkbenchState, cmd: &str, args: Value| -> Option<Result<Value, String>> {
            match cmd {
                "marketplace.refresh" => {
                    plugin.refresh_catalog();
                    Some(Ok(json!(true)))
                }
                "marketplace.setQuery" => {
                    if let Some(q) = args.as_str() {
                        if let Ok(mut st) = plugin.inner.write() {
                            st.query = q.to_string();
                        }
                        plugin.apply_filter();
                    }
                    Some(Ok(json!(true)))
                }
                "marketplace.clearSearch" => {
                    if let Ok(mut st) = plugin.inner.write() {
                        st.query.clear();
                        st.category = "All".to_string();
                        st.filters_open = false;
                    }
                    plugin.apply_filter();
                    Some(Ok(json!(true)))
                }
                "marketplace.toggleFilters" => {
                    if let Ok(mut st) = plugin.inner.write() {
                        st.filters_open = !st.filters_open;
                    }
                    Some(Ok(json!(true)))
                }
                "marketplace.setCategory" => {
                    if let Some(c) = args.as_str() {
                        if let Ok(mut st) = plugin.inner.write() {
                            st.category = c.to_string();
                        }
                        plugin.apply_filter();
                    }
                    Some(Ok(json!(true)))
                }
                "marketplace.openDetail" => {
                    let ext_id = args.as_str()?.to_string();
                    let found = plugin
                        .inner
                        .read()
                        .ok()
                        .and_then(|st| st.index.extensions.iter().find(|e| e.id == ext_id).cloned());
                    let found = found.or_else(|| {
                        plugin.host.list_installed().into_iter().find(|r| r.manifest.id == ext_id).map(|r| {
                            let m = r.manifest;
                            CatalogExtension {
                                id: m.id,
                                name: m.name,
                                publisher: m.publisher,
                                description: m.description,
                                runtime: String::new(),
                                categories: m.categories,
                                capabilities: Vec::new(),
                                downloads: 0,
                                latest_version: m.version,
                                readme: String::new(),
                                sha256: String::new(),
                                download_url: String::new(),
                            }
                        })
                    });
                    if let Some(ext) = found {
                        let installed = plugin.host.is_installed(&ext.id);
                        wb.open_extension_detail(ExtensionDetailViewData {
                            id: ext.id,
                            name: ext.name,
                            publisher: ext.publisher,
                            version: ext.latest_version,
                            description: ext.description,
                            readme: ext.readme,
                            categories: ext.categories,
                            capabilities: ext.capabilities,
                            installed,
                            enabled: installed,
                            downloads: ext.downloads,
                        });
                        return Some(Ok(json!(true)));
                    }
                    Some(Err(format!("Extension '{ext_id}' not found in catalog")))
                }
                "marketplace.install" => {
                    let ext_id = args.as_str()?.to_string();
                    let (url, found, index_key, already_installing) = {
                        let Ok(st) = plugin.inner.read() else {
                            return Some(Err("Marketplace lock poisoned".into()));
                        };
                        (
                            st.registry_url.clone(),
                            st.index.extensions.iter().find(|e| e.id == ext_id).cloned(),
                            st.index.public_key_b64.clone(),
                            st.installing.contains(&ext_id),
                        )
                    };
                    if already_installing {
                        return Some(Ok(json!({ "status": "installing", "id": ext_id })));
                    }
                    let Some(ext) = found else {
                        return Some(Err(format!("Extension '{ext_id}' not found in registry catalog")));
                    };
                    let pubkey = match effective_public_key(&index_key) {
                        Ok(pk) => pk.to_string(),
                        Err(e) => {
                            wb.notify(
                                NotificationLevel::Error,
                                "Marketplace signing key rejected",
                                Some(e.clone()),
                                "strata.marketplace",
                            );
                            return Some(Err(e));
                        }
                    };
                    if let Ok(mut st) = plugin.inner.write() {
                        if !st.installing.insert(ext.id.clone()) {
                            return Some(Ok(json!({ "status": "installing", "id": ext.id })));
                        }
                    }
                    wb.refresh_plugin_feeds();

                    let inner = Arc::clone(&plugin.inner);
                    let ext_c = ext.clone();
                    std::thread::spawn(move || {
                        let res = RegistryHttpClient::new(&url).download_slx(&ext_c);
                        if let Ok(mut st) = inner.write() {
                            st.installing.remove(&ext_c.id);
                            st.completed_installs.push((ext_c, pubkey, res));
                            st.needs_feed_refresh = true;
                        }
                    });
                    Some(Ok(json!({ "status": "installing", "id": ext.id })))
                }
                "marketplace.uninstall" => {
                    let ext_id = args.as_str()?.to_string();
                    plugin.host.uninstall(&ext_id, wb);
                    plugin.update_detail_tabs_installed(wb, &ext_id, false);
                    wb.refresh_plugin_feeds();
                    wb.notify(
                        NotificationLevel::Info,
                        format!("Uninstalled {ext_id}"),
                        Some("All contributed commands, themes, languages, and WASM instances cleanly disposed.".into()),
                        "strata.marketplace",
                    );
                    Some(Ok(json!(true)))
                }
                _ => None,
            }
        })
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
        let filters_on = st.filters_open || !st.category.eq_ignore_ascii_case("All");
        let text = |t: String, color: Option<String>| PluginViewNode::Text {
            text: t,
            muted: true,
            mono: false,
            bold: false,
            color,
        };
        match view_id {
            "extensions.header" => {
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
                Some(PluginViewNode::Column {
                    gap: 4,
                    padding: 0,
                    children: kids,
                })
            }
            "extensions.search_results" => {
                if st.query.trim().is_empty() && st.category.eq_ignore_ascii_case("All") {
                    return None;
                }
                let mut kids = Vec::new();
                if st.loading && st.index.extensions.is_empty() {
                    kids.push(text("Loading extensions from the online Marketplace...".into(), None));
                } else if let Some(err) = &st.last_error {
                    if st.index.extensions.is_empty() {
                        kids.push(text(format!("Offline: {err}"), Some("#cca700".into())));
                    }
                }
                if st.catalog.is_empty() && kids.is_empty() {
                    kids.push(text("No extensions found.".into(), None));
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
            "extensions.installed" => {
                let installed = self.host.list_installed();
                if installed.is_empty() {
                    return Some(PluginViewNode::Column {
                        gap: 0,
                        padding: 8,
                        children: vec![text("No extensions installed.".into(), None)],
                    });
                }
                let kids = installed
                    .into_iter()
                    .map(|rec| {
                        let m = &rec.manifest;
                        let cat = st.index.extensions.iter().find(|e| e.id == m.id);
                        let categories: Vec<String> = cat
                            .map(|e| e.categories.clone())
                            .unwrap_or_else(|| m.categories.clone());
                        let (mono, icon, bg) =
                            extension_icon_style(&m.id, &categories, &format!("{:?}", m.runtime).to_ascii_lowercase());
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
                Some(PluginViewNode::Column {
                    gap: 0,
                    padding: 0,
                    children: kids,
                })
            }
            "extensions.recommended" | "extensions.marketplace" => {
                if st.loading && st.index.extensions.is_empty() {
                    return Some(PluginViewNode::Column {
                        gap: 0,
                        padding: 8,
                        children: vec![text("Loading extensions from the online Marketplace...".into(), None)],
                    });
                }
                if let (Some(err), true) = (&st.last_error, st.index.extensions.is_empty()) {
                    return Some(PluginViewNode::Column {
                        gap: 0,
                        padding: 8,
                        children: vec![text(format!("Offline: {err}"), Some("#cca700".into()))],
                    });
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
                Some(PluginViewNode::Column {
                    gap: 0,
                    padding: 0,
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

    const SAMPLE: &str = r#"{"schema_version":1,"public_key_b64":"AAAA","extensions":[
        {"id":"slate.lsp-rust","name":"rust-analyzer","publisher":"slate","description":"Rust IntelliSense","categories":["Language Servers"],"latest_version":"1.0.0","download_url":"extensions/slate.lsp-rust-1.0.0.slx","sha256":"abc"},
        {"id":"slate.theme-nordic-slate","name":"Nordic Slate","publisher":"slate","description":"Dark theme","categories":["Themes"],"latest_version":"1.0.0","download_url":"extensions/slate.theme-nordic-slate-1.0.0.slx","sha256":"def"}]}"#;

    #[test]
    fn index_parses_and_filters_client_side() {
        let idx = MarketplaceIndex::parse(SAMPLE.as_bytes()).unwrap();
        assert_eq!(idx.extensions.len(), 2);
        assert_eq!(idx.filter("", "All").len(), 2);
        assert_eq!(idx.filter("", "Language Servers").len(), 1);
        assert_eq!(idx.filter("nordic", "All")[0].id, "slate.theme-nordic-slate");
        assert!(idx.filter("rust", "Themes").is_empty());
    }

    #[test]
    fn rejects_non_https_and_local_registries() {
        for bad in [
            "http://marketplace.slate.larvance.com",
            "http://127.0.0.1:8080",
            "https://localhost:8080",
            "https://127.0.0.1",
            "ftp://example.com",
        ] {
            assert!(RegistryHttpClient::validate_url(bad).is_err(), "{bad}");
        }
        assert!(RegistryHttpClient::validate_url(DEFAULT_MARKETPLACE_URL).is_ok());
        assert!(RegistryHttpClient::new("http://127.0.0.1:8080").fetch_index().is_err());
    }

    #[test]
    fn default_marketplace_is_online_https() {
        assert!(DEFAULT_MARKETPLACE_URL.starts_with("https://"));
        assert!(!DEFAULT_MARKETPLACE_URL.contains("127.0.0.1"));
        assert!(!DEFAULT_MARKETPLACE_URL.contains("localhost"));
    }

    #[test]
    fn relative_download_urls_resolve_against_base() {
        let c = RegistryHttpClient::new("https://marketplace.slate.larvance.com/");
        assert_eq!(
            c.absolute("extensions/a.slx"),
            "https://marketplace.slate.larvance.com/extensions/a.slx"
        );
    }

    fn panel_plugin() -> Arc<MarketplacePlugin> {
        let p = MarketplacePlugin::new_offline(PluginHost::new(std::env::temp_dir().join("slate-panel-test-ext")), DEFAULT_MARKETPLACE_URL);
        p.set_index(MarketplaceIndex::parse(SAMPLE.as_bytes()).unwrap());
        p
    }

    fn count_cards(n: &PluginViewNode) -> usize {
        match n {
            PluginViewNode::ExtensionCard { .. } => 1,
            PluginViewNode::Column { children, .. } | PluginViewNode::Row { children, .. } => {
                children.iter().map(count_cards).sum()
            }
            _ => 0,
        }
    }

    #[test]
    fn extensions_panel_emits_pinned_search_and_split_cards_when_empty() {
        let p = panel_plugin();
        let header = p.render_view("extensions.header").unwrap();
        let PluginViewNode::Column { children, .. } = header else { panic!("column") };
        assert!(matches!(children[0], PluginViewNode::SearchInput { .. }));
        assert!(p.render_view("extensions.search_results").is_none());
        let rec = p.render_view("extensions.recommended").unwrap();
        assert_eq!(count_cards(&rec), 2);
    }

    #[test]
    fn extensions_panel_emits_flat_search_results_when_query_active() {
        let p = panel_plugin();
        {
            let mut st = p.inner.write().unwrap();
            st.query = "nordic".into();
        }
        p.apply_filter();
        let res = p.render_view("extensions.search_results").unwrap();
        assert_eq!(count_cards(&res), 1);
        {
            let mut st = p.inner.write().unwrap();
            st.query.clear();
        }
        p.apply_filter();
        assert!(p.render_view("extensions.search_results").is_none());
    }

    #[test]
    fn packed_dist_all_extensions_install_and_uninstall_cleanly() {
        let dist = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../marketplace-dist");
        let Ok(raw) = std::fs::read(dist.join("index.json")) else {
            return;
        };
        let idx = MarketplaceIndex::parse(&raw).unwrap();
        let key = effective_public_key(&idx.public_key_b64).unwrap().to_string();
        let tmp = std::env::temp_dir().join(format!("slate-e2e-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let host = PluginHost::new(tmp.join("ext"));
        let mut wb = WorkbenchState::new(&tmp);
        for ext in &idx.extensions {
            let bytes = std::fs::read(dist.join(&ext.download_url)).unwrap();
            host.install_slx_bytes(&bytes, Some(&ext.sha256), Some(&key), &mut wb)
                .unwrap_or_else(|e| panic!("install {}: {e}", ext.id));
            assert!(host.is_installed(&ext.id), "{}", ext.id);
            host.uninstall(&ext.id, &mut wb);
            assert!(!host.is_installed(&ext.id), "{}", ext.id);
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// When a locally packed `marketplace-dist/` exists, every bundle must verify against the
    /// key pinned in this binary and match the SHA-256 published in the index.
    #[test]
    fn packed_dist_verifies_against_pinned_key() {
        let dist = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../marketplace-dist");
        let Ok(raw) = std::fs::read(dist.join("index.json")) else {
            return;
        };
        let idx = MarketplaceIndex::parse(&raw).unwrap();
        assert!(!idx.extensions.is_empty());
        let key = effective_public_key(&idx.public_key_b64).expect("index key matches pinned key");
        for ext in &idx.extensions {
            let bytes = std::fs::read(dist.join(&ext.download_url)).unwrap();
            let pkg = slate_plugin_host::SlxPackage::from_bytes(&bytes).unwrap();
            assert_eq!(pkg.sha256, ext.sha256, "{}", ext.id);
            pkg.verify_signature(key).unwrap_or_else(|e| panic!("{}: {e}", ext.id));
        }
    }
}
