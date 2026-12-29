//! Embeds the built-in Plain Report template (full package, offline fallback)
//! and the Münster adapter metadata + scaffold (gallery and scaffolding work
//! before the component is installed) from `templates/` into the binary.

use std::fs;
use std::path::{Path, PathBuf};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir).expect("read template dir").flatten().collect();
    entries.sort_by_key(|e| e.path());
    for e in entries {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if name == ".DS_Store" || name == ".upstream" {
            continue;
        }
        if p.is_dir() {
            walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = dunce::canonicalize(manifest_dir.join("../../templates")).expect("templates/ dir");
    // (embedded key prefix, source dir or file, key relative to)
    let mut entries: Vec<(String, PathBuf)> = Vec::new();

    let plain = root.join("plain-report");
    let mut files = Vec::new();
    walk(&plain, &mut files);
    for f in files {
        let rel = f.strip_prefix(&plain).unwrap().to_string_lossy().replace('\\', "/");
        entries.push((format!("plain-report/{rel}"), f));
    }

    let ms = root.join("uni-ms-thesis");
    entries.push(("uni-ms-thesis/template.toml".into(), ms.join("adapter/template.toml")));
    let mut files = Vec::new();
    walk(&ms.join("scaffold"), &mut files);
    for f in files {
        let rel = f.strip_prefix(&ms).unwrap().to_string_lossy().replace('\\', "/");
        entries.push((format!("uni-ms-thesis/{rel}"), f));
    }
    let previews = ms.join("adapter/previews");
    if previews.is_dir() {
        let mut files = Vec::new();
        walk(&previews, &mut files);
        for f in files {
            let rel = f.strip_prefix(&previews).unwrap().to_string_lossy().replace('\\', "/");
            entries.push((format!("uni-ms-thesis/previews/{rel}"), f));
        }
    }

    for id in ["latex-thesis", "acl-paper", "ieee-conference", "latex-blank", "typst-blank"] {
        let dir = root.join(id);
        let mut files = Vec::new();
        walk(&dir, &mut files);
        for f in files {
            let rel = f.strip_prefix(&dir).unwrap().to_string_lossy().replace('\\', "/");
            entries.push((format!("{id}/{rel}"), f));
        }
    }

    let mut code = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
    for (key, path) in &entries {
        code.push_str(&format!("    ({key:?}, include_bytes!({:?})),\n", path.to_string_lossy()));
    }
    code.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("embedded.rs");
    fs::write(out, code).unwrap();

    println!("cargo:rerun-if-changed={}", plain.display());
    println!("cargo:rerun-if-changed={}", ms.join("adapter").display());
    println!("cargo:rerun-if-changed={}", ms.join("adapter/previews").display());
    println!("cargo:rerun-if-changed={}", ms.join("scaffold").display());
    for id in ["latex-thesis", "acl-paper", "ieee-conference", "latex-blank", "typst-blank"] {
        println!("cargo:rerun-if-changed={}", root.join(id).display());
    }
    for (_, path) in &entries {
        println!("cargo:rerun-if-changed={}", path.display());
    }
}
