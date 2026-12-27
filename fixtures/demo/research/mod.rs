//! Issue 3 demo data (§11): libraries, highlights, reading states, collections,
//! notes and paper PDFs, written in the contract on-disk formats (overview §5.2):
//! `library/papers/<key>.toml` (`library::PaperFile`), `library/pdf/<sha16>.pdf`,
//! `notes/<ulid>-<slug>.md` (`notes::NoteMeta` frontmatter), `[[collections]]` in
//! `thesis.toml`, and `refs.bib`.
//!
//! Everything is generated from code (no network, frozen time), so every run is
//! byte-identical. The paper PDFs are generated placeholders.

pub mod bib;
pub mod catalog;
pub mod masters;
pub mod notes;
pub mod others;
pub mod pdf;
pub mod pdf_fixtures;
pub mod text;

use std::collections::BTreeMap;
use std::path::Path;

use ::notes::{NoteFile, NoteKind, NoteMeta, PaperNote};
use chrono::{DateTime, Duration, TimeZone, Utc};
use library::{Attachment, Highlight, HighlightColor, ManuscriptAnchor, PaperFile, QuoteAnchor, Reading, ReadingState};
use sha2::{Digest, Sha256};
use tw_core::{AppResult, project::CollectionDef};

use catalog::Row;
use pdf::{Block, Page, Run};
use text::Rng;

/// Everything the seed writes for one project.
#[derive(Debug, Clone, Default)]
pub struct DemoLibrary {
    /// `thesis.toml [[collections]]`.
    pub collections: Vec<CollectionDef>,
    pub papers: Vec<PaperFile>,
    /// `library/pdf/<sha16>.pdf` contents.
    pub pdfs: BTreeMap<String, Vec<u8>>,
    /// (`notes/<ulid>-<slug>.md`, file contents).
    pub notes: Vec<(String, String)>,
    /// Entries kept verbatim below the refs.bib marker (not in the library).
    pub foreign_bib: String,
    /// Papers whose recorded PDF file is not written to disk (§8, "PDF not on this Mac").
    pub missing_pdfs: Vec<String>,
}

impl DemoLibrary {
    pub fn refs_bib(&self) -> String {
        bib::render(&self.papers, &self.foreign_bib)
    }

    pub fn highlight_count(&self) -> usize {
        self.papers.iter().map(|p| p.highlights.len()).sum()
    }

    pub fn paper(&self, key: &str) -> Option<&PaperFile> {
        self.papers.iter().find(|p| p.citekey == key)
    }

    /// Write papers, PDFs and notes under `root` (refs.bib and thesis.toml are
    /// written by the caller with the rest of the project).
    pub fn write(&self, root: &Path) -> AppResult<()> {
        let papers = root.join("library/papers");
        let pdfs = root.join("library/pdf");
        let notes = root.join("notes");
        for d in [&papers, &pdfs, &notes] {
            std::fs::create_dir_all(d)?;
        }
        for p in &self.papers {
            std::fs::write(root.join(PaperFile::rel_path(&p.citekey)), p.to_toml())?;
        }
        let absent: std::collections::BTreeSet<&str> = self
            .papers
            .iter()
            .filter(|p| self.missing_pdfs.contains(&p.citekey))
            .flat_map(|p| p.attachments.iter().map(|a| a.sha.as_str()))
            .collect();
        for (sha, bytes) in &self.pdfs {
            if absent.contains(sha.as_str()) {
                continue;
            }
            std::fs::write(root.join(library::pdf_rel_path(sha)), bytes)?;
        }
        for (rel, text) in &self.notes {
            if let Some(dir) = root.join(rel).parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(root.join(rel), text)?;
        }
        Ok(())
    }
}

/// The demo library of a seeded project folder (`None` = no library).
pub fn library_for(folder: &str) -> Option<DemoLibrary> {
    let mut lib = match folder {
        "masters-thesis" => masters::library(),
        f => others::library(f)?,
    };
    pdf_fixtures::apply(&mut lib);
    Some(lib)
}

pub fn sha16(bytes: &[u8]) -> String {
    let d = Sha256::digest(bytes);
    d.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

pub fn ts(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).expect("valid timestamp").with_timezone(&Utc)
}

/// Deterministic ULID from a time and a seed string.
pub fn ulid_at(at: DateTime<Utc>, seed: &str) -> String {
    let mut r = Rng::of(seed);
    let rand = ((r.next_u64() as u128) << 64 | r.next_u64() as u128) & ((1u128 << 80) - 1);
    ulid::Ulid::from_parts(at.timestamp_millis() as u64, rand).to_string()
}

/// `Abernathy, Ferraro, Hargrove, et al.` style short author line.
pub fn short_authors(r: &Row) -> String {
    let fam: Vec<&str> = r.authors.iter().map(|a| a.family.as_str()).collect();
    if fam.len() <= 5 { fam.join(", ") } else { format!("{}, et al.", fam[..3].join(", ")) }
}

/// "Abernathy et al. 2020".
pub fn author_year(r: &Row) -> String {
    let first = r.authors.first().map(|a| a.family.as_str()).unwrap_or("Anon.");
    match r.authors.len() {
        1 => format!("{first} {}", r.year),
        2 => format!("{first} and {} {}", r.authors[1].family, r.year),
        _ => format!("{first} et al. {}", r.year),
    }
}

/// A highlight before layout (page, text, …); rects/anchor/section come from the PDF.
#[derive(Debug, Clone)]
pub struct HlSpec {
    pub page: u32,
    pub text: String,
    pub color: HighlightColor,
    pub note: Option<String>,
    pub created: DateTime<Utc>,
    pub edited: Option<DateTime<Utc>>,
    pub used_in: Vec<ManuscriptAnchor>,
    /// Fixed section label (custom pages); else derived from the page heading.
    pub section: Option<String>,
}

/// Demo paper whose PDF carries printed page labels (its `pages` range start).
pub const LABELED_PAPER: &str = "brattle2024input";
/// Demo paper whose printed page numbers appear only in the footer text (no PDF
/// labels, no `pages` in its catalog entry).
pub const FOOTER_PAPER: &str = "cresswell2022conditioning";
pub const FOOTER_START: u32 = 4452;

/// Everything about one paper besides its catalogue row.
#[derive(Debug, Clone)]
pub struct PaperPlan {
    pub added: DateTime<Utc>,
    pub collections: Vec<String>,
    pub reading: Reading,
    pub abstract_text: String,
    pub highlights: Vec<HlSpec>,
    pub note: PaperNote,
    pub bibtex_extra: BTreeMap<String, String>,
    pub url: Option<String>,
    /// Custom pages (page index → blocks); other pages are generated.
    pub custom_pages: BTreeMap<u32, Page>,
    /// Extra attachments before the primary one: (label, header variant).
    pub versions: Vec<String>,
}

const SECTIONS: &[&str] =
    &["Introduction", "Background", "Method", "Experiments", "Results", "Analysis", "Discussion", "Conclusion"];

/// Section heading of a generated page: `(number, name)`; page 0 = Introduction.
fn page_section(page: u32, pages: u32) -> (usize, &'static str) {
    if pages <= 1 {
        return (1, SECTIONS[0]);
    }
    let body = pages.saturating_sub(1).max(1);
    let i = ((page as usize) * SECTIONS.len() / body as usize).min(SECTIONS.len() - 1);
    (i + 1, SECTIONS[i])
}

fn venue_line(r: &Row) -> String {
    match r.entry_type {
        "inproceedings" => format!("Published as a conference paper at {} {}", r.venue, r.year),
        "article" => format!("{} · {}", r.venue, r.year),
        _ => match r.arxiv {
            Some(id) => format!("Preprint · arXiv:{id}"),
            None => format!("{} · {}", r.venue, r.year),
        },
    }
}

/// Build the pages of a placeholder PDF. `hls` are (index, spec) of highlights.
fn generic_pages(r: &Row, plan: &PaperPlan, header: &str) -> Vec<Page> {
    let mut by_page: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (i, h) in plan.highlights.iter().enumerate() {
        by_page.entry(h.page).or_default().push(i);
    }
    let mut pages = Vec::with_capacity(r.pdf_pages as usize);
    let mut last_section = usize::MAX;
    for p in 0..r.pdf_pages {
        if let Some(custom) = plan.custom_pages.get(&p) {
            pages.push(custom.clone());
            continue;
        }
        let mut blocks = vec![Block::Header(header.to_string())];
        let hls = by_page.get(&p).cloned().unwrap_or_default();
        if p == 0 {
            blocks.push(Block::Title(r.title.to_string()));
            blocks.push(Block::Centered(short_authors(r)));
            blocks.push(Block::Centered(venue_line(r)));
            blocks.push(Block::Heading("Abstract".into()));
            blocks.push(Block::Para(vec![Run::plain(plan.abstract_text.clone())]));
        }
        let (n, name) = page_section(p, r.pdf_pages);
        if n != last_section {
            blocks.push(Block::Heading(format!("{n} {name}")));
            last_section = n;
        }
        // One paragraph per highlight (filler around it), then filler paragraphs.
        let seed = format!("{}/p{p}", r.key);
        for (j, &h) in hls.iter().enumerate() {
            blocks.push(Block::Para(vec![
                Run::plain(text::filler(&format!("{seed}/a{j}"), 1)),
                Run::hl(plan.highlights[h].text.clone(), h),
                Run::plain(text::filler(&format!("{seed}/b{j}"), 1)),
            ]));
        }
        let paras = if p == 0 { 1 } else { 3usize.saturating_sub(hls.len()).max(1) };
        for k in 0..paras {
            blocks.push(Block::Para(vec![Run::plain(text::filler(&format!("{seed}/f{k}"), 3))]));
        }
        pages.push(Page { blocks });
    }
    pages
}

/// Text of the runs around highlight `h` on its page: (prefix, suffix), ≤ 32 chars each.
fn anchors(pages: &[Page], h: usize) -> QuoteAnchor {
    for page in pages {
        for b in &page.blocks {
            if let Block::Para(runs) = b
                && let Some(i) = runs.iter().position(|r| r.hl == Some(h))
            {
                let tail = |s: &str| {
                    let chars: Vec<char> = s.chars().collect();
                    chars[chars.len().saturating_sub(32)..].iter().collect::<String>()
                };
                let prefix = if i > 0 { tail(&format!("{} ", runs[i - 1].text.trim_end())) } else { String::new() };
                let suffix = runs
                    .get(i + 1)
                    .map(|r| format!(" {}", r.text.trim_start()).chars().take(32).collect())
                    .unwrap_or_default();
                return QuoteAnchor { prefix, suffix };
            }
        }
    }
    QuoteAnchor { prefix: String::new(), suffix: String::new() }
}

/// Section label of highlight `h` from the last heading before it ("§2 Methods").
fn section_of(pages: &[Page], h: usize, page: u32) -> Option<String> {
    let mut current: Option<String> = None;
    for (pi, p) in pages.iter().enumerate() {
        for b in &p.blocks {
            match b {
                Block::Heading(t) if t != "Abstract" => current = Some(t.clone()),
                Block::Para(runs) if pi as u32 == page && runs.iter().any(|r| r.hl == Some(h)) => {
                    return current.map(|t| format!("§{t}"));
                }
                _ => {}
            }
        }
    }
    current.map(|t| format!("§{t}"))
}

/// Turn a catalogue row + plan into the paper file and its PDF(s).
pub fn build_paper(r: &Row, plan: PaperPlan, pdfs: &mut BTreeMap<String, Vec<u8>>) -> PaperFile {
    let header = venue_line(r);
    let pages = generic_pages(r, &plan, &header);
    let footer_start = (r.key == FOOTER_PAPER).then_some(FOOTER_START);
    let (streams, rects) = match footer_start {
        Some(start) => pdf::layout_with_footer_start(&pages, start),
        None => pdf::layout(&pages),
    };
    let mut attachments = Vec::new();
    for label in &plan.versions {
        let mut alt = streams.clone();
        alt[0] = alt[0].replacen("Published as a conference paper", "Preprint. Under review", 1);
        let bytes = pdf::build(&alt, &format!("{} ({label})", r.title), &short_authors(r));
        let sha = sha16(&bytes);
        pdfs.insert(sha.clone(), bytes);
        attachments.push(Attachment {
            sha,
            label: Some(label.clone()),
            pages: r.pdf_pages,
            primary: false,
            source_url: Some(match r.arxiv {
                Some(_) => format!("https://arxiv.org/pdf/{}", r.arxiv.unwrap_or_default()),
                None => String::new(),
            })
            .filter(|u| !u.is_empty()),
            file_name: Some(format!("{}-{}.pdf", r.key, label.replace(' ', "-"))),
            ..Default::default()
        });
    }
    let labeled_start = (r.key == LABELED_PAPER)
        .then(|| r.pages.and_then(|p| p.split("--").next()).and_then(|s| s.trim().parse::<u32>().ok()))
        .flatten();
    let primary = match labeled_start {
        Some(start) => pdf::build_with_page_labels(&streams, r.title, &short_authors(r), start),
        None => pdf::build(&streams, r.title, &short_authors(r)),
    };
    let label = if plan.versions.is_empty() {
        match r.arxiv {
            Some(_) => format!("arXiv v{}", 1 + text::fnv(r.key) % 3),
            None => "Publisher PDF".into(),
        }
    } else {
        "camera-ready".into()
    };
    let sha = sha16(&primary);
    pdfs.insert(sha.clone(), primary);
    attachments.push(Attachment {
        sha,
        label: Some(label),
        pages: r.pdf_pages,
        primary: true,
        source_url: plan.url.clone().or_else(|| r.arxiv.map(|id| format!("https://arxiv.org/pdf/{id}"))),
        file_name: Some(format!("{}.pdf", r.key)),
        ..Default::default()
    });

    let highlights = plan
        .highlights
        .iter()
        .enumerate()
        .map(|(i, h)| Highlight {
            id: ulid_at(h.created, &format!("{}/hl/{i}", r.key)),
            color: h.color,
            kind: Default::default(),
            page: h.page,
            created: h.created,
            edited: h.edited,
            text: h.text.clone(),
            rects: rects.iter().filter(|(hi, _, _)| *hi == i).map(|(_, _, rect)| *rect).collect(),
            anchor: Some(anchors(&pages, i)),
            section: h.section.clone().or_else(|| section_of(&pages, i, h.page)),
            note: h.note.clone(),
            used_in: h.used_in.clone(),
            not_found: false,
        })
        .collect();

    PaperFile {
        schema: library::model::PAPER_SCHEMA,
        citekey: r.key.into(),
        title: r.title.into(),
        authors: r.authors.clone(),
        year: Some(r.year),
        venue: Some(r.venue.into()),
        entry_type: r.entry_type.into(),
        doi: r.doi.map(Into::into),
        arxiv: r.arxiv.map(Into::into),
        url: plan.url.or_else(|| match (r.doi, r.arxiv) {
            (Some(d), _) => Some(format!("https://doi.org/{d}")),
            (None, Some(a)) => Some(format!("https://arxiv.org/abs/{a}")),
            _ => None,
        }),
        pages: r.pages.map(Into::into),
        abstract_text: Some(plan.abstract_text),
        collections: plan.collections,
        added: plan.added,
        needs_review: false,
        bibtex_extra: plan.bibtex_extra,
        attachments,
        reading: plan.reading,
        highlights,
        extra: Default::default(),
    }
}

/// The 02A paper note as its own note file (`notes/papers/<citekey>.md`), if it has
/// content. The note is Notes-area data (Issue 4c), not part of the paper TOML.
pub fn paper_note_file(r: &Row, note: &PaperNote) -> Option<(String, String)> {
    if note.is_empty() {
        return None;
    }
    let at = note.edited.unwrap_or_else(|| at_utc(2026, 11, 5, 8, 0));
    let meta = NoteMeta {
        id: ulid_at(at, &format!("paper-note/{}", r.key)),
        title: author_year(r),
        kind: NoteKind::Paper,
        paper: Some(r.key.into()),
        page: None,
        highlight: None,
        pinned: false,
        tags: Vec::new(),
        created: at,
        updated: at,
        links: Vec::new(),
        headline: note.headline.clone(),
        relevance: note.relevance,
        questions: note.questions.clone(),
        extra: Default::default(),
    };
    let body = note.summary.clone().unwrap_or_default();
    Some((PaperNote::rel_path(r.key), NoteFile { meta, body }.to_text()))
}

/// A default plan: generated abstract, no highlights, unread.
pub fn default_plan(r: &Row, added: DateTime<Utc>) -> PaperPlan {
    PaperPlan {
        added,
        collections: Vec::new(),
        reading: Reading::default(),
        abstract_text: text::abstract_for(r.key, r.title),
        highlights: Vec::new(),
        note: Default::default(),
        bibtex_extra: BTreeMap::new(),
        url: None,
        custom_pages: BTreeMap::new(),
        versions: Vec::new(),
    }
}

/// `n` generated highlights spread over pages `1..=last_page` (page 0 rarely),
/// created between `from` and `to`.
pub fn generated_highlights(
    key: &str,
    n: usize,
    last_page: u32,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    note_pct: u64,
) -> Vec<HlSpec> {
    let mut r = Rng::of(&format!("{key}/highlights"));
    let span = (to - from).num_minutes().max(60);
    let mut out: Vec<HlSpec> = (0..n)
        .map(|i| {
            let page = if last_page == 0 { 0 } else { 1 + (r.below(last_page as u64) as u32) };
            let color = match r.below(100) {
                0..=49 => HighlightColor::Yellow,
                50..=69 => HighlightColor::Green,
                70..=87 => HighlightColor::Blue,
                _ => HighlightColor::Pink,
            };
            let note = r.chance(note_pct).then(|| text::highlight_note(key, i));
            HlSpec {
                page,
                text: text::highlight_sentence(key, i),
                color,
                note,
                created: from + Duration::minutes(r.below(span as u64) as i64),
                edited: None,
                used_in: Vec::new(),
                section: None,
            }
        })
        .collect();
    // Created in reading order (by page), like a real read-through.
    let mut times: Vec<DateTime<Utc>> = out.iter().map(|h| h.created).collect();
    times.sort();
    out.sort_by_key(|h| h.page);
    for (h, t) in out.iter_mut().zip(times) {
        h.created = t;
    }
    out
}

/// The research fixtures were authored against the Issue 1–3 demo clock (5 Nov,
/// 10:00 UTC). Issue 4 moved `SEED_NOW` to 13:36 UTC (05A), so every authored time
/// moves by the same 3 h 36 min and all relative labels ("2h ago", "4d") stay as they were.
pub const CLOCK_SHIFT_MINUTES: i64 = 3 * 60 + 36;

/// An authored research time (shifted by [`CLOCK_SHIFT_MINUTES`]).
pub fn utc(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Utc> {
    at_utc(y, m, d, h, min) + Duration::minutes(CLOCK_SHIFT_MINUTES)
}

/// An exact UTC time (not shifted; Issue 4 history and anything authored against 13:36).
pub fn at_utc(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(y, m, d, h, min, 0).single().expect("valid date")
}

/// Reading state shortcut. `page` is 0-based.
pub fn reading(
    state: ReadingState,
    page: u32,
    pages: u32,
    percent: Option<u32>,
    opened: Option<DateTime<Utc>>,
    secs: u64,
) -> Reading {
    let percent = percent.unwrap_or_else(|| ((page + 1) * 100 / pages.max(1)).min(100));
    Reading { state, page, max_page: page, percent, last_opened: opened, seconds_read: secs, queue_position: None }
}

#[cfg(test)]
mod tests;
