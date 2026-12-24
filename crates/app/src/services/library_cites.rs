//! "Cited in" (Issue 3 §1.1): `doc_tools::scan_citations` over every document file of a
//! project (open buffers first, else disk), cached per file by content hash so a rescan
//! only re-parses changed files. Feeds the library "Ch 2 Ch 3" chips, the paper note's
//! "Used in", the Citations view (usages, numbering, unknown keys) and the "Cited" filter.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::Path;

use library::view::{CitedChip, UsageChip, UsageDto};
use tw_core::project::{MANIFEST_FILE, Manifest};

use crate::services::write::store::str_byte_to_utf16;

/// One citation in a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Cite {
    pub key: String,
    /// 1-based line.
    pub line: u32,
    /// UTF-16 offset of the key (editor jump).
    pub offset: u32,
}

#[derive(Debug, Clone)]
struct Heading {
    line: u32,
    level: u8,
    text: String,
}

#[derive(Debug, Clone)]
struct FileScan {
    hash: u64,
    cites: Vec<Cite>,
    headings: Vec<Heading>,
    labels: Vec<String>,
}

/// Per-project scan cache (lives in `LibraryState`).
#[derive(Debug, Default)]
pub struct CiteCache {
    files: HashMap<String, FileScan>,
}

/// Where a key is used, resolved for display.
#[derive(Debug, Clone, PartialEq)]
pub struct Usage {
    pub file: String,
    pub line: u32,
    pub offset: u32,
    /// "Ch 3" (chapters) or the file name.
    pub chip: String,
    /// "Ch 2 · §2.3".
    pub short: String,
    /// "2.3 Retrieval-augmented models" / "3 Retrieval Strategies — intro".
    pub long: String,
}

/// A whole-project view of the citations.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CiteSnapshot {
    /// key → usages in document order.
    pub usages: BTreeMap<String, Vec<Usage>>,
    /// Keys in first-use order (document order: chapters, then other files).
    pub order: Vec<String>,
    /// Labels defined anywhere (`<fig:x>`): refs to them are not citations.
    pub labels: HashSet<String>,
}

impl CiteSnapshot {
    pub fn usages_of(&self, key: &str) -> &[Usage] {
        self.usages.get(key).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Is `key` a reference to a label (not a citation)?
    pub fn is_label(&self, key: &str) -> bool {
        self.labels.contains(key)
    }

    /// "Ch 2", "Ch 3" chips per key (chapter order, lines per file).
    pub fn chips(&self) -> HashMap<String, Vec<CitedChip>> {
        let mut out = HashMap::new();
        for (key, uses) in &self.usages {
            let mut chips: Vec<CitedChip> = Vec::new();
            for u in uses {
                match chips.iter_mut().find(|c| c.file == u.file) {
                    Some(c) => c.lines.push(u.line),
                    None => chips.push(CitedChip { label: u.chip.clone(), file: u.file.clone(), lines: vec![u.line] }),
                }
            }
            out.insert(key.clone(), chips);
        }
        out
    }

    /// Citations view chips: one per file (first line), `broken` for unknown keys.
    pub fn usage_chips(&self, key: &str, broken: bool) -> Vec<UsageChip> {
        let mut out: Vec<UsageChip> = Vec::new();
        for u in self.usages_of(key) {
            if !out.iter().any(|c| c.file == u.file) {
                out.push(UsageChip { label: u.chip.clone(), file: u.file.clone(), line: u.line, broken });
            }
        }
        out
    }

    /// Paper note "Used in" (`short` labels) or Citations USED IN (`long` labels).
    pub fn usage_dtos(&self, key: &str, long: bool) -> Vec<UsageDto> {
        self.usages_of(key)
            .iter()
            .map(|u| UsageDto {
                label: if long { u.long.clone() } else { u.short.clone() },
                file: u.file.clone(),
                line: u.line,
                offset: u.offset,
                lost: false,
            })
            .collect()
    }
}

/// Every Typst/LaTeX document of a project (project-relative, `/`), skipping
/// generated and research folders.
pub fn doc_files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let path = e.path();
            let rel = path.strip_prefix(root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            if path.is_dir() {
                if !store::reindex::IGNORED_DIRS.contains(&name.as_str())
                    && !matches!(rel.as_str(), "library" | "notes")
                {
                    stack.push(path);
                }
            } else if doc_tools::Lang::is_prose_path(&rel) && rel != "template.typ" {
                out.push(rel);
            }
        }
    }
    out.sort();
    out
}

fn hash_text(text: &str) -> u64 {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

fn scan_file(text: &str, lang: doc_tools::Lang) -> FileScan {
    let cites = doc_tools::scan_citations(lang, text)
        .into_iter()
        .map(|c| Cite { offset: str_byte_to_utf16(text, c.key_range.start), line: c.line, key: c.key })
        .collect();
    let headings = doc_tools::headings(lang, text)
        .into_iter()
        .map(|h| Heading { line: h.line + 1, level: h.level, text: h.text })
        .collect();
    let labels = doc_tools::labels(lang, text).into_iter().map(|l| l.name).collect();
    FileScan { hash: hash_text(text), cites, headings, labels }
}

impl CiteCache {
    /// Scan the project. `texts` overrides disk for open buffers. Only files whose
    /// content changed are re-parsed.
    pub fn scan(&mut self, root: &Path, texts: &HashMap<String, String>) -> CiteSnapshot {
        let manifest = std::fs::read_to_string(root.join(MANIFEST_FILE)).ok().and_then(|t| Manifest::parse(&t).ok());
        let chapters: Vec<String> =
            manifest.as_ref().map(|m| m.outline.chapters.iter().map(|c| c.file.clone()).collect()).unwrap_or_default();
        let main = manifest.as_ref().map(|m| m.engine.main.clone()).unwrap_or_else(|| "main.typ".into());

        let mut files = doc_files(root);
        for f in texts.keys() {
            if doc_tools::Lang::is_prose_path(f) && !files.contains(f) && f != "template.typ" {
                files.push(f.clone());
            }
        }
        // Document order: main, chapters in outline order, then everything else.
        files.sort_by_key(|f| {
            let rank = if *f == main {
                0
            } else if let Some(i) = chapters.iter().position(|c| c == f) {
                1 + i
            } else {
                10_000
            };
            (rank, f.clone())
        });
        self.files.retain(|k, _| files.contains(k));

        let mut snap = CiteSnapshot::default();
        let mut seen = HashSet::new();
        for file in &files {
            let text = match texts.get(file) {
                Some(t) => t.clone(),
                None => match tw_core::fsutil::read_text(root.join(file)) {
                    Ok(t) => t,
                    Err(_) => continue,
                },
            };
            let h = hash_text(&text);
            let lang = doc_tools::Lang::of_path(file).unwrap_or(doc_tools::Lang::Typst);
            if self.files.get(file).is_none_or(|s| s.hash != h) {
                self.files.insert(file.clone(), scan_file(&text, lang));
            }
            let scan = &self.files[file];
            snap.labels.extend(scan.labels.iter().cloned());
            let chapter = chapters.iter().position(|c| c == file).map(|i| i as u32 + 1);
            let ext = format!(".{}", lang.extension());
            let chip = match chapter {
                Some(n) => format!("Ch {n}"),
                None => file.rsplit('/').next().unwrap_or(file).trim_end_matches(ext.as_str()).to_string(),
            };
            let sections = number_headings(&scan.headings, chapter);
            for c in &scan.cites {
                let (short, long) = section_labels(&sections, c.line, &chip, chapter);
                snap.usages.entry(c.key.clone()).or_default().push(Usage {
                    file: file.clone(),
                    line: c.line,
                    offset: c.offset,
                    chip: chip.clone(),
                    short,
                    long,
                });
                if seen.insert(c.key.clone()) {
                    snap.order.push(c.key.clone());
                }
            }
        }
        // Label refs are not citations.
        let labels = snap.labels.clone();
        snap.usages.retain(|k, _| !labels.contains(k));
        snap.order.retain(|k| !labels.contains(k));
        snap
    }
}

/// (line, level, "2.3", title) of numbered headings of a chapter file.
fn number_headings(hs: &[Heading], chapter: Option<u32>) -> Vec<(u32, u8, String, String)> {
    let mut counters = [0u32; 6];
    let mut out = Vec::new();
    for h in hs {
        let level = h.level.clamp(1, 6) as usize;
        counters[level - 1] += 1;
        for c in counters.iter_mut().skip(level) {
            *c = 0;
        }
        let number = match chapter {
            Some(n) => {
                let mut parts = vec![n.to_string()];
                parts.extend(counters[1..level].iter().map(|c| c.to_string()));
                parts.join(".")
            }
            None => String::new(),
        };
        out.push((h.line, h.level, number, h.text.clone()));
    }
    out
}

/// ("Ch 2 · §2.3", "2.3 Retrieval-augmented models") for a line.
fn section_labels(
    sections: &[(u32, u8, String, String)],
    line: u32,
    chip: &str,
    chapter: Option<u32>,
) -> (String, String) {
    let current = sections.iter().rev().find(|s| s.0 <= line);
    match (current, chapter) {
        (Some((_, level, number, title)), Some(_)) if *level > 1 => {
            (format!("{chip} · §{number}"), format!("{number} {title}"))
        }
        (Some((_, _, number, title)), Some(_)) => (chip.to_string(), format!("{number} {title} — intro")),
        (Some((_, _, _, title)), None) => (chip.to_string(), format!("{chip} · {title}")),
        (None, _) => (chip.to_string(), chip.to_string()),
    }
}

/// "Ch 3 · §3.1" for a line of a file (quote anchors, note links).
pub fn place_label(root: &Path, file: &str, text: &str, line: u32) -> String {
    let manifest = std::fs::read_to_string(root.join(MANIFEST_FILE)).ok().and_then(|t| Manifest::parse(&t).ok());
    let chapter =
        manifest.as_ref().and_then(|m| m.outline.chapters.iter().position(|c| c.file == file)).map(|i| i as u32 + 1);
    let lang = doc_tools::Lang::of_path(file).unwrap_or(doc_tools::Lang::Typst);
    let ext = format!(".{}", lang.extension());
    let chip = match chapter {
        Some(n) => format!("Ch {n}"),
        None => file.rsplit('/').next().unwrap_or(file).trim_end_matches(ext.as_str()).to_string(),
    };
    let scan = scan_file(text, lang);
    let sections = number_headings(&scan.headings, chapter);
    section_labels(&sections, line, &chip, chapter).0
}

/// Re-find a manuscript anchor (text-quote selector + line hint): exact match nearest to
/// the hint, preferring matching prefix/suffix. `None` = lost.
pub fn resolve_quote(text: &str, quote: &library::model::TextQuote, line_hint: u32) -> Option<(u32, u32)> {
    if quote.exact.is_empty() {
        return None;
    }
    let mut best: Option<(i64, usize)> = None;
    for (at, _) in text.match_indices(&quote.exact) {
        let line = text[..at].matches('\n').count() as i64 + 1;
        let mut score = (line - i64::from(line_hint)).abs();
        if !quote.prefix.is_empty() && !text[..at].ends_with(&quote.prefix) {
            score += 10_000;
        }
        if !quote.suffix.is_empty() && !text[at + quote.exact.len()..].starts_with(&quote.suffix) {
            score += 10_000;
        }
        if best.is_none_or(|b| score < b.0) {
            best = Some((score, at));
        }
    }
    best.map(|(_, at)| (text[..at].matches('\n').count() as u32 + 1, str_byte_to_utf16(text, at)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn quotes_resolve_near_the_hint() {
        let q = library::model::TextQuote { exact: "x".into(), prefix: "a ".into(), suffix: String::new() };
        let text = "a x\nb x\na x\n";
        assert_eq!(resolve_quote(text, &q, 3), Some((3, 10)));
        assert_eq!(resolve_quote(text, &q, 1), Some((1, 2)));
        let lost = library::model::TextQuote { exact: "zzz".into(), prefix: String::new(), suffix: String::new() };
        assert_eq!(resolve_quote(text, &lost, 1), None);
    }

    use super::*;

    #[test]
    fn scans_demo_project_in_document_order() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/demo/projects/masters-thesis");
        let mut cache = CiteCache::default();
        let snap = cache.scan(&root, &HashMap::new());
        let lewis = snap.usages_of("abernathy2020selecting");
        assert!(!lewis.is_empty());
        assert!(lewis.iter().all(|u| u.chip.starts_with("Ch ")));
        // Chips per file in chapter order.
        let chips = snap.chips();
        let files: Vec<&str> = chips["abernathy2020selecting"].iter().map(|c| c.file.as_str()).collect();
        let mut sorted = files.clone();
        sorted.sort();
        assert_eq!(files, sorted);
        // Section labels.
        let u = lewis.iter().find(|u| u.short.contains('§'));
        if let Some(u) = u {
            assert!(u.long.starts_with(&u.short[u.short.find('§').unwrap() + '§'.len_utf8()..]));
        }
        // Refs to labels (`@ch:retrieval`, `@tab:…`) are not citations.
        assert!(snap.usages.keys().all(|k| !snap.labels.contains(k)));
        // Buffer text overrides disk and only that file is re-parsed.
        let mut texts = HashMap::new();
        texts.insert("chapters/03-retrieval.typ".to_string(), "= Retrieval\n== Sub\nSee @newkey2024.\n".to_string());
        let snap2 = cache.scan(&root, &texts);
        let u = &snap2.usages_of("newkey2024")[0];
        assert_eq!((u.chip.as_str(), u.line, u.short.as_str(), u.long.as_str()), ("Ch 3", 3, "Ch 3 · §3.1", "3.1 Sub"));
    }

    #[test]
    fn heading_numbers() {
        let hs = vec![
            Heading { line: 1, level: 1, text: "Background".into() },
            Heading { line: 5, level: 2, text: "A".into() },
            Heading { line: 9, level: 2, text: "B".into() },
            Heading { line: 12, level: 3, text: "C".into() },
        ];
        let n = number_headings(&hs, Some(2));
        let nums: Vec<&str> = n.iter().map(|s| s.2.as_str()).collect();
        assert_eq!(nums, ["2", "2.1", "2.2", "2.2.1"]);
        assert_eq!(section_labels(&n, 3, "Ch 2", Some(2)), ("Ch 2".into(), "2 Background — intro".into()));
        assert_eq!(section_labels(&n, 10, "Ch 2", Some(2)), ("Ch 2 · §2.2".into(), "2.2 B".into()));
    }
}
