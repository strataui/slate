use std::collections::HashSet;
use std::sync::{Arc, RwLock};

use serde_json::{json, Value};
use slate_plugin_api::NotificationLevel;
use slate_plugin_host::PluginHost;
use slate_workbench::{
    ExtensionDetailViewData, TabContent, WorkbenchActionHook, WorkbenchState,
};

use super::catalog::{effective_public_key, CatalogExtension, MarketplaceIndex};
use super::client::RegistryHttpClient;

pub(super) struct MarketplaceState {
    registry_url: String,
    pub(super) query: String,
    pub(super) category: String,
    pub(super) filters_open: bool,
    pub(super) index: MarketplaceIndex,
    pub(super) catalog: Vec<CatalogExtension>,
    pub(super) loading: bool,
    pub(super) last_error: Option<String>,
    pub(super) installing: HashSet<String>,
    completed_installs: Vec<(CatalogExtension, String, Result<Vec<u8>, String>)>,
    needs_feed_refresh: bool,
}

/// Internal Extensions Marketplace plugin (`strata.marketplace`).
pub struct MarketplacePlugin {
    pub(super) host: PluginHost,
    pub(super) inner: Arc<RwLock<MarketplaceState>>,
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

    pub(super) fn apply_filter(&self) {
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
        Arc::new(
            move |wb: &mut WorkbenchState, cmd: &str, args: Value| -> Option<Result<Value, String>> {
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
                    "marketplace.openDetail" => plugin.handle_open_detail(wb, &args),
                    "marketplace.install" => plugin.handle_install(wb, &args),
                    "marketplace.uninstall" => plugin.handle_uninstall(wb, &args),
                    _ => None,
                }
            },
        )
    }

    fn handle_open_detail(
        &self,
        wb: &mut WorkbenchState,
        args: &Value,
    ) -> Option<Result<Value, String>> {
        let ext_id = args.as_str()?.to_string();
        let found = self
            .inner
            .read()
            .ok()
            .and_then(|st| st.index.extensions.iter().find(|e| e.id == ext_id).cloned());
        let found = found.or_else(|| {
            self.host.list_installed().into_iter().find(|r| r.manifest.id == ext_id).map(|r| {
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
            let installed = self.host.is_installed(&ext.id);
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

    fn handle_install(
        &self,
        wb: &mut WorkbenchState,
        args: &Value,
    ) -> Option<Result<Value, String>> {
        let ext_id = args.as_str()?.to_string();
        let (url, found, index_key, already_installing) = {
            let Ok(st) = self.inner.read() else {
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
        if let Ok(mut st) = self.inner.write() {
            if !st.installing.insert(ext.id.clone()) {
                return Some(Ok(json!({ "status": "installing", "id": ext.id })));
            }
        }
        wb.refresh_plugin_feeds();

        let inner = Arc::clone(&self.inner);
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

    fn handle_uninstall(
        &self,
        wb: &mut WorkbenchState,
        args: &Value,
    ) -> Option<Result<Value, String>> {
        let ext_id = args.as_str()?.to_string();
        self.host.uninstall(&ext_id, wb);
        self.update_detail_tabs_installed(wb, &ext_id, false);
        wb.refresh_plugin_feeds();
        wb.notify(
            NotificationLevel::Info,
            format!("Uninstalled {ext_id}"),
            Some("All contributed commands, themes, languages, and WASM instances cleanly disposed.".into()),
            "strata.marketplace",
        );
        Some(Ok(json!(true)))
    }
}
