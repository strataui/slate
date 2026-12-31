use std::collections::HashMap;
use std::io::Read;
use std::time::Duration;

use super::catalog::{CatalogExtension, MarketplaceIndex};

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

    pub(super) fn absolute(&self, path_or_url: &str) -> String {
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
