use serde::{Deserialize, Serialize};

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
