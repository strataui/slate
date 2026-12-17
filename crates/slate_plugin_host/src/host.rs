//! Dynamic `PluginHost`: Installs, Verifies, Hot-Activates, Disables, and Uninstalls `.slx` Extensions.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};
use strata_editor::{LanguageConfig, LanguageId, SyntaxProvider};
use slate_plugin_api::{
    DisposableBag, PluginLifecycle, PluginManifest, RuntimeKind, StudioPlugin,
};
use slate_workbench::{WorkbenchState, WorkbenchTheme};

use crate::declarative::DeclarativeSyntaxProvider;
use crate::lua_runtime::LuaPluginInstance;
use crate::slx::{SlxPackage, NATIVE_BLOCKED_PREFIX};
use crate::wasm_runtime::{WasmPluginInstance, WasmSyntaxProvider, DEFAULT_FUEL_PER_CALL};

const PACKAGE_FILE: &str = "package.slx";

/// Record of an installed `.slx` extension managed by [`PluginHost`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledExtensionRecord {
    pub manifest: PluginManifest,
    pub sha256: String,
    pub install_dir: PathBuf,
    pub readme: String,
    pub lifecycle: PluginLifecycle,
}

/// Callback fired after an extension is installed (`true`) or uninstalled (`false`).
pub type LifecycleHook = Arc<dyn Fn(&InstalledExtensionRecord, bool) + Send + Sync>;

/// Manages the lifecycle of dynamic `.slx` extensions (declarative themes, declarative languages,
/// and fuel-limited sandboxed WebAssembly plugins) with zero-leak [`DisposableBag`] cleanup.
#[derive(Clone)]
pub struct PluginHost {
    extensions_dir: PathBuf,
    records: Arc<RwLock<BTreeMap<String, InstalledExtensionRecord>>>,
    disposables: Arc<RwLock<BTreeMap<String, DisposableBag>>>,
    wasm_instances: Arc<RwLock<BTreeMap<String, Arc<WasmPluginInstance>>>>,
    lifecycle_hooks: Arc<RwLock<Vec<LifecycleHook>>>,
}

impl PluginHost {
    pub fn new(extensions_dir: impl AsRef<Path>) -> Self {
        Self {
            extensions_dir: extensions_dir.as_ref().to_path_buf(),
            records: Arc::new(RwLock::new(BTreeMap::new())),
            disposables: Arc::new(RwLock::new(BTreeMap::new())),
            wasm_instances: Arc::new(RwLock::new(BTreeMap::new())),
            lifecycle_hooks: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Registers a callback fired after every install (`true`) and uninstall (`false`).
    /// Used to bind extension contributions (e.g. language servers) to their runtimes.
    pub fn on_lifecycle(&self, hook: LifecycleHook) {
        if let Ok(mut hooks) = self.lifecycle_hooks.write() {
            hooks.push(hook);
        }
    }

    fn fire_lifecycle(&self, rec: &InstalledExtensionRecord, installed: bool) {
        let hooks: Vec<LifecycleHook> = self
            .lifecycle_hooks
            .read()
            .map(|h| h.clone())
            .unwrap_or_default();
        for h in hooks {
            h(rec, installed);
        }
    }

    /// Re-activates every extension previously installed into `extensions_dir`
    /// (each install keeps its verified `.slx` as `package.slx`). Returns how many were restored.
    pub fn load_installed_from_disk(&self, wb: &mut WorkbenchState) -> usize {
        let Ok(rd) = std::fs::read_dir(&self.extensions_dir) else {
            return 0;
        };
        let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        dirs.sort();
        let mut restored = 0;
        for dir in dirs {
            let Ok(bytes) = std::fs::read(dir.join(PACKAGE_FILE)) else {
                continue;
            };
            if self.install_slx_bytes(&bytes, None, None, wb).is_ok() {
                restored += 1;
            }
        }
        restored
    }

    pub fn extensions_dir(&self) -> &Path {
        &self.extensions_dir
    }

    /// Verifies, extracts, and hot-activates a `.slx` extension bundle directly into `wb`
    /// with ZERO restart!
    pub fn install_slx_bytes(
        &self,
        slx_bytes: &[u8],
        expected_sha256: Option<&str>,
        public_key_b64: Option<&str>,
        wb: &mut WorkbenchState,
    ) -> Result<InstalledExtensionRecord, String> {
        let pkg = match SlxPackage::from_bytes(slx_bytes) {
            Ok(p) => p,
            Err(e) => {
                if let Some(msg) = e.strip_prefix(NATIVE_BLOCKED_PREFIX) {
                    wb.notify(
                        slate_plugin_api::NotificationLevel::Warning,
                        "Extension blocked: native code is not allowed",
                        Some(msg.to_string()),
                        "Plugin Host",
                    );
                    return Err(msg.to_string());
                }
                return Err(e);
            }
        };

        if let Some(exp) = expected_sha256 {
            if !pkg.sha256.eq_ignore_ascii_case(exp.trim()) {
                return Err(format!(
                    "SHA-256 mismatch for '{}': expected {exp}, got {}",
                    pkg.manifest.id, pkg.sha256
                ));
            }
        }

        if let Some(pk) = public_key_b64 {
            pkg.verify_signature(pk)?;
        }

        let ext_id = pkg.manifest.id.clone();
        // Cleanly unload any previously installed version of this extension.
        if self.is_installed(&ext_id) {
            self.uninstall(&ext_id, wb);
        }

        let safe_dir_name = format!(
            "{}-{}",
            ext_id.replace(['/', '\\', ':'], "_"),
            pkg.manifest.version.replace(['/', '\\', ':'], "_")
        );
        let install_dir = self.extensions_dir.join(safe_dir_name);
        pkg.extract_to(&install_dir)?;
        let _ = std::fs::write(install_dir.join(PACKAGE_FILE), slx_bytes);

        let mut bag = DisposableBag::new(&ext_id);

        // 1. Register declarative Color Themes contributed by `.slx`.
        for th_contrib in &pkg.manifest.contributes.themes {
            let Some(raw) = pkg.files.get(&th_contrib.path) else {
                continue;
            };
            let json_str = std::str::from_utf8(raw)
                .map_err(|e| format!("Theme '{}' not UTF-8: {e}", th_contrib.path))?;
            let mut theme = WorkbenchTheme::from_theme_json(json_str)?;
            theme.id = th_contrib.id.clone();
            theme.name = th_contrib.label.clone();
            wb.themes.register_theme(theme);
            bag.theme_ids.push(th_contrib.id.clone());
        }

        // 1b. Activate contributed file icon themes.
        for ic in &pkg.manifest.contributes.icon_themes {
            let Some(raw) = pkg.files.get(&ic.path) else { continue };
            let json_str = std::str::from_utf8(raw)
                .map_err(|e| format!("Icon theme '{}' not UTF-8: {e}", ic.path))?;
            wb.icon_theme = slate_icons::FileIconTheme::from_json(json_str)
                .map_err(|e| format!("Invalid icon theme '{}': {e}", ic.path))?;
        }

        // 2. Instantiate WASM plugin if runtime == Wasm.
        let wasm_instance: Option<Arc<WasmPluginInstance>> =
            if pkg.manifest.runtime == RuntimeKind::Wasm {
                let wasm_bytes = pkg
                    .wasm_bytes()
                    .ok_or_else(|| "Missing WASM binary in .slx".to_string())?;
                let inst = Arc::new(WasmPluginInstance::instantiate(
                    pkg.manifest.clone(),
                    wasm_bytes,
                    Arc::clone(&wb.workspace_fs),
                    wb.settings.clone(),
                    DEFAULT_FUEL_PER_CALL,
                )?);
                if let Ok(mut map) = self.wasm_instances.write() {
                    map.insert(ext_id.clone(), Arc::clone(&inst));
                }
                let plugin_obj: Arc<dyn StudioPlugin> = inst.clone();
                wb.register_plugin(plugin_obj);
                Some(inst)
            } else if pkg.manifest.runtime == RuntimeKind::Lua {
                let entry = pkg.manifest.entry.as_deref().unwrap_or("main.lua");
                let src = pkg
                    .files
                    .get(entry)
                    .and_then(|b| std::str::from_utf8(b).ok())
                    .ok_or_else(|| format!("Lua extension missing entry script '{entry}'"))?;
                let inst = Arc::new(LuaPluginInstance::new(
                    pkg.manifest.clone(),
                    src,
                    Arc::clone(&wb.workspace_fs),
                )?);
                let plugin_obj: Arc<dyn StudioPlugin> = inst;
                wb.register_plugin(plugin_obj);
                None
            } else {
                // Declarative-only pack still registers a lightweight manifest plugin so commands/settings show cleanly.
                let decl = Arc::new(DeclarativePackPlugin {
                    manifest: pkg.manifest.clone(),
                });
                wb.register_plugin(decl);
                None
            };

        // 3. Register contributed Languages (declarative JSON grammar OR WASM tokenizer!).
        for lang in &pkg.manifest.contributes.languages {
            let lid = LanguageId::new(&lang.id);
            let cfg = LanguageConfig {
                id: lid.clone(),
                display_name: lang.display_name.clone(),
                extensions: lang.extensions.clone(),
                filenames: lang.filenames.clone(),
                line_comment: lang.line_comment.clone(),
                block_comment: None,
                brackets: vec![('(', ')'), ('[', ']'), ('{', '}')],
                auto_closing_pairs: vec![
                    ('(', ')'),
                    ('[', ']'),
                    ('{', '}'),
                    ('"', '"'),
                    ('\'', '\''),
                ],
                indent_size: 4,
            };

            if let Some(grammar_path) = &lang.grammar_path {
                if let Some(raw) = pkg.files.get(grammar_path) {
                    if let Ok(s) = std::str::from_utf8(raw) {
                        if let Ok(provider) = DeclarativeSyntaxProvider::from_json(s) {
                            let p_clone = provider.clone();
                            wb.languages.register_language(
                                cfg,
                                Arc::new(move || Box::new(p_clone.clone()) as Box<dyn SyntaxProvider>),
                            );
                            bag.language_ids.push(lang.id.clone());
                            continue;
                        }
                    }
                }
            }

            if let Some(ref wasm_inst) = wasm_instance {
                let lid_clone = lid.clone();
                let w_clone = Arc::clone(wasm_inst);
                wb.languages.register_language(
                    cfg,
                    Arc::new(move || {
                        Box::new(WasmSyntaxProvider::new(lid_clone.clone(), Arc::clone(&w_clone)))
                            as Box<dyn SyntaxProvider>
                    }),
                );
                bag.language_ids.push(lang.id.clone());
            }
        }

        let record = InstalledExtensionRecord {
            manifest: pkg.manifest.clone(),
            sha256: pkg.sha256.clone(),
            install_dir,
            readme: pkg.readme(),
            lifecycle: PluginLifecycle::Active,
        };

        if let Ok(mut recs) = self.records.write() {
            recs.insert(ext_id.clone(), record.clone());
        }
        if let Ok(mut bags) = self.disposables.write() {
            bags.insert(ext_id.clone(), bag);
        }

        self.fire_lifecycle(&record, true);
        wb.log_output(
            "Plugin Host",
            &format!(
                "Hot-installed {} v{} (sha256: {}...)",
                record.manifest.id,
                record.manifest.version,
                &record.sha256[..12]
            ),
        );
        Ok(record)
    }

    /// Cleanly uninstalls an extension, removing its commands, views, themes, languages, and files.
    pub fn uninstall(&self, ext_id: &str, wb: &mut WorkbenchState) -> bool {
        wb.unregister_plugin(ext_id);

        if let Ok(mut bags) = self.disposables.write() {
            if let Some(bag) = bags.remove(ext_id) {
                for th_id in &bag.theme_ids {
                    wb.themes.unregister_theme(th_id);
                }
                for lang_id in &bag.language_ids {
                    wb.languages.unregister_language(&LanguageId::new(lang_id));
                }
            }
        }

        if let Ok(mut wasm_map) = self.wasm_instances.write() {
            wasm_map.remove(ext_id);
        }

        let mut removed_rec: Option<InstalledExtensionRecord> = None;
        let removed = if let Ok(mut recs) = self.records.write() {
            if let Some(rec) = recs.remove(ext_id) {
                let _ = std::fs::remove_dir_all(&rec.install_dir);
                removed_rec = Some(rec);
                true
            } else {
                false
            }
        } else {
            false
        };

        if let Some(rec) = removed_rec {
            if !rec.manifest.contributes.icon_themes.is_empty() {
                wb.icon_theme = slate_icons::FileIconTheme::strata_seti();
            }
            self.fire_lifecycle(&rec, false);
        }
        if removed {
            wb.log_output("Plugin Host", &format!("Uninstalled extension {ext_id}"));
        }
        removed
    }

    pub fn is_installed(&self, ext_id: &str) -> bool {
        self.records
            .read()
            .map(|m| m.contains_key(ext_id))
            .unwrap_or(false)
    }

    pub fn list_installed(&self) -> Vec<InstalledExtensionRecord> {
        self.records
            .read()
            .map(|m| m.values().cloned().collect())
            .unwrap_or_default()
    }

    pub fn wasm_instance(&self, ext_id: &str) -> Option<Arc<WasmPluginInstance>> {
        self.wasm_instances.read().ok()?.get(ext_id).cloned()
    }
}

struct DeclarativePackPlugin {
    manifest: PluginManifest,
}

impl StudioPlugin for DeclarativePackPlugin {
    fn manifest(&self) -> PluginManifest {
        self.manifest.clone()
    }
}
