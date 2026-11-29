//! Unified Command Service (`CommandService`).
//!
//! Every action in Slate — menus, Command Palette (`Ctrl+Shift+P`), keybindings,
//! toolbar buttons, internal plugins, and dynamic WASM extensions — executes exclusively
//! through named command IDs (e.g. `"file.open"`, `"workbench.action.toggleSidebar"`).

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::context_keys::ContextKeyService;

/// Metadata describing a registered command shown in menus, keybindings, and Command Palette.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandDescriptor {
    pub id: String,
    pub title: String,
    pub category: Option<String>,
    pub icon: Option<String>,
    /// Optional `when` precondition expression evaluated before execution.
    pub when: Option<String>,
    /// Owning plugin ID (`"core"` for built-in workbench commands).
    pub source: String,
}

impl CommandDescriptor {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            category: None,
            icon: None,
            when: None,
            source: "core".to_string(),
        }
    }

    pub fn with_category(mut self, category: impl Into<String>) -> Self {
        self.category = Some(category.into());
        self
    }

    pub fn with_icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn with_when(mut self, when: impl Into<String>) -> Self {
        self.when = Some(when.into());
        self
    }

    pub fn with_source(mut self, source: impl Into<String>) -> Self {
        self.source = source.into();
        self
    }

    /// Formats `"Category: Title"` (or `"Title"` when uncategorized) for the Command Palette.
    pub fn display_label(&self) -> String {
        match &self.category {
            Some(cat) if !cat.is_empty() => format!("{cat}: {}", self.title),
            _ => self.title.clone(),
        }
    }
}

/// Result payload returned by a command handler.
pub type CommandResult = Result<Value, String>;

/// Boxed thread-safe command execution handler.
pub type CommandHandler = Arc<dyn Fn(Value) -> CommandResult + Send + Sync>;

struct RegisteredCommand {
    descriptor: CommandDescriptor,
    handler: CommandHandler,
}

/// Central registry & dispatcher for all workbench and plugin commands.
#[derive(Clone, Default)]
pub struct CommandService {
    commands: Arc<RwLock<HashMap<String, RegisteredCommand>>>,
    history: Arc<RwLock<Vec<String>>>,
}

impl std::fmt::Debug for CommandService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count = self.commands.read().map(|m| m.len()).unwrap_or(0);
        f.debug_struct("CommandService")
            .field("registered_count", &count)
            .finish()
    }
}

impl CommandService {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a command descriptor and its execution handler.
    pub fn register(&self, descriptor: CommandDescriptor, handler: CommandHandler) {
        if let Ok(mut map) = self.commands.write() {
            map.insert(
                descriptor.id.clone(),
                RegisteredCommand {
                    descriptor,
                    handler,
                },
            );
        }
    }

    /// Unregisters a command by ID (called during plugin unload / disposal).
    pub fn unregister(&self, id: &str) -> bool {
        self.commands
            .write()
            .map(|mut m| m.remove(id).is_some())
            .unwrap_or(false)
    }

    /// Removes every command registered by `source` (used on hot plugin disable/uninstall).
    pub fn unregister_by_source(&self, source: &str) -> usize {
        if let Ok(mut map) = self.commands.write() {
            let before = map.len();
            map.retain(|_, v| v.descriptor.source != source);
            before.saturating_sub(map.len())
        } else {
            0
        }
    }

    /// Checks whether a command ID is registered.
    pub fn has_command(&self, id: &str) -> bool {
        self.commands
            .read()
            .map(|m| m.contains_key(id))
            .unwrap_or(false)
    }

    /// Returns the descriptor for `id`, if registered.
    pub fn descriptor(&self, id: &str) -> Option<CommandDescriptor> {
        self.commands
            .read()
            .ok()?
            .get(id)
            .map(|c| c.descriptor.clone())
    }

    /// Executes `id` with optional JSON `args`, validating its `when` precondition if present.
    pub fn execute(
        &self,
        id: &str,
        args: Value,
        context_keys: &ContextKeyService,
    ) -> CommandResult {
        let (handler, when_clause) = {
            let map = self
                .commands
                .read()
                .map_err(|_| "CommandService lock poisoned".to_string())?;
            let entry = map
                .get(id)
                .ok_or_else(|| format!("Unknown command '{id}'"))?;
            (Arc::clone(&entry.handler), entry.descriptor.when.clone())
        };

        if let Some(when) = when_clause {
            if !context_keys.evaluate(&when) {
                return Err(format!(
                    "Command '{id}' precondition not satisfied: {when}"
                ));
            }
        }

        if let Ok(mut hist) = self.history.write() {
            hist.retain(|h| h != id);
            hist.insert(0, id.to_string());
            if hist.len() > 64 {
                hist.truncate(64);
            }
        }

        handler(args)
    }

    /// Lists all registered commands sorted alphabetically, optionally filtered by a fuzzy query.
    pub fn search(&self, query: &str) -> Vec<CommandDescriptor> {
        let q = query.trim().to_ascii_lowercase();
        let recent = self
            .history
            .read()
            .map(|h| h.clone())
            .unwrap_or_default();
        let mut results: Vec<(i32, CommandDescriptor)> = self
            .commands
            .read()
            .map(|map| {
                map.values()
                    .filter_map(|entry| {
                        let label = entry.descriptor.display_label();
                        let score = fuzzy_score(&q, &label, &entry.descriptor.id)?;
                        let recency_bonus = recent
                            .iter()
                            .position(|r| r == &entry.descriptor.id)
                            .map(|idx| (64 - idx as i32).max(0))
                            .unwrap_or(0);
                        Some((score + recency_bonus, entry.descriptor.clone()))
                    })
                    .collect()
            })
            .unwrap_or_default();

        results.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.display_label().cmp(&b.1.display_label()))
        });
        results.into_iter().map(|(_, d)| d).collect()
    }
}

/// Lightweight VS Code-style fuzzy matcher scoring exact prefix > substring > subsequence matches.
pub fn fuzzy_score(query_lower: &str, label: &str, id: &str) -> Option<i32> {
    if query_lower.is_empty() {
        return Some(100);
    }
    let label_l = label.to_ascii_lowercase();
    let id_l = id.to_ascii_lowercase();
    if label_l == query_lower || id_l == query_lower {
        return Some(1000);
    }
    if label_l.starts_with(query_lower) {
        return Some(600);
    }
    if let Some(pos) = label_l.find(query_lower) {
        return Some(400 - (pos as i32).min(200));
    }
    if let Some(pos) = id_l.find(query_lower) {
        return Some(300 - (pos as i32).min(150));
    }

    // Subsequence match across label characters
    let mut qi = query_lower.chars().peekable();
    let mut matched = 0i32;
    let mut streak = 0i32;
    for ch in label_l.chars() {
        if qi.peek() == Some(&ch) {
            qi.next();
            streak += 1;
            matched += 10 + streak * 5;
        } else {
            streak = 0;
        }
    }
    if qi.peek().is_none() {
        Some(matched)
    } else {
        None
    }
}
