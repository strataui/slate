//! Multi-color File Icon Theme registry (Seti / Material-style) with JSON pack overrides.
//!
//! Maps filenames and extensions (`.rs`, `Cargo.toml`, `Cargo.lock`, `.gitignore`, `LICENSE`,
//! `README.md`, `.go`, `.ts`, `.tsx`, `.js`, `.py`, `.json`, `.toml`, `.yaml`, `.md`, `.html`,
//! `.css`, `.xml`, `.sh`, `Dockerfile`, `.wasm`, `.slx`, open/closed folders) to crisp,
//! recognizable multi-color vector icons matching modern icon themes.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use strata_dom::{Attribute, NodeBlueprint, Tag};

/// Resolved file/folder icon specification with primary color, badge glyph, and vector shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileIconSpec {
    pub id: String,
    pub color: String,
    pub secondary_color: Option<String>,
    pub glyph: String,
    pub is_folder: bool,
    pub is_expanded: bool,
}

impl FileIconSpec {
    pub fn file(id: &str, color: &str, glyph: &str) -> Self {
        Self {
            id: id.to_string(),
            color: color.to_string(),
            secondary_color: None,
            glyph: glyph.to_string(),
            is_folder: false,
            is_expanded: false,
        }
    }

    pub fn folder(id: &str, color: &str, expanded: bool) -> Self {
        Self {
            id: id.to_string(),
            color: color.to_string(),
            secondary_color: None,
            glyph: String::new(),
            is_folder: true,
            is_expanded: expanded,
        }
    }
}

/// Declarative JSON-loadable File Icon Theme allowing plugins to override icons by filename,
/// extension, or folder name.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileIconTheme {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub file_names: HashMap<String, FileIconSpec>,
    #[serde(default)]
    pub file_extensions: HashMap<String, FileIconSpec>,
    #[serde(default)]
    pub folder_names: HashMap<String, String>,
    #[serde(default = "default_file_spec")]
    pub default_file: FileIconSpec,
    #[serde(default = "default_folder_color")]
    pub default_folder_color: String,
}

fn default_file_spec() -> FileIconSpec {
    FileIconSpec::file("default", "#9ca3af", "≡")
}

fn default_folder_color() -> String {
    "#c09553".to_string()
}

impl Default for FileIconTheme {
    fn default() -> Self {
        Self::strata_seti()
    }
}

impl FileIconTheme {
    /// Built-in modern / Seti-inspired multi-color icon theme.
    pub fn strata_seti() -> Self {
        let mut file_names = HashMap::new();
        file_names.insert(
            "cargo.toml".to_string(),
            FileIconSpec::file("cargo-toml", "#e67e22", "C"),
        );
        file_names.insert(
            "cargo.lock".to_string(),
            FileIconSpec::file("cargo-lock", "#95a5a6", "L"),
        );
        file_names.insert(
            ".gitignore".to_string(),
            FileIconSpec::file("git", "#f14e32", "G"),
        );
        file_names.insert(
            ".gitattributes".to_string(),
            FileIconSpec::file("git", "#f14e32", "G"),
        );
        file_names.insert(
            ".gitmodules".to_string(),
            FileIconSpec::file("git", "#f14e32", "G"),
        );
        file_names.insert(
            "license".to_string(),
            FileIconSpec::file("license", "#e2b93d", "§"),
        );
        file_names.insert(
            "license.md".to_string(),
            FileIconSpec::file("license", "#e2b93d", "§"),
        );
        file_names.insert(
            "readme.md".to_string(),
            FileIconSpec::file("readme", "#42a5f5", "i"),
        );
        file_names.insert(
            "dockerfile".to_string(),
            FileIconSpec::file("docker", "#2496ed", "D"),
        );
        file_names.insert(
            "docker-compose.yml".to_string(),
            FileIconSpec::file("docker", "#2496ed", "D"),
        );
        file_names.insert(
            "docker-compose.yaml".to_string(),
            FileIconSpec::file("docker", "#2496ed", "D"),
        );
        file_names.insert(
            "go.mod".to_string(),
            FileIconSpec::file("go-mod", "#00add8", "Go"),
        );
        file_names.insert(
            "go.sum".to_string(),
            FileIconSpec::file("go-sum", "#7dd3fc", "Go"),
        );
        file_names.insert(
            "package.json".to_string(),
            FileIconSpec::file("npm", "#cb3837", "{}"),
        );
        file_names.insert(
            "makefile".to_string(),
            FileIconSpec::file("make", "#e37933", "M"),
        );

        let mut file_extensions = HashMap::new();
        file_extensions.insert("rs".to_string(), FileIconSpec::file("rust", "#dea584", "Rs"));
        file_extensions.insert("go".to_string(), FileIconSpec::file("go", "#00add8", "Go"));
        file_extensions.insert("ts".to_string(), FileIconSpec::file("ts", "#3178c6", "TS"));
        file_extensions.insert("tsx".to_string(), FileIconSpec::file("tsx", "#61dafb", "TX"));
        file_extensions.insert("js".to_string(), FileIconSpec::file("js", "#f7df1e", "JS"));
        file_extensions.insert("jsx".to_string(), FileIconSpec::file("jsx", "#61dafb", "JX"));
        file_extensions.insert("py".to_string(), FileIconSpec::file("python", "#3776ab", "Py"));
        file_extensions.insert("json".to_string(), FileIconSpec::file("json", "#fbc02d", "{}"));
        file_extensions.insert("toml".to_string(), FileIconSpec::file("toml", "#9c4221", "T"));
        file_extensions.insert("yaml".to_string(), FileIconSpec::file("yaml", "#cb171e", "Y"));
        file_extensions.insert("yml".to_string(), FileIconSpec::file("yaml", "#cb171e", "Y"));
        file_extensions.insert("md".to_string(), FileIconSpec::file("markdown", "#519aba", "M↓"));
        file_extensions.insert("html".to_string(), FileIconSpec::file("html", "#e34c26", "<>"));
        file_extensions.insert("css".to_string(), FileIconSpec::file("css", "#42a5f5", "#"));
        file_extensions.insert("scss".to_string(), FileIconSpec::file("scss", "#cd6799", "S"));
        file_extensions.insert("xml".to_string(), FileIconSpec::file("xml", "#e37933", "</>"));
        file_extensions.insert("svg".to_string(), FileIconSpec::file("svg", "#ffb13b", "◇"));
        file_extensions.insert("sh".to_string(), FileIconSpec::file("shell", "#89e051", "$"));
        file_extensions.insert("bash".to_string(), FileIconSpec::file("shell", "#89e051", "$"));
        file_extensions.insert("zsh".to_string(), FileIconSpec::file("shell", "#89e051", "$"));
        file_extensions.insert("c".to_string(), FileIconSpec::file("c", "#599eff", "C"));
        file_extensions.insert("h".to_string(), FileIconSpec::file("h", "#a074c4", "H"));
        file_extensions.insert("cpp".to_string(), FileIconSpec::file("cpp", "#519aba", "C+"));
        file_extensions.insert("cc".to_string(), FileIconSpec::file("cpp", "#519aba", "C+"));
        file_extensions.insert("hpp".to_string(), FileIconSpec::file("hpp", "#a074c4", "H+"));
        file_extensions.insert("java".to_string(), FileIconSpec::file("java", "#cc3e44", "Jv"));
        file_extensions.insert("cs".to_string(), FileIconSpec::file("csharp", "#519aba", "C#"));
        file_extensions.insert("lua".to_string(), FileIconSpec::file("lua", "#51a0cf", "Lu"));
        file_extensions.insert("zig".to_string(), FileIconSpec::file("zig", "#f7a41d", "Zg"));
        file_extensions.insert("kt".to_string(), FileIconSpec::file("kotlin", "#a97bff", "Kt"));
        file_extensions.insert("kts".to_string(), FileIconSpec::file("kotlin", "#a97bff", "Kt"));
        file_extensions.insert("swift".to_string(), FileIconSpec::file("swift", "#f05138", "Sw"));
        file_extensions.insert("rb".to_string(), FileIconSpec::file("ruby", "#cc342d", "Rb"));
        file_extensions.insert("php".to_string(), FileIconSpec::file("php", "#777bb4", "Ph"));
        file_extensions.insert("nix".to_string(), FileIconSpec::file("nix", "#7ebae4", "Nx"));
        file_extensions.insert("graphql".to_string(), FileIconSpec::file("graphql", "#e535ab", "GQ"));
        file_extensions.insert("gql".to_string(), FileIconSpec::file("graphql", "#e535ab", "GQ"));
        file_extensions.insert("proto".to_string(), FileIconSpec::file("proto", "#4caf50", "Pb"));
        file_extensions.insert("cmake".to_string(), FileIconSpec::file("cmake", "#064f8c", "Cm"));
        file_extensions.insert("ini".to_string(), FileIconSpec::file("ini", "#9ca3af", "⚙"));
        file_extensions.insert("env".to_string(), FileIconSpec::file("env", "#eab308", "⚙"));
        file_extensions.insert("conf".to_string(), FileIconSpec::file("ini", "#9ca3af", "⚙"));
        file_extensions.insert("jsonc".to_string(), FileIconSpec::file("json", "#fbc02d", "{}"));
        file_extensions.insert("sdsl".to_string(), FileIconSpec::file("strata-dsl", "#38bdf8", "SD"));
        file_extensions.insert("wasm".to_string(), FileIconSpec::file("wasm", "#654ff0", "WA"));
        file_extensions.insert("slx".to_string(), FileIconSpec::file("slx", "#38bdf8", "SL"));
        file_extensions.insert("sql".to_string(), FileIconSpec::file("sql", "#e38c00", "DB"));
        file_extensions.insert("lock".to_string(), FileIconSpec::file("lock", "#95a5a6", "L"));
        file_extensions.insert("txt".to_string(), FileIconSpec::file("text", "#9ca3af", "≡"));
        file_extensions.insert("png".to_string(), FileIconSpec::file("image", "#a074c4", "▣"));
        file_extensions.insert("jpg".to_string(), FileIconSpec::file("image", "#a074c4", "▣"));
        file_extensions.insert("wgsl".to_string(), FileIconSpec::file("shader", "#a855f7", "GL"));

        file_names.insert(
            "cmakelists.txt".to_string(),
            FileIconSpec::file("cmake", "#064f8c", "Cm"),
        );
        file_names.insert(
            ".env".to_string(),
            FileIconSpec::file("env", "#eab308", "⚙"),
        );

        let mut folder_names = HashMap::new();
        folder_names.insert("src".to_string(), "#4caf50".to_string());
        folder_names.insert("crates".to_string(), "#e67e22".to_string());
        folder_names.insert("apps".to_string(), "#38bdf8".to_string());
        folder_names.insert("plugins".to_string(), "#a855f7".to_string());
        folder_names.insert("extensions".to_string(), "#22c55e".to_string());
        folder_names.insert("services".to_string(), "#00add8".to_string());
        folder_names.insert("tests".to_string(), "#22c55e".to_string());
        folder_names.insert("docs".to_string(), "#60a5fa".to_string());
        folder_names.insert("server".to_string(), "#00add8".to_string());
        folder_names.insert("scripts".to_string(), "#89e051".to_string());
        folder_names.insert(".github".to_string(), "#94a3b8".to_string());
        folder_names.insert(".devcontainer".to_string(), "#2496ed".to_string());
        folder_names.insert("target".to_string(), "#64748b".to_string());

        Self {
            id: "strata-seti".to_string(),
            name: "Seti (Slate)".to_string(),
            file_names,
            file_extensions,
            folder_names,
            default_file: FileIconSpec::file("default", "#9ca3af", "≡"),
            default_folder_color: "#c09553".to_string(),
        }
    }

    /// Minimal monochrome icon theme.
    pub fn minimal() -> Self {
        Self {
            id: "minimal".to_string(),
            name: "Minimal (Slate)".to_string(),
            file_names: HashMap::new(),
            file_extensions: HashMap::new(),
            folder_names: HashMap::new(),
            default_file: FileIconSpec::file("minimal-file", "#9ca3af", ""),
            default_folder_color: "#9ca3af".to_string(),
        }
    }

    /// Disabled file icon theme (`None` in the editor's File Icon Theme picker).
    pub fn none() -> Self {
        Self {
            id: "none".to_string(),
            name: "None".to_string(),
            file_names: HashMap::new(),
            file_extensions: HashMap::new(),
            folder_names: HashMap::new(),
            default_file: FileIconSpec::file("none", "transparent", ""),
            default_folder_color: "transparent".to_string(),
        }
    }

    /// Resolves a built-in File Icon Theme by ID (`"none"`, `"minimal"`, `"seti"` / `"strata-seti"`).
    pub fn from_id(id: &str) -> Self {
        match id.to_ascii_lowercase().as_str() {
            "none" => Self::none(),
            "minimal" => Self::minimal(),
            _ => Self::strata_seti(),
        }
    }

    /// Parses a JSON icon theme pack contributed by an extension.
    ///
    /// Compact preset packs (`{"id":"minimal","style":"minimal"}`) resolve to the matching
    /// built-in theme; full packs with explicit icon maps are used as-is.
    pub fn from_json(json_str: &str) -> Result<Self, serde_json::Error> {
        let v: serde_json::Value = serde_json::from_str(json_str)?;
        let parsed: FileIconTheme = serde_json::from_value(v.clone())?;
        if parsed.file_names.is_empty()
            && parsed.file_extensions.is_empty()
            && v.get("default_file").is_none()
        {
            let key = v
                .get("style")
                .and_then(|s| s.as_str())
                .unwrap_or(&parsed.id)
                .to_string();
            let mut base = Self::from_id(&key);
            if !parsed.id.is_empty() {
                base.id = parsed.id;
            }
            if !parsed.name.is_empty() {
                base.name = parsed.name;
            }
            for (k, c) in parsed.folder_names {
                base.folder_names.insert(k, c);
            }
            return Ok(base);
        }
        Ok(parsed)
    }

    /// Resolves the best matching [`FileIconSpec`] for a path or filename.
    pub fn resolve(&self, path: &str, is_dir: bool, is_expanded: bool) -> FileIconSpec {
        if self.id == "none" {
            return FileIconSpec {
                id: "none".to_string(),
                color: "transparent".to_string(),
                secondary_color: None,
                glyph: String::new(),
                is_folder: is_dir,
                is_expanded,
            };
        }
        let p = Path::new(path);
        let file_name = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(path)
            .to_ascii_lowercase();

        if is_dir {
            let color = self
                .folder_names
                .get(&file_name)
                .cloned()
                .unwrap_or_else(|| self.default_folder_color.clone());
            return FileIconSpec::folder(&file_name, &color, is_expanded);
        }

        if let Some(exact) = self.file_names.get(&file_name) {
            return exact.clone();
        }

        if let Some(ext) = p
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase)
        {
            if let Some(by_ext) = self.file_extensions.get(&ext) {
                return by_ext.clone();
            }
        }

        self.default_file.clone()
    }
}

/// Renders a resolved [`FileIconSpec`] as a crisp vector SVG icon (`16px` default).
pub fn render_file_icon(spec: &FileIconSpec, size_px: f32) -> NodeBlueprint {
    if spec.id == "none" {
        return NodeBlueprint::Empty;
    }

    if spec.is_folder {
        let path_d = if spec.is_expanded {
            "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v1H5l-2 9V7z M5 10h16l-2 9H3l2-9z"
        } else {
            "M3 6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6z"
        };
        return NodeBlueprint::element(
            Tag::Svg,
            vec!["inline-block shrink-0 select-none".to_string()],
            vec![
                Attribute::property("data-file-icon", format!("folder:{}", spec.id)),
                Attribute::property("viewBox", "0 0 24 24"),
                Attribute::property("fill", spec.color.clone()),
                Attribute::property("stroke", spec.color.clone()),
                Attribute::property(
                    "style",
                    format!("width: {size_px:.0}px; height: {size_px:.0}px;"),
                ),
            ],
            vec![NodeBlueprint::element(
                Tag::Path,
                Vec::new(),
                vec![
                    Attribute::property("d", path_d),
                    Attribute::property("stroke-width", "1.4"),
                    Attribute::property("stroke-linejoin", "round"),
                ],
                Vec::new(),
            )],
        );
    }

    // Vector SVG shapes for recognizable Seti/file types!
    if let Some(svg_d) = file_icon_svg_path(&spec.id) {
        return NodeBlueprint::element(
            Tag::Svg,
            vec!["inline-block shrink-0 select-none".to_string()],
            vec![
                Attribute::property("data-file-icon", spec.id.clone()),
                Attribute::property("viewBox", "0 0 24 24"),
                Attribute::property("fill", "none"),
                Attribute::property("stroke", spec.color.clone()),
                Attribute::property(
                    "style",
                    format!("width: {size_px:.0}px; height: {size_px:.0}px;"),
                ),
            ],
            vec![NodeBlueprint::element(
                Tag::Path,
                Vec::new(),
                vec![
                    Attribute::property("d", svg_d),
                    Attribute::property("stroke-width", "1.8"),
                    Attribute::property("stroke-linecap", "round"),
                    Attribute::property("stroke-linejoin", "round"),
                ],
                Vec::new(),
            )],
        );
    }

    // Compact colored monogram file badge matching Seti's ultra-legible 16x16 icons.
    let font_size = if spec.glyph.chars().count() >= 2 {
        (size_px * 0.56).max(8.0)
    } else {
        (size_px * 0.68).max(9.0)
    };
    NodeBlueprint::element(
        Tag::Span,
        vec![
            "inline-flex items-center justify-center font-mono font-bold select-none shrink-0 leading-none"
                .to_string(),
        ],
        vec![
            Attribute::property("data-file-icon", spec.id.clone()),
            Attribute::property(
                "style",
                format!(
                    "width: {size_px:.0}px; height: {size_px:.0}px; color: {}; font-size: {font_size:.1}px;",
                    spec.color
                ),
            ),
        ],
        vec![NodeBlueprint::text(spec.glyph.clone())],
    )
}

fn file_icon_svg_path(id: &str) -> Option<&'static str> {
    match id {
        "rust" | "cargo-toml" => Some("M12 5a7 7 0 1 0 0 14 7 7 0 0 0 0-14z M12 2v3 M12 19v3 M2 12h3 M19 12h3 M5 5l2 2 M17 17l2 2 M19 5l-2 2 M5 19l2-2"),
        "cargo-lock" | "lock" => Some("M6 11h12v9H6v-9z M9 11V8a3 3 0 0 1 6 0v3"),
        "git" => Some("M12 3l9 9-9 9-9-9 9-9z M9 12h6 M12 9v6"),
        "license" => Some("M12 3l7 4v5c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V7l7-4z"),
        "readme" => Some("M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z M12 16v-5 M12 8h.01"),
        "markdown" => Some("M4 17V7l4 5 4-5v10 M17 7v10 M14 14l3 3 3-3"),
        "json" | "npm" => Some("M8 4c-2 0-2 2-2 4v2c0 1-1 2-2 2 1 0 2 1 2 2v2c0 2 0 4 2 4 M16 4c2 0 2 2 2 4v2c0 1 1 2 2 2-1 0-2 1-2 2v2c0 2 0 4-2 4"),
        "toml" | "ini" | "env" => Some("M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z M12 3v2 M12 19v2 M3 12h2 M19 12h2"),
        "docker" => Some("M3 13h18c0 4-3 7-8 7H8c-3 0-5-2-5-5v-2z M6 9h3v4H6V9z M10 9h3v4h-3V9z M14 9h3v4h-3V9z M10 5h3v4h-3V5z"),
        "html" | "xml" => Some("M8 7l-5 5 5 5 M16 7l5 5-5 5 M13 5l-2 14"),
        "shell" => Some("M4 5h16v14H4V5z M8 9l3 3-3 3 M13 15h4"),
        "sql" => Some("M4 7c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3z M4 7v10c0 1.7 3.6 3 8 3s8-1.3 8-3V7 M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3"),
        "minimal-file" | "default" | "text" => Some("M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9l-6-6z M14 3v6h6"),
        _ => None,
    }
}
