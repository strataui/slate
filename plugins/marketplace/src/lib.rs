//! Extensions Marketplace Plugin (`strata.marketplace`).
//!
//! Talks live over HTTP/1.1 to the Go `.slx` Extension Registry & Marketplace Server:
//! - Searches and filters published extensions (`GET /api/v1/extensions`)
//! - Opens rich Extension Detail tabs (`README.md`, capabilities, downloads, version)
//! - Downloads signed `.slx` bundles (`GET /api/v1/extensions/{id}/{ver}/download`)
//! - Fetches registry Ed25519 public key (`GET /api/v1/public-key`)
//! - Verifies SHA-256 + Ed25519 cryptographic signature and hot-activates WASM, Theme, and
//!   Language extensions live via [`PluginHost`] with ZERO restart!

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use slate_plugin_api::{
    Capability, ContributedActivityContainer, ContributedCommand, ContributedView,
    NotificationLevel, PluginActionButton, PluginContributes, PluginManifest, PluginViewNode,
    StudioPlugin,
};
use slate_plugin_host::PluginHost;
use slate_workbench::{
    ExtensionDetailViewData, TabContent, WorkbenchActionHook, WorkbenchState,
};

/// Catalog entry returned by the Go Registry Server `GET /api/v1/extensions`.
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
}

/// Pure-Rust zero-dependency HTTP/1.1 client for communicating with the Go Registry Server.
#[derive(Debug, Clone)]
pub struct RegistryHttpClient {
    base_url: String,
}

/// Raw HTTP/1.1 response tuple `(status_code, headers_lowercase, body_bytes)`.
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

    fn parse_host_port_prefix(&self) -> Result<(String, u16, String), String> {
        let rest = self
            .base_url
            .strip_prefix("http://")
            .ok_or_else(|| format!("Registry URL must start with http:// (got {})", self.base_url))?;
        let (host_port, prefix) = match rest.find('/') {
            Some(idx) => (&rest[..idx], rest[idx..].trim_end_matches('/').to_string()),
            None => (rest, String::new()),
        };
        let (host, port) = match host_port.rsplit_once(':') {
            Some((h, p)) => (
                h.to_string(),
                p.parse::<u16>()
                    .map_err(|_| format!("Invalid port in registry URL: {host_port}"))?,
            ),
            None => (host_port.to_string(), 80),
        };
        Ok((host, port, prefix))
    }

    /// Executes an HTTP/1.1 GET and returns `(status_code, headers_lowercase, raw_body_bytes)`.
    pub fn get_raw(&self, path_and_query: &str) -> Result<HttpRawResponse, String> {
        let (host, port, prefix) = self.parse_host_port_prefix()?;
        let addr = format!("{host}:{port}");
        let mut stream = TcpStream::connect(&addr)
            .map_err(|e| format!("Cannot reach registry at {addr}: {e}"))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

        let full_path = format!("{prefix}{path_and_query}");
        let req = format!(
            "GET {full_path} HTTP/1.1\r\nHost: {host}:{port}\r\nUser-Agent: slate/0.1\r\nConnection: close\r\n\r\n"
        );
        stream
            .write_all(req.as_bytes())
            .and_then(|_| stream.flush())
            .map_err(|e| format!("HTTP write failed: {e}"))?;

        let mut raw = Vec::new();
        stream
            .read_to_end(&mut raw)
            .map_err(|e| format!("HTTP read failed: {e}"))?;

        let sep = raw
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or_else(|| "Malformed HTTP response".to_string())?;
        let header_str = String::from_utf8_lossy(&raw[..sep]);
        let mut lines = header_str.lines();
        let status = lines
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(500);
        let mut headers = HashMap::new();
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
            }
        }
        let body_slice = &raw[sep + 4..];
        let body = if headers
            .get("transfer-encoding")
            .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"))
        {
            decode_chunked(body_slice)
        } else {
            body_slice.to_vec()
        };
        Ok((status, headers, body))
    }

    pub fn fetch_public_key(&self) -> Result<String, String> {
        let (status, _, body) = self.get_raw("/api/v1/public-key")?;
        if status != 200 {
            return Err(format!("GET /api/v1/public-key returned HTTP {status}"));
        }
        let val: Value =
            serde_json::from_slice(&body).map_err(|e| format!("Invalid public-key JSON: {e}"))?;
        val.get("public_key_b64")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| "Missing public_key_b64 in response".to_string())
    }

    pub fn search(&self, query: &str, category: &str) -> Result<Vec<CatalogExtension>, String> {
        let mut qs = Vec::new();
        if !query.trim().is_empty() {
            qs.push(format!("q={}", url_encode(query.trim())));
        }
        if !category.trim().is_empty() && !category.eq_ignore_ascii_case("all") {
            qs.push(format!("category={}", url_encode(category.trim())));
        }
        let path = if qs.is_empty() {
            "/api/v1/extensions".to_string()
        } else {
            format!("/api/v1/extensions?{}", qs.join("&"))
        };
        let (status, _, body) = self.get_raw(&path)?;
        if status != 200 {
            return Err(format!("GET {path} returned HTTP {status}"));
        }
        let val: Value =
            serde_json::from_slice(&body).map_err(|e| format!("Invalid catalog JSON: {e}"))?;
        let exts = val
            .get("extensions")
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new()));
        serde_json::from_value(exts).map_err(|e| format!("Catalog parse error: {e}"))
    }

    pub fn download_slx(&self, id: &str, version: &str) -> Result<(Vec<u8>, Option<String>), String> {
        let path = format!("/api/v1/extensions/{id}/{version}/download");
        let (status, headers, body) = self.get_raw(&path)?;
        if status != 200 {
            return Err(format!("Download {id}@{version} returned HTTP {status}"));
        }
        let sha = headers.get("x-slx-sha256").cloned();
        Ok((body, sha))
    }
}

fn decode_chunked(mut data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while !data.is_empty() {
        let Some(crlf) = data.windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let hex_line = String::from_utf8_lossy(&data[..crlf]);
        let hex_part = hex_line.split(';').next().unwrap_or("").trim();
        let Ok(len) = usize::from_str_radix(hex_part, 16) else {
            break;
        };
        data = &data[crlf + 2..];
        if len == 0 {
            break;
        }
        let take = len.min(data.len());
        out.extend_from_slice(&data[..take]);
        data = &data[take..];
        if data.starts_with(b"\r\n") {
            data = &data[2..];
        }
    }
    out
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

struct MarketplaceState {
    registry_url: String,
    query: String,
    category: String,
    catalog: Vec<CatalogExtension>,
    last_error: Option<String>,
}

/// Internal Extensions Marketplace plugin (`strata.marketplace`).
pub struct MarketplacePlugin {
    host: PluginHost,
    inner: RwLock<MarketplaceState>,
}

impl MarketplacePlugin {
    pub fn new(host: PluginHost, registry_url: impl Into<String>) -> Arc<Self> {
        let url = registry_url.into();
        let p = Arc::new(Self {
            host,
            inner: RwLock::new(MarketplaceState {
                registry_url: url,
                query: String::new(),
                category: "All".to_string(),
                catalog: Vec::new(),
                last_error: None,
            }),
        });
        p.refresh_catalog();
        p
    }

    pub fn plugin_host(&self) -> &PluginHost {
        &self.host
    }

    pub fn refresh_catalog(&self) {
        let (url, query, cat) = {
            let Ok(st) = self.inner.read() else {
                return;
            };
            (st.registry_url.clone(), st.query.clone(), st.category.clone())
        };
        let client = RegistryHttpClient::new(&url);
        match client.search(&query, &cat) {
            Ok(list) => {
                if let Ok(mut st) = self.inner.write() {
                    st.catalog = list;
                    st.last_error = None;
                }
            }
            Err(e) => {
                if let Ok(mut st) = self.inner.write() {
                    st.last_error = Some(e);
                }
            }
        }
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
                    // Pick up registry URL from settings if edited at runtime.
                    let cfg_url = wb.settings.get_string(
                        "extensions.registryUrl",
                        None,
                        &plugin
                            .inner
                            .read()
                            .ok()
                            .map(|s| s.registry_url.clone())
                            .unwrap_or_else(|| "http://127.0.0.1:8080".to_string()),
                    );
                    if let Ok(mut st) = plugin.inner.write() {
                        st.registry_url = cfg_url;
                    }
                    plugin.refresh_catalog();
                    Some(Ok(json!(true)))
                }
                "marketplace.setQuery" => {
                    if let Some(q) = args.as_str() {
                        if let Ok(mut st) = plugin.inner.write() {
                            st.query = q.to_string();
                        }
                        plugin.refresh_catalog();
                    }
                    Some(Ok(json!(true)))
                }
                "marketplace.setCategory" => {
                    if let Some(c) = args.as_str() {
                        if let Ok(mut st) = plugin.inner.write() {
                            st.category = c.to_string();
                        }
                        plugin.refresh_catalog();
                    }
                    Some(Ok(json!(true)))
                }
                "marketplace.openDetail" => {
                    let ext_id = args.as_str()?.to_string();
                    let found = plugin
                        .inner
                        .read()
                        .ok()
                        .and_then(|st| st.catalog.iter().find(|e| e.id == ext_id).cloned());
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
                    let (url, found) = {
                        let Ok(st) = plugin.inner.read() else {
                            return Some(Err("Marketplace lock poisoned".into()));
                        };
                        (
                            st.registry_url.clone(),
                            st.catalog.iter().find(|e| e.id == ext_id).cloned(),
                        )
                    };
                    let Some(ext) = found else {
                        return Some(Err(format!("Extension '{ext_id}' not found in registry catalog")));
                    };
                    let client = RegistryHttpClient::new(&url);
                    let pubkey = match client.fetch_public_key() {
                        Ok(pk) => pk,
                        Err(e) => {
                            wb.notify(NotificationLevel::Error, "Failed fetching registry public key", Some(e.clone()), "strata.marketplace");
                            return Some(Err(e));
                        }
                    };
                    let (slx_bytes, hdr_sha) = match client.download_slx(&ext.id, &ext.latest_version) {
                        Ok(res) => res,
                        Err(e) => {
                            wb.notify(NotificationLevel::Error, format!("Failed downloading {}", ext.name), Some(e.clone()), "strata.marketplace");
                            return Some(Err(e));
                        }
                    };
                    let fallback_sha = if ext.sha256.is_empty() {
                        None
                    } else {
                        Some(ext.sha256.as_str())
                    };
                    let expected_sha = hdr_sha.as_deref().or(fallback_sha);

                    match plugin
                        .host
                        .install_slx_bytes(&slx_bytes, expected_sha, Some(&pubkey), wb)
                    {
                        Ok(rec) => {
                            plugin.update_detail_tabs_installed(wb, &ext.id, true);
                            plugin.refresh_catalog();
                            wb.refresh_plugin_feeds();
                            wb.notify(
                                NotificationLevel::Info,
                                format!("Installed {} v{} (Ed25519 verified)", rec.manifest.name, rec.manifest.version),
                                Some("Extension hot-activated live with zero restart.".into()),
                                "strata.marketplace",
                            );
                            Some(Ok(json!({
                                "installed": rec.manifest.id,
                                "version": rec.manifest.version,
                                "sha256": rec.sha256
                            })))
                        }
                        Err(e) => {
                            wb.notify(
                                NotificationLevel::Error,
                                format!("Install verification failed for {}", ext.name),
                                Some(e.clone()),
                                "strata.marketplace",
                            );
                            Some(Err(e))
                        }
                    }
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
            "Browse, search, cryptographically verify, and hot-install .slx extensions from the Go Extension Registry.",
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
                    id: "extensions.marketplace".into(),
                    container_id: "extensions".into(),
                    title: "MARKETPLACE".into(),
                    order: 0,
                    when: None,
                    default_collapsed: false,
                },
                ContributedView {
                    id: "extensions.installed".into(),
                    container_id: "extensions".into(),
                    title: "INSTALLED".into(),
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
            "extensions.marketplace" => {
                let mut kids = vec![
                    PluginViewNode::Input {
                        id: "marketplace-search-input".into(),
                        placeholder: "Search Extensions in Registry...".into(),
                        value: st.query.clone(),
                        change_command: Some("marketplace.setQuery".into()),
                        submit_command: Some("marketplace.refresh".into()),
                    },
                    PluginViewNode::Row {
                        gap: 4,
                        padding: 2,
                        children: ["All", "Themes", "Programming Languages", "Productivity"]
                            .into_iter()
                            .map(|cat| PluginViewNode::Button {
                                label: match cat {
                                    "Programming Languages" => "Langs".into(),
                                    "Productivity" => "Tools".into(),
                                    other => other.into(),
                                },
                                codicon: None,
                                primary: st.category.eq_ignore_ascii_case(cat),
                                command: "marketplace.setCategory".into(),
                                args: json!(cat),
                                tooltip: Some(format!("Filter by {cat}")),
                            })
                            .collect(),
                    },
                    PluginViewNode::Row {
                        gap: 6,
                        padding: 2,
                        children: vec![
                            PluginViewNode::Text {
                                text: format!("Registry: {}", st.registry_url),
                                muted: true,
                                mono: true,
                                bold: false,
                                color: None,
                            },
                            PluginViewNode::Button {
                                label: String::new(),
                                codicon: Some("refresh".into()),
                                primary: false,
                                command: "marketplace.refresh".into(),
                                args: Value::Null,
                                tooltip: Some("Refresh catalog from Go Registry Server".into()),
                            },
                        ],
                    },
                ];

                if let Some(err) = &st.last_error {
                    kids.push(PluginViewNode::Text {
                        text: format!("Offline: {err}"),
                        muted: true,
                        mono: false,
                        bold: false,
                        color: Some("#cca700".into()),
                    });
                } else if st.catalog.is_empty() {
                    kids.push(PluginViewNode::Text {
                        text: "No extensions matched your filter.".into(),
                        muted: true,
                        mono: false,
                        bold: false,
                        color: None,
                    });
                }

                for ext in &st.catalog {
                    let installed = self.host.is_installed(&ext.id);
                    let badge = if installed {
                        Some("✓".to_string())
                    } else if ext.runtime == "wasm" {
                        Some("WASM".to_string())
                    } else {
                        Some(format!("v{}", ext.latest_version))
                    };
                    let action = if installed {
                        PluginActionButton::new(
                            "trash",
                            "Uninstall Extension",
                            "marketplace.uninstall",
                            json!(ext.id),
                        )
                    } else {
                        PluginActionButton::new(
                            "cloud-download",
                            "Install Extension",
                            "marketplace.install",
                            json!(ext.id),
                        )
                    };
                    kids.push(PluginViewNode::TreeItem {
                        id: format!("ext:{}", ext.id),
                        label: ext.name.clone(),
                        description: Some(ext.publisher.clone()),
                        codicon: Some("extensions".into()),
                        file_icon_path: None,
                        is_dir: false,
                        depth: 0,
                        expandable: false,
                        expanded: false,
                        selected: false,
                        dimmed: false,
                        label_color: None,
                        badge,
                        badge_color: Some(if installed {
                            "#73c991".into()
                        } else if ext.runtime == "wasm" {
                            "#c586c0".into()
                        } else {
                            "#3794ff".into()
                        }),
                        click_command: Some("marketplace.openDetail".into()),
                        click_args: json!(ext.id),
                        actions: vec![action],
                    });
                }

                Some(PluginViewNode::Column {
                    gap: 4,
                    padding: 6,
                    children: kids,
                })
            }
            "extensions.installed" => {
                let installed = self.host.list_installed();
                if installed.is_empty() {
                    return Some(PluginViewNode::Text {
                        text: "No third-party .slx extensions installed yet.".into(),
                        muted: true,
                        mono: false,
                        bold: false,
                        color: None,
                    });
                }
                let kids = installed
                    .into_iter()
                    .map(|rec| PluginViewNode::TreeItem {
                        id: format!("inst:{}", rec.manifest.id),
                        label: rec.manifest.name.clone(),
                        description: Some(format!("v{} · {}", rec.manifest.version, rec.manifest.id)),
                        codicon: Some("check".into()),
                        file_icon_path: None,
                        is_dir: false,
                        depth: 0,
                        expandable: false,
                        expanded: false,
                        selected: false,
                        dimmed: false,
                        label_color: None,
                        badge: Some("ACTIVE".into()),
                        badge_color: Some("#73c991".into()),
                        click_command: Some("marketplace.openDetail".into()),
                        click_args: json!(rec.manifest.id),
                        actions: vec![PluginActionButton::new(
                            "trash",
                            "Uninstall",
                            "marketplace.uninstall",
                            json!(rec.manifest.id),
                        )],
                    })
                    .collect();
                Some(PluginViewNode::Column {
                    gap: 2,
                    padding: 6,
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
    use std::net::TcpListener;

    #[test]
    fn http_client_parses_catalog_and_public_key_over_tcp() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        let srv = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 1024];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                if req.starts_with("GET /api/v1/public-key") {
                    let body = r#"{"algorithm":"Ed25519","public_key_b64":"AAAA"}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = stream.write_all(resp.as_bytes());
                } else if req.starts_with("GET /api/v1/extensions") {
                    let body = r#"{"total":1,"extensions":[{"id":"strata.demo","name":"Demo Ext","publisher":"strata","description":"Hi","runtime":"declarative","categories":["Themes"],"capabilities":["themes"],"downloads":5,"latest_version":"1.0.0","readme":"hi","sha256":"abc"}]}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = stream.write_all(resp.as_bytes());
                }
            }
        });

        let client = RegistryHttpClient::new(format!("http://127.0.0.1:{port}"));
        assert_eq!(client.fetch_public_key().unwrap(), "AAAA");
        let list = client.search("demo", "All").unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "strata.demo");
        srv.join().unwrap();
    }
}
