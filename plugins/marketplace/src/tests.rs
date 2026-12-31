use std::sync::Arc;

use slate_plugin_api::{PluginViewNode, StudioPlugin};
use slate_plugin_host::PluginHost;
use slate_workbench::WorkbenchState;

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
