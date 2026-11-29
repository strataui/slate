//! Comprehensive Multi-Chord Keybinding System (`KeybindingService`).
//!
//! Features:
//! - Multi-chord sequences (`Ctrl+K Ctrl+S`, `Ctrl+K Z`, `Ctrl+Shift+P`)
//! - 3-tier priority cascade: `Default` → `Plugin` → `User` (`keybindings.json`)
//! - Removal rules prefixed with `-` (e.g. `command: "-workbench.action.closeWindow"`)
//! - Full `when` clause evaluation via [`ContextKeyService`]
//! - Conflict detection & human-readable shortcut formatting.

use std::path::Path;
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::context_keys::ContextKeyService;

/// Priority layer for a keybinding rule (higher overrides lower).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum KeybindingLayer {
    Default = 0,
    Plugin = 1,
    User = 2,
}

/// Normalized single keystroke (modifiers + canonical key name).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyStroke {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
    /// Lowercase canonical key name (e.g. `"p"`, `"k"`, `"enter"`, `"f5"`, `"backquote"`).
    pub key: String,
}

impl KeyStroke {
    pub fn new(ctrl: bool, shift: bool, alt: bool, meta: bool, key: &str) -> Self {
        Self {
            ctrl,
            shift,
            alt,
            meta,
            key: canonicalize_key(key),
        }
    }

    /// Parses a single chord step such as `"Ctrl+Shift+P"`, `"Alt+F12"`, or ``"Ctrl+`"``.
    pub fn parse(spec: &str) -> Result<Self, String> {
        let trimmed = spec.trim();
        if trimmed.is_empty() {
            return Err("Empty keystroke".to_string());
        }
        let mut ctrl = false;
        let mut shift = false;
        let mut alt = false;
        let mut meta = false;
        let mut main_key: Option<String> = None;

        // Handle literal `+` key cleanly (e.g. "Ctrl++" or "Ctrl+Plus")
        let normalized_plus = trimmed.replace("++", "+plus");
        for raw_part in normalized_plus.split('+') {
            let part = raw_part.trim();
            if part.is_empty() {
                continue;
            }
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "cmdorctrl" => ctrl = true,
                "shift" => shift = true,
                "alt" | "option" => alt = true,
                "meta" | "cmd" | "super" | "win" => meta = true,
                other => main_key = Some(canonicalize_key(other)),
            }
        }

        let key = main_key.ok_or_else(|| format!("Keystroke '{spec}' has no primary key"))?;
        Ok(Self {
            ctrl,
            shift,
            alt,
            meta,
            key,
        })
    }

    /// Formats as human-readable label (e.g. `"Ctrl+Shift+P"`).
    pub fn format_display(&self) -> String {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        if self.meta {
            parts.push("Meta".to_string());
        }
        parts.push(display_key(&self.key));
        parts.join("+")
    }
}

/// Ordered sequence of 1 or more keystrokes (e.g. `Ctrl+K Ctrl+S`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyChord {
    pub strokes: Vec<KeyStroke>,
}

impl KeyChord {
    pub fn parse(spec: &str) -> Result<Self, String> {
        let mut strokes = Vec::new();
        for part in spec.split_whitespace() {
            strokes.push(KeyStroke::parse(part)?);
        }
        if strokes.is_empty() {
            return Err("Empty key chord".to_string());
        }
        Ok(Self { strokes })
    }

    pub fn format_display(&self) -> String {
        self.strokes
            .iter()
            .map(KeyStroke::format_display)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Declarative keybinding rule matching VS Code's `keybindings.json` schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeybindingRule {
    pub key: String,
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Value>,
    #[serde(default = "default_layer")]
    pub layer: KeybindingLayer,
    #[serde(default = "default_source")]
    pub source: String,
}

fn default_layer() -> KeybindingLayer {
    KeybindingLayer::User
}

fn default_source() -> String {
    "user".to_string()
}

impl KeybindingRule {
    pub fn new(
        key: impl Into<String>,
        command: impl Into<String>,
        when: Option<&str>,
        layer: KeybindingLayer,
        source: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            command: command.into(),
            when: when.map(str::to_string),
            args: None,
            layer,
            source: source.into(),
        }
    }

    pub fn is_removal(&self) -> bool {
        self.command.starts_with('-')
    }

    pub fn target_command(&self) -> &str {
        self.command.strip_prefix('-').unwrap_or(&self.command)
    }

    pub fn parsed_chord(&self) -> Option<KeyChord> {
        KeyChord::parse(&self.key).ok()
    }
}

/// Outcome of dispatching a single physical keystroke through [`KeybindingService`].
#[derive(Debug, Clone, PartialEq)]
pub enum KeyDispatchOutcome {
    /// Matched a complete key chord; execute `command` with `args`.
    Matched { command: String, args: Value },
    /// Matched a prefix of one or more multi-chord rules (e.g. `Ctrl+K` awaiting second key).
    PendingChord { prefix: String },
    /// No active keybinding matched.
    NoMatch,
}

/// Conflict report where two active rules share the exact same key chord and compatible scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeybindingConflict {
    pub chord: String,
    pub commands: Vec<String>,
}

#[derive(Default)]
struct KeybindingState {
    rules: Vec<KeybindingRule>,
    pending_strokes: Vec<KeyStroke>,
}

/// Central keybinding resolver with multi-chord state machine and JSON persistence.
#[derive(Clone, Default)]
pub struct KeybindingService {
    inner: Arc<RwLock<KeybindingState>>,
}

impl std::fmt::Debug for KeybindingService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count = self.inner.read().map(|s| s.rules.len()).unwrap_or(0);
        f.debug_struct("KeybindingService")
            .field("rule_count", &count)
            .finish()
    }
}

impl KeybindingService {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a service pre-populated with Slate's comprehensive VS Code-compatible defaults.
    pub fn with_default_bindings() -> Self {
        let svc = Self::new();
        let defaults: &[(&str, &str, Option<&str>)] = &[
            // Command Palette & Navigation (secondary aliases first, primary display shortcut last!)
            ("F1", "workbench.action.showCommands", None),
            ("Ctrl+Shift+P", "workbench.action.showCommands", None),
            ("Ctrl+P", "workbench.action.quickOpen", None),
            ("Ctrl+Shift+O", "workbench.action.gotoSymbol", None),
            ("Ctrl+T", "workbench.action.gotoSymbolWorkspace", None),
            ("Ctrl+G", "workbench.action.gotoLine", None),
            ("Ctrl+R", "workbench.action.openRecent", None),
            ("Alt+Left", "workbench.nav.back", None),
            ("Ctrl+Alt+-", "workbench.nav.back", None),
            ("Alt+Right", "workbench.nav.forward", None),
            ("Ctrl+Shift+-", "workbench.nav.forward", None),
            ("Ctrl+K Ctrl+Q", "workbench.action.navigateToLastEditLocation", None),
            // File
            ("Ctrl+N", "file.newFile", None),
            ("Ctrl+Shift+N", "window.newWindow", None),
            ("Ctrl+O", "file.openFile", None),
            ("Ctrl+K Ctrl+O", "file.openFolder", None),
            ("Ctrl+Shift+T", "file.reopenClosedEditor", None),
            ("Ctrl+S", "file.save", None),
            ("Ctrl+Shift+S", "file.saveAs", None),
            ("Ctrl+K S", "file.saveAll", None),
            ("Ctrl+W", "workbench.action.closeActiveEditor", None),
            ("Ctrl+K F", "workbench.action.closeFolder", None),
            ("Alt+F4", "window.close", None),
            ("Ctrl+Q", "workbench.action.quit", None),
            // Edit & Coding (guarded by editorTextFocus so inputs are never hijacked)
            ("Ctrl+F", "editor.action.find", Some("editorTextFocus")),
            ("Ctrl+H", "editor.action.replace", Some("editorTextFocus")),
            ("Ctrl+Shift+H", "workbench.action.replaceInFiles", None),
            ("Ctrl+Shift+7", "editor.action.commentLine", Some("editorTextFocus")),
            ("Ctrl+/", "editor.action.commentLine", Some("editorTextFocus")),
            ("Shift+Alt+A", "editor.action.blockComment", Some("editorTextFocus")),
            ("Ctrl+Shift+A", "editor.action.blockComment", Some("editorTextFocus")),
            ("Ctrl+Shift+K", "editor.action.deleteLines", Some("editorTextFocus")),
            ("Alt+Up", "editor.action.moveLinesUpAction", Some("editorTextFocus")),
            ("Alt+Down", "editor.action.moveLinesDownAction", Some("editorTextFocus")),
            ("Ctrl+Shift+Alt+Up", "editor.action.copyLinesUpAction", Some("editorTextFocus")),
            ("Ctrl+Shift+Alt+Down", "editor.action.copyLinesDownAction", Some("editorTextFocus")),
            ("Shift+Alt+Up", "editor.action.insertCursorAbove", Some("editorTextFocus")),
            ("Ctrl+Alt+Up", "editor.action.insertCursorAbove", Some("editorTextFocus")),
            ("Shift+Alt+Down", "editor.action.insertCursorBelow", Some("editorTextFocus")),
            ("Ctrl+Alt+Down", "editor.action.insertCursorBelow", Some("editorTextFocus")),
            ("Shift+Alt+I", "editor.action.insertCursorAtEndOfEachLineSelected", Some("editorTextFocus")),
            ("Shift+Alt+Right", "editor.action.smartSelect.expand", Some("editorTextFocus")),
            ("Shift+Alt+Left", "editor.action.smartSelect.shrink", Some("editorTextFocus")),
            ("Ctrl+D", "editor.action.addSelectionToNextFindMatch", Some("editorTextFocus")),
            ("Ctrl+Shift+L", "editor.action.selectHighlights", Some("editorTextFocus")),
            ("Ctrl+Shift+\\", "editor.action.jumpToBracket", Some("editorTextFocus")),
            ("Alt+Z", "editor.action.toggleWordWrap", None),
            // View & Layout
            ("Ctrl+B", "workbench.action.toggleSidebarVisibility", None),
            ("Ctrl+J", "workbench.action.togglePanel", None),
            ("Ctrl+Alt+B", "workbench.action.toggleAuxiliaryBar", None),
            ("Ctrl+K Z", "workbench.action.toggleZenMode", None),
            ("Ctrl+=", "window.zoomIn", None),
            ("Ctrl+-", "window.zoomOut", None),
            ("Ctrl+NumPad0", "window.resetZoom", None),
            ("Ctrl+`", "workbench.action.terminal.toggleTerminal", None),
            ("Ctrl+Shift+`", "workbench.action.terminal.new", None),
            ("Ctrl+Shift+5", "workbench.action.terminal.split", None),
            ("Ctrl+Shift+B", "workbench.action.tasks.build", None),
            ("Ctrl+Shift+E", "workbench.view.explorer", None),
            ("Ctrl+Shift+F", "workbench.view.search", None),
            ("Ctrl+Shift+G", "workbench.view.scm", None),
            ("Ctrl+Shift+D", "workbench.view.debug", None),
            ("Ctrl+Shift+X", "workbench.view.extensions", None),
            ("Ctrl+Shift+M", "workbench.actions.view.problems", None),
            ("Ctrl+K Ctrl+H", "workbench.action.output.toggleOutput", None),
            ("Ctrl+Shift+Y", "workbench.debug.action.toggleRepl", None),
            // Preferences
            ("Ctrl+,", "workbench.action.openSettings", None),
            ("Ctrl+K Ctrl+R", "workbench.action.openKeybindings", None),
            ("Ctrl+K Ctrl+S", "workbench.action.openKeybindings", None),
            ("Ctrl+K Ctrl+T", "workbench.action.selectTheme", None),
            // Splits & Groups
            ("Ctrl+\\", "workbench.action.splitEditorRight", None),
            ("Ctrl+K Ctrl+\\", "workbench.action.splitEditorDown", None),
            ("Shift+Alt+0", "workbench.action.flipEditorLayout", None),
            ("Ctrl+1", "workbench.action.focusGroup", None),
            ("Ctrl+2", "workbench.action.focusGroup", None),
            ("Ctrl+3", "workbench.action.focusGroup", None),
            // Debug & Diagnostics
            ("F5", "workbench.action.debug.start", None),
            ("Ctrl+F5", "workbench.action.debug.run", None),
            ("Shift+F5", "workbench.action.debug.stop", Some("inDebugMode")),
            ("Ctrl+Shift+F5", "workbench.action.debug.restart", Some("inDebugMode")),
            ("F8", "editor.action.marker.next", None),
            ("Shift+F8", "editor.action.marker.prev", None),
            ("F9", "editor.debug.action.toggleBreakpoint", Some("editorTextFocus")),
            ("Shift+F9", "editor.debug.action.toggleBreakpoint", Some("editorTextFocus")),
            ("F10", "workbench.action.debug.stepOver", Some("inDebugMode")),
            ("F11", "workbench.action.debug.stepInto", Some("inDebugMode")),
            ("Shift+F11", "workbench.action.debug.stepOut", Some("inDebugMode")),
            ("F12", "editor.action.revealDefinition", Some("editorTextFocus")),
            ("Ctrl+F12", "editor.action.goToImplementation", Some("editorTextFocus")),
            ("Shift+F12", "editor.action.goToReferences", Some("editorTextFocus")),
            ("Ctrl+Space", "editor.action.triggerSuggest", Some("editorTextFocus")),
            ("Alt+Shift+F", "editor.action.formatDocument", Some("editorTextFocus")),
            ("Ctrl+Tab", "workbench.action.nextEditor", None),
            ("Ctrl+Shift+Tab", "workbench.action.previousEditor", None),
        ];

        for &(key, cmd, when) in defaults {
            svc.register_rule(KeybindingRule::new(
                key,
                cmd,
                when,
                KeybindingLayer::Default,
                "core",
            ));
        }
        svc
    }

    pub fn register_rule(&self, rule: KeybindingRule) {
        if let Ok(mut state) = self.inner.write() {
            state.rules.push(rule);
        }
    }

    pub fn unregister_by_source(&self, source: &str) -> usize {
        if let Ok(mut state) = self.inner.write() {
            let before = state.rules.len();
            state.rules.retain(|r| r.source != source);
            before.saturating_sub(state.rules.len())
        } else {
            0
        }
    }

    /// Cancels any active pending chord prefix (e.g. on Escape or focus change).
    pub fn cancel_chord(&self) {
        if let Ok(mut state) = self.inner.write() {
            state.pending_strokes.clear();
        }
    }

    /// Returns the human-readable pending chord prefix if awaiting a follow-up keystroke.
    pub fn pending_chord_label(&self) -> Option<String> {
        let state = self.inner.read().ok()?;
        if state.pending_strokes.is_empty() {
            return None;
        }
        Some(
            state
                .pending_strokes
                .iter()
                .map(KeyStroke::format_display)
                .collect::<Vec<_>>()
                .join(" "),
        )
    }

    /// Resolves effective active rules (applying higher layers and `-command` removals).
    pub fn resolved_rules(&self) -> Vec<KeybindingRule> {
        let Ok(state) = self.inner.read() else {
            return Vec::new();
        };
        let mut removals: Vec<(Option<KeyChord>, String, KeybindingLayer)> = Vec::new();
        for rule in &state.rules {
            if rule.is_removal() {
                removals.push((
                    rule.parsed_chord(),
                    rule.target_command().to_string(),
                    rule.layer,
                ));
            }
        }

        let mut active: Vec<KeybindingRule> = state
            .rules
            .iter()
            .filter(|r| !r.is_removal())
            .filter(|r| {
                let chord = r.parsed_chord();
                !removals.iter().any(|(rem_chord, rem_cmd, rem_layer)| {
                    *rem_layer >= r.layer
                        && rem_cmd == &r.command
                        && (rem_chord.is_none() || *rem_chord == chord)
                })
            })
            .cloned()
            .collect();

        // Higher layers (User > Plugin > Default) take precedence; later registrations win within same layer.
        active.sort_by_key(|r| r.layer);
        active.reverse();
        active
    }

    /// Dispatches a physical keystroke through the multi-chord state machine.
    pub fn dispatch(
        &self,
        stroke: KeyStroke,
        context_keys: &ContextKeyService,
    ) -> KeyDispatchOutcome {
        let active_rules = self.resolved_rules();
        let Ok(mut state) = self.inner.write() else {
            return KeyDispatchOutcome::NoMatch;
        };

        let mut candidate = state.pending_strokes.clone();
        candidate.push(stroke.clone());

        let mut has_longer_prefix = false;
        let mut exact_match: Option<(String, Value)> = None;

        for rule in &active_rules {
            let Some(chord) = rule.parsed_chord() else {
                continue;
            };
            if let Some(when) = &rule.when {
                if !context_keys.evaluate(when) {
                    continue;
                }
            }
            if chord.strokes == candidate {
                if exact_match.is_none() {
                    exact_match = Some((
                        rule.command.clone(),
                        rule.args.clone().unwrap_or(Value::Null),
                    ));
                }
            } else if chord.strokes.len() > candidate.len()
                && chord.strokes[..candidate.len()] == candidate[..]
            {
                has_longer_prefix = true;
            }
        }

        if let Some((command, args)) = exact_match {
            state.pending_strokes.clear();
            return KeyDispatchOutcome::Matched { command, args };
        }

        if has_longer_prefix {
            state.pending_strokes = candidate;
            let prefix = state
                .pending_strokes
                .iter()
                .map(KeyStroke::format_display)
                .collect::<Vec<_>>()
                .join(" ");
            return KeyDispatchOutcome::PendingChord { prefix };
        }

        // If we had a pending chord that didn't match with the new key, clear pending and return NoMatch.
        state.pending_strokes.clear();
        KeyDispatchOutcome::NoMatch
    }

    /// Looks up the highest-priority formatted shortcut for `command_id` (for menus & tooltips).
    pub fn shortcut_for_command(&self, command_id: &str) -> Option<String> {
        self.resolved_rules()
            .into_iter()
            .find(|r| r.command == command_id)
            .and_then(|r| r.parsed_chord().map(|c| c.format_display()))
    }

    /// Detects active keybinding conflicts where two different commands share the same chord & `when` clause.
    pub fn detect_conflicts(&self) -> Vec<KeybindingConflict> {
        let active = self.resolved_rules();
        let mut by_key: std::collections::HashMap<(String, Option<String>), Vec<String>> =
            std::collections::HashMap::new();
        for r in active {
            if let Some(chord) = r.parsed_chord() {
                let entry = by_key
                    .entry((chord.format_display(), r.when.clone()))
                    .or_default();
                if !entry.contains(&r.command) {
                    entry.push(r.command);
                }
            }
        }
        let mut conflicts: Vec<KeybindingConflict> = by_key
            .into_iter()
            .filter(|(_, cmds)| cmds.len() > 1)
            .map(|((chord, _), commands)| KeybindingConflict { chord, commands })
            .collect();
        conflicts.sort_by(|a, b| a.chord.cmp(&b.chord));
        conflicts
    }

    /// Replaces User-layer rules from a VS Code-format `keybindings.json` string.
    pub fn load_user_json(&self, json_str: &str) -> Result<usize, String> {
        let mut user_rules: Vec<KeybindingRule> =
            serde_json::from_str(json_str).map_err(|e| format!("Invalid keybindings JSON: {e}"))?;
        for r in &mut user_rules {
            r.layer = KeybindingLayer::User;
            r.source = "user".to_string();
        }
        let count = user_rules.len();
        if let Ok(mut state) = self.inner.write() {
            state.rules.retain(|r| r.layer != KeybindingLayer::User);
            state.rules.extend(user_rules);
        }
        Ok(count)
    }

    /// Serializes User-layer keybindings to pretty JSON.
    pub fn export_user_json(&self) -> Result<String, String> {
        let user_rules: Vec<KeybindingRule> = self
            .inner
            .read()
            .map_err(|_| "Lock poisoned".to_string())?
            .rules
            .iter()
            .filter(|r| r.layer == KeybindingLayer::User)
            .cloned()
            .collect();
        serde_json::to_string_pretty(&user_rules).map_err(|e| e.to_string())
    }

    /// Saves User-layer keybindings atomically to disk.
    pub fn save_user_file(&self, path: &Path) -> Result<(), String> {
        let json = self.export_user_json()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }
}

fn canonicalize_key(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "`" | "backquote" | "grave" => "backquote".to_string(),
        "\\" | "backslash" => "backslash".to_string(),
        "," | "comma" => "comma".to_string(),
        "." | "period" => "period".to_string(),
        "/" | "slash" => "slash".to_string(),
        "-" | "minus" => "minus".to_string(),
        "=" | "equal" => "equal".to_string(),
        "+" | "plus" => "plus".to_string(),
        "[" | "bracketleft" => "bracketleft".to_string(),
        "]" | "bracketright" => "bracketright".to_string(),
        ";" | "semicolon" => "semicolon".to_string(),
        "'" | "quote" => "quote".to_string(),
        " " | "space" => "space".to_string(),
        "esc" | "escape" => "escape".to_string(),
        "return" | "enter" => "enter".to_string(),
        "del" | "delete" => "delete".to_string(),
        "up" | "arrowup" => "up".to_string(),
        "down" | "arrowdown" => "down".to_string(),
        "left" | "arrowleft" => "left".to_string(),
        "right" | "arrowright" => "right".to_string(),
        "pageup" => "pageup".to_string(),
        "pagedown" => "pagedown".to_string(),
        "numpad0" => "numpad0".to_string(),
        other => other.to_string(),
    }
}

fn display_key(canonical: &str) -> String {
    match canonical {
        "backquote" => "`".to_string(),
        "backslash" => "\\".to_string(),
        "comma" => ",".to_string(),
        "period" => ".".to_string(),
        "slash" => "/".to_string(),
        "minus" => "-".to_string(),
        "equal" => "=".to_string(),
        "plus" => "+".to_string(),
        "bracketleft" => "[".to_string(),
        "bracketright" => "]".to_string(),
        "semicolon" => ";".to_string(),
        "quote" => "'".to_string(),
        "space" => "Space".to_string(),
        "escape" => "Esc".to_string(),
        "enter" => "Enter".to_string(),
        "tab" => "Tab".to_string(),
        "up" => "Up".to_string(),
        "down" => "Down".to_string(),
        "left" => "Left".to_string(),
        "right" => "Right".to_string(),
        "pageup" => "PageUp".to_string(),
        "pagedown" => "PageDown".to_string(),
        "numpad0" => "NumPad0".to_string(),
        s if s.len() == 1 => s.to_ascii_uppercase(),
        s if s.starts_with('f') && s[1..].chars().all(|c| c.is_ascii_digit()) => {
            s.to_ascii_uppercase()
        }
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        }
    }
}
