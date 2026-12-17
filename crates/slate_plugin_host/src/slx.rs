//! `.slx` Signed Extension Bundle Reader, Validator, Signer, and Safe Extractor.
//!
//! Format: standard ZIP archive containing:
//! - `manifest.json` (required [`PluginManifest`])
//! - `plugin.wasm` (optional when `runtime == RuntimeKind::Wasm`)
//! - `themes/*.json`, `grammars/*.json`, `icons/*.json`, `README.md`
//! - `SIGNATURE` (optional base64 Ed25519 signature over canonical sorted SHA-256 content manifest).

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path};

use base64::Engine as _;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use sha2::{Digest, Sha256};
use slate_plugin_api::{PluginManifest, RuntimeKind};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Error prefix marking a blocked native-code extension (surfaced as a warning toast).
pub const NATIVE_BLOCKED_PREFIX: &str = "NATIVE_CODE_BLOCKED: ";

const MAX_ENTRY_BYTES: usize = 32 * 1024 * 1024;
const MAX_ENTRIES: usize = 512;

/// Parsed, validated `.slx` extension bundle held safely in memory.
#[derive(Debug, Clone)]
pub struct SlxPackage {
    pub manifest: PluginManifest,
    pub files: BTreeMap<String, Vec<u8>>,
    pub sha256: String,
    pub signature_b64: Option<String>,
}

impl SlxPackage {
    /// Reads and validates a `.slx` ZIP archive from raw bytes with strict zip-slip protection.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let sha256 = sha256_hex(bytes);
        let cursor = Cursor::new(bytes);
        let mut archive =
            ZipArchive::new(cursor).map_err(|e| format!("Invalid .slx ZIP archive: {e}"))?;

        if archive.len() > MAX_ENTRIES {
            return Err(format!(
                ".slx archive exceeds max entry limit ({} > {MAX_ENTRIES})",
                archive.len()
            ));
        }

        let mut files = BTreeMap::new();
        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| format!("Failed reading .slx entry #{i}: {e}"))?;
            if entry.is_dir() {
                continue;
            }
            let raw_name = entry.name().to_string();
            validate_safe_rel_path(&raw_name)?;
            if entry.size() as usize > MAX_ENTRY_BYTES {
                return Err(format!("Entry '{raw_name}' exceeds {MAX_ENTRY_BYTES} bytes limit"));
            }
            let mut buf = Vec::with_capacity(entry.size().min(1024 * 1024) as usize);
            entry
                .read_to_end(&mut buf)
                .map_err(|e| format!("Failed reading '{raw_name}': {e}"))?;
            if buf.len() > MAX_ENTRY_BYTES {
                return Err(format!("Entry '{raw_name}' exceeded decompressed size limit"));
            }
            files.insert(raw_name, buf);
        }

        let manifest_bytes = files
            .get("manifest.json")
            .ok_or_else(|| ".slx bundle is missing required manifest.json".to_string())?;

        // Hard security rule: never load native/Rust code. Reject before parsing further.
        let declared_runtime = serde_json::from_slice::<serde_json::Value>(manifest_bytes)
            .ok()
            .and_then(|v| v.get("runtime").and_then(|r| r.as_str()).map(str::to_string));
        if let Some(w) = slate_plugin_api::native_injection_warning(
            declared_runtime.as_deref(),
            files.keys().map(String::as_str),
        ) {
            return Err(format!("{NATIVE_BLOCKED_PREFIX}{w}"));
        }
        let manifest: PluginManifest = serde_json::from_slice(manifest_bytes)
            .map_err(|e| format!("Invalid manifest.json: {e}"))?;

        if manifest.id.trim().is_empty() || !manifest.id.contains('.') {
            return Err("manifest.json id must be in 'publisher.name' format".to_string());
        }

        if manifest.runtime == RuntimeKind::Lua {
            let entry_path = manifest.entry.as_deref().unwrap_or("main.lua");
            let src = files
                .get(entry_path)
                .ok_or_else(|| format!("Lua extension missing entry script '{entry_path}'"))?;
            if std::str::from_utf8(src).is_err() {
                return Err(format!("Entry '{entry_path}' is not valid UTF-8 Lua source"));
            }
        }

        if manifest.runtime == RuntimeKind::Wasm {
            let entry_path = manifest
                .entry
                .as_deref()
                .unwrap_or("plugin.wasm");
            let wasm_bytes = files
                .get(entry_path)
                .ok_or_else(|| format!("WASM plugin missing entry module '{entry_path}'"))?;
            if wasm_bytes.len() < 4 || &wasm_bytes[..4] != b"\0asm" {
                return Err(format!("Entry '{entry_path}' is not a valid WebAssembly binary"));
            }
        }

        let signature_b64 = files
            .get("SIGNATURE")
            .and_then(|b| std::str::from_utf8(b).ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        Ok(Self {
            manifest,
            files,
            sha256,
            signature_b64,
        })
    }

    /// Computes canonical SHA-256 payload over every archive file EXCEPT `SIGNATURE`.
    pub fn canonical_signing_payload(&self) -> Vec<u8> {
        canonical_payload_from_map(&self.files)
    }

    /// Verifies the embedded `SIGNATURE` against a base64-encoded 32-byte Ed25519 public key.
    pub fn verify_signature(&self, public_key_b64: &str) -> Result<(), String> {
        let sig_b64 = self
            .signature_b64
            .as_deref()
            .ok_or_else(|| "Extension .slx bundle does not contain a SIGNATURE file".to_string())?;
        let payload = self.canonical_signing_payload();
        verify_ed25519_signature(&payload, sig_b64, public_key_b64)
    }

    /// Returns the raw WASM entry bytes if this is a WASM extension.
    pub fn wasm_bytes(&self) -> Option<&[u8]> {
        if self.manifest.runtime != RuntimeKind::Wasm {
            return None;
        }
        let path = self.manifest.entry.as_deref().unwrap_or("plugin.wasm");
        self.files.get(path).map(Vec::as_slice)
    }

    /// Returns UTF-8 README text if packaged.
    pub fn readme(&self) -> String {
        self.files
            .get("README.md")
            .and_then(|b| std::str::from_utf8(b).ok())
            .map(str::to_string)
            .unwrap_or_else(|| self.manifest.description.clone())
    }

    /// Safely extracts all entries into `dest_dir`.
    pub fn extract_to(&self, dest_dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
        for (rel, data) in &self.files {
            validate_safe_rel_path(rel)?;
            let out = dest_dir.join(rel);
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&out, data).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

/// Computes lowercase hex SHA-256 digest of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Computes deterministic signing payload over sorted `(path, sha256(bytes))` entries excluding `SIGNATURE`.
pub fn canonical_payload_from_map(files: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut out = String::new();
    for (name, bytes) in files {
        if name == "SIGNATURE" {
            continue;
        }
        out.push_str(name);
        out.push(':');
        out.push_str(&sha256_hex(bytes));
        out.push('\n');
    }
    out.into_bytes()
}

/// Signs `payload` with an Ed25519 [`SigningKey`] and returns standard base64 signature.
pub fn sign_ed25519(payload: &[u8], key: &SigningKey) -> String {
    let sig = key.sign(payload);
    base64::engine::general_purpose::STANDARD.encode(sig.to_bytes())
}

/// Verifies a base64 Ed25519 signature over `payload` against a base64 32-byte public key.
pub fn verify_ed25519_signature(
    payload: &[u8],
    sig_b64: &str,
    public_key_b64: &str,
) -> Result<(), String> {
    let pk_bytes = base64::engine::general_purpose::STANDARD
        .decode(public_key_b64.trim())
        .map_err(|e| format!("Invalid base64 public key: {e}"))?;
    let pk_arr: [u8; 32] = pk_bytes
        .try_into()
        .map_err(|_| "Ed25519 public key must be 32 bytes".to_string())?;
    let verifying_key = VerifyingKey::from_bytes(&pk_arr)
        .map_err(|e| format!("Invalid Ed25519 public key: {e}"))?;

    let sig_bytes = base64::engine::general_purpose::STANDARD
        .decode(sig_b64.trim())
        .map_err(|e| format!("Invalid base64 signature: {e}"))?;
    let sig_arr: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| "Ed25519 signature must be 64 bytes".to_string())?;
    let signature = Signature::from_bytes(&sig_arr);

    verifying_key
        .verify(payload, &signature)
        .map_err(|_| "Ed25519 signature verification failed (bundle tampered or untrusted key)".to_string())
}

/// Builds a valid `.slx` ZIP archive from a manifest, extra files, and optional Ed25519 signing key.
pub fn build_slx_bytes(
    manifest: &PluginManifest,
    mut extra_files: BTreeMap<String, Vec<u8>>,
    signing_key: Option<&SigningKey>,
) -> Result<Vec<u8>, String> {
    let manifest_bytes =
        serde_json::to_vec_pretty(manifest).map_err(|e| e.to_string())?;
    extra_files.insert("manifest.json".to_string(), manifest_bytes);

    if let Some(sk) = signing_key {
        let payload = canonical_payload_from_map(&extra_files);
        let sig_b64 = sign_ed25519(&payload, sk);
        extra_files.insert("SIGNATURE".to_string(), sig_b64.into_bytes());
    }

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut cursor);
        let options =
            SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (path, data) in &extra_files {
            validate_safe_rel_path(path)?;
            writer
                .start_file(path, options)
                .map_err(|e| e.to_string())?;
            writer.write_all(data).map_err(|e| e.to_string())?;
        }
        writer.finish().map_err(|e| e.to_string())?;
    }
    Ok(cursor.into_inner())
}

fn validate_safe_rel_path(raw: &str) -> Result<(), String> {
    if raw.is_empty() || raw.starts_with('/') || raw.starts_with('\\') || raw.contains('\0') {
        return Err(format!("Unsafe archive entry path rejected: '{raw}'"));
    }
    for comp in Path::new(raw).components() {
        match comp {
            Component::Normal(_) => {}
            _ => return Err(format!("Path traversal component rejected in '{raw}'")),
        }
    }
    Ok(())
}
