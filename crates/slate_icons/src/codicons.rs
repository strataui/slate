//! Monochrome IDE UI glyph suite (`Codicon`) covering every workbench surface:
//! TitleBar, Activity Bar, Explorer, Search, Source Control, Run & Debug, Extensions,
//! Remote Explorer, Panel, and Status Bar.

use serde::{Deserialize, Serialize};
use strata_dom::{Attribute, NodeBlueprint, Tag};

/// Named UI glyph rendered as a crisp vector SVG (`viewBox="0 0 24 24"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Codicon {
    // Brand & TitleBar
    StrataMark,
    Menu,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    LayoutSidebarLeft,
    LayoutSidebarLeftOff,
    LayoutPanel,
    LayoutPanelOff,
    LayoutSidebarRight,
    LayoutSidebarRightOff,
    Layout,
    ChromeMinimize,
    ChromeMaximize,
    ChromeRestore,
    ChromeClose,

    // Activity Bar
    Files,
    Search,
    SourceControl,
    DebugAlt,
    Extensions,
    RemoteExplorer,
    Account,
    SettingsGear,
    Python,
    CppTools,

    // Explorer & Tree
    ChevronRight,
    ChevronDown,
    Folder,
    FolderOpened,
    File,
    NewFile,
    NewFolder,
    Refresh,
    CollapseAll,
    SplitHorizontal,
    SplitVertical,
    Close,
    Ellipsis,
    GoToFile,

    // Symbols (Outline / Breadcrumbs / Completion)
    SymbolClass,
    SymbolStruct,
    SymbolEnum,
    SymbolInterface,
    SymbolFunction,
    SymbolMethod,
    SymbolVariable,
    SymbolConstant,
    SymbolModule,
    SymbolProperty,

    // Source Control / Git
    GitBranch,
    GitCommit,
    GitMerge,
    Sync,
    CloudUpload,
    CloudDownload,
    Diff,
    Add,
    Remove,
    Discard,
    Check,
    History,

    // Run & Debug
    Play,
    DebugPause,
    DebugStepOver,
    DebugStepInto,
    DebugStepOut,
    DebugRestart,
    DebugStop,
    DebugDisconnect,
    DebugConsole,
    CircleFilled,
    CircleOutline,

    // Panel / Status Bar / Utility
    Terminal,
    Error,
    Warning,
    Info,
    Bell,
    BellDot,
    Remote,
    Vm,
    Container,
    Package,
    Plug,
    Globe,
    Lock,
    Sparkle,
    Filter,
    ClearAll,
    Trash,
    Edit,
    Copy,
    ExternalLink,
    Pin,
    PassFilled,
    RecordKeys,
    SortPrecedence,
    OpenJson,
    DockToTab,
    Ports,
    GitGraph,
    Replace,
    ReplaceAll,
    ListTree,
    Keyboard,
    CloudSync,
    SymbolKeyword,
    SymbolSnippet,
    GoToDefinition,
}

impl Codicon {
    /// Looks up a [`Codicon`] by kebab-case name (used by plugin manifests and themes).
    pub fn from_name(name: &str) -> Option<Self> {
        let normalized = name.trim().to_ascii_lowercase();
        let trimmed = normalized.strip_prefix("codicon:").unwrap_or(&normalized);
        match trimmed {
            "strata-mark" | "logo" => Some(Self::StrataMark),
            "menu" => Some(Self::Menu),
            "arrow-left" => Some(Self::ArrowLeft),
            "arrow-right" => Some(Self::ArrowRight),
            "arrow-up" => Some(Self::ArrowUp),
            "arrow-down" => Some(Self::ArrowDown),
            "layout-sidebar-left" => Some(Self::LayoutSidebarLeft),
            "layout-sidebar-left-off" => Some(Self::LayoutSidebarLeftOff),
            "layout-panel" => Some(Self::LayoutPanel),
            "layout-panel-off" => Some(Self::LayoutPanelOff),
            "layout-sidebar-right" => Some(Self::LayoutSidebarRight),
            "layout-sidebar-right-off" => Some(Self::LayoutSidebarRightOff),
            "layout" => Some(Self::Layout),
            "chrome-minimize" => Some(Self::ChromeMinimize),
            "chrome-maximize" => Some(Self::ChromeMaximize),
            "chrome-restore" => Some(Self::ChromeRestore),
            "chrome-close" => Some(Self::ChromeClose),
            "python" | "python-env" => Some(Self::Python),
            "cpp-tools" | "cmake" | "cpp" => Some(Self::CppTools),
            "files" | "explorer" => Some(Self::Files),
            "search" => Some(Self::Search),
            "source-control" | "git" => Some(Self::SourceControl),
            "debug-alt" | "debug" => Some(Self::DebugAlt),
            "extensions" | "marketplace" => Some(Self::Extensions),
            "remote-explorer" | "remote-containers" => Some(Self::RemoteExplorer),
            "account" => Some(Self::Account),
            "settings-gear" | "settings" => Some(Self::SettingsGear),
            "chevron-right" => Some(Self::ChevronRight),
            "chevron-down" => Some(Self::ChevronDown),
            "folder" => Some(Self::Folder),
            "folder-opened" => Some(Self::FolderOpened),
            "file" => Some(Self::File),
            "new-file" => Some(Self::NewFile),
            "new-folder" => Some(Self::NewFolder),
            "refresh" => Some(Self::Refresh),
            "collapse-all" => Some(Self::CollapseAll),
            "split-horizontal" => Some(Self::SplitHorizontal),
            "split-vertical" => Some(Self::SplitVertical),
            "close" => Some(Self::Close),
            "ellipsis" => Some(Self::Ellipsis),
            "go-to-file" => Some(Self::GoToFile),
            "symbol-class" => Some(Self::SymbolClass),
            "symbol-struct" => Some(Self::SymbolStruct),
            "symbol-enum" => Some(Self::SymbolEnum),
            "symbol-interface" => Some(Self::SymbolInterface),
            "symbol-function" => Some(Self::SymbolFunction),
            "symbol-method" => Some(Self::SymbolMethod),
            "symbol-variable" => Some(Self::SymbolVariable),
            "symbol-constant" => Some(Self::SymbolConstant),
            "symbol-module" => Some(Self::SymbolModule),
            "symbol-property" => Some(Self::SymbolProperty),
            "git-branch" => Some(Self::GitBranch),
            "git-commit" => Some(Self::GitCommit),
            "git-merge" => Some(Self::GitMerge),
            "sync" => Some(Self::Sync),
            "cloud-upload" => Some(Self::CloudUpload),
            "cloud-download" => Some(Self::CloudDownload),
            "diff" => Some(Self::Diff),
            "add" => Some(Self::Add),
            "remove" => Some(Self::Remove),
            "discard" => Some(Self::Discard),
            "check" => Some(Self::Check),
            "history" | "timeline" => Some(Self::History),
            "play" => Some(Self::Play),
            "debug-pause" => Some(Self::DebugPause),
            "debug-step-over" => Some(Self::DebugStepOver),
            "debug-step-into" => Some(Self::DebugStepInto),
            "debug-step-out" => Some(Self::DebugStepOut),
            "debug-restart" => Some(Self::DebugRestart),
            "debug-stop" => Some(Self::DebugStop),
            "debug-disconnect" => Some(Self::DebugDisconnect),
            "debug-console" => Some(Self::DebugConsole),
            "circle-filled" => Some(Self::CircleFilled),
            "circle-outline" => Some(Self::CircleOutline),
            "terminal" => Some(Self::Terminal),
            "error" => Some(Self::Error),
            "warning" => Some(Self::Warning),
            "info" => Some(Self::Info),
            "bell" => Some(Self::Bell),
            "bell-dot" => Some(Self::BellDot),
            "remote" => Some(Self::Remote),
            "vm" => Some(Self::Vm),
            "container" => Some(Self::Container),
            "package" => Some(Self::Package),
            "plug" => Some(Self::Plug),
            "globe" => Some(Self::Globe),
            "lock" => Some(Self::Lock),
            "sparkle" => Some(Self::Sparkle),
            "filter" => Some(Self::Filter),
            "clear-all" => Some(Self::ClearAll),
            "trash" => Some(Self::Trash),
            "edit" => Some(Self::Edit),
            "copy" => Some(Self::Copy),
            "external-link" => Some(Self::ExternalLink),
            "pin" => Some(Self::Pin),
            "pass-filled" => Some(Self::PassFilled),
            "record-keys" => Some(Self::RecordKeys),
            "sort-precedence" => Some(Self::SortPrecedence),
            "open-json" | "json" => Some(Self::OpenJson),
            "dock-to-tab" => Some(Self::DockToTab),
            "ports" => Some(Self::Ports),
            "git-graph" => Some(Self::GitGraph),
            "replace" => Some(Self::Replace),
            "replace-all" => Some(Self::ReplaceAll),
            "list-tree" => Some(Self::ListTree),
            "keyboard" => Some(Self::Keyboard),
            "cloud-sync" => Some(Self::CloudSync),
            "symbol-keyword" => Some(Self::SymbolKeyword),
            "symbol-snippet" => Some(Self::SymbolSnippet),
            "go-to-definition" => Some(Self::GoToDefinition),
            _ => None,
        }
    }

    /// Returns the SVG path data (`d` attribute in `0 0 24 24` coordinates) and whether the icon is filled.
    pub const fn svg_path(self) -> (&'static str, bool) {
        match self {
            // Layered slate/strata geometric mark
            Self::StrataMark => (
                "M12 3L3 8l9 5 9-5-9-5z M3 13l9 5 9-5 M3 17.5l9 5 9-5",
                false,
            ),
            Self::Menu => ("M4 6h16 M4 12h16 M4 18h16", false),
            Self::ArrowLeft => ("M19 12H5 M12 19l-7-7 7-7", false),
            Self::ArrowRight => ("M5 12h14 M12 5l7 7-7 7", false),
            Self::ArrowUp => ("M12 19V5 M5 12l7-7 7 7", false),
            Self::ArrowDown => ("M12 5v14 M19 12l-7 7-7-7", false),
            Self::LayoutSidebarLeft => (
                "M3 4h18v16H3V4z M9 4v16 M5 8h2 M5 11h2 M5 14h2",
                false,
            ),
            Self::LayoutSidebarLeftOff => ("M3 4h18v16H3V4z M9 4v16", false),
            Self::LayoutPanel => ("M3 4h18v16H3V4z M3 14h18 M6 17h4", false),
            Self::LayoutPanelOff => ("M3 4h18v16H3V4z M3 14h18", false),
            Self::LayoutSidebarRight => (
                "M3 4h18v16H3V4z M15 4v16 M17 8h2 M17 11h2 M17 14h2",
                false,
            ),
            Self::LayoutSidebarRightOff => ("M3 4h18v16H3V4z M15 4v16", false),
            Self::Layout => ("M3 4h18v16H3V4z M9 4v16 M9 14h12", false),
            Self::ChromeMinimize => ("M5 12h14", false),
            Self::ChromeMaximize => ("M5 5h14v14H5V5z", false),
            Self::ChromeRestore => ("M7 9h10v10H7V9z M9 9V6h9v9h-3", false),
            Self::ChromeClose => ("M6 6l12 12 M18 6L6 18", false),

            // Activity Bar icons
            Self::Files => (
                "M15 2H7a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V6l-4-4z M14 2v5h5 M3 8v12a2 2 0 0 0 2 2h10",
                false,
            ),
            Self::Search => ("M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16z M21 21l-4.35-4.35", false),
            Self::SourceControl => (
                "M6 3v12 M18 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6z M6 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6z M18 9a9 9 0 0 1-9 9",
                false,
            ),
            Self::DebugAlt => (
                "M8 6l11 6-11 6V6z M4 10h2 M4 14h2 M5 6l2 2 M5 18l2-2",
                false,
            ),
            Self::Extensions => (
                "M3 3h7v7H3V3z M14 3h7v7h-7V3z M3 14h7v7H3v-7z M14 14h7v7h-7v-7z",
                false,
            ),
            Self::RemoteExplorer => (
                "M4 4h16v11H4V4z M8 20h8 M12 15v5 M8 9l2 2-2 2 M13 13h3",
                false,
            ),
            Self::Account => (
                "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8z M4 20a8 8 0 0 1 16 0",
                false,
            ),
            Self::SettingsGear => (
                "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 1 1 0 4h-.09c-.66 0-1.25.4-1.51 1z",
                false,
            ),

            Self::Python => (
                "M12 3H10a3 3 0 0 0-3 3v3h6v1.2H6.5A3.5 3.5 0 0 0 3 13.5v1A3.5 3.5 0 0 0 6.5 18H8v-2.5A3.5 3.5 0 0 1 11.5 12h3A2.5 2.5 0 0 0 17 9.5V6a3 3 0 0 0-3-3h-2z M17 12v2.5a3.5 3.5 0 0 1-3.5 3.5h-3A2.5 2.5 0 0 0 8 20.5V21a3 3 0 0 0 3 3h3a3 3 0 0 0 3-3v-3h1.5a3.5 3.5 0 0 0 3.5-3.5v-1A3.5 3.5 0 0 0 17.5 12 M10 5.5h.01 M14 21h.01",
                false,
            ),
            Self::CppTools => (
                "M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8l-5-5z M14 3v5h5 M10 12.5 8.5 14l1.5 1.5 M14 12.5l1.5 1.5-1.5 1.5 M12.5 11.5l-1 5",
                false,
            ),

            // Explorer & Tree
            Self::ChevronRight => ("M9 6l6 6-6 6", false),
            Self::ChevronDown => ("M6 9l6 6 6-6", false),
            Self::Folder => (
                "M3 6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6z",
                false,
            ),
            Self::FolderOpened => (
                "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v1H5l-2 9V7z M5 10h16l-2 9H3l2-9z",
                false,
            ),
            Self::File => (
                "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8l-6-6z M14 2v6h6",
                false,
            ),
            Self::NewFile => (
                "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8l-6-6z M12 11v6 M9 14h6",
                false,
            ),
            Self::NewFolder => (
                "M3 6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6z M12 11v6 M9 14h6",
                false,
            ),
            Self::Refresh => (
                "M21 12a9 9 0 1 1-2.64-6.36L21 8 M21 3v5h-5",
                false,
            ),
            Self::CollapseAll => ("M4 7h16 M7 12h10 M10 17h4", false),
            Self::SplitHorizontal => ("M3 4h18v16H3V4z M12 4v16", false),
            Self::SplitVertical => ("M3 4h18v16H3V4z M3 12h18", false),
            Self::Close => ("M7 7l10 10 M17 7L7 17", false),
            Self::Ellipsis => (
                "M5 12h.01 M12 12h.01 M19 12h.01",
                false,
            ),
            Self::GoToFile => (
                "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8l-6-6z M9 15l6-6 M11 9h4v4",
                false,
            ),

            // Symbols
            Self::SymbolClass | Self::SymbolStruct => ("M4 6h16v12H4V6z M4 10h16 M10 10v8", false),
            Self::SymbolEnum => ("M5 6h14 M5 12h14 M5 18h14", false),
            Self::SymbolInterface => ("M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8z M12 12v8 M8 16h8", false),
            Self::SymbolFunction | Self::SymbolMethod => ("M4 8l8-4 8 4-8 4-8-4z M4 16l8 4 8-4", false),
            Self::SymbolVariable => ("M4 7h16v10H4V7z M8 12h8", false),
            Self::SymbolConstant => ("M5 5h14v14H5V5z M8 10h8 M8 14h8", false),
            Self::SymbolModule => ("M4 4h7v7H4V4z M13 4h7v7h-7V4z M4 13h7v7H4v-7z", false),
            Self::SymbolProperty => ("M14.7 6.3a4 4 0 0 0-5.4 5.4L4 17l3 3 5.3-5.3a4 4 0 0 0 5.4-5.4l-2.5 2.5-2-2 2.5-2.5z", false),

            // Git
            Self::GitBranch => (
                "M6 3v12 M18 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6z M6 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6z M18 9a9 9 0 0 1-9 9",
                false,
            ),
            Self::GitCommit => ("M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8z M3 12h5 M16 12h5", false),
            Self::GitMerge => ("M6 3v18 M18 18a3 3 0 1 0 0-6 3 3 0 0 0 0 6z M6 6a9 9 0 0 0 9 9", false),
            Self::Sync => ("M4 12a8 8 0 0 1 13.66-5.66L20 8 M20 4v4h-4 M20 12a8 8 0 0 1-13.66 5.66L4 16 M4 20v-4h4", false),
            Self::CloudUpload => ("M12 19V9 M8 13l4-4 4 4 M20 16.5A4.5 4.5 0 0 0 17.5 8h-1.2A7 7 0 1 0 4 14.5", false),
            Self::CloudDownload => ("M12 9v10 M8 15l4 4 4-4 M20 16.5A4.5 4.5 0 0 0 17.5 8h-1.2A7 7 0 1 0 4 14.5", false),
            Self::Diff => ("M12 5v8 M8 9h8 M8 17h8", false),
            Self::Add => ("M12 5v14 M5 12h14", false),
            Self::Remove => ("M5 12h14", false),
            Self::Discard => ("M9 14L4 9l5-5 M20 20v-7a4 4 0 0 0-4-4H4", false),
            Self::Check => ("M5 13l4 4L19 7", false),
            Self::History => ("M3 12a9 9 0 1 0 3-6.7L3 8 M3 3v5h5 M12 7v5l3 2", false),

            // Run & Debug
            Self::Play => ("M6 4l14 8-14 8V4z", true),
            Self::DebugPause => ("M7 5h3v14H7V5z M14 5h3v14h-3V5z", true),
            Self::DebugStepOver => ("M4 15a8 8 0 0 1 16 0 M16 11l4 4-4 4 M12 20h.01", false),
            Self::DebugStepInto => ("M12 4v12 M7 11l5 5 5-5 M5 20h14", false),
            Self::DebugStepOut => ("M12 16V4 M7 9l5-5 5 5 M5 20h14", false),
            Self::DebugRestart => ("M4 12a8 8 0 1 1 2.34 5.66 M4 4v5h5", false),
            Self::DebugStop => ("M6 6h12v12H6V6z", true),
            Self::DebugDisconnect => ("M18 6L6 18 M7 7l3 3 M14 14l3 3", false),
            Self::DebugConsole => ("M4 5h16v14H4V5z M8 9l3 3-3 3 M13 15h4", false),
            Self::CircleFilled => ("M12 6a6 6 0 1 0 0 12 6 6 0 0 0 0-12z", true),
            Self::CircleOutline => ("M12 6a6 6 0 1 0 0 12 6 6 0 0 0 0-12z", false),

            // Panel & Status Bar
            Self::Terminal => ("M4 5h16v14H4V5z M8 9l3 3-3 3 M13 15h4", false),
            Self::Error => ("M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20z M15 9l-6 6 M9 9l6 6", false),
            Self::Warning => ("M12 3L2 20h20L12 3z M12 9v5 M12 17h.01", false),
            Self::Info => ("M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20z M12 16v-4 M12 8h.01", false),
            Self::Bell => ("M18 8a6 6 0 0 0-12 0c0 7-3 9-3 9h18s-3-2-3-9 M13.73 21a2 2 0 0 1-3.46 0", false),
            Self::BellDot => ("M18 8a6 6 0 0 0-12 0c0 7-3 9-3 9h18s-3-2-3-9 M19 5a2 2 0 1 0 0-4 2 2 0 0 0 0 4z", false),
            Self::Remote => ("M7 7l5 5-5 5 M17 7l-5 5 5 5", false),
            Self::Vm => ("M3 5h18v12H3V5z M8 21h8 M12 17v4", false),
            Self::Container => ("M3 7l9-4 9 4v10l-9 4-9-4V7z M3 7l9 4 9-4 M12 11v10", false),
            Self::Package => ("M12 3l8 4.5v9L12 21l-8-4.5v-9L12 3z M12 12l8-4.5 M12 12v9 M12 12L4 7.5", false),
            Self::Plug => ("M12 22v-5 M9 8V2 M15 8V2 M18 8v5a6 6 0 0 1-12 0V8h12z", false),
            Self::Globe => ("M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20z M2 12h20 M12 2a15 15 0 0 1 0 20 M12 2a15 15 0 0 0 0 20", false),
            Self::Lock => ("M5 11h14v10H5V11z M8 11V7a4 4 0 0 1 8 0v4", false),
            Self::Sparkle => ("M12 3l2.2 6.8L21 12l-6.8 2.2L12 21l-2.2-6.8L3 12l6.8-2.2L12 3z", false),
            Self::Filter => ("M3 5h18l-7 8v6l-4-2v-4L3 5z", false),
            Self::ClearAll => ("M4 6h16 M6 12h12 M8 18h8", false),
            Self::Trash => ("M3 6h18 M8 6V4h8v2 M6 6l1 14h10l1-14", false),
            Self::Edit => ("M16 3l5 5L8 21H3v-5L16 3z", false),
            Self::Copy => ("M8 8h12v12H8V8z M4 16V4h12", false),
            Self::ExternalLink => ("M14 4h6v6 M10 14L20 4 M20 14v6H4V4h6", false),
            Self::Pin => ("M12 17v5 M9 4h6l-1 6 3 3H7l3-3-1-6z", false),
            Self::PassFilled => ("M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20z M8 12l3 3 5-6", false),
            Self::RecordKeys => ("M12 12m-4 0a4 4 0 1 0 8 0a4 4 0 1 0 -8 0 M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18z", false),
            Self::SortPrecedence => ("M4 7h10 M4 12h7 M4 17h4 M17 6v12 M14 15l3 3 3-3", false),
            Self::OpenJson => ("M8 4c-2 0-2 2-2 4v2c0 1-1 2-2 2 1 0 2 1 2 2v2c0 2 0 4 2 4 M16 4c2 0 2 2 2 4v2c0 1 1 2 2 2-1 0-2 1-2 2v2c0 2 0 4-2 4", false),
            Self::DockToTab => ("M3 5h18v14H3V5z M3 9h18 M8 5v4", false),
            Self::Ports => ("M4 12h4 M16 12h4 M12 4v4 M12 16v4 M8 12a4 4 0 1 0 8 0a4 4 0 1 0-8 0", false),
            Self::GitGraph => ("M6 4v16 M6 7a2 2 0 1 0 0-4a2 2 0 1 0 0 4z M6 19a2 2 0 1 0 0-4a2 2 0 1 0 0 4z M18 11a2 2 0 1 0 0-4a2 2 0 1 0 0 4z M6 12c4 0 12 0 12-1", false),
            Self::Replace => ("M4 7h10 M11 4l3 3-3 3 M20 17H10 M13 14l-3 3 3 3", false),
            Self::ReplaceAll => ("M4 6h10 M11 3l3 3-3 3 M4 12h16 M20 18H10 M13 15l-3 3 3 3", false),
            Self::ListTree => ("M4 5h6 M4 12h10 M4 19h10 M6 5v14 M6 12h2 M6 19h2", false),
            Self::Keyboard => ("M3 6h18v12H3V6z M7 10h.01 M11 10h.01 M15 10h.01 M17 10h.01 M7 14h10", false),
            Self::CloudSync => ("M18 15a4 4 0 0 0-1-7.87A6 6 0 1 0 5 11a4 4 0 0 0 1 7.87 M9 17l3 3 3-3 M12 13v7", false),
            Self::SymbolKeyword => ("M4 6h16 M4 12h10 M4 18h14", false),
            Self::SymbolSnippet => ("M4 5h16v12H4V5z M4 19h4 M10 19h4 M16 19h4", false),
            Self::GoToDefinition => ("M14 4h6v6 M10 14L20 4 M4 8v12h12", false),
        }
    }
}

/// Renders any [`Codicon`] as a crisp inline SVG [`NodeBlueprint`].
pub fn render_codicon(icon: Codicon, size_px: f32, color: Option<&str>) -> NodeBlueprint {
    let stroke_or_fill = color.unwrap_or("currentColor");
    let svg_style = format!(
        "width: {size_px:.0}px; height: {size_px:.0}px; color: {stroke_or_fill};"
    );

    // Icons mirroring glyphs 1:1 are filled outlines in their native viewBox.
    if let Some((view_box, path_d, evenodd)) = crate::activity_glyphs::activity_glyph(icon) {
        let mut path_attrs = vec![Attribute::property("d", path_d)];
        if evenodd {
            path_attrs.push(Attribute::property("fill-rule", "evenodd"));
        }
        return NodeBlueprint::element(
            Tag::Svg,
            vec!["inline-block shrink-0 select-none".to_string()],
            vec![
                Attribute::property("viewBox", view_box),
                Attribute::property("fill", stroke_or_fill),
                Attribute::property("stroke", "none"),
                Attribute::property("style", svg_style),
            ],
            vec![NodeBlueprint::element(Tag::Path, Vec::new(), path_attrs, Vec::new())],
        );
    }

    let (path_d, filled) = icon.svg_path();

    let (fill_attr, stroke_attr) = if filled {
        (stroke_or_fill, "none")
    } else {
        ("none", stroke_or_fill)
    };

    NodeBlueprint::element(
        Tag::Svg,
        vec!["inline-block shrink-0 select-none".to_string()],
        vec![
            Attribute::property("viewBox", "0 0 24 24"),
            Attribute::property("fill", fill_attr),
            Attribute::property("stroke", stroke_attr),
            Attribute::property("style", svg_style),
        ],
        vec![NodeBlueprint::element(
            Tag::Path,
            Vec::new(),
            vec![
                Attribute::property("d", path_d),
                Attribute::property("stroke-width", "1.75"),
                Attribute::property("stroke-linecap", "round"),
                Attribute::property("stroke-linejoin", "round"),
            ],
            Vec::new(),
        )],
    )
}
