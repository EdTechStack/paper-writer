//! Citations view (08A) and Edit Entry (08B) backend (Issue 3 §7; owner: slice
//! `library`): every library paper, every foreign refs.bib entry and every cited key
//! that resolves to nothing, with health checks, one-click fixes, numbering and the
//! formatted IEEE/APA entry.
//!
//! Numbering = first-use order of the cited keys in document order (main file, then
//! chapters in outline order) — the order Typst numbers an IEEE bibliography in.
//! Formatted entries: the engine's `FormatReferences` (hayagriva, = Typst's own output,
//! protocol v3 plain text); italic runs are derived by locating the container title
//! (venue), or the title of books/theses, in that text. Without an engine a local
//! rendering in the same shape is used.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use engine_host::{Request, Response};
use library::bib::{self, apply_fields, entry_bibtex, fields_of, parse_entry_fields};
use library::dto;
use library::health::{self, CitationFix, CitationIssue, IssueKind};
use library::model::{Author, PaperFile};
use library::service::{ForeignEntry, normalize_doi};
use library::view::*;
use tw_core::project::{MANIFEST_FILE, Manifest};
use tw_core::{AppError, AppResult, ProjectId};

use crate::events::LibraryChangeKind as Kind;
use crate::services::library::{changed, open, papers_added, rewrite_citations, with_svc};
use crate::services::library_cites::CiteSnapshot;
use crate::services::library_index::{cites, sync_bib_now};
use crate::state::AppState;

/// One reference of the Citations view with what the inspector needs.
struct Entry {
    row: CitationRow,
    authors: Vec<Author>,
    entry_type: String,
    fields: BTreeMap<String, String>,
    bibtex: String,
    foreign: Option<ForeignEntry>,
}

struct Snapshot {
    entries: Vec<Entry>,
    library_total: u32,
}

async fn snapshot(state: &AppState, project: ProjectId) -> AppResult<(Snapshot, CiteSnapshot)> {
    let (ctx, root) = open(state, project).await?;
    let snap = cites(&ctx, project, &root).await;
    let (papers, foreign) = with_svc(&root, |s| Ok((s.papers()?, s.foreign_entries()))).await?;
    Ok((build(&papers, &foreign, &snap), snap))
}

fn build(papers: &[PaperFile], foreign: &BTreeMap<String, ForeignEntry>, snap: &CiteSnapshot) -> Snapshot {
    let known: Vec<&str> =
        papers.iter().map(|p| p.citekey.as_str()).chain(foreign.keys().map(String::as_str)).collect();
    let numbers: HashMap<&str, u32> = snap
        .order
        .iter()
        .filter(|k| known.contains(&k.as_str()))
        .enumerate()
        .map(|(i, k)| (k.as_str(), i as u32 + 1))
        .collect();
    // Duplicates by DOI (library + foreign).
    let mut by_doi: HashMap<String, Vec<String>> = HashMap::new();
    for p in papers {
        if let Some(d) = p.doi.as_deref().map(normalize_doi).filter(|d| !d.is_empty()) {
            by_doi.entry(d).or_default().push(p.citekey.clone());
        }
    }
    for f in foreign.values() {
        if let Some(d) = f.fields.get("doi").map(|d| normalize_doi(d)).filter(|d| !d.is_empty()) {
            by_doi.entry(d).or_default().push(f.key.clone());
        }
    }
    let duplicate = |key: &str, doi: Option<&str>| -> Option<CitationIssue> {
        let d = normalize_doi(doi?);
        let other = by_doi.get(&d)?.iter().find(|k| *k != key)?;
        Some(health::duplicate_of(other))
    };

    let mut entries = Vec::new();
    for p in papers {
        let mut issues = health::paper_issues(p);
        issues.extend(duplicate(&p.citekey, p.doi.as_deref()));
        entries.push(Entry {
            row: CitationRow {
                citekey: p.citekey.clone(),
                number: numbers.get(p.citekey.as_str()).copied(),
                title: Some(p.title.clone()),
                authors_short: Some(dto::authors_etal(&p.authors)),
                venue: p.venue.clone(),
                year: p.year,
                used_in: snap.usage_chips(&p.citekey, false),
                issues,
                in_library: true,
            },
            authors: p.authors.clone(),
            entry_type: p.entry_type.clone(),
            fields: fields_of(p),
            bibtex: entry_bibtex(p),
            foreign: None,
        });
    }
    for f in foreign.values() {
        if papers.iter().any(|p| p.citekey == f.key) {
            continue;
        }
        let mut probe = PaperFile::new(&f.key, chrono::DateTime::UNIX_EPOCH);
        apply_fields(&mut probe, &f.entry_type, &f.fields);
        let mut issues = vec![health::not_in_library()];
        issues.extend(health::paper_issues(&probe));
        issues.extend(duplicate(&f.key, probe.doi.as_deref()));
        entries.push(Entry {
            row: CitationRow {
                citekey: f.key.clone(),
                number: numbers.get(f.key.as_str()).copied(),
                title: Some(probe.title.clone()).filter(|t| !t.is_empty()),
                authors_short: Some(dto::authors_etal(&probe.authors)).filter(|a| !a.is_empty()),
                venue: probe.venue.clone(),
                year: probe.year,
                used_in: snap.usage_chips(&f.key, false),
                issues,
                in_library: false,
            },
            authors: probe.authors.clone(),
            entry_type: f.entry_type.clone(),
            fields: f.fields.clone(),
            bibtex: f.source.clone(),
            foreign: Some(f.clone()),
        });
    }
    for key in snap.usages.keys() {
        if known.contains(&key.as_str()) {
            continue;
        }
        entries.push(Entry {
            row: CitationRow {
                citekey: key.clone(),
                number: None,
                title: None,
                authors_short: None,
                venue: None,
                year: None,
                used_in: snap.usage_chips(key, true),
                issues: vec![health::key_not_found(key, known.iter().copied())],
                in_library: false,
            },
            authors: Vec::new(),
            entry_type: String::new(),
            fields: BTreeMap::new(),
            bibtex: String::new(),
            foreign: None,
        });
    }
    // Numbered (bibliography order), then broken keys, then the uncited by key.
    entries.sort_by(|a, b| {
        let rank = |e: &Entry| match e.row.number {
            Some(n) => (0, n, String::new()),
            None if e.row.issues.iter().any(|i| i.kind == IssueKind::KeyNotFound) => {
                (1, 0, e.row.citekey.to_lowercase())
            }
            None => (2, 0, e.row.citekey.to_lowercase()),
        };
        rank(a).cmp(&rank(b))
    });
    Snapshot { entries, library_total: papers.len() as u32 }
}

fn needs_fix(row: &CitationRow) -> bool {
    !row.issues.is_empty() && !row.used_in.is_empty()
}

fn matches(row: &CitationRow, q: &str) -> bool {
    let q = q.to_lowercase();
    [Some(&row.citekey), row.title.as_ref(), row.authors_short.as_ref(), row.venue.as_ref()]
        .into_iter()
        .flatten()
        .any(|s| s.to_lowercase().contains(&q))
}

pub async fn list(
    state: &AppState,
    project: ProjectId,
    filter: CitationFilter,
    search: Option<String>,
) -> AppResult<CitationsPage> {
    let (snap, _) = snapshot(state, project).await?;
    // 08A: "64 cited" = references in the compiled bibliography (numbered; a broken key is
    // not one). "Needs fix" = issues that reach the thesis: cited entries and broken keys;
    // an uncited entry's issue (e.g. a foreign refs.bib entry) still shows in its row.
    let mut counts = CitationCounts::default();
    for e in &snap.entries {
        // 08A: "All 64" = the bibliography (numbered entries); uncited library
        // papers are library records, not references, and have their own view.
        if e.row.number.is_some() {
            counts.all += 1;
            counts.cited += 1;
        }
        if e.row.used_in.is_empty() {
            counts.uncited += 1;
        }
        if needs_fix(&e.row) {
            counts.needs_fix += 1;
        }
    }
    let q = search.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let rows = snap
        .entries
        .into_iter()
        .map(|e| e.row)
        .filter(|r| match filter {
            CitationFilter::All => r.number.is_some() || !r.in_library,
            CitationFilter::Cited => !r.used_in.is_empty(),
            CitationFilter::Uncited => r.used_in.is_empty(),
            CitationFilter::NeedsFix => needs_fix(r),
        })
        .filter(|r| q.is_none_or(|q| matches(r, q)))
        .collect();
    Ok(CitationsPage { rows, counts, library_total: snap.library_total })
}

pub async fn detail(state: &AppState, project: ProjectId, citekey: String) -> AppResult<CitationDetail> {
    let (snap, cites) = snapshot(state, project).await?;
    let e = snap
        .entries
        .into_iter()
        .find(|e| e.row.citekey == citekey)
        .ok_or_else(|| AppError::not_found("Reference not found").with_detail(citekey.clone()))?;
    let root = state.store.require_project(project)?.path;
    let style = crate::services::citation_style::document_style(state, project).await?;
    let formatted =
        if e.entry_type.is_empty() { Vec::new() } else { formatted(state, project, &root, &e, &style).await };
    let notes = state
        .store
        .library_paper_notes(project, &citekey)
        .unwrap_or_default()
        .into_iter()
        .map(|(id, title)| NoteRef { id, title })
        .collect();
    Ok(CitationDetail {
        used_in: cites.usage_dtos(&citekey, true),
        authors: e.authors.clone(),
        formatted,
        notes,
        bibtex: e.bibtex.clone(),
        row: e.row,
        style: style.id,
        style_name: style.name,
    })
}

// ── Formatted entry (IN YOUR BIBLIOGRAPHY) ──────────────────────────────────

async fn formatted(
    state: &AppState,
    project: ProjectId,
    root: &Path,
    e: &Entry,
    style: &crate::services::citation_style::DocumentStyle,
) -> Vec<StyledRun> {
    let text = match engine_format(state, project, root, &e.row.citekey, &style.engine_style).await {
        Some(t) => t,
        None => local_format(e, &style.id),
    };
    // IEEE label = the number in the compiled bibliography (a single-entry request says [1]).
    let text = if style.id == "ieee" {
        match e.row.number {
            Some(n) if text.starts_with("[1]") => format!("[{n}]{}", &text[3..]),
            None if text.starts_with("[1]") => text[3..].trim_start().to_string(),
            _ => text,
        }
    } else {
        text
    };
    italicize(&text, &italic_candidates(e))
}

async fn engine_format(state: &AppState, project: ProjectId, root: &Path, key: &str, style: &str) -> Option<String> {
    let locale = std::fs::read_to_string(root.join(MANIFEST_FILE))
        .ok()
        .and_then(|t| Manifest::parse(&t).ok())
        .map(|m| serde_json::to_value(m.language).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default())
        .map(|l| l.split('+').next().unwrap_or("en").to_string())
        .unwrap_or_else(|| "en".into());
    let session = state.write.get(state, project).ok()?;
    let host = session.engine().await.ok()?;
    let req = engine_host::protocol::FormatReferences {
        bib_paths: vec![bib::REFS_BIB.to_string()],
        keys: vec![key.to_string()],
        style: style.to_string(),
        locale,
    };
    match host.call(Request::FormatReferences(req)).await {
        Ok(Response::References(refs)) => refs.into_iter().find(|r| r.key == key).map(|r| r.text),
        Ok(_) => None,
        Err(e) => {
            tracing::debug!(error = %e, "FormatReferences failed; local rendering");
            None
        }
    }
}

fn italic_candidates(e: &Entry) -> Vec<String> {
    let ty = e.entry_type.as_str();
    let venue = ["journal", "journaltitle", "booktitle"].iter().find_map(|f| e.fields.get(*f)).cloned();
    match ty {
        "book" | "phdthesis" | "mastersthesis" | "thesis" | "techreport" | "report" | "misc" | "online"
            if venue.is_none() =>
        {
            e.fields.get("title").cloned().into_iter().collect()
        }
        _ => venue.into_iter().collect(),
    }
}

/// Split `text` into runs with every (case-insensitive) occurrence of a candidate italic.
pub fn italicize(text: &str, candidates: &[String]) -> Vec<StyledRun> {
    let lower = text.to_ascii_lowercase();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for c in candidates.iter().map(|c| c.trim()).filter(|c| c.len() > 1) {
        let needle = c.to_ascii_lowercase();
        if let Some(at) = lower.find(&needle) {
            spans.push((at, at + needle.len()));
        } else if let Some(at) = lower.find(needle.trim_end_matches('.')) {
            spans.push((at, at + needle.trim_end_matches('.').len()));
        }
    }
    spans.sort();
    let mut runs = Vec::new();
    let mut pos = 0;
    for (s, e) in spans {
        if s < pos || !text.is_char_boundary(s) || !text.is_char_boundary(e) {
            continue;
        }
        if s > pos {
            runs.push(StyledRun { text: text[pos..s].to_string(), italic: false, bold: false });
        }
        runs.push(StyledRun { text: text[s..e].to_string(), italic: true, bold: false });
        pos = e;
    }
    if pos < text.len() {
        runs.push(StyledRun { text: text[pos..].to_string(), italic: false, bold: false });
    }
    runs
}

/// Fallback rendering without a running engine. `ieee` and `apa` keep their
/// familiar shapes; the other named styles use their nearest honest
/// bibliography shape; every style without an honest local shape shows the
/// plain fields (no invented APA punctuation).
fn local_format(e: &Entry, style: &str) -> String {
    match style {
        "ieee" => local_ieee(e),
        "apa" => local_apa(e),
        "harvard-cite-them-right" => local_harvard(e),
        "chicago-author-date" | "chicago-notes" => local_chicago(e),
        "mla" => local_mla(e),
        _ => local_plain(e),
    }
}

fn initials_of(a: &Author) -> String {
    a.given
        .as_deref()
        .map(|g| {
            g.split([' ', '-'])
                .filter(|p| !p.is_empty())
                .map(|p| format!("{}.", p.chars().next().unwrap_or(' ')))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default()
}

fn local_title(e: &Entry) -> String {
    e.fields.get("title").cloned().unwrap_or_default()
}

fn local_venue(e: &Entry) -> String {
    ["journal", "booktitle", "school", "institution", "publisher", "howpublished"]
        .iter()
        .map(|k| e.fields.get(*k).cloned().unwrap_or_default())
        .find(|v| !v.is_empty())
        .unwrap_or_default()
}

fn local_year(e: &Entry) -> String {
    e.fields.get("year").cloned().unwrap_or_default()
}

fn local_pages(e: &Entry) -> String {
    e.fields.get("pages").cloned().unwrap_or_default().replace("--", "–")
}

fn local_ieee(e: &Entry) -> String {
    let title = local_title(e);
    let venue = local_venue(e);
    let year = local_year(e);
    let pages = local_pages(e);
    let names: Vec<String> =
        e.authors.iter().map(|a| format!("{} {}", initials_of(a), a.family).trim().to_string()).collect();
    let authors = match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        n if n > 6 => format!("{} et al.", names[0]),
        _ => format!("{}, and {}", names[..names.len() - 1].join(", "), names[names.len() - 1]),
    };
    let mut s = format!("[1] {authors}, “{title},”");
    if !venue.is_empty() {
        s.push_str(&format!(" in {venue},"));
    }
    if !year.is_empty() {
        s.push_str(&format!(" {year}"));
    }
    if !pages.is_empty() {
        s.push_str(&format!(", pp. {pages}"));
    }
    s.push('.');
    s
}

fn local_apa(e: &Entry) -> String {
    let title = local_title(e);
    let venue = local_venue(e);
    let year = local_year(e);
    let pages = local_pages(e);
    let names: Vec<String> = e.authors.iter().map(|a| format!("{}, {}", a.family, initials_of(a))).collect();
    let authors = match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        _ => format!("{}, & {}", names[..names.len() - 1].join(", "), names[names.len() - 1]),
    };
    let mut s = format!("{authors} ({}). {title}.", if year.is_empty() { "n.d." } else { &year });
    if !venue.is_empty() {
        s.push_str(&format!(" {venue}"));
        if !pages.is_empty() {
            s.push_str(&format!(", {pages}"));
        }
        s.push('.');
    }
    s
}

fn local_harvard(e: &Entry) -> String {
    let title = local_title(e);
    let venue = local_venue(e);
    let year = local_year(e);
    let pages = local_pages(e);
    let names: Vec<String> = e.authors.iter().map(|a| format!("{}, {}", a.family, initials_of(a))).collect();
    let authors = match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        _ => format!("{} and {}", names[..names.len() - 1].join(", "), names[names.len() - 1]),
    };
    let mut s = format!("{authors} ({}). {title}.", if year.is_empty() { "n.d." } else { &year });
    if !venue.is_empty() {
        s.push_str(&format!(" {venue}"));
        if !pages.is_empty() {
            s.push_str(&format!(", pp. {pages}"));
        }
        s.push('.');
    }
    s
}

fn full_names(e: &Entry) -> String {
    let names: Vec<String> = e
        .authors
        .iter()
        .map(|a| match a.given.as_deref().filter(|g| !g.trim().is_empty()) {
            Some(g) => format!("{}, {}", a.family, g),
            None => a.family.clone(),
        })
        .collect();
    match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        n => format!("{}, and {}", names[..n - 1].join(", "), names[n - 1]),
    }
}

fn local_chicago(e: &Entry) -> String {
    let title = local_title(e);
    let venue = local_venue(e);
    let year = local_year(e);
    let pages = local_pages(e);
    let authors = full_names(e);
    let mut s = format!("{authors}. {year}. “{title}.”");
    if !venue.is_empty() {
        s.push_str(&format!(" {venue}"));
        if !pages.is_empty() {
            s.push_str(&format!(", {pages}"));
        }
        s.push('.');
    }
    s
}

fn local_mla(e: &Entry) -> String {
    let title = local_title(e);
    let venue = local_venue(e);
    let year = local_year(e);
    let pages = local_pages(e);
    let authors = full_names(e);
    let mut s = format!("{authors}. “{title}.”");
    if !venue.is_empty() {
        s.push_str(&format!(" {venue}"));
        if !pages.is_empty() {
            s.push_str(&format!(", {pages}"));
        }
        if !year.is_empty() {
            s.push_str(&format!(", {year}"));
        }
        s.push('.');
    } else if !year.is_empty() {
        s.push_str(&format!(" {year}."));
    }
    s
}

/// Plain fields for styles without an honest local shape.
fn local_plain(e: &Entry) -> String {
    let title = local_title(e);
    let venue = local_venue(e);
    let year = local_year(e);
    let names: Vec<String> = e.authors.iter().map(|a| a.family.clone()).collect();
    let authors = names.join("; ");
    let mut s = if authors.is_empty() { String::new() } else { format!("{authors}. {title}.") };
    if s.is_empty() {
        s = format!("{title}.");
    }
    if !venue.is_empty() {
        s.push_str(&format!(" {venue}."));
    }
    if !year.is_empty() {
        s.push_str(&format!(" {year}."));
    }
    s.trim().to_string()
}

// ── Fixes ──────────────────────────────────────────────────────────────────

pub async fn fix(state: &AppState, project: ProjectId, citekey: String, fix: CitationFix) -> AppResult<()> {
    let (ctx, root) = open(state, project).await?;
    match fix {
        CitationFix::FixKey { to } => {
            let (snap, _) = snapshot(state, project).await?;
            if !snap.entries.iter().any(|e| e.row.citekey == to && (e.row.in_library || e.foreign.is_some())) {
                return Err(AppError::not_found("No entry with this key").with_detail(to));
            }
            rewrite_citations(state, project, &citekey, &to).await?;
            ctx.emit(project, Kind::Citations, vec![citekey, to]);
        }
        CitationFix::Merge { into } => {
            let (snap, _) = snapshot(state, project).await?;
            let find = |k: &str| snap.entries.iter().find(|e| e.row.citekey == k);
            match (find(&citekey), find(&into)) {
                (Some(a), Some(b)) if a.row.in_library && b.row.in_library => {
                    crate::services::library::merge(state, project, into, citekey).await?;
                }
                // A foreign duplicate of a library paper: drop the foreign entry, keep the citations.
                (Some(a), Some(b)) if a.foreign.is_some() && b.row.in_library => {
                    let src = a.foreign.as_ref().map(|f| f.source.clone()).unwrap_or_default();
                    remove_foreign(&root, &src)?;
                    rewrite_citations(state, project, &citekey, &into).await?;
                    sync_bib_now(&ctx, project, root.clone()).await?;
                }
                _ => return Err(AppError::invalid("Only duplicates in the library can be merged")),
            }
        }
        CitationFix::AddToLibrary => {
            let (snap, _) = snapshot(state, project).await?;
            let f = snap
                .entries
                .iter()
                .find_map(|e| e.foreign.as_ref().filter(|f| f.key == citekey))
                .cloned()
                .ok_or_else(|| AppError::not_found("Not a refs.bib entry").with_detail(citekey.clone()))?;
            let now = state.now();
            let pattern = state.settings().citations.citekey_pattern;
            let key = with_svc(&root, move |s| {
                let (mut papers, _) = bib::papers_from_bibtex(&f.source, now);
                let p = papers.pop().ok_or_else(|| AppError::invalid("This entry doesn't parse"))?;
                match s.add_paper_with(p, None, &pattern)? {
                    library::service::Added::Added { citekey } | library::service::Added::Duplicate { citekey } => {
                        Ok(citekey)
                    }
                }
            })
            .await?;
            papers_added(state, project, vec![key]).await?;
            sync_bib_now(&ctx, project, root).await?;
        }
        CitationFix::FetchCrossref => {
            crate::services::import::fetch_crossref(state, project, citekey).await?;
        }
    }
    Ok(())
}

fn remove_foreign(root: &Path, source: &str) -> AppResult<()> {
    let path = root.join(bib::REFS_BIB);
    let text = tw_core::fsutil::read_text(&path)?;
    if let Some(at) = text.find(source) {
        let mut out = text.clone();
        out.replace_range(at..at + source.len(), "");
        tw_core::fsutil::write_text(&path, &out)?;
    }
    Ok(())
}

// ── Edit Entry (08B) ───────────────────────────────────────────────────────

fn required_fields(entry_type: &str) -> Vec<&'static str> {
    let venue = bib::venue_field(entry_type);
    let mut v = vec!["author", "title"];
    if venue != "howpublished" {
        v.push(venue);
    }
    v.push("year");
    v
}

fn optional_fields(entry_type: &str) -> Vec<&'static str> {
    match entry_type {
        "article" => vec!["volume", "number", "pages", "doi", "url"],
        "inproceedings" | "conference" | "incollection" => vec!["pages", "publisher", "doi", "url"],
        "book" => vec!["edition", "doi", "url"],
        "misc" | "online" => vec!["howpublished", "doi", "url"],
        _ => vec!["pages", "doi", "url"],
    }
}

fn field_label(name: &str) -> String {
    match name {
        "author" => "Authors".into(),
        "booktitle" => "Venue / Booktitle".into(),
        "journal" => "Journal".into(),
        "howpublished" => "Published in".into(),
        "doi" => "DOI".into(),
        "url" => "URL".into(),
        "eprint" => "arXiv id".into(),
        "archiveprefix" => "Archive".into(),
        other => {
            let mut c = other.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
    }
}

fn form(
    key: &str,
    entry_type: &str,
    fields: &BTreeMap<String, String>,
    bibtex: String,
    issues: &[CitationIssue],
) -> EntryForm {
    let required = required_fields(entry_type);
    let mut names: Vec<String> = required.iter().map(|s| s.to_string()).collect();
    for n in optional_fields(entry_type) {
        if !names.iter().any(|x| x == n) {
            names.push(n.to_string());
        }
    }
    for n in fields.keys() {
        if !names.contains(n) {
            names.push(n.clone());
        }
    }
    let venue = bib::venue_field(entry_type);
    let issue_for = |name: &str| {
        issues
            .iter()
            .find(|i| match i.kind {
                IssueKind::MissingPages => name == "pages",
                IssueKind::MissingDoi => name == "doi",
                IssueKind::MissingVenue => name == venue,
                IssueKind::MissingYear => name == "year",
                _ => false,
            })
            .cloned()
    };
    EntryForm {
        citekey: key.to_string(),
        entry_type: entry_type.to_string(),
        fields: names
            .iter()
            .map(|n| EntryField {
                label: field_label(n),
                value: fields.get(n).cloned().unwrap_or_default(),
                required: required.contains(&n.as_str()),
                issue: issue_for(n),
                name: n.clone(),
            })
            .collect(),
        bibtex,
    }
}

pub async fn entry_get(state: &AppState, project: ProjectId, citekey: String) -> AppResult<EntryForm> {
    let (snap, _) = snapshot(state, project).await?;
    let e = snap
        .entries
        .into_iter()
        .find(|e| e.row.citekey == citekey && !e.entry_type.is_empty())
        .ok_or_else(|| AppError::not_found("Reference not found").with_detail(citekey.clone()))?;
    Ok(form(&citekey, &e.entry_type, &e.fields, e.bibtex, &e.row.issues))
}

pub async fn entry_save(
    state: &AppState,
    project: ProjectId,
    citekey: String,
    save: EntrySave,
) -> AppResult<EntryForm> {
    let (ctx, root) = open(state, project).await?;
    let (entry_type, fields, new_key) = match save {
        EntrySave::Fields { entry_type, fields } => {
            let mut map = BTreeMap::new();
            let mut new_key = None;
            for (k, v) in fields {
                let k = k.trim().to_ascii_lowercase();
                if k == "citekey" {
                    new_key = Some(v.trim().to_string());
                } else if !v.trim().is_empty() {
                    map.insert(k, v.trim().to_string());
                }
            }
            (entry_type.trim().to_ascii_lowercase(), map, new_key)
        }
        EntrySave::Raw { bibtex } => {
            let (ty, key, map) = parse_entry_fields(&bibtex)
                .ok_or_else(|| AppError::invalid("This BibTeX doesn't parse").with_detail(bibtex.clone()))?;
            (ty, map, Some(key))
        }
    };
    if !fields.contains_key("title") {
        return Err(AppError::invalid("A reference needs a title"));
    }
    if entry_type.is_empty() || !entry_type.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(AppError::invalid("Unknown entry type"));
    }
    let key = citekey.clone();
    let is_library = {
        let k = key.clone();
        with_svc(&root, move |s| Ok(s.key_taken(&k))).await?
    };
    if is_library {
        let (ty, f) = (entry_type.clone(), fields.clone());
        let k = key.clone();
        with_svc(&root, move |s| {
            s.update(&k, |p| {
                let abstract_text = p.abstract_text.clone();
                apply_fields(p, &ty, &f);
                if p.abstract_text.is_none() {
                    p.abstract_text = abstract_text;
                }
                p.needs_review = false;
                Ok(())
            })
        })
        .await?;
        changed(&ctx, project, &root, Kind::Updated, vec![key.clone()], true).await;
        if let Some(nk) = new_key.filter(|nk| *nk != key) {
            crate::services::library::rename_citekey(state, project, key.clone(), nk.clone(), true).await?;
            return entry_get(state, project, nk).await;
        }
    } else {
        // A foreign refs.bib entry: rewrite it in place below the marker.
        let (snap, _) = snapshot(state, project).await?;
        let source = snap
            .entries
            .iter()
            .find_map(|e| e.foreign.as_ref().filter(|f| f.key == key))
            .map(|f| f.source.clone())
            .ok_or_else(|| AppError::not_found("Reference not found").with_detail(key.clone()))?;
        let out_key = new_key.clone().unwrap_or_else(|| key.clone());
        if let Some(msg) = library::citekey::invalid_reason(&out_key) {
            return Err(AppError::invalid(msg));
        }
        let mut p = PaperFile::new(&out_key, state.now());
        apply_fields(&mut p, &entry_type, &fields);
        let rendered = entry_bibtex(&p);
        let path = root.join(bib::REFS_BIB);
        let text = tw_core::fsutil::read_text(&path)?;
        let updated = text.replacen(&source, &rendered, 1);
        tw_core::fsutil::write_text(&path, &updated)?;
        if out_key != key {
            rewrite_citations(state, project, &key, &out_key).await?;
        }
        sync_bib_now(&ctx, project, root.clone()).await?;
        return entry_get(state, project, out_key).await;
    }
    entry_get(state, project, key).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn italic_runs_follow_the_venue() {
        let text = "[3] P. Abernathy et al., “Retrieval-augmented generation,” in Advances in Neural Information Processing Systems, 2020, pp. 4452–4467.";
        let runs = italicize(text, &["Advances in Neural Information Processing Systems".into()]);
        assert_eq!(runs.len(), 3);
        assert!(runs[1].italic && runs[1].text == "Advances in Neural Information Processing Systems");
        assert_eq!(runs.iter().map(|r| r.text.as_str()).collect::<String>(), text);
        let none = italicize("plain", &["missing".into()]);
        assert_eq!(none, vec![StyledRun { text: "plain".into(), italic: false, bold: false }]);
    }

    #[test]
    fn local_rendering_shapes() {
        let mut fields = BTreeMap::new();
        fields.insert("title".to_string(), "Tessera".to_string());
        fields.insert("booktitle".to_string(), "ICLR".to_string());
        fields.insert("year".to_string(), "2024".to_string());
        let e = Entry {
            row: CitationRow {
                citekey: "corrigan2024segmentlevel".into(),
                number: Some(2),
                title: None,
                authors_short: None,
                venue: None,
                year: None,
                used_in: vec![],
                issues: vec![],
                in_library: true,
            },
            authors: vec![
                Author { family: "Corrigan".into(), given: Some("Malik".into()) },
                Author { family: "Vogel".into(), given: Some("Sofia".into()) },
            ],
            entry_type: "inproceedings".into(),
            fields,
            bibtex: String::new(),
            foreign: None,
        };
        assert_eq!(local_format(&e, "ieee"), "[1] M. Corrigan, and S. Vogel, “Tessera,” in ICLR, 2024.");
        assert_eq!(local_format(&e, "apa"), "Corrigan, M., & Vogel, S. (2024). Tessera. ICLR.");
        assert_eq!(
            local_format(&e, "chicago-author-date"),
            "Corrigan, Malik, and Vogel, Sofia. 2024. “Tessera.” ICLR."
        );
        assert_eq!(local_format(&e, "mla"), "Corrigan, Malik, and Vogel, Sofia. “Tessera.” ICLR, 2024.");
        assert_eq!(local_format(&e, "harvard-cite-them-right"), "Corrigan, M. and Vogel, S. (2024). Tessera. ICLR.");
        let plain = local_format(&e, "authoryear");
        assert!(plain.starts_with("Corrigan; Vogel. Tessera."), "{plain}");
        assert_ne!(local_format(&e, "chicago-notes"), local_format(&e, "apa"));
        assert_ne!(local_format(&e, "mla"), local_format(&e, "apa"));
        assert_ne!(local_format(&e, "something-unknown"), local_format(&e, "apa"));
        let runs = italicize(&local_format(&e, "apa"), &italic_candidates(&e));
        assert!(runs.iter().any(|r| r.italic && r.text == "ICLR"));
    }
}
