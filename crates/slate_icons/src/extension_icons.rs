//! Minimalist Vector SVG Logos for Slate Extensions and Language Servers.
//!
//! Each icon uses a clean `0 0 24 24` vector geometry designed to stay sharp both
//! in the 42x42 sidebar card tile and the 68x68 Extension Detail header.

use strata_dom::{Attribute, NodeBlueprint, Tag};

#[derive(Clone, Copy)]
struct VectorLayer {
    d: &'static str,
    fill: &'static str,
    stroke: &'static str,
    stroke_width: &'static str,
}

impl VectorLayer {
    const fn stroke(d: &'static str, stroke: &'static str, stroke_width: &'static str) -> Self {
        Self {
            d,
            fill: "none",
            stroke,
            stroke_width,
        }
    }

    const fn fill(d: &'static str, fill: &'static str) -> Self {
        Self {
            d,
            fill,
            stroke: "none",
            stroke_width: "0",
        }
    }
}

/// Tile background and border colors paired with [`render_extension_icon`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtensionIconPalette {
    pub bg: &'static str,
    pub border: &'static str,
}

/// Returns cohesive dark-surface tile colors for any extension ID or category.
pub fn extension_icon_palette(ext_id: &str) -> ExtensionIconPalette {
    match ext_id {
        "slate.lsp-rust" => ExtensionIconPalette { bg: "#2b1b17", border: "#7a3b2a" },
        "slate.lsp-python" => ExtensionIconPalette { bg: "#172536", border: "#2e5a88" },
        "slate.lsp-cpp" => ExtensionIconPalette { bg: "#172438", border: "#325c8f" },
        "slate.lsp-csharp" => ExtensionIconPalette { bg: "#261a36", border: "#6b3f9e" },
        "slate.lsp-go" => ExtensionIconPalette { bg: "#102a33", border: "#0082a3" },
        "slate.lsp-java" => ExtensionIconPalette { bg: "#2b1f16", border: "#8c5320" },
        "slate.lsp-lua" => ExtensionIconPalette { bg: "#171d38", border: "#3b4c9e" },
        "slate.lsp-nix" => ExtensionIconPalette { bg: "#162636", border: "#3b729c" },
        "slate.lsp-shell" => ExtensionIconPalette { bg: "#162b1c", border: "#2d703b" },
        "slate.lsp-strata" => ExtensionIconPalette { bg: "#14263b", border: "#296bb8" },
        "slate.lsp-toml" => ExtensionIconPalette { bg: "#292215", border: "#85672c" },
        "slate.lsp-typescript" => ExtensionIconPalette { bg: "#152538", border: "#2b63a3" },
        "slate.lsp-web" => ExtensionIconPalette { bg: "#1c2434", border: "#42639c" },
        "slate.lsp-yaml" => ExtensionIconPalette { bg: "#2c191c", border: "#853842" },
        "slate.lsp-zig" => ExtensionIconPalette { bg: "#2b2012", border: "#996415" },
        "slate.containers" => ExtensionIconPalette { bg: "#13273a", border: "#1d6fb8" },
        "slate.cpp-tools" => ExtensionIconPalette { bg: "#1a2333", border: "#3c5e94" },
        "slate.python-env" => ExtensionIconPalette { bg: "#152730", border: "#2a6e82" },
        "slate.remote-explorer" => ExtensionIconPalette { bg: "#142a2b", border: "#25787a" },
        "slate.todo-tree" => ExtensionIconPalette { bg: "#2a2214", border: "#8a6820" },
        "slate.word-counter" => ExtensionIconPalette { bg: "#20242c", border: "#4a5568" },
        "slate.theme-obsidian-dark" => ExtensionIconPalette { bg: "#1b1d29", border: "#4a5178" },
        "slate.theme-daylight-light" => ExtensionIconPalette { bg: "#2b2416", border: "#9c7827" },
        "slate.theme-high-contrast-dark" => ExtensionIconPalette { bg: "#141820", border: "#4b6b94" },
        "slate.theme-midnight-amber" => ExtensionIconPalette { bg: "#261d14", border: "#8f5f22" },
        "slate.theme-modern-dark-plus" => ExtensionIconPalette { bg: "#1b2130", border: "#3f659e" },
        "slate.theme-nordic-slate" => ExtensionIconPalette { bg: "#19242d", border: "#466e85" },
        _ => ExtensionIconPalette { bg: "#1e2633", border: "#375a7f" },
    }
}

fn layers_for(ext_id: &str) -> Vec<VectorLayer> {
    match ext_id {
        // Mechanical cog outline + center R-bar motif
        "slate.lsp-rust" => vec![
            VectorLayer::stroke(
                "M12 4.5V2.8 M12 21.2V19.5 M4.5 12H2.8 M21.2 12H19.5 M6.7 6.7L5.5 5.5 M18.5 18.5L17.3 17.3 M17.3 6.7L18.5 5.5 M5.5 18.5L6.7 17.3",
                "#e8835c",
                "1.9",
            ),
            VectorLayer::stroke("M12 6.2a5.8 5.8 0 1 0 0 11.6a5.8 5.8 0 1 0 0-11.6", "#e8835c", "1.9"),
            VectorLayer::stroke("M10 15V9.2h2.6a1.7 1.7 0 0 1 0 3.4H10 M12.2 12.6L14.2 15", "#f7c4b2", "1.7"),
        ],
        // Interlocking twin serpent curves
        "slate.lsp-python" => vec![
            VectorLayer::stroke(
                "M12 4.2c-2.8 0-3.8 1.2-3.8 2.9v2h5.2c1.4 0 2.6.9 2.6 2.4v.5H8.5c-2.1 0-3.7 1.4-3.7 3.6c0 1.4.7 2.4 1.7 2.9",
                "#5ea6e8",
                "2.0",
            ),
            VectorLayer::stroke(
                "M12 19.8c2.8 0 3.8-1.2 3.8-2.9v-2h-5.2c-1.4 0-2.6-.9-2.6-2.4v-.5h7.5c2.1 0 3.7-1.4 3.7-3.6c0-1.4-.7-2.4-1.7-2.9",
                "#f7ca45",
                "2.0",
            ),
            VectorLayer::fill("M10.2 6.6a0.9 0.9 0 1 0 0.01 0z", "#ffffff"),
            VectorLayer::fill("M13.8 17.4a0.9 0.9 0 1 0 0.01 0z", "#ffffff"),
        ],
        // Hexagon + crisp C++
        "slate.lsp-cpp" => vec![
            VectorLayer::stroke("M12 3l7.8 4.5v9L12 21l-7.8-4.5v-9z", "#659ad2", "1.7"),
            VectorLayer::stroke("M10.6 9.5a2.8 2.8 0 1 0 0 5", "#ffffff", "1.9"),
            VectorLayer::stroke("M13 12h3 M14.5 10.5v3 M16.8 12h2.4 M18 10.8v2.4", "#9cc7f5", "1.5"),
        ],
        // Hexagon + crisp C#
        "slate.lsp-csharp" => vec![
            VectorLayer::stroke("M12 3l7.8 4.5v9L12 21l-7.8-4.5v-9z", "#a864e0", "1.7"),
            VectorLayer::stroke("M10.8 9.5a2.8 2.8 0 1 0 0 5", "#ffffff", "1.9"),
            VectorLayer::stroke("M13.6 10.8h4.2 M13.2 13.2h4.2 M14.7 9.4l-0.8 5.2 M16.9 9.4l-0.8 5.2", "#d8b4fe", "1.5"),
        ],
        // Aerodynamic GO speed glyph
        "slate.lsp-go" => vec![
            VectorLayer::stroke("M3.2 9.5h3.3 M2.2 12.2h3.8 M3.6 14.9h2.6", "#5ad2f4", "1.7"),
            VectorLayer::stroke("M11.8 9.6a2.8 2.8 0 1 0 0 4.8h-1.6 M11.8 12h1", "#ffffff", "1.9"),
            VectorLayer::stroke("M17.2 9a3 3 0 1 0 0 6a3 3 0 1 0 0-6", "#29beb0", "1.9"),
        ],
        // Minimalist coffee cup + steam
        "slate.lsp-java" => vec![
            VectorLayer::stroke("M6 12h9.5v3.2a4.4 4.4 0 0 1-4.4 4.4h-.7A4.4 4.4 0 0 1 6 15.2z", "#f59e42", "1.8"),
            VectorLayer::stroke("M15.5 13h2.2a1.8 1.8 0 0 1 0 3.6h-2.2", "#f59e42", "1.7"),
            VectorLayer::stroke("M8.8 8.8c-.6-.9.6-1.9 0-2.8 M12.2 8.8c-.6-.9.6-1.9 0-2.8", "#7aaee0", "1.6"),
        ],
        // Crescent/planet + orbital satellite
        "slate.lsp-lua" => vec![
            VectorLayer::stroke("M12 12m-5.5 0a5.5 5.5 0 1 0 11 0a5.5 5.5 0 1 0 -11 0", "#6e88f7", "2.0"),
            VectorLayer::fill("M13.6 9.8a1.4 1.4 0 1 0 0.01 0z", "#ffffff"),
            VectorLayer::fill("M18.6 5.4a1.7 1.7 0 1 0 0.01 0z", "#9cb0ff"),
            VectorLayer::stroke("M5.5 6.2a9 9 0 0 1 10-1.9", "#6e88f7", "1.4"),
        ],
        // Geometric 6-fold snowflake / lambda lattice
        "slate.lsp-nix" => vec![
            VectorLayer::stroke("M12 3.2v17.6 M4.4 7.6l15.2 8.8 M19.6 7.6L4.4 16.4", "#7ec3f2", "1.75"),
            VectorLayer::stroke("M9.8 5.2L12 7.2l2.2-2 M9.8 18.8L12 16.8l2.2 2", "#b9e1fc", "1.5"),
        ],
        // Shell prompt box >_
        "slate.lsp-shell" => vec![
            VectorLayer::stroke("M3.5 5.5h17v13h-17z", "#4ec970", "1.75"),
            VectorLayer::stroke("M7 9.5l3.2 2.5L7 14.5 M12.5 14.5h4.5", "#ffffff", "1.9"),
        ],
        // Layered isometric strata bars
        "slate.lsp-strata" => vec![
            VectorLayer::stroke("M4.5 8l7.5-3.6L19.5 8L12 11.6z", "#7cc4ff", "1.8"),
            VectorLayer::stroke("M4.5 12l7.5 3.6L19.5 12", "#3794ff", "1.8"),
            VectorLayer::stroke("M4.5 16l7.5 3.6L19.5 16", "#2b6cb0", "1.8"),
        ],
        // Bracketed TOML emblem [T]
        "slate.lsp-toml" => vec![
            VectorLayer::stroke("M7.5 5H4.8v14h2.7 M16.5 5h2.7v14h-2.7", "#e5c07b", "1.9"),
            VectorLayer::stroke("M9 8.5h6 M12 8.5v7", "#ffffff", "2.0"),
        ],
        // Rounded badge + crisp TS
        "slate.lsp-typescript" => vec![
            VectorLayer::stroke("M4 5.5a1.5 1.5 0 0 1 1.5-1.5h13a1.5 1.5 0 0 1 1.5 1.5v13a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 18.5z", "#4f9cf9", "1.8"),
            VectorLayer::stroke("M7 10h4.5 M9.25 10v6", "#ffffff", "1.9"),
            VectorLayer::stroke("M16.8 10.6c-.4-.5-1-.7-1.7-.7c-1 0-1.7.6-1.7 1.4c0 .9.8 1.2 1.8 1.5c1 .3 1.7.7 1.7 1.6c0 1-.8 1.6-1.9 1.6c-.9 0-1.6-.3-2.1-.9", "#9cd0ff", "1.8"),
        ],
        // Web angle brackets + slash / meridian
        "slate.lsp-web" => vec![
            VectorLayer::stroke("M8.2 7.5L3.8 12l4.4 4.5 M15.8 7.5l4.4 4.5l-4.4 4.5", "#61afef", "1.95"),
            VectorLayer::stroke("M13.6 6.2L10.4 17.8", "#e5a663", "1.85"),
        ],
        // Hierarchical YAML key-value branches
        "slate.lsp-yaml" => vec![
            VectorLayer::stroke("M6 6v10.5c0 .8.7 1.5 1.5 1.5H10", "#e06c75", "1.8"),
            VectorLayer::stroke("M10 7.5h8 M10 12h6.5 M12.5 16.5h5.5", "#f3a6ad", "1.9"),
            VectorLayer::fill("M6 6a1.4 1.4 0 1 0 0.01 0z", "#ffffff"),
        ],
        // Geometric lightning Z
        "slate.lsp-zig" => vec![
            VectorLayer::stroke("M5.5 6.5h13l-11 11h11", "#f7a41d", "2.2"),
            VectorLayer::stroke("M4.5 10.5l2.5-4 M19.5 13.5l-2.5 4", "#ffd27a", "1.6"),
        ],
        // Layered build prism triangle
        "slate.cpp-tools" => vec![
            VectorLayer::stroke("M12 4.2L4.2 18.8h15.6z", "#6ca6e8", "1.85"),
            VectorLayer::stroke("M12 4.2v8.2l7.8 6.4 M12 12.4l-7.8 6.4", "#e06c75", "1.6"),
        ],
        // Container stacked blocks
        "slate.containers" => vec![
            VectorLayer::stroke("M4.5 13.5h15v3a3 3 0 0 1-3 3h-9a3 3 0 0 1-3-3z", "#38bdf8", "1.8"),
            VectorLayer::stroke("M6.5 9.5h3v4h-3z M10.5 9.5h3v4h-3z M14.5 9.5h3v4h-3z M10.5 5.5h3v4h-3z", "#bae6fd", "1.5"),
        ],
        // Virtual environment hexagon + node
        "slate.python-env" => vec![
            VectorLayer::stroke("M12 3.5l7 4v9l-7 4l-7-4v-9z", "#38bdf8", "1.75"),
            VectorLayer::stroke("M8.8 10.5h6.4 M12 7.5v8.5", "#fbbf24", "1.8"),
            VectorLayer::fill("M12 16a1.4 1.4 0 1 0 0.01 0z", "#ffffff"),
        ],
        // Globe + bidirectional remote link
        "slate.remote-explorer" => vec![
            VectorLayer::stroke("M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0-16 M4.5 12h15 M12 4a12 12 0 0 1 0 16 M12 4a12 12 0 0 0 0 16", "#2dd4bf", "1.6"),
            VectorLayer::stroke("M15.5 15.5l3.8 3.8 M19.3 15.5v3.8h-3.8", "#ffffff", "1.7"),
        ],
        // Checklist branch tree
        "slate.todo-tree" => vec![
            VectorLayer::stroke("M4.8 7.5l1.6 1.6l3-3.2 M12.2 7.5h7 M4.8 13l1.6 1.6l3-3.2 M12.2 13h7 M7 17.8h12.2", "#fbbf24", "1.85"),
            VectorLayer::fill("M4.8 17.8a1.1 1.1 0 1 0 0.01 0z", "#ffffff"),
        ],
        // Document text + word bar gauge
        "slate.word-counter" => vec![
            VectorLayer::stroke("M5.5 5.5h13 M5.5 9.5h9.5 M5.5 13.5h6", "#cbd5e1", "1.85"),
            VectorLayer::stroke("M14.5 18.5v-4 M17.5 18.5v-6.5 M11.5 18.5v-2.2", "#38bdf8", "2.0"),
        ],
        // Obsidian faceted gem
        "slate.theme-obsidian-dark" => vec![
            VectorLayer::stroke("M8 4.5h8l4 5l-8 10.2L4 9.5z", "#818cf8", "1.8"),
            VectorLayer::stroke("M4 9.5h16 M8 4.5L9.5 9.5L12 19.7L14.5 9.5L16 4.5", "#c7d2fe", "1.4"),
        ],
        // Crisp sun emblem
        "slate.theme-daylight-light" => vec![
            VectorLayer::stroke("M12 7.8a4.2 4.2 0 1 0 0 8.4a4.2 4.2 0 1 0 0-8.4", "#fbbf24", "1.9"),
            VectorLayer::stroke("M12 3.2v2 M12 18.8v2 M3.2 12h2 M18.8 12h2 M5.8 5.8l1.4 1.4 M16.8 16.8l1.4 1.4 M18.2 5.8l-1.4 1.4 M7.2 16.8l-1.4 1.4", "#fde68a", "1.8"),
        ],
        // Split high-contrast disc
        "slate.theme-high-contrast-dark" => vec![
            VectorLayer::stroke("M12 4.2a7.8 7.8 0 1 0 0 15.6a7.8 7.8 0 1 0 0-15.6", "#ffffff", "1.9"),
            VectorLayer::fill("M12 4.5a7.5 7.5 0 0 0 0 15z", "#38bdf8"),
        ],
        // Crescent moon + warm amber star
        "slate.theme-midnight-amber" => vec![
            VectorLayer::stroke("M15.8 15.2a6.4 6.4 0 0 1-8-8a6.6 6.6 0 1 0 8 8z", "#f59e0b", "1.85"),
            VectorLayer::stroke("M16.5 5.2v3.6 M14.7 7h3.6", "#fde68a", "1.7"),
        ],
        // Overlapping theme palette cards
        "slate.theme-modern-dark-plus" => vec![
            VectorLayer::stroke("M4.8 5.2h9.5v10.5H4.8z", "#60a5fa", "1.8"),
            VectorLayer::stroke("M9.7 8.3h9.5v10.5H9.7z", "#c084fc", "1.8"),
            VectorLayer::fill("M14.5 13.5a1.5 1.5 0 1 0 0.01 0z", "#ffffff"),
        ],
        // Nordic mountain peaks + polar star
        "slate.theme-nordic-slate" => vec![
            VectorLayer::stroke("M3.8 18.2L9.6 8.4l4.2 6.8l2.6-3.6l3.8 6.6z", "#88c0d0", "1.85"),
            VectorLayer::stroke("M16.8 4.8v2.8 M15.4 6.2h2.8", "#eceff4", "1.6"),
        ],
        // Generic fallback extension puzzle/cube
        _ => vec![
            VectorLayer::stroke("M12 3.8l7.5 4.2v8L12 20.2L4.5 16v-8z", "#60a5fa", "1.8"),
            VectorLayer::stroke("M12 12l7.5-4 M12 12v8.2 M12 12L4.5 8", "#93c5fd", "1.5"),
        ],
    }
}

/// Renders a crisp minimalist SVG vector logo for an extension ID at `size_px`.
pub fn render_extension_icon(ext_id: &str, size_px: f32) -> NodeBlueprint {
    let svg_style = format!("width: {size_px:.0}px; height: {size_px:.0}px;");
    let children = layers_for(ext_id)
        .iter()
        .map(|layer| {
            let mut attrs = vec![
                Attribute::property("d", layer.d),
                Attribute::property("fill", layer.fill),
                Attribute::property("stroke", layer.stroke),
            ];
            if layer.stroke != "none" {
                attrs.push(Attribute::property("stroke-width", layer.stroke_width));
                attrs.push(Attribute::property("stroke-linecap", "round"));
                attrs.push(Attribute::property("stroke-linejoin", "round"));
            }
            NodeBlueprint::element(Tag::Path, Vec::new(), attrs, Vec::new())
        })
        .collect();

    NodeBlueprint::element(
        Tag::Svg,
        vec!["inline-block shrink-0 select-none".to_string()],
        vec![
            Attribute::property("data-extension-icon", ext_id.to_string()),
            Attribute::property("viewBox", "0 0 24 24"),
            Attribute::property("fill", "none"),
            Attribute::property("stroke", "none"),
            Attribute::property("style", svg_style),
        ],
        children,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_OFFICIAL_IDS: &[&str] = &[
        "slate.lsp-rust",
        "slate.lsp-python",
        "slate.lsp-cpp",
        "slate.lsp-csharp",
        "slate.lsp-go",
        "slate.lsp-java",
        "slate.lsp-lua",
        "slate.lsp-nix",
        "slate.lsp-shell",
        "slate.lsp-strata",
        "slate.lsp-toml",
        "slate.lsp-typescript",
        "slate.lsp-web",
        "slate.lsp-yaml",
        "slate.lsp-zig",
        "slate.containers",
        "slate.cpp-tools",
        "slate.python-env",
        "slate.remote-explorer",
        "slate.todo-tree",
        "slate.word-counter",
        "slate.theme-obsidian-dark",
        "slate.theme-daylight-light",
        "slate.theme-high-contrast-dark",
        "slate.theme-midnight-amber",
        "slate.theme-modern-dark-plus",
        "slate.theme-nordic-slate",
    ];

    #[test]
    fn all_official_extensions_have_dedicated_vector_logos() {
        let fallback_d = layers_for("slate.unknown")[0].d;
        for id in ALL_OFFICIAL_IDS {
            let layers = layers_for(id);
            assert!(!layers.is_empty(), "{id} has no SVG layers");
            assert_ne!(
                layers[0].d, fallback_d,
                "{id} unexpectedly fell back to generic icon"
            );
            let palette = extension_icon_palette(id);
            assert!(palette.bg.starts_with('#'));
            assert!(palette.border.starts_with('#'));
            let node = render_extension_icon(id, 24.0);
            assert!(matches!(node, NodeBlueprint::Element { .. }));
        }
    }
}
