//! BibTeX file import (01C "Import BibTeX file…", onboarding step 7): keys and fields
//! are kept as written; `file = {…}` fields (JabRef, Zotero, Better BibTeX exports)
//! attach their PDFs when the paths exist.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use tw_core::{AppError, AppResult};

use super::ImportedPaper;
use crate::bib::{apply_fields, parse_entry_fields, scan_entries};
use crate::model::PaperFile;

/// Papers of a `.bib` text; `base` resolves relative `file` paths. Unparsable entries
/// are returned by key in the second list.
pub fn papers_from_bib_text(text: &str, base: &Path, now: DateTime<Utc>) -> (Vec<ImportedPaper>, Vec<String>) {
    let mut out = Vec::new();
    let mut failed = Vec::new();
    let entries = scan_entries(text);
    // `@string` macros (`booktitle = neurips`) must be in scope when an entry is parsed alone.
    let strings: String =
        entries.iter().filter(|r| r.kind == "string").map(|r| format!("{}\n", &text[r.range.clone()])).collect();
    for raw in entries {
        let Some(key) = raw.key.clone() else { continue };
        let src = &text[raw.range.clone()];
        let parsed = parse_entry_fields(src)
            .or_else(|| (!strings.is_empty()).then(|| parse_entry_fields(&format!("{strings}{src}"))).flatten());
        let Some((_, _, fields)) = parsed else {
            failed.push(key);
            continue;
        };
        let kind = raw.kind.clone();
        // `@string`, `@comment`, `@preamble` are not papers.
        if matches!(kind.to_ascii_lowercase().as_str(), "string" | "comment" | "preamble") {
            continue;
        }
        let pdfs = fields.get("file").map(|f| file_field_paths(f, base)).unwrap_or_default();
        let mut p = PaperFile::new(&key, now);
        apply_fields(&mut p, &kind, &fields);
        if p.title.trim().is_empty() {
            failed.push(key);
            continue;
        }
        out.push(ImportedPaper { label: key, paper: p, pdfs, ..Default::default() });
    }
    (out, failed)
}

pub fn read_bib_file(path: &Path, now: DateTime<Utc>) -> AppResult<(Vec<ImportedPaper>, Vec<String>)> {
    let bytes = std::fs::read(path)
        .map_err(|e| AppError::not_found("Couldn't read the BibTeX file").with_detail(e.to_string()))?;
    let text = String::from_utf8_lossy(&bytes);
    let base = path.parent().unwrap_or(Path::new("."));
    Ok(papers_from_bib_text(&text, base, now))
}

/// Count entries without reading attachments (import preview).
pub fn count_bib_file(path: &Path) -> AppResult<(u32, u32)> {
    let (papers, _) = read_bib_file(path, Utc::now())?;
    let pdfs = papers.iter().filter(|p| !p.pdfs.is_empty()).count() as u32;
    Ok((papers.len() as u32, pdfs))
}

/// Existing PDF paths of a `file` field:
/// JabRef `Description:path/to.pdf:PDF;…`, Zotero `Full Text PDF:/abs/x.pdf:application/pdf`,
/// Better BibTeX `/abs/x.pdf;/abs/y.pdf`. `\:` / `\;` are escapes.
pub fn file_field_paths(field: &str, base: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for part in split_unescaped(field, ';').into_iter().filter(|p| !p.trim().is_empty()) {
        let pieces = split_unescaped(&part, ':');
        let candidates: Vec<String> = match pieces.len() {
            0 => continue,
            1 => vec![pieces[0].clone()],
            // "desc:path:type" (path may itself contain ':' → join the middle).
            n if n >= 3 => vec![pieces[1..n - 1].join(":"), part.clone()],
            _ => vec![part.clone(), pieces[1].clone()],
        };
        for c in candidates {
            let c = unescape(c.trim());
            if c.is_empty() {
                continue;
            }
            let p = PathBuf::from(&c);
            let p = if p.is_absolute() { p } else { base.join(p) };
            if p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
                if !out.contains(&p) {
                    out.push(p);
                }
                break;
            }
        }
    }
    out
}

fn split_unescaped(s: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(&n) = chars.peek()
        {
            cur.push(c);
            cur.push(n);
            chars.next();
            continue;
        }
        if c == sep {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    out.push(cur);
    out
}

fn unescape(s: &str) -> String {
    s.replace("\\:", ":").replace("\\;", ";").replace("\\\\", "\\").replace("{\\_}", "_").replace("\\_", "_")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_fields() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        std::fs::create_dir_all(base.join("files/12")).unwrap();
        std::fs::write(base.join("files/12/rag.pdf"), b"%PDF-1.4").unwrap();
        std::fs::write(base.join("a b.pdf"), b"%PDF-1.4").unwrap();
        let abs = base.join("a b.pdf");
        let abs_s = abs.display().to_string();
        assert_eq!(file_field_paths(":files/12/rag.pdf:PDF", base), vec![base.join("files/12/rag.pdf")]);
        assert_eq!(file_field_paths(&format!("Full Text PDF:{abs_s}:application/pdf"), base), vec![abs.clone()]);
        assert_eq!(
            file_field_paths(&format!("{abs_s};files/12/rag.pdf"), base),
            vec![abs.clone(), base.join("files/12/rag.pdf")]
        );
        assert_eq!(file_field_paths("Snapshot:files/12/page.html:text/html", base), Vec::<PathBuf>::new());
        assert_eq!(file_field_paths(":missing.pdf:PDF", base), Vec::<PathBuf>::new());
    }

    #[test]
    fn bib_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("rag.pdf"), b"%PDF-1.4").unwrap();
        let text = r#"
@string{neurips = "NeurIPS"}
@inproceedings{abernathy2020selecting,
  title = {Retrieval-Grounded Generation for Knowledge-Heavy {NLP} Tasks},
  author = {Abernathy, Dario and Ferraro, Sven},
  booktitle = neurips,
  year = {2020},
  file = {:rag.pdf:PDF}
}
@misc{broken,
  title = {Oops
@article{ballard2020dense, title={Dense Passage Retrieval}, author={Ballard, Rosa}, journal={EMNLP}, year=2020}
"#;
        let (papers, _failed) = papers_from_bib_text(text, dir.path(), Utc::now());
        let keys: Vec<&str> = papers.iter().map(|p| p.paper.citekey.as_str()).collect();
        assert!(keys.contains(&"abernathy2020selecting"), "{keys:?}");
        let rag = papers.iter().find(|p| p.paper.citekey == "abernathy2020selecting").unwrap();
        assert_eq!(rag.pdfs, vec![dir.path().join("rag.pdf")]);
        assert_eq!(rag.paper.authors[0].family, "Abernathy");
        assert_eq!(rag.paper.year, Some(2020));
        assert!(!rag.paper.bibtex_extra.contains_key("file"));
    }
}
