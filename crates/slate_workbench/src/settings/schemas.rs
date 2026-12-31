//! Core built-in setting schemas and schema builder helpers.

use serde_json::json;

use super::{SettingSchema, SettingType, SettingsService};

fn s_bool(key: &str, category: &str, title: &str, desc: &str, default: bool) -> SettingSchema {
    SettingSchema {
        key: key.to_string(),
        category: category.to_string(),
        title: title.to_string(),
        description: desc.to_string(),
        setting_type: SettingType::Boolean,
        default_value: json!(default),
        source: "core".to_string(),
    }
}

fn s_int(
    key: &str,
    category: &str,
    title: &str,
    desc: &str,
    default: i64,
    min: i64,
    max: i64,
) -> SettingSchema {
    SettingSchema {
        key: key.to_string(),
        category: category.to_string(),
        title: title.to_string(),
        description: desc.to_string(),
        setting_type: SettingType::Integer {
            min: Some(min),
            max: Some(max),
        },
        default_value: json!(default),
        source: "core".to_string(),
    }
}

fn s_str(key: &str, category: &str, title: &str, desc: &str, default: &str) -> SettingSchema {
    SettingSchema {
        key: key.to_string(),
        category: category.to_string(),
        title: title.to_string(),
        description: desc.to_string(),
        setting_type: SettingType::String,
        default_value: json!(default),
        source: "core".to_string(),
    }
}

fn s_enum(
    key: &str,
    category: &str,
    title: &str,
    desc: &str,
    variants: &[&str],
    default: &str,
) -> SettingSchema {
    SettingSchema {
        key: key.to_string(),
        category: category.to_string(),
        title: title.to_string(),
        description: desc.to_string(),
        setting_type: SettingType::Enum(variants.iter().map(|v| (*v).to_string()).collect()),
        default_value: json!(default),
        source: "core".to_string(),
    }
}

impl SettingsService {
    /// Creates a [`SettingsService`] pre-populated with 52 authentic IDE schemas.
    pub fn with_core_schemas() -> Self {
        let svc = Self::new();
        let mut core_schemas = Vec::new();
        core_schemas.extend(text_editor_general_schemas());
        core_schemas.extend(text_editor_feature_schemas());
        core_schemas.extend(workbench_and_window_schemas());
        core_schemas.extend(feature_and_app_schemas());

        for schema in core_schemas {
            svc.register_schema(schema);
        }
        svc
    }
}

fn text_editor_general_schemas() -> Vec<SettingSchema> {
    vec![
    // === Text Editor (General, Cursor, Find, Font, Formatting, Diff, Minimap, Suggestions, Files) ===
    s_int(
        "editor.tabSize",
        "Text Editor",
        "Tab Size",
        "The number of spaces a tab is equal to. Overrides when `editor.detectIndentation` is off.",
        4,
        1,
        16,
    ),
    s_bool(
        "editor.insertSpaces",
        "Text Editor",
        "Insert Spaces",
        "Insert spaces when pressing Tab.",
        true,
    ),
    s_enum(
        "editor.wordWrap",
        "Text Editor",
        "Word Wrap",
        "Controls how lines should wrap in the editor.",
        &["off", "on", "wordWrapColumn", "bounded"],
        "off",
    ),
    s_enum(
        "editor.renderWhitespace",
        "Text Editor",
        "Render Whitespace",
        "Controls how the editor should render whitespace characters.",
        &["none", "boundary", "selection", "trailing", "all"],
        "selection",
    ),
    s_bool(
        "editor.renderControlCharacters",
        "Text Editor",
        "Render Control Characters",
        "Controls whether the editor should render control characters.",
        false,
    ),
    s_enum(
        "editor.lineNumbers",
        "Text Editor",
        "Line Numbers",
        "Controls the display of line numbers.",
        &["on", "off", "relative", "interval"],
        "on",
    ),
    s_bool(
        "editor.stickyScroll.enabled",
        "Text Editor",
        "Sticky Scroll: Enabled",
        "Shows the nested current scopes during the scroll at the top of the editor.",
        true,
    ),
    s_bool(
        "editor.colorDecorators",
        "Text Editor",
        "Color Decorators",
        "Controls whether the editor should render inline color decorators and color pickers.",
        true,
    ),
    s_enum(
        "editor.autoClosingBrackets",
        "Text Editor",
        "Auto Closing Brackets",
        "Controls whether the editor should automatically close brackets after typing an opening bracket.",
        &["always", "languageDefined", "beforeWhitespace", "never"],
        "languageDefined",
    ),
    s_enum(
        "editor.multiCursorModifier",
        "Text Editor/Cursor",
        "Multi Cursor Modifier",
        "The modifier to be used to add multiple cursors with the mouse.",
        &["alt", "ctrlCmd"],
        "alt",
    ),
    s_enum(
        "editor.cursorStyle",
        "Text Editor/Cursor",
        "Cursor Style",
        "Controls the cursor style in the text editor.",
        &["line", "block", "underline", "line-thin", "block-outline", "underline-thin"],
        "line",
    ),
    s_enum(
        "editor.cursorBlinking",
        "Text Editor/Cursor",
        "Cursor Blinking",
        "Control the cursor animation style.",
        &["blink", "smooth", "phase", "expand", "solid"],
        "blink",
    ),
    s_int(
        "editor.cursorWidth",
        "Text Editor/Cursor",
        "Cursor Width",
        "Controls the width of the cursor when `editor.cursorStyle` is set to `line`.",
        2,
        1,
        8,
    ),
    s_bool(
        "editor.find.autoFindInSelection",
        "Text Editor/Find",
        "Find: Auto Find In Selection",
        "Controls whether the search operation is carried out on selected text automatically.",
        false,
    ),
    s_bool(
        "editor.find.loop",
        "Text Editor/Find",
        "Find: Loop",
        "Controls whether the search automatically restarts from the beginning when no further matches are found.",
        true,
    ),
    s_int(
        "editor.fontSize",
        "Text Editor/Font",
        "Font Size",
        "Controls the font size in pixels.",
        13,
        9,
        36,
    ),
    s_int(
        "editor.lineHeight",
        "Text Editor/Font",
        "Line Height",
        "Controls the line height in pixels for each code editor line.",
        21,
        14,
        48,
    ),
    s_str(
        "editor.fontFamily",
        "Text Editor/Font",
        "Font Family",
        "Controls the font family for code buffers.",
        "JetBrains Mono, Fira Code, monospace",
    ),
    s_bool(
        "editor.fontLigatures",
        "Text Editor/Font",
        "Font Ligatures",
        "Configures font ligatures or font features.",
        false,
    ),
    ]
}

fn text_editor_feature_schemas() -> Vec<SettingSchema> {
    vec![
    s_bool(
        "editor.formatOnSave",
        "Text Editor/Formatting",
        "Format On Save",
        "Format a file on save when a language formatter is available.",
        false,
    ),
    s_bool(
        "editor.formatOnPaste",
        "Text Editor/Formatting",
        "Format On Paste",
        "Controls whether the editor should automatically format pasted content.",
        false,
    ),
    s_bool(
        "diffEditor.renderSideBySide",
        "Text Editor/Diff Editor",
        "Diff Editor: Render Side By Side",
        "Controls whether the diff editor shows the diff side by side or inline.",
        true,
    ),
    s_bool(
        "diffEditor.ignoreTrimWhitespace",
        "Text Editor/Diff Editor",
        "Diff Editor: Ignore Trim Whitespace",
        "When enabled, the diff editor ignores changes in leading or trailing whitespace.",
        true,
    ),
    s_bool(
        "editor.minimap.enabled",
        "Text Editor/Minimap",
        "Minimap: Enabled",
        "Controls whether the Canvas2D minimap is shown.",
        true,
    ),
    s_enum(
        "editor.minimap.side",
        "Text Editor/Minimap",
        "Minimap: Side",
        "Controls the side where to render the minimap.",
        &["right", "left"],
        "right",
    ),
    s_int(
        "editor.minimap.maxColumn",
        "Text Editor/Minimap",
        "Minimap: Max Column",
        "Limit the width of the minimap to render at most a certain number of columns.",
        120,
        40,
        240,
    ),
    s_bool(
        "editor.quickSuggestions",
        "Text Editor/Suggestions",
        "Quick Suggestions",
        "Controls whether IntelliSense suggestions should automatically show up while typing.",
        true,
    ),
    s_bool(
        "editor.acceptSuggestionOnEnter",
        "Text Editor/Suggestions",
        "Accept Suggestion On Enter",
        "Controls whether suggestions should be accepted on Enter in addition to Tab.",
        true,
    ),
    s_enum(
        "files.autoSave",
        "Text Editor/Files",
        "Auto Save",
        "Controls auto save of editors that have unsaved changes.",
        &["off", "afterDelay", "onFocusChange", "onWindowChange"],
        "off",
    ),
    s_int(
        "files.autoSaveDelay",
        "Text Editor/Files",
        "Auto Save Delay",
        "Controls the delay in ms after which a dirty editor is saved automatically.",
        1000,
        100,
        10000,
    ),
    s_bool(
        "files.trimTrailingWhitespace",
        "Text Editor/Files",
        "Trim Trailing Whitespace",
        "When enabled, will trim trailing whitespace when saving a file.",
        false,
    ),
    s_enum(
        "files.eol",
        "Text Editor/Files",
        "Eol",
        "The default end of line character.",
        &["auto", "\\n", "\\r\\n"],
        "auto",
    ),
    ]
}

fn workbench_and_window_schemas() -> Vec<SettingSchema> {
    vec![
    // === Workbench ===
    s_enum(
        "workbench.colorTheme",
        "Workbench/Appearance",
        "Color Theme",
        "Specifies the color theme used across the workbench and editor.",
        &[
            "Modern Dark+",
            "Obsidian Dark",
            "Daylight Light",
            "Nordic Slate",
            "High Contrast Dark",
            "Midnight Amber",
        ],
        "Modern Dark+",
    ),
    s_enum(
        "workbench.iconTheme",
        "Workbench/Appearance",
        "File Icon Theme",
        "Built-in file icon theme displayed in the Explorer and editor tabs (seti: colorful language icons, minimal: monochrome file glyphs, none: hide file icons).",
        &["seti", "minimal", "none"],
        "seti",
    ),
    s_enum(
        "workbench.productIconTheme",
        "Workbench/Appearance",
        "Product Icon Theme",
        "Specifies the product icon theme used in workbench chrome.",
        &["Default", "Minimal Outline"],
        "Default",
    ),
    s_enum(
        "workbench.sideBar.location",
        "Workbench/Appearance",
        "Side Bar: Location",
        "Controls the location of the primary side bar and activity bar.",
        &["left", "right"],
        "left",
    ),
    s_enum(
        "workbench.activityBar.location",
        "Workbench/Appearance",
        "Activity Bar: Location",
        "Controls the location of the Activity Bar relative to the Primary Side Bar.",
        &["default", "top", "bottom", "hidden"],
        "default",
    ),
    s_bool(
        "breadcrumbs.enabled",
        "Workbench/Breadcrumbs",
        "Breadcrumbs: Enabled",
        "Enable/disable navigation breadcrumbs above the editor.",
        true,
    ),
    s_enum(
        "workbench.editor.showTabs",
        "Workbench/Editor Management",
        "Editor: Show Tabs",
        "Controls whether opened editors should show as tabs, a single tab, or be hidden.",
        &["multiple", "single", "none"],
        "multiple",
    ),
    s_bool(
        "workbench.editor.enablePreview",
        "Workbench/Editor Management",
        "Editor: Enable Preview",
        "Controls whether opened editors show as preview tabs.",
        true,
    ),
    s_enum(
        "workbench.settings.editor",
        "Workbench/Settings Editor",
        "Settings: Editor",
        "Determines which settings editor to use by default (`ui` or `json`).",
        &["ui", "json"],
        "ui",
    ),
    s_bool(
        "zenMode.centerLayout",
        "Workbench/Zen Mode",
        "Zen Mode: Center Layout",
        "Controls whether turning on Zen Mode also centers the editor layout.",
        true,
    ),
    // === Window ===
    s_enum(
        "window.titleBarStyle",
        "Window",
        "Title Bar Style",
        "Adjust the appearance of the window title bar.",
        &["custom", "native"],
        "custom",
    ),
    s_bool(
        "window.commandCenter",
        "Window",
        "Command Center",
        "Show command launcher together with the window title.",
        true,
    ),
    s_int(
        "window.zoomLevel",
        "Window",
        "Zoom Level",
        "Adjust the zoom level of the window.",
        0,
        -4,
        5,
    ),
    ]
}

fn feature_and_app_schemas() -> Vec<SettingSchema> {
    vec![
    // === Features (Explorer, Search, Debug, Testing, Terminal, Source Control) ===
    s_bool(
        "explorer.compactFolders",
        "Features/Explorer",
        "Compact Folders",
        "Controls whether the explorer should render single-child folders in a compact form.",
        true,
    ),
    s_bool(
        "explorer.confirmDelete",
        "Features/Explorer",
        "Confirm Delete",
        "Controls whether the explorer should ask for confirmation when deleting a file.",
        true,
    ),
    s_bool(
        "search.useIgnoreFiles",
        "Features/Search",
        "Use Ignore Files",
        "Controls whether to use `.gitignore` and `.ignore` files when searching for files.",
        true,
    ),
    s_bool(
        "debug.inlineValues",
        "Features/Debug",
        "Inline Values",
        "Show variable values inline in editor while debugging.",
        true,
    ),
    s_bool(
        "testing.automaticallyOpenPeekView",
        "Features/Testing",
        "Automatically Open Peek View",
        "Configures when the test failure peek view is automatically opened.",
        true,
    ),
    s_int(
        "terminal.integrated.fontSize",
        "Features/Terminal",
        "Integrated: Font Size",
        "Controls the font size in pixels of the integrated terminal.",
        13,
        9,
        32,
    ),
    s_str(
        "terminal.integrated.defaultProfile",
        "Features/Terminal",
        "Integrated: Default Profile",
        "The default shell profile used when launching a new terminal.",
        "bash",
    ),
    s_bool(
        "git.enabled",
        "Features/Source Control",
        "Git: Enabled",
        "Whether Git Source Control integration and gutter decorations are enabled.",
        true,
    ),
    s_bool(
        "git.autofetch",
        "Features/Source Control",
        "Git: Autofetch",
        "Periodically fetch changes from your Git remotes.",
        false,
    ),
    // === Application, Security, Extensions ===
    s_enum(
        "update.mode",
        "Application",
        "Update: Mode",
        "Configure whether you receive automatic updates.",
        &["default", "manual", "none"],
        "default",
    ),
    s_bool(
        "security.workspace.trust.enabled",
        "Security",
        "Workspace Trust: Enabled",
        "Controls whether Workspace Trust is enabled for executing tasks and extensions.",
        true,
    ),
    s_str(
        "extensions.registryUrl",
        "Extensions",
        "Extension Registry URL",
        "Base HTTP URL of the Slate Extension Registry & Marketplace server.",
        "http://127.0.0.1:8080",
    ),
    s_bool(
        "extensions.autoUpdate",
        "Extensions",
        "Auto Update",
        "Controls the automatic update behavior of installed `.slx` extensions.",
        true,
    ),
    ]
}
