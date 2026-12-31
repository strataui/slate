//! Extensions Marketplace Plugin (`strata.marketplace`).
//!
//! Talks to the online Slate Marketplace over HTTPS only (static `index.json` + signed `.slx`
//! bundles on a free CDN). There is no local registry, even in development builds:
//! - Fetches `GET /index.json` in the background and filters/searches it client-side
//! - Opens rich Extension Detail tabs (`README.md`, capabilities, version)
//! - Downloads signed `.slx` bundles from each entry's `download_url`
//! - Verifies SHA-256 + Ed25519 against the signing key pinned in this binary and hot-activates
//!   language servers, themes and tools live via [`PluginHost`] with ZERO restart!

mod catalog;
mod client;
mod plugin;
#[cfg(test)]
mod tests;
mod views;

pub use catalog::{
    effective_public_key, CatalogExtension, MarketplaceIndex, CATEGORIES, DEFAULT_MARKETPLACE_URL,
    PINNED_PUBLIC_KEY_B64,
};
pub use client::{HttpRawResponse, RegistryHttpClient};
pub use plugin::MarketplacePlugin;
pub use views::{build_extension_card, extension_icon_style, format_downloads};
