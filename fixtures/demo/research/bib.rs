//! `refs.bib` in the managed layout (Issue 3 §1.3): header, every library paper
//! sorted by key with aligned `=`, then the marker and foreign entries verbatim.
//! The `library` slice owns the real renderer (`library::bib`); this one only has
//! to produce a valid, deterministic file the engine compiles.

use library::PaperFile;
use library::bib::{HEADER, MARKER};

pub fn entry(p: &PaperFile) -> String {
    let mut fields: Vec<(String, String)> = vec![("title".into(), p.title.clone())];
    if !p.authors.is_empty() {
        let names: Vec<String> = p
            .authors
            .iter()
            .map(|a| match &a.given {
                Some(g) => format!("{}, {g}", a.family),
                None => a.family.clone(),
            })
            .collect();
        fields.push(("author".into(), names.join(" and ")));
    }
    if let Some(v) = &p.venue {
        let name = match p.entry_type.as_str() {
            "inproceedings" | "incollection" => "booktitle",
            "article" => "journal",
            "book" | "phdthesis" | "mastersthesis" | "techreport" => "publisher",
            _ => "howpublished",
        };
        fields.push((name.into(), v.clone()));
    }
    for (k, v) in &p.bibtex_extra {
        fields.push((k.clone(), v.clone()));
    }
    if let Some(y) = p.year {
        fields.push(("year".into(), y.to_string()));
    }
    if let Some(v) = &p.pages {
        fields.push(("pages".into(), v.clone()));
    }
    if let Some(v) = &p.doi {
        fields.push(("doi".into(), v.clone()));
    }
    if let Some(v) = &p.arxiv {
        fields.push(("eprint".into(), v.clone()));
        fields.push(("archiveprefix".into(), "arXiv".into()));
    }
    if let Some(v) = &p.url {
        fields.push(("url".into(), v.clone()));
    }
    let width = fields.iter().map(|(k, _)| k.len()).max().unwrap_or(0);
    let body: Vec<String> = fields.iter().map(|(k, v)| format!("  {k:<width$} = {{{v}}}")).collect();
    format!("@{}{{{},\n{}\n}}\n", p.entry_type, p.citekey, body.join(",\n"))
}

pub fn render(papers: &[PaperFile], foreign: &str) -> String {
    let mut sorted: Vec<&PaperFile> = papers.iter().collect();
    sorted.sort_by(|a, b| a.citekey.cmp(&b.citekey));
    let mut out = format!("{HEADER}\n\n");
    for p in sorted {
        out.push_str(&entry(p));
        out.push('\n');
    }
    out.push_str(MARKER);
    out.push('\n');
    if !foreign.trim().is_empty() {
        out.push('\n');
        out.push_str(foreign.trim_end());
        out.push('\n');
    }
    out
}
