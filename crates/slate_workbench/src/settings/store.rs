//! Runtime storage, cascade resolution, search filtering, and JSON persistence.

use std::path::Path;

use serde_json::{Map, Value};

use super::{SettingSchema, SettingScope, SettingsService};

impl SettingsService {
    pub fn register_schema(&self, schema: SettingSchema) {
        if let Ok(mut state) = self.inner.write() {
            state.schemas.insert(schema.key.clone(), schema);
            self.bump_revision();
        }
    }

    pub fn unregister_schemas_by_source(&self, source: &str) -> usize {
        if let Ok(mut state) = self.inner.write() {
            let before = state.schemas.len();
            state.schemas.retain(|_, s| s.source != source);
            let removed = before.saturating_sub(state.schemas.len());
            if removed > 0 {
                self.bump_revision();
            }
            removed
        } else {
            0
        }
    }

    /// Returns `true` if `key` currently has an explicit override at `scope` differing from default.
    pub fn is_modified(&self, scope: &SettingScope, key: &str) -> bool {
        let Ok(state) = self.inner.read() else {
            return false;
        };
        let default = state.schemas.get(key).map(|s| &s.default_value);
        let val = match scope {
            SettingScope::User => state.user_overrides.get(key),
            SettingScope::Workspace => state.workspace_overrides.get(key),
            SettingScope::Language(lang) => state
                .language_overrides
                .get(&lang.to_ascii_lowercase())
                .and_then(|m| m.get(key)),
        };
        match (val, default) {
            (Some(v), Some(d)) => v != d,
            (Some(_), None) => true,
            _ => false,
        }
    }

    /// Returns `true` if `key` has ANY user or workspace override differing from default.
    pub fn is_modified_anywhere(&self, key: &str) -> bool {
        self.is_modified(&SettingScope::User, key)
            || self.is_modified(&SettingScope::Workspace, key)
    }

    /// Returns the number of modified settings in `scope`.
    pub fn modified_count(&self, scope: &SettingScope) -> usize {
        let Ok(state) = self.inner.read() else {
            return 0;
        };
        state
            .schemas
            .keys()
            .filter(|k| self.is_modified(scope, k))
            .count()
    }

    /// Resolves `key` through the 4-tier cascade: Default → User → Workspace → `[Language]`.
    pub fn get(&self, key: &str, language_id: Option<&str>) -> Option<Value> {
        let state = self.inner.read().ok()?;
        if let Some(lang) = language_id {
            if let Some(lang_map) = state.language_overrides.get(&lang.to_ascii_lowercase()) {
                if let Some(v) = lang_map.get(key) {
                    return Some(v.clone());
                }
            }
        }
        if let Some(v) = state.workspace_overrides.get(key) {
            return Some(v.clone());
        }
        if let Some(v) = state.user_overrides.get(key) {
            return Some(v.clone());
        }
        state.schemas.get(key).map(|s| s.default_value.clone())
    }

    pub fn get_bool(&self, key: &str, language_id: Option<&str>, fallback: bool) -> bool {
        self.get(key, language_id)
            .and_then(|v| v.as_bool())
            .unwrap_or(fallback)
    }

    pub fn get_i64(&self, key: &str, language_id: Option<&str>, fallback: i64) -> i64 {
        self.get(key, language_id)
            .and_then(|v| v.as_i64())
            .unwrap_or(fallback)
    }

    pub fn get_f64(&self, key: &str, language_id: Option<&str>, fallback: f64) -> f64 {
        self.get(key, language_id)
            .and_then(|v| v.as_f64())
            .unwrap_or(fallback)
    }

    pub fn get_string(&self, key: &str, language_id: Option<&str>, fallback: &str) -> String {
        self.get(key, language_id)
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| fallback.to_string())
    }

    /// Sets an override value at the specified scope (`User`, `Workspace`, or `Language`).
    pub fn set(&self, scope: SettingScope, key: impl Into<String>, value: Value) {
        if let Ok(mut state) = self.inner.write() {
            let k = key.into();
            match scope {
                SettingScope::User => {
                    state.user_overrides.insert(k, value);
                }
                SettingScope::Workspace => {
                    state.workspace_overrides.insert(k, value);
                }
                SettingScope::Language(lang) => {
                    state
                        .language_overrides
                        .entry(lang.to_ascii_lowercase())
                        .or_default()
                        .insert(k, value);
                }
            }
            self.bump_revision();
        }
    }

    /// Removes an override at `scope`, falling back to lower-precedence tiers.
    pub fn reset(&self, scope: SettingScope, key: &str) {
        if let Ok(mut state) = self.inner.write() {
            match scope {
                SettingScope::User => {
                    state.user_overrides.remove(key);
                }
                SettingScope::Workspace => {
                    state.workspace_overrides.remove(key);
                }
                SettingScope::Language(lang) => {
                    if let Some(m) = state.language_overrides.get_mut(&lang.to_ascii_lowercase()) {
                        m.remove(key);
                    }
                }
            }
            self.bump_revision();
        }
    }

    /// Alias for `reset` clearing both User and Workspace overrides for a key if desired.
    pub fn reset_setting(&self, scope: SettingScope, key: &str) {
        self.reset(scope, key);
    }

    /// Lists all registered schemas filtered by query syntax:
    /// supports `@modified`, `@ext:<source>`, `@feature:<name>`, `@lang:<id>`, `@id:<key>`,
    /// plus free-text matching on key, title, category, and description.
    pub fn search_schemas(&self, query: &str) -> Vec<SettingSchema> {
        let Ok(state) = self.inner.read() else {
            return Vec::new();
        };

        let mut only_modified = false;
        let mut ext_filter: Option<String> = None;
        let mut feature_filter: Option<String> = None;
        let mut id_filter: Option<String> = None;
        let mut lang_filter = false;
        let mut text_terms: Vec<String> = Vec::new();

        for raw_tok in query.split_whitespace() {
            let low = raw_tok.to_ascii_lowercase();
            if low == "@modified" {
                only_modified = true;
            } else if let Some(rest) = low.strip_prefix("@ext:") {
                ext_filter = Some(rest.to_string());
            } else if let Some(rest) = low.strip_prefix("@feature:") {
                feature_filter = Some(rest.to_string());
            } else if let Some(rest) = low.strip_prefix("@id:") {
                id_filter = Some(rest.to_string());
            } else if low.starts_with("@lang:") {
                lang_filter = true;
            } else if !low.starts_with('@') {
                text_terms.push(low);
            }
        }

        state
            .schemas
            .values()
            .filter(|s| {
                if only_modified {
                    let mod_u = state
                        .user_overrides
                        .get(&s.key)
                        .map(|v| v != &s.default_value)
                        .unwrap_or(false);
                    let mod_w = state
                        .workspace_overrides
                        .get(&s.key)
                        .map(|v| v != &s.default_value)
                        .unwrap_or(false);
                    if !mod_u && !mod_w {
                        return false;
                    }
                }
                if let Some(ref ext) = ext_filter {
                    if !ext.is_empty() && !s.source.to_ascii_lowercase().contains(ext) {
                        return false;
                    }
                }
                if let Some(ref feat) = feature_filter {
                    if !feat.is_empty()
                        && !s.category.to_ascii_lowercase().contains(feat)
                        && !s.key.to_ascii_lowercase().starts_with(feat)
                    {
                        return false;
                    }
                }
                if let Some(ref id) = id_filter {
                    if !id.is_empty() && !s.key.to_ascii_lowercase().contains(id) {
                        return false;
                    }
                }
                if lang_filter
                    && !s.key.starts_with("editor.")
                    && !s.key.starts_with("files.")
                {
                    return false;
                }
                for term in &text_terms {
                    let matches = s.key.to_ascii_lowercase().contains(term)
                        || s.title.to_ascii_lowercase().contains(term)
                        || s.category.to_ascii_lowercase().contains(term)
                        || s.description.to_ascii_lowercase().contains(term);
                    if !matches {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect()
    }

    /// Parses standard `settings.json` (including `"[rust]": { ... }` language blocks)
    /// into either `User` or `Workspace` scope.
    pub fn load_json(&self, is_workspace: bool, json_str: &str) -> Result<usize, String> {
        let parsed: Value =
            serde_json::from_str(json_str).map_err(|e| format!("Invalid settings JSON: {e}"))?;
        let obj = parsed
            .as_object()
            .ok_or_else(|| "Settings JSON root must be an object".to_string())?;

        let mut count = 0usize;
        if let Ok(mut state) = self.inner.write() {
            let state_ref = &mut *state;
            let target = if is_workspace {
                &mut state_ref.workspace_overrides
            } else {
                &mut state_ref.user_overrides
            };
            target.clear();

            for (k, v) in obj {
                if k.starts_with('[') && k.ends_with(']') && k.len() > 2 {
                    if let Some(lang_obj) = v.as_object() {
                        let lang_id = k[1..k.len() - 1].to_ascii_lowercase();
                        let lang_map = state_ref
                            .language_overrides
                            .entry(lang_id)
                            .or_default();
                        for (lk, lv) in lang_obj {
                            lang_map.insert(lk.clone(), lv.clone());
                            count += 1;
                        }
                    }
                } else {
                    target.insert(k.clone(), v.clone());
                    count += 1;
                }
            }
            self.bump_revision();
        }
        Ok(count)
    }

    /// Exports User or Workspace overrides (plus `[lang]` blocks when exporting User) as pretty JSON.
    pub fn export_json(&self, is_workspace: bool) -> Result<String, String> {
        let state = self
            .inner
            .read()
            .map_err(|_| "Settings lock poisoned".to_string())?;
        let mut root = Map::new();
        let src = if is_workspace {
            &state.workspace_overrides
        } else {
            &state.user_overrides
        };
        for (k, v) in src {
            root.insert(k.clone(), v.clone());
        }
        if !is_workspace {
            for (lang, overrides) in &state.language_overrides {
                if !overrides.is_empty() {
                    let mut lm = Map::new();
                    for (k, v) in overrides {
                        lm.insert(k.clone(), v.clone());
                    }
                    root.insert(format!("[{lang}]"), Value::Object(lm));
                }
            }
        }
        serde_json::to_string_pretty(&Value::Object(root)).map_err(|e| e.to_string())
    }

    /// Atomically persists settings JSON to disk (`tmp` + rename).
    pub fn save_file(&self, is_workspace: bool, path: &Path) -> Result<(), String> {
        let json = self.export_json(is_workspace)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    /// Loads settings JSON from disk if the file exists.
    pub fn load_file(&self, is_workspace: bool, path: &Path) -> Result<usize, String> {
        if !path.exists() {
            return Ok(0);
        }
        let content = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        self.load_json(is_workspace, &content)
    }
}
