//! Slate Icon Library: Codicon UI glyphs + Multi-Color File Icon Themes.

pub mod codicons;
pub mod file_icons;

pub use codicons::{render_codicon, Codicon};
pub use file_icons::{render_file_icon, FileIconSpec, FileIconTheme};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_codicon_lookup_and_render() {
        assert_eq!(Codicon::from_name("files"), Some(Codicon::Files));
        assert_eq!(Codicon::from_name("codicon:source-control"), Some(Codicon::SourceControl));
        assert_eq!(Codicon::from_name("remote-explorer"), Some(Codicon::RemoteExplorer));
        assert_eq!(Codicon::from_name("nonexistent"), None);

        let node = render_codicon(Codicon::StrataMark, 18.0, Some("#007acc"));
        assert!(matches!(node, strata_dom::NodeBlueprint::Element { .. }));
    }

    #[test]
    fn test_file_icon_resolution_and_json_override() {
        let theme = FileIconTheme::strata_seti();
        assert_eq!(theme.resolve("src/main.rs", false, false).id, "rust");
        assert_eq!(theme.resolve("Cargo.toml", false, false).id, "cargo-toml");
        assert_eq!(theme.resolve("Cargo.lock", false, false).id, "cargo-lock");
        assert_eq!(theme.resolve(".gitignore", false, false).id, "git");
        assert_eq!(theme.resolve("README.md", false, false).id, "readme");
        assert_eq!(theme.resolve("Dockerfile", false, false).id, "docker");
        assert_eq!(theme.resolve("server/main.go", false, false).id, "go");
        assert_eq!(theme.resolve("ext/demo.slx", false, false).id, "slx");
        assert!(theme.resolve("src", true, true).is_expanded);

        let json = serde_json::to_string(&theme).unwrap();
        let roundtrip = FileIconTheme::from_json(&json).unwrap();
        assert_eq!(roundtrip.id, theme.id);
        assert_eq!(roundtrip.resolve("lib.rs", false, false).color, "#dea584");
    }
}
