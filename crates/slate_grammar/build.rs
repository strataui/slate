//! Embeds every built-in language pack (`extensions/languages/**`) into the binary so syntax
//! detection works from any working directory with zero on-disk dependencies.
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, String, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, base, out);
        } else if let Ok(rel) = p.strip_prefix(base) {
            let mut comps = rel.components();
            let pack = comps.next().map(|c| c.as_os_str().to_string_lossy().into_owned());
            let rest: PathBuf = comps.collect();
            if let Some(pack) = pack {
                out.push((pack, rest.to_string_lossy().replace('\\', "/"), p.clone()));
            }
        }
    }
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let base = manifest.join("..").join("..").join("extensions").join("languages");
    println!("cargo:rerun-if-changed={}", base.display());
    let mut files = Vec::new();
    walk(&base, &base, &mut files);
    let mut src = String::from("pub static EMBEDDED_FILES: &[(&str, &str, &[u8])] = &[\n");
    for (pack, rel, abs) in files {
        let abs = std::fs::canonicalize(&abs).unwrap_or(abs);
        let _ = writeln!(src, "    ({pack:?}, {rel:?}, include_bytes!({:?})),", abs.to_string_lossy());
    }
    src.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("embedded_languages.rs");
    std::fs::write(out, src).unwrap();
}
