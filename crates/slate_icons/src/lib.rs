//! Slate Icon Library: Codicon UI glyphs + Multi-Color File Icon Themes.

pub mod activity_glyphs;
pub mod codicons;
pub mod extension_icons;
pub mod file_icons;

pub use codicons::{render_codicon, Codicon};
pub use extension_icons::{extension_icon_palette, render_extension_icon, ExtensionIconPalette};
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

#[cfg(test)]
mod glyph_tests {
    use super::*;

    #[test]
    fn activity_bar_icons_use_activity_glyphs() {
        for icon in [
            Codicon::Files,
            Codicon::Search,
            Codicon::SourceControl,
            Codicon::DebugAlt,
            Codicon::Extensions,
            Codicon::RemoteExplorer,
            Codicon::Account,
            Codicon::SettingsGear,
            Codicon::Container,
        ] {
            let (vb, d, _) = activity_glyphs::activity_glyph(icon).expect("glyph");
            assert!(vb.starts_with("0 0 "));
            assert!(d.len() > 40);
        }
    }
}

#[cfg(test)]
mod preset_tests {
    use super::*;

    #[test]
    fn test_compact_preset_icon_theme_json() {
        let min = FileIconTheme::from_json(
            r#"{"id":"minimal","name":"Minimal (Slate)","enabled":true,"style":"minimal"}"#,
        )
        .unwrap();
        assert_eq!(min.resolve("a.rs", false, false).id, "minimal-file");
        let none = FileIconTheme::from_json(
            r#"{"id":"none","name":"None","enabled":false,"style":"none"}"#,
        )
        .unwrap();
        assert_eq!(none.resolve("a.rs", false, false).id, "none");
        let seti = FileIconTheme::from_json(
            r#"{"id":"strata-seti","name":"Seti (Slate)","enabled":true,"style":"seti"}"#,
        )
        .unwrap();
        assert_eq!(seti.resolve("lib.rs", false, false).id, "rust");
    }
}
