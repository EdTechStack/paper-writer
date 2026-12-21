//! Project index for editor intelligence (Issue 6 §3.2): every `.tex` file
//! (disk + unsaved overlays), cite keys with a short label from the `.bib`
//! files, the distribution's package names, and project assets for
//! `\input`/`\includegraphics`.
//!
//! Built once per project and cached by [`crate::LatexHost`]; a `SetFile` or
//! `Update` drops the cache so the next completion sees the edit.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use latex_tools::ide::ProjectIndex;

use crate::dist::{self, Distribution};

/// Directories that never hold editor-visible sources.
const SKIP_DIRS: &[&str] = &[".git", ".thesis", "build", "exports", "library", "node_modules", ".hg", ".svn"];

pub fn build(root: &Path, overlays: &BTreeMap<String, String>, dist: Option<&Distribution>) -> ProjectIndex {
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    let mut bibs: BTreeMap<String, String> = BTreeMap::new();
    let mut assets: BTreeSet<String> = BTreeSet::new();
    walk(root, root, &mut files, &mut bibs, &mut assets);

    // Unsaved buffers win and may not exist on disk yet.
    for (path, text) in overlays {
        match path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()) {
            Some(ext) if ext == "tex" => {
                files.insert(path.clone(), text.clone());
                assets.insert(path.clone());
            }
            Some(ext) if ext == "bib" => {
                bibs.insert(path.clone(), text.clone());
                assets.insert(path.clone());
            }
            _ => {}
        }
    }

    let mut cite_keys = Vec::new();
    for (path, text) in &bibs {
        cite_keys.extend(cite_entries(path, text));
    }
    cite_keys.sort_by(|a, b| a.0.cmp(&b.0));
    cite_keys.dedup_by(|a, b| a.0 == b.0);

    ProjectIndex {
        files: files.into_iter().collect(),
        cite_keys,
        packages: dist.map(dist::available_packages).unwrap_or_default(),
        assets: assets.into_iter().collect(),
    }
}

fn walk(
    root: &Path,
    dir: &Path,
    files: &mut BTreeMap<String, String>,
    bibs: &mut BTreeMap<String, String>,
    assets: &mut BTreeSet<String>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if name.starts_with('.') || SKIP_DIRS.contains(&name.as_ref()) {
                continue;
            }
            walk(root, &path, files, bibs, assets);
            continue;
        }
        if name.starts_with('.') {
            continue;
        }
        let Ok(rel) = path.strip_prefix(root) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let Some(ext) = rel.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()) else { continue };
        assets.insert(rel.clone());
        if ext == "tex"
            && let Ok(text) = std::fs::read_to_string(&path)
        {
            files.insert(rel, text);
        } else if ext == "bib"
            && let Ok(text) = std::fs::read_to_string(&path)
        {
            bibs.insert(rel, text);
        }
    }
}

/// `(key, "Family 2020 · Short title")` for every entry of a `.bib` file.
fn cite_entries(path: &str, text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('@') {
        rest = &rest[at + 1..];
        let kind_end = rest.find(['{', '(']).unwrap_or(0);
        if kind_end == 0 {
            continue;
        }
        let kind = rest[..kind_end].trim().to_ascii_lowercase();
        if matches!(kind.as_str(), "comment" | "string" | "preamble") {
            rest = &rest[kind_end + 1..];
            continue;
        }
        let open = kind_end;
        let close = matching(rest, open);
        let Some(close) = close else { break };
        let body = &rest[open + 1..close];
        rest = &rest[close + 1..];
        let Some((key, fields)) = body.split_once(',') else { continue };
        let key = key.trim();
        if key.is_empty() {
            continue;
        }
        let author = field(fields, "author").or_else(|| field(fields, "editor"));
        let year = field(fields, "year").or_else(|| field(fields, "date").and_then(|d| d.get(..4).map(str::to_string)));
        let title = field(fields, "title");
        let family = author.as_deref().and_then(first_author_family);
        let mut label = String::new();
        if let Some(family) = family {
            label.push_str(&family);
        }
        if let Some(year) = year.filter(|y| !y.is_empty()) {
            if !label.is_empty() {
                label.push(' ');
            }
            label.push_str(&year);
        }
        if let Some(title) = title.filter(|t| !t.is_empty()) {
            if !label.is_empty() {
                label.push_str(" · ");
            }
            label.push_str(&short_title(&title));
        }
        if label.is_empty() {
            label = path.to_string();
        }
        out.push((key.to_string(), label));
    }
    out
}

fn matching(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let (start, close) = match bytes.get(open)? {
        b'{' => (open + 1, b'}'),
        b'(' => (open + 1, b')'),
        _ => return None,
    };
    let mut depth = 0i32;
    let mut quoted = false;
    for (i, b) in bytes.iter().enumerate().skip(start) {
        match b {
            b'"' if depth == 0 => quoted = !quoted,
            _ if quoted => {}
            b'{' => depth += 1,
            b'}' if *b == close && depth == 0 => return Some(i),
            b'}' => depth -= 1,
            b')' if *b == close && depth == 0 => return Some(i),
            _ => {}
        }
    }
    None
}

fn field(fields: &str, name: &str) -> Option<String> {
    let bytes = fields.as_bytes();
    let mut depth = 0i32;
    let mut quoted = false;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' if depth == 0 => quoted = !quoted,
            _ if quoted => {}
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        if depth == 0
            && !quoted
            && fields.get(i..).is_some_and(|s| s.starts_with(name))
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric())
            && fields.get(i + name.len()..).is_some_and(|s| s.trim_start().starts_with('='))
        {
            let after_eq = fields.get(i + name.len()..)?.find('=')? + i + name.len() + 1;
            let value = &fields[after_eq..];
            let value = value.trim_start();
            let bytes = value.as_bytes();
            let first = bytes.first()?;
            let raw = if *first == b'{' {
                let close = matching(value, 0)?;
                &value[1..close]
            } else if *first == b'"' {
                let end = value[1..].find('"').map(|p| p + 1)?;
                &value[1..end]
            } else {
                let end = value.find([',', '\n']).unwrap_or(value.len());
                value[..end].trim_end()
            };
            return Some(clean(raw));
        }
        i += 1;
    }
    None
}

fn clean(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' => {}
            '\\' => {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            _ => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn first_author_family(author: &str) -> Option<String> {
    let first = author.split(" and ").next()?.trim();
    if first.is_empty() {
        return None;
    }
    let family = first.split(',').next().unwrap_or(first).trim();
    Some(family.to_string())
}

fn short_title(title: &str) -> String {
    const MAX: usize = 32;
    if title.chars().count() <= MAX {
        return title.to_string();
    }
    let mut out: String = title.chars().take(MAX).collect();
    if let Some(cut) = out.rfind(' ') {
        out.truncate(cut);
    }
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        std::fs::create_dir_all(root.join("chapters")).unwrap();
        std::fs::create_dir_all(root.join("figures")).unwrap();
        std::fs::write(root.join("main.tex"), "\\input{chapters/intro}\n").unwrap();
        std::fs::write(root.join("chapters/intro.tex"), "\\chapter{Intro}\\label{ch:intro}\n").unwrap();
        std::fs::write(root.join("figures/plot.pdf"), b"%PDF").unwrap();
        std::fs::write(
            root.join("refs.bib"),
            "@article{abernathy2020selecting,\n  author = {Abernathy, Dario and Ferraro, Sven},\n  title = {Selecting Evidence before Writing Grounded Answers},\n  year = {2020}\n}\n",
        )
        .unwrap();
        t
    }

    #[test]
    fn indexes_files_cites_assets_and_overlays() {
        let t = project();
        let mut overlays = BTreeMap::new();
        overlays.insert("chapters/new.tex".into(), "\\section{Fresh}\\label{sec:fresh}\n".into());
        let index = build(t.path(), &overlays, None);
        assert!(index.files.iter().any(|(p, _)| p == "chapters/intro.tex"));
        assert!(index.files.iter().any(|(p, _)| p == "chapters/new.tex"));
        assert!(index.assets.iter().any(|p| p == "figures/plot.pdf"));
        let cite = index.cite_keys.iter().find(|(k, _)| k == "abernathy2020selecting").expect("cite");
        assert!(cite.1.starts_with("Abernathy 2020"), "{}", cite.1);
    }

    #[test]
    fn bib_fields_handle_nested_braces() {
        let entries = cite_entries(
            "refs.bib",
            "@inproceedings{x2024,\n title = {A {Nested} Title},\n author = {{ACME Corp}},\n year = {2024}\n}\n@string{foo = {bar}}\n",
        );
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, "x2024");
        assert!(entries[0].1.contains("ACME Corp 2024"), "{}", entries[0].1);
    }
}
