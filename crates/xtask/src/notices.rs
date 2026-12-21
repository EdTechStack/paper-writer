//! `cargo xtask notices`: the third-party license audit (Issue 7 §3.1).
//!
//! Sources:
//! - Rust: `cargo about generate --format json` (config in `about.toml`).
//! - UI: `pnpm -C ui licenses list --prod --json` plus each package's LICENSE file.
//! - Fonts/templates: the files in `ui/public/fonts` and `templates/*`.
//! - Engines/bundled tools: the hand list below (TeX Live, PDFium, libgit2, …).
//!
//! Writes `THIRD_PARTY_NOTICES.md` (human-readable, full license appendix) and
//! `crates/app/resources/acknowledgements.json` (read by `app_acknowledgements`).
//! The JSON keeps per-crate copyright lines instead of repeating the full MIT
//! text 600 times; the full texts live in the Markdown appendix and the links.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

const JSON_OUT: &str = "crates/app/resources/acknowledgements.json";
const MD_OUT: &str = "THIRD_PARTY_NOTICES.md";

pub fn run(root: &Path) -> Result<()> {
    let mut notices: Vec<Notice> = Vec::new();
    let mut licenses: BTreeMap<String, String> = BTreeMap::new();

    let rust = rust_notices(root, &mut licenses)?;
    notices.extend(rust);
    notices.extend(npm_notices(root, &mut licenses)?);
    notices.extend(font_notices(root, &mut licenses)?);
    notices.extend(template_notices(root, &mut licenses)?);
    notices.extend(tool_notices(root)?);

    let order = |g: &str| match g {
        "app" => 0,
        "interface" => 1,
        "fonts" => 2,
        "templates" => 3,
        _ => 4,
    };
    notices.sort_by(|a, b| (order(a.group), &a.name, &a.version).cmp(&(order(b.group), &b.name, &b.version)));

    let json = serde_json::to_string_pretty(&Value::Array(notices.iter().map(Notice::to_json).collect()))?;
    write(root.join(JSON_OUT), format!("{json}\n").as_bytes())?;
    write(root.join(MD_OUT), markdown(&notices, &licenses).as_bytes())?;
    println!("notices: {} components → {JSON_OUT}, {MD_OUT}", notices.len());
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
struct Notice {
    group: &'static str,
    name: String,
    version: Option<String>,
    license: String,
    url: Option<String>,
    text: String,
}

impl Notice {
    fn to_json(&self) -> Value {
        json!({
            "group": self.group,
            "name": self.name,
            "version": self.version,
            "license": self.license,
            "url": self.url,
            "text": self.text,
        })
    }
}

fn write(path: PathBuf, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, bytes).with_context(|| format!("writing {}", path.display()))
}

fn cargo() -> String {
    std::env::var("CARGO").unwrap_or_else(|_| "cargo".into())
}

/// `cargo about generate --format json` → one notice per crate. The full text of
/// each license goes into the Markdown appendix; a crate's `text` is its
/// copyright lines (usually the first lines of the matching license file).
type CrateInfo = (String, Option<String>, BTreeSet<String>);

fn rust_notices(root: &Path, licenses: &mut BTreeMap<String, String>) -> Result<Vec<Notice>> {
    let out = Command::new(cargo())
        .args(["about", "generate", "--format", "json", "--locked"])
        .current_dir(root)
        .output()
        .context("running `cargo about` (install it with `cargo install --locked cargo-about --features cli`)")?;
    if !out.status.success() {
        bail!("`cargo about` failed:\n{}", String::from_utf8_lossy(&out.stderr));
    }
    let doc: Value = serde_json::from_slice(&out.stdout).context("parsing cargo-about JSON")?;
    let list = doc["licenses"].as_array().context("cargo-about JSON has no licenses")?;

    let mut by_crate: BTreeMap<(String, String), CrateInfo> = BTreeMap::new();
    for lic in list {
        let text = lic["text"].as_str().unwrap_or_default();
        let id = lic["id"].as_str().unwrap_or("Unknown");
        licenses.entry(id.to_string()).or_insert_with(|| text.to_string());
        for used in lic["used_by"].as_array().into_iter().flatten() {
            let c = &used["crate"];
            let (Some(name), Some(version)) = (c["name"].as_str(), c["version"].as_str()) else { continue };
            let expression = c["license"].as_str().unwrap_or(id).to_string();
            let url = c["repository"].as_str().or_else(|| c["homepage"].as_str()).map(str::to_string);
            let entry =
                by_crate.entry((name.to_string(), version.to_string())).or_insert((expression, url, BTreeSet::new()));
            let lines = copyright_lines(text);
            if !lines.is_empty() {
                entry.2.insert(lines);
            } else if entry.2.is_empty() {
                entry.2.insert(format!("{name} {version} — see the license text for {id}."));
            }
        }
    }

    Ok(by_crate
        .into_iter()
        .map(|((name, version), (license, url, lines))| {
            let text = if lines.is_empty() {
                format!("{name} {version} · {license}")
            } else {
                lines.into_iter().collect::<Vec<_>>().join("\n\n")
            };
            Notice { group: "app", name, version: Some(version), license, url, text }
        })
        .collect())
}

/// Copyright lines of a license text (the parts that differ per crate).
fn copyright_lines(text: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() {
            if !out.is_empty() {
                break;
            }
            continue;
        }
        let lower = t.to_ascii_lowercase();
        if lower.contains("copyright") || lower.contains("(c)") || t.starts_with('©') {
            out.push(line.trim_end());
        }
    }
    out.join("\n")
}

/// `pnpm -C ui licenses list --prod --json`: grouped by license expression.
fn npm_notices(root: &Path, licenses: &mut BTreeMap<String, String>) -> Result<Vec<Notice>> {
    let out = Command::new("pnpm")
        .args(["-C", "ui", "licenses", "list", "--prod", "--json"])
        .current_dir(root)
        .output()
        .context("running `pnpm -C ui licenses list`")?;
    if !out.status.success() {
        bail!("`pnpm licenses` failed:\n{}", String::from_utf8_lossy(&out.stderr));
    }
    let doc: Value = serde_json::from_slice(&out.stdout).context("parsing pnpm licenses JSON")?;
    let Some(groups) = doc.as_object() else { return Ok(Vec::new()) };
    let mut notices = Vec::new();
    for (license, entries) in groups {
        for entry in entries.as_array().into_iter().flatten() {
            let name = entry["name"].as_str().unwrap_or("package").to_string();
            let version =
                entry["versions"].as_array().and_then(|v| v.first()).and_then(Value::as_str).map(str::to_string);
            let expression = entry["license"].as_str().unwrap_or(license).to_string();
            let path = entry["paths"].as_array().and_then(|p| p.first()).and_then(Value::as_str);
            let text = path
                .map(license_file_text)
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| format!("{name} {}\n{expression}", version.as_deref().unwrap_or("")));
            licenses.entry(expression.clone()).or_insert_with(|| text.clone());
            notices.push(Notice {
                group: "interface",
                name,
                version,
                license: expression,
                url: path.and_then(package_url),
                text,
            });
        }
    }
    notices.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    Ok(notices)
}

fn license_file_text(dir: &str) -> String {
    let read = |name: &str| std::fs::read_to_string(Path::new(dir).join(name)).ok();
    let Ok(rd) = std::fs::read_dir(dir) else { return String::new() };
    let mut candidates: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
            n.starts_with("license") || n.starts_with("copying")
        })
        .collect();
    candidates.sort();
    for p in candidates {
        if let Some(text) = p.file_name().and_then(|n| n.to_str()).and_then(read)
            && !text.trim().is_empty()
        {
            return text;
        }
    }
    String::new()
}

fn package_url(dir: &str) -> Option<String> {
    let pkg = std::fs::read_to_string(Path::new(dir).join("package.json")).ok()?;
    let v: Value = serde_json::from_str(&pkg).ok()?;
    v["homepage"]
        .as_str()
        .or_else(|| v["repository"]["url"].as_str())
        .map(|u| u.trim_start_matches("git+").trim_end_matches(".git").to_string())
}

/// Bundled fonts: license files live next to the woff2 files; versions come from
/// `VERSIONS.txt` (or the upstream release used by the subsetting script).
fn font_notices(root: &Path, licenses: &mut BTreeMap<String, String>) -> Result<Vec<Notice>> {
    let dir = root.join("ui/public/fonts");
    let fonts = [
        ("DM Sans", "2.0", "LICENSE-DMSans.txt", "https://github.com/googlefonts/dm-fonts"),
        ("JetBrains Mono", "2.304", "LICENSE-JetBrainsMono.txt", "https://github.com/JetBrains/JetBrainsMono"),
        ("Libertinus Serif", "7.051", "LICENSE-LibertinusSerif.txt", "https://github.com/alerque/libertinus"),
    ];
    let mut out = Vec::new();
    for (name, version, file, url) in fonts {
        let text = std::fs::read_to_string(dir.join(file)).unwrap_or_default();
        licenses.entry("OFL-1.1".into()).or_insert_with(|| text.clone());
        out.push(Notice {
            group: "fonts",
            name: name.into(),
            version: Some(version.into()),
            license: "OFL-1.1".into(),
            url: Some(url.into()),
            text,
        });
    }
    Ok(out)
}

/// Bundled template packages: metadata from `template.toml`, license text from
/// the package's `LICENSE*` file (the Münster template keeps its upstream MIT).
fn template_notices(root: &Path, licenses: &mut BTreeMap<String, String>) -> Result<Vec<Notice>> {
    let dir = root.join("templates");
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(&dir) else { return Ok(out) };
    for entry in rd.flatten() {
        let manifest =
            ["template.toml", "adapter/template.toml"].into_iter().map(|p| entry.path().join(p)).find(|p| p.is_file());
        let Some(manifest) = manifest else { continue };
        let Ok(text) = std::fs::read_to_string(&manifest) else { continue };
        let value: toml::Value = match toml::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("template {} skipped: {e}", manifest.display());
                continue;
            }
        };
        let name = value.get("name").and_then(|v| v.as_str()).unwrap_or("Template");
        let id = value.get("id").and_then(|v| v.as_str()).unwrap_or_default();
        let version = value.get("version").and_then(|v| v.as_str());
        let license_text = ["LICENSE-upstream.md", "LICENSE"]
            .into_iter()
            .find_map(|f| std::fs::read_to_string(entry.path().join(f)).ok())
            .unwrap_or_else(|| {
                format!("{name} {} · MIT · built-in template", version.unwrap_or_default()).trim_end().to_string()
            });
        licenses.entry("MIT".into()).or_insert_with(|| license_text.clone());
        let url = match id {
            "uni-ms-thesis" => Some("https://github.com/Flibbo/uni-ms-tt".to_string()),
            _ => None,
        };
        out.push(Notice {
            group: "templates",
            name: name.into(),
            version: version.map(str::to_string),
            license: "MIT".into(),
            url,
            text: license_text,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// Engines and bundled tools that are not Cargo/npm packages (hand list from the
/// issue brief). `text` is the upstream notice; the links hold the full license.
fn tool_notices(root: &Path) -> Result<Vec<Notice>> {
    let notes = [
        (
            "Typst",
            None,
            "Apache-2.0",
            "https://typst.app",
            "Typst is licensed under the Apache License, Version 2.0.\n\nCopyright 2022–2026 The Typst Project Developers.",
        ),
        (
            "TeX Live",
            Some("2026"),
            "Various",
            "https://tug.org/texlive/",
            "TeX Live is a distribution of TeX and related programs. Every package keeps its own license; the distribution as a whole is free software. See the TeX Live documentation for the per-package licenses.",
        ),
        (
            "latexmk",
            None,
            "GPL-2.0",
            "https://ctan.org/pkg/latexmk",
            "latexmk is free software under the GNU General Public License, version 2.",
        ),
        (
            "PDFium",
            Some("8125"),
            "BSD-3-Clause",
            "https://pdfium.googlesource.com/pdfium/",
            "Copyright 2014–2026 The PDFium Authors.\n\nRedistribution and use in source and binary forms, with or without modification, are permitted under the BSD 3-Clause License.",
        ),
        (
            "libgit2",
            None,
            "GPL-2.0 WITH linking exception",
            "https://libgit2.org",
            "libgit2 is licensed under the GNU General Public License, version 2, with a linking exception that allows linking it into this application.",
        ),
        (
            "minisign",
            None,
            "ISC",
            "https://jedisct1.github.io/minisign/",
            "minisign is released under the ISC license.",
        ),
    ];
    let _ = root;
    Ok(notes
        .into_iter()
        .map(|(name, version, license, url, text)| Notice {
            group: "tools",
            name: name.into(),
            version: version.map(str::to_string),
            license: license.into(),
            url: Some(url.into()),
            text: text.into(),
        })
        .collect())
}

fn group_name(group: &str) -> &'static str {
    match group {
        "app" => "App",
        "interface" => "Interface",
        "fonts" => "Fonts",
        "templates" => "Templates",
        _ => "Tools",
    }
}

fn markdown(notices: &[Notice], licenses: &BTreeMap<String, String>) -> String {
    let mut md = String::from(
        "# Third-Party Notices\n\n\
Paper Writer is free and open source under the MIT OR Apache-2.0 license.\n\
It bundles and links the third-party components below. Each component keeps\n\
its own license; the full license texts follow the tables.\n\n\
Generated by `cargo xtask notices` — do not edit by hand.\n",
    );
    let mut group = "";
    for n in notices {
        if n.group != group {
            group = n.group;
            md.push_str(&format!(
                "\n## {}\n\n| Component | Version | License | Link |\n|---|---|---|---|\n",
                group_name(group)
            ));
        }
        let version = n.version.as_deref().unwrap_or("—");
        let link = match &n.url {
            Some(u) => format!("<{u}>"),
            None => "—".into(),
        };
        md.push_str(&format!("| {} | {} | `{}` | {} |\n", escape(&n.name), escape(version), escape(&n.license), link));
    }

    md.push_str("\n## License texts\n");
    for (id, text) in licenses {
        if text.trim().is_empty() {
            continue;
        }
        md.push_str(&format!("\n### {id}\n\n```\n{}\n```\n", text.trim()));
    }
    md
}

fn escape(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copyright_lines_keep_only_the_first_copyright_block() {
        let text = "Copyright 2024 A\nCopyright 2025 B\n\nPermission is hereby granted…";
        assert_eq!(copyright_lines(text), "Copyright 2024 A\nCopyright 2025 B");
        assert_eq!(copyright_lines("Permission only"), "");
    }

    #[test]
    fn group_names_match_the_app_enum() {
        assert_eq!(group_name("app"), "App");
        assert_eq!(group_name("interface"), "Interface");
        assert_eq!(group_name("fonts"), "Fonts");
        assert_eq!(group_name("templates"), "Templates");
        assert_eq!(group_name("tools"), "Tools");
    }

    #[test]
    fn generated_json_matches_the_contract() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let raw = std::fs::read_to_string(root.join(JSON_OUT)).expect("run `cargo xtask notices` first");
        let list: Vec<Value> = serde_json::from_str(&raw).expect("acknowledgements JSON parses");
        assert!(!list.is_empty());
        for group in ["app", "interface", "fonts", "templates", "tools"] {
            assert!(list.iter().any(|n| n["group"] == group), "missing group {group}");
        }
        for n in &list {
            assert!(!n["name"].as_str().unwrap_or_default().is_empty());
            assert!(!n["license"].as_str().unwrap_or_default().is_empty());
            assert!(!n["text"].as_str().unwrap_or_default().is_empty());
        }
    }
}
