//! `slate-marketplace-packer`
//!
//! ```text
//! slate-marketplace-packer keygen <key-file>
//! slate-marketplace-packer build [--source marketplace] [--out marketplace-dist] [--key-file <file>]
//! ```
//! The signing seed is read from `--key-file` or `$SLATE_MARKETPLACE_SIGNING_KEY` (base64, 32 bytes).
//! Output is a fully static directory (`index.json`, `public-key.json`, `extensions/*.slx`,
//! `index.html`, `_headers`) deployable to any free static host.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use ed25519_dalek::SigningKey;
use serde_json::{json, Value};
use slate_plugin_api::PluginManifest;
use slate_plugin_host::{build_slx_bytes, sha256_hex, SlxPackage};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("keygen") => keygen(args.get(1).ok_or("usage: keygen <key-file>")?),
        Some("build") => build(&args[1..]),
        _ => Err("usage: slate-marketplace-packer <keygen|build> ...".into()),
    }
}

fn keygen(path: &str) -> Result<(), String> {
    use std::io::Read;
    let mut seed = [0u8; 32];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut seed))
        .map_err(|e| format!("cannot read OS randomness: {e}"))?;
    let key = SigningKey::from_bytes(&seed);
    if let Some(parent) = Path::new(path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path, B64.encode(seed)).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    println!("{}", B64.encode(key.verifying_key().to_bytes()));
    Ok(())
}

fn load_key(key_file: Option<&str>) -> Result<SigningKey, String> {
    let raw = match key_file {
        Some(p) => std::fs::read_to_string(p).map_err(|e| format!("reading key file: {e}"))?,
        None => std::env::var("SLATE_MARKETPLACE_SIGNING_KEY")
            .map_err(|_| "no --key-file and $SLATE_MARKETPLACE_SIGNING_KEY is not set".to_string())?,
    };
    let seed: [u8; 32] = B64
        .decode(raw.trim())
        .map_err(|e| format!("invalid base64 signing key: {e}"))?
        .try_into()
        .map_err(|_| "signing key must be 32 bytes".to_string())?;
    Ok(SigningKey::from_bytes(&seed))
}

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn collect_files(dir: &Path, base: &Path, out: &mut BTreeMap<String, Vec<u8>>) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect_files(&p, base, out)?;
        } else {
            let rel = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
            if rel == "manifest.json" {
                continue; // regenerated from the parsed manifest
            }
            out.insert(rel, std::fs::read(&p).map_err(|e| e.to_string())?);
        }
    }
    Ok(())
}

fn build(args: &[String]) -> Result<(), String> {
    let source = PathBuf::from(arg_value(args, "--source").unwrap_or_else(|| "marketplace".into()));
    let out = PathBuf::from(arg_value(args, "--out").unwrap_or_else(|| "marketplace-dist".into()));
    let key = load_key(arg_value(args, "--key-file").as_deref())?;
    let public_key_b64 = B64.encode(key.verifying_key().to_bytes());

    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(out.join("extensions")).map_err(|e| e.to_string())?;

    let mut ext_dirs = Vec::new();
    for cat in std::fs::read_dir(&source).map_err(|e| format!("{}: {e}", source.display()))?.flatten() {
        if cat.path().is_dir() {
            for ext in std::fs::read_dir(cat.path()).map_err(|e| e.to_string())?.flatten() {
                if ext.path().join("manifest.json").is_file() {
                    ext_dirs.push(ext.path());
                }
            }
        }
    }
    ext_dirs.sort();

    let mut entries = Vec::new();
    for dir in ext_dirs {
        let raw = std::fs::read_to_string(dir.join("manifest.json")).map_err(|e| e.to_string())?;
        let manifest: PluginManifest = serde_json::from_str(&raw)
            .map_err(|e| format!("{}: invalid manifest: {e}", dir.display()))?;
        let mut files = BTreeMap::new();
        collect_files(&dir, &dir, &mut files)?;
        let readme = files
            .get("README.md")
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default();
        let slx = build_slx_bytes(&manifest, files, Some(&key))?;
        let pkg = SlxPackage::from_bytes(&slx)?;
        pkg.verify_signature(&public_key_b64)?;
        let sha = sha256_hex(&slx);
        if !pkg.sha256.eq_ignore_ascii_case(&sha) {
            return Err(format!("{}: sha256 mismatch between packer and host", manifest.id));
        }
        let file_name = format!("{}-{}.slx", manifest.id, manifest.version);
        std::fs::write(out.join("extensions").join(&file_name), &slx).map_err(|e| e.to_string())?;
        println!("packed {file_name} ({} bytes)", slx.len());
        entries.push(json!({
            "id": manifest.id,
            "name": manifest.name,
            "publisher": manifest.publisher,
            "description": manifest.description,
            "runtime": format!("{:?}", manifest.runtime).to_ascii_lowercase(),
            "categories": manifest.categories,
            "capabilities": manifest.capabilities.iter().map(|c| format!("{c:?}")).collect::<Vec<_>>(),
            "downloads": 0,
            "latest_version": manifest.version,
            "readme": readme,
            "sha256": pkg.sha256,
            "download_url": format!("extensions/{file_name}"),
        }));
    }

    let index = json!({
        "schema_version": 1,
        "public_key_b64": public_key_b64,
        "extensions": entries,
    });
    write_json(&out.join("index.json"), &index)?;
    write_json(&out.join("public-key.json"), &json!({"algorithm": "Ed25519", "public_key_b64": public_key_b64}))?;
    std::fs::write(
        out.join("_headers"),
        "/*\n  Access-Control-Allow-Origin: *\n  X-Content-Type-Options: nosniff\n/index.json\n  Cache-Control: public, max-age=300\n/extensions/*\n  Cache-Control: public, max-age=31536000, immutable\n",
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(out.join("index.html"), render_html(&entries)).map_err(|e| e.to_string())?;
    println!("wrote {} extensions to {}", entries.len(), out.display());
    Ok(())
}

fn write_json(path: &Path, v: &Value) -> Result<(), String> {
    std::fs::write(path, serde_json::to_string_pretty(v).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn render_html(entries: &[Value]) -> String {
    let mut rows = String::new();
    for e in entries {
        let s = |k: &str| e[k].as_str().unwrap_or("");
        let cats = e["categories"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        rows.push_str(&format!(
            "<li data-q=\"{q}\"><div><strong>{name}</strong> <code>{id}</code><p>{desc}</p><small>{cats} &middot; v{ver}</small></div><a href=\"{url}\">Download .slx</a></li>\n",
            q = esc(&format!("{} {} {}", s("name"), s("id"), s("description")).to_ascii_lowercase()),
            name = esc(s("name")), id = esc(s("id")), desc = esc(s("description")),
            cats = esc(&cats), ver = esc(s("latest_version")), url = esc(s("download_url")),
        ));
    }
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Slate Marketplace</title>\
<style>body{{background:#0b0d12;color:#e6e8ee;font:15px/1.5 system-ui,sans-serif;margin:0}}main{{max-width:860px;margin:0 auto;padding:48px 20px}}h1{{margin:0 0 4px;font-size:28px}}p.sub{{color:#8b93a7;margin:0 0 24px}}input{{width:100%;box-sizing:border-box;padding:10px 12px;background:#12151c;border:1px solid #232838;border-radius:8px;color:inherit;font:inherit;margin-bottom:16px}}ul{{list-style:none;padding:0;margin:0}}li{{display:flex;justify-content:space-between;align-items:center;gap:16px;padding:14px 16px;border:1px solid #232838;border-radius:10px;margin-bottom:10px;background:#0f1218}}li p{{margin:2px 0;color:#aab1c3}}small{{color:#6f7890}}code{{color:#7aa2f7;font-size:12px}}a{{color:#7aa2f7;text-decoration:none;white-space:nowrap}}</style></head><body><main>\
<h1>Slate Marketplace</h1><p class=\"sub\">Language servers, themes and tools for Slate. Install them from inside Slate; every package is Ed25519-signed.</p>\
<input id=\"q\" placeholder=\"Search extensions\" autocomplete=\"off\"><ul id=\"list\">\n{rows}</ul>\
<script>const q=document.getElementById('q');q.addEventListener('input',()=>{{const v=q.value.toLowerCase();document.querySelectorAll('#list li').forEach(li=>li.style.display=li.dataset.q.includes(v)?'':'none')}})</script>\
</main></body></html>"
    )
}
