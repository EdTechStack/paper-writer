//! Browser items (Issue 14): one paper handed over by the extension's panel.
//!
//! Entry order (W5): pasted BibTeX as it is; pasted DOI/title; DOI/arXiv id from the
//! page through our lookup; the page's own title, authors and year (marked "Check
//! details"); the PDF's text. The browser's PDF is used first; if there is none, the
//! usual free open-access search runs.
//!
//! A paper that exists without a PDF gets the PDF (`PdfAdded`); a paper that already
//! has one keeps it (`AlreadyThere`). If the PDF's own DOI differs from the entry's,
//! the PDF is not joined: it becomes its own paper and the result says so.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use pdf::PdfInfo;
use tw_core::{AppError, AppResult};

use super::bibtex_file;
use super::meta::{AuthorEvidence, Meta, clean_text, norm_title, split_name};
use super::parse::{self, Query};
use super::pipeline::{
    ItemOptions, Pipeline, authors_from_meta, blocking, meta_of_paper, paper_from_meta, pdf_info, verify_pdf,
};
use super::resolve::{Hints, MAX_PDF_BYTES, Resolution};
use super::types::MetadataSource;
use crate::dto;
use crate::model::{Author, PaperFile};
use crate::service::{Added, LibraryService, PdfJoin, file_name_of, normalize_arxiv, normalize_doi};

pub const CHECK_DETAILS: &str = "Check details";
pub const DIFFERENT_PAPER: &str = "This PDF belongs to a different paper.";
pub const COULD_NOT_DOWNLOAD: &str = "Couldn't download the PDF.";
pub const NOTHING_TO_SAVE: &str = "No paper found to save.";
pub const ENTRY_NOT_CHANGED: &str = "Already in your library. Its BibTeX was not changed.";
pub const PASTED_NOT_FOUND: &str = "No paper found for what you pasted.";

/// What the page says about its paper (protocol `PagePaper`, without protocol types).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BrowserPage {
    pub url: String,
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub year: Option<i32>,
    pub doi: Option<String>,
    pub arxiv: Option<String>,
    pub venue: Option<String>,
}

/// The PDF in the handover folder. `file_name` is only shown, never used as a path.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowserPdf {
    pub path: PathBuf,
    pub file_name: Option<String>,
    pub source_url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BrowserItem {
    pub page: Option<BrowserPage>,
    pub pasted: Option<String>,
    pub pdf: Option<BrowserPdf>,
}

/// What the panel shows about the written paper.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowserPaper {
    pub citekey: String,
    pub title: String,
    pub authors_short: String,
    pub year: Option<i32>,
    pub needs_review: bool,
    /// Title, authors, year, DOI or arXiv id is there. Otherwise "entry missing".
    pub has_entry: bool,
    pub has_pdf: bool,
    /// This request created the paper.
    pub created: bool,
}

impl BrowserPaper {
    fn of(paper: &PaperFile, created: bool) -> Self {
        BrowserPaper {
            citekey: paper.citekey.clone(),
            title: paper.title.clone(),
            authors_short: dto::authors_short(&paper.authors),
            year: paper.year,
            needs_review: paper.needs_review,
            has_entry: entry_present(paper),
            has_pdf: paper.primary_pdf().is_some(),
            created,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserOutcome {
    Added,
    PdfAdded,
    AlreadyThere,
}

/// One paper this item changed (for undo after a restart).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserContribution {
    pub citekey: String,
    pub paper_added: bool,
    /// sha16 of the PDF this item attached, if any.
    pub pdf_added: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BrowserDone {
    pub outcome: BrowserOutcome,
    pub message: Option<String>,
    pub paper: BrowserPaper,
    /// Only papers this request created or changed; main paper first.
    pub contributions: Vec<BrowserContribution>,
    /// An existing paper's entry was filled from the pasted BibTeX/query.
    pub paper_changed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BrowserSaveResult {
    Done(BrowserDone),
    /// Offline: nothing written, the request waits and is retried.
    Offline,
    Failed(String),
}

struct CheckedPdf {
    path: PathBuf,
    info: Option<PdfInfo>,
    sha16: String,
    doi: Option<String>,
    arxiv: Option<String>,
    display_name: Option<String>,
    source_url: Option<String>,
}

#[derive(Debug, Clone)]
enum EntrySource {
    Meta { meta: Meta, needs_review: bool },
    Paper(PaperFile),
}

struct ResolvedEntry {
    source: EntrySource,
    /// A note for the panel, e.g. more than one BibTeX entry was pasted.
    message: Option<String>,
}

enum EntryResolution {
    Entry(Box<ResolvedEntry>),
    Offline,
    Nothing,
    Failed(String),
}

enum Pasted {
    Entry(Box<ResolvedEntry>),
    Offline,
    Continue,
    Failed(String),
}

enum Separate {
    Done,
    Offline,
}

fn non_empty(s: &str) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// The paper can be cited. What a lookup or the user gave counts as it is; what we only read off
/// the page or the PDF (`needs_review`) counts when it has a title, an author and a year. A title
/// alone is not BibTeX: the panel then says so and asks for it.
pub fn entry_present(paper: &PaperFile) -> bool {
    !paper.title.trim().is_empty() && (!paper.needs_review || (!paper.authors.is_empty() && paper.year.is_some()))
}

fn pattern_of(opts: &ItemOptions) -> String {
    if opts.pattern.trim().is_empty() { crate::citekey::DEFAULT_PATTERN.to_string() } else { opts.pattern.clone() }
}

fn apply_collections(svc: &LibraryService, key: &str, collections: &[String]) -> AppResult<()> {
    if collections.is_empty() {
        return Ok(());
    }
    let known: Vec<String> = svc.collections()?.into_iter().map(|c| c.id).collect();
    let add: Vec<String> = collections.iter().filter(|c| known.contains(c)).cloned().collect();
    if !add.is_empty() {
        svc.set_collections(std::slice::from_ref(&key.to_string()), &add, &[])?;
    }
    Ok(())
}

fn find_existing(
    svc: &LibraryService,
    doi: Option<&str>,
    arxiv: Option<&str>,
    sha16: Option<&str>,
    title: &str,
) -> AppResult<Option<String>> {
    if let Some(k) = svc.find_duplicate(doi, arxiv, sha16)? {
        return Ok(Some(k));
    }
    svc.find_by_title(title)
}

fn page_authors(page: Option<&BrowserPage>) -> Vec<Author> {
    let Some(page) = page else { return Vec::new() };
    page.authors.iter().map(|a| a.trim()).filter(|a| !a.is_empty()).map(split_name).collect()
}

fn normalized_ids(doi: Option<&str>, arxiv: Option<&str>) -> (Option<String>, Option<String>) {
    let mut doi = doi.map(normalize_doi).filter(|d| !d.is_empty());
    let mut arxiv = arxiv.map(normalize_arxiv).filter(|a| !a.is_empty());
    if let Some(d) = doi.clone()
        && let Some(rest) = d.strip_prefix("10.48550/arxiv.")
    {
        doi = None;
        arxiv = Some(normalize_arxiv(rest));
    }
    (doi, arxiv)
}

fn merge_contribution(out: &mut Vec<BrowserContribution>, citekey: &str, paper_added: bool, pdf_added: Option<String>) {
    if let Some(c) = out.iter_mut().find(|c| c.citekey == citekey) {
        c.paper_added |= paper_added;
        if pdf_added.is_some() {
            c.pdf_added = pdf_added;
        }
        return;
    }
    out.push(BrowserContribution { citekey: citekey.to_string(), paper_added, pdf_added });
}

async fn check_pdf(pdf: &BrowserPdf) -> AppResult<CheckedPdf> {
    let path = pdf.path.clone();
    let display =
        pdf.file_name.as_deref().map(|n| file_name_of(std::path::Path::new(n))).filter(|n| !n.trim().is_empty());
    let source_url = pdf.source_url.clone().and_then(|u| non_empty(&u));
    let (info, sha16, doi, arxiv) = blocking(move || {
        let meta = std::fs::metadata(&path).map_err(|_| AppError::invalid("This file is not a PDF."))?;
        if !meta.is_file() || meta.len() > MAX_PDF_BYTES {
            return Err(AppError::invalid("This file is not a PDF."));
        }
        verify_pdf(&path).map_err(|_| AppError::invalid("This file is not a PDF."))?;
        let (_, sha16) = pdf::hash_file(&path)?;
        let info = pdf_info(&path)?;
        let doi = info.as_ref().and_then(|i| i.doi.clone()).map(|d| normalize_doi(&d)).filter(|d| !d.is_empty());
        let arxiv = info.as_ref().and_then(|i| i.arxiv.clone()).map(|a| normalize_arxiv(&a)).filter(|a| !a.is_empty());
        Ok((info, sha16, doi, arxiv))
    })
    .await?;
    Ok(CheckedPdf { path: pdf.path.clone(), info, sha16, doi, arxiv, display_name: display, source_url })
}

/// Fill an existing paper's entry from pasted BibTeX or a resolved query.
fn apply_entry(paper: &mut PaperFile, src: EntrySource) {
    match src {
        EntrySource::Meta { meta, .. } => {
            paper.title = meta.title;
            paper.authors = meta.authors;
            paper.year = meta.year;
            paper.venue = meta.venue;
            paper.entry_type = meta.entry_type;
            paper.doi = meta.doi;
            paper.arxiv = meta.arxiv;
            paper.url = meta.url;
            paper.pages = meta.pages;
            paper.abstract_text = meta.abstract_text;
            paper.bibtex_extra = meta.extra;
        }
        EntrySource::Paper(imported) => {
            paper.title = imported.title;
            paper.authors = imported.authors;
            paper.year = imported.year;
            paper.venue = imported.venue;
            paper.entry_type = imported.entry_type;
            paper.doi = imported.doi;
            paper.arxiv = imported.arxiv;
            paper.url = imported.url;
            paper.pages = imported.pages;
            paper.abstract_text = imported.abstract_text;
            paper.bibtex_extra = imported.bibtex_extra;
        }
    }
    paper.needs_review = false;
}

/// Does `title` (normalized) appear in the PDF's title or first pages? Titles with
/// four or more words match as a substring; shorter ones only as the exact candidate.
fn title_in_pdf(title: &str, pdf: &CheckedPdf) -> bool {
    let Some(info) = pdf.info.as_ref() else { return false };
    let wanted = norm_title(title);
    if wanted.is_empty() {
        return false;
    }
    let candidate = info.title_candidate.as_deref().or(info.meta_title.as_deref()).map(norm_title);
    if wanted.split_whitespace().count() >= 4 {
        let needle = format!(" {wanted} ");
        let pages = format!(" {} ", norm_title(&info.first_pages_text));
        let title_text = candidate.as_deref().map(|t| format!(" {t} ")).unwrap_or_default();
        pages.contains(&needle) || title_text.contains(&needle)
    } else {
        candidate.as_deref() == Some(wanted.as_str())
    }
}

/// A PDF belongs to a different paper when its DOI differs and neither an agreeing
/// arXiv id nor the paper's title in the PDF says it is the same work (preprint and
/// journal versions, or a DOI quoted from a reference).
fn pdf_conflicts(paper: &PaperFile, pdf: &CheckedPdf) -> bool {
    if title_in_pdf(&paper.title, pdf) {
        return false;
    }
    let doi_agrees = match (paper.doi.as_deref().map(normalize_doi), pdf.doi.as_deref()) {
        (Some(a), Some(b)) if !a.is_empty() && !b.is_empty() => Some(a.as_str() == b),
        _ => None,
    };
    if doi_agrees == Some(true) {
        return false;
    }
    let arxiv_agrees = match (paper.arxiv.as_deref().map(normalize_arxiv), pdf.arxiv.as_deref()) {
        (Some(a), Some(b)) if !a.is_empty() && !b.is_empty() => Some(a.as_str() == b),
        _ => None,
    };
    if arxiv_agrees == Some(true) {
        return false;
    }
    doi_agrees == Some(false) || arxiv_agrees == Some(false)
}

async fn resolve_pasted(pipeline: &Pipeline, pasted: &str, page_authors: &[Author], opts: &ItemOptions) -> Pasted {
    let now = opts.now.unwrap_or_else(Utc::now);
    match parse::classify(pasted) {
        Query::Bibtex(text) => {
            let root = pipeline.root.clone();
            let parsed = blocking(move || {
                let (papers, failed) = bibtex_file::papers_from_bib_text(&text, &root, now);
                let total = papers.len() + failed.len();
                Ok(papers.into_iter().next().map(|mut p| {
                    if p.paper.added == DateTime::<Utc>::UNIX_EPOCH {
                        p.paper.added = now;
                    }
                    (p.paper, total)
                }))
            })
            .await;
            match parsed {
                Ok(Some((paper, total))) => Pasted::Entry(Box::new(ResolvedEntry {
                    source: EntrySource::Paper(paper),
                    message: (total > 1).then(|| format!("Only the first of {total} BibTeX entries was added.")),
                })),
                Ok(None) => Pasted::Failed("This BibTeX doesn't parse.".into()),
                Err(e) => Pasted::Failed(e.message),
            }
        }
        Query::Doi(doi) => {
            let resolution = pipeline.resolver.resolve(Hints::doi(&doi)).await;
            pasted_resolution(resolution)
        }
        Query::Arxiv(id) => {
            let resolution = pipeline.resolver.resolve(Hints::arxiv(&id)).await;
            pasted_resolution(resolution)
        }
        Query::Title(title) => {
            let evidence =
                if page_authors.is_empty() { AuthorEvidence::None } else { AuthorEvidence::Names(page_authors) };
            let resolution = pipeline.resolver.resolve(Hints::title(&title, evidence)).await;
            pasted_resolution(resolution)
        }
        Query::Invalid => Pasted::Continue,
    }
}

fn pasted_resolution(resolution: Resolution) -> Pasted {
    match resolution {
        Resolution::Found(meta) => Pasted::Entry(Box::new(ResolvedEntry {
            source: EntrySource::Meta { meta: *meta, needs_review: false },
            message: None,
        })),
        Resolution::Offline => Pasted::Offline,
        Resolution::NotFound => Pasted::Continue,
    }
}

async fn resolve_entry(
    pipeline: &Pipeline,
    input: &BrowserItem,
    pdf: Option<&CheckedPdf>,
    opts: &ItemOptions,
) -> EntryResolution {
    let authors = page_authors(input.page.as_ref());
    // 1 + 2: pasted BibTeX as it is, or pasted DOI/arXiv/title through the lookup.
    if let Some(pasted) = input.pasted.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
        match resolve_pasted(pipeline, pasted, &authors, opts).await {
            Pasted::Entry(src) => return EntryResolution::Entry(src),
            Pasted::Offline => return EntryResolution::Offline,
            Pasted::Failed(msg) => return EntryResolution::Failed(msg),
            Pasted::Continue => {}
        }
    }
    let (page_doi, page_arxiv) =
        input.page.as_ref().map(|p| normalized_ids(p.doi.as_deref(), p.arxiv.as_deref())).unwrap_or((None, None));
    // 3: DOI/arXiv id from the page through our lookup. Offline keeps the item waiting
    // instead of writing the page's own data.
    if page_doi.is_some() || page_arxiv.is_some() {
        let hints = Hints {
            doi: page_doi.as_deref(),
            arxiv: page_arxiv.as_deref(),
            title: None,
            authors: AuthorEvidence::None,
            verify_text: None,
        };
        match pipeline.resolver.resolve(hints).await {
            Resolution::Found(meta) => {
                return EntryResolution::Entry(Box::new(ResolvedEntry {
                    source: EntrySource::Meta { meta: *meta, needs_review: false },
                    message: None,
                }));
            }
            Resolution::Offline => return EntryResolution::Offline,
            Resolution::NotFound => {}
        }
    }
    // 4: the page's own title, authors and year, marked "Check details".
    if let Some(page) = &input.page {
        let title = page.title.as_deref().map(clean_text).filter(|t| !t.trim().is_empty());
        if let Some(title) = title {
            let mut meta = Meta::new(MetadataSource::Bibtex, title);
            meta.authors = authors;
            meta.year = page.year;
            meta.venue = page.venue.as_deref().and_then(non_empty);
            meta.url = non_empty(&page.url);
            meta.doi = page_doi;
            meta.arxiv = page_arxiv;
            // A page that only knows the title: the PDF's text may lead to the real entry.
            if (meta.authors.is_empty() || meta.year.is_none())
                && let Some(pdf) = pdf
                && let EntryResolution::Entry(found) = resolve_pdf_entry(pipeline, pdf).await
                && matches!(found.source, EntrySource::Meta { needs_review: false, .. })
            {
                return EntryResolution::Entry(found);
            }
            return EntryResolution::Entry(Box::new(ResolvedEntry {
                source: EntrySource::Meta { meta, needs_review: true },
                message: None,
            }));
        }
    }
    // 5: the PDF's text.
    if let Some(pdf) = pdf {
        return resolve_pdf_entry(pipeline, pdf).await;
    }
    EntryResolution::Nothing
}

async fn resolve_pdf_entry(pipeline: &Pipeline, pdf: &CheckedPdf) -> EntryResolution {
    let info = pdf.info.as_ref();
    let title = info
        .and_then(|i| i.title_candidate.clone().or_else(|| i.meta_title.clone()))
        .filter(|t| t.split_whitespace().count() >= 2);
    let text = info
        .map(|i| format!("{}\n{}", i.meta_author.clone().unwrap_or_default(), i.first_pages_text))
        .unwrap_or_default();
    let mut hints = Hints {
        doi: pdf.doi.as_deref(),
        arxiv: pdf.arxiv.as_deref(),
        title: title.as_deref(),
        authors: if text.trim().is_empty() { AuthorEvidence::None } else { AuthorEvidence::Text(&text) },
        verify_text: info.map(|i| i.first_pages_text.as_str()).filter(|t| !t.trim().is_empty()),
    };
    if matches!(hints.authors, AuthorEvidence::None) {
        hints.title = None;
    }
    match pipeline.resolver.resolve(hints).await {
        Resolution::Found(mut meta) => {
            if meta.arxiv.is_none() {
                meta.arxiv = pdf.arxiv.clone();
            }
            EntryResolution::Entry(Box::new(ResolvedEntry {
                source: EntrySource::Meta { meta: *meta, needs_review: false },
                message: None,
            }))
        }
        Resolution::Offline => EntryResolution::Offline,
        Resolution::NotFound => {
            let mut meta = Meta::new(MetadataSource::Pdf, title.unwrap_or_default());
            meta.authors = info.and_then(|i| i.meta_author.as_deref()).map(authors_from_meta).unwrap_or_default();
            meta.doi = pdf.doi.clone();
            meta.arxiv = pdf.arxiv.clone();
            let has_something =
                !meta.title.trim().is_empty() || !meta.authors.is_empty() || meta.doi.is_some() || meta.arxiv.is_some();
            EntryResolution::Entry(Box::new(ResolvedEntry {
                source: EntrySource::Meta { meta, needs_review: has_something },
                message: None,
            }))
        }
    }
}

impl Pipeline {
    /// Save one browser item: write/find the paper, call `on_paper` (the panel's
    /// `working` state), then attach the browser PDF or run the free open-access search.
    pub async fn browser_save(
        &self,
        input: &BrowserItem,
        opts: &ItemOptions,
        known: Option<&str>,
        item_added_paper: bool,
        on_paper: &mut (dyn FnMut(&BrowserPaper) + Send),
    ) -> BrowserSaveResult {
        match self.browser_save_inner(input, opts, known, item_added_paper, on_paper).await {
            Ok(result) => result,
            Err(e) => BrowserSaveResult::Failed(e.message),
        }
    }

    async fn browser_save_inner(
        &self,
        input: &BrowserItem,
        opts: &ItemOptions,
        known: Option<&str>,
        item_added_paper: bool,
        on_paper: &mut (dyn FnMut(&BrowserPaper) + Send),
    ) -> AppResult<BrowserSaveResult> {
        let now = opts.now.unwrap_or_else(Utc::now);
        let pdf = match &input.pdf {
            Some(p) => match check_pdf(p).await {
                Ok(c) => Some(c),
                Err(e) => return Ok(BrowserSaveResult::Failed(e.message)),
            },
            None => None,
        };
        let root = self.root.clone();
        let known_paper = match known {
            Some(k) => {
                let root = root.clone();
                let k = k.to_string();
                blocking(move || Ok(LibraryService::new(&root).paper(&k).ok())).await?
            }
            None => None,
        };
        let mut paper_changed = false;
        let mut pasted_ignored = false;
        let (citekey, created, paper, mut message) = if let Some(mut paper) = known_paper {
            // A pasted entry on a paper this item added replaces ours (cite key stays).
            // On a paper that was there before, nothing is replaced.
            let pasted = input.pasted.as_deref().map(str::trim).filter(|p| !p.is_empty());
            let mut entry_message = None;
            let mut pasted_missing = false;
            if let Some(pasted) = pasted {
                if item_added_paper {
                    let authors = page_authors(input.page.as_ref());
                    match resolve_pasted(self, pasted, &authors, opts).await {
                        Pasted::Entry(res) => {
                            let ResolvedEntry { source, message } = *res;
                            let root = root.clone();
                            let key = paper.citekey.clone();
                            paper = blocking(move || {
                                let svc = LibraryService::new(&root);
                                let (p, _) = svc.update(&key, |p| {
                                    apply_entry(p, source);
                                    Ok(())
                                })?;
                                Ok(p)
                            })
                            .await?;
                            paper_changed = true;
                            entry_message = message;
                        }
                        Pasted::Offline => return Ok(BrowserSaveResult::Offline),
                        Pasted::Failed(msg) => return Ok(BrowserSaveResult::Failed(msg)),
                        Pasted::Continue => pasted_missing = true,
                    }
                } else {
                    pasted_ignored = true;
                }
            }
            let message = if pasted_missing {
                Some(PASTED_NOT_FOUND.to_string())
            } else if let Some(message) = entry_message {
                Some(message)
            } else {
                (paper.needs_review && entry_present(&paper)).then(|| CHECK_DETAILS.to_string())
            };
            (paper.citekey.clone(), false, paper, message)
        } else {
            let entry = match resolve_entry(self, input, pdf.as_ref(), opts).await {
                EntryResolution::Entry(e) => *e,
                EntryResolution::Offline => return Ok(BrowserSaveResult::Offline),
                EntryResolution::Failed(msg) => return Ok(BrowserSaveResult::Failed(msg)),
                EntryResolution::Nothing => return Ok(BrowserSaveResult::Failed(NOTHING_TO_SAVE.into())),
            };
            let ResolvedEntry { source: entry_source, message: entry_message } = entry;
            let pasted = input.pasted.as_deref().map(str::trim).is_some_and(|p| !p.is_empty());
            let pdf_sha = pdf.as_ref().map(|p| p.sha16.clone());
            let root = root.clone();
            let opts = opts.clone();
            let (key, created, paper) = blocking(move || {
                let svc = LibraryService::new(&root);
                let pattern = pattern_of(&opts);
                let (mut paper, needs_review) = match entry_source {
                    EntrySource::Meta { meta, needs_review } => (paper_from_meta(&meta, now), needs_review),
                    EntrySource::Paper(paper) => (paper, false),
                };
                if let Some(k) =
                    find_existing(&svc, paper.doi.as_deref(), paper.arxiv.as_deref(), pdf_sha.as_deref(), &paper.title)?
                {
                    return Ok((k.clone(), false, svc.paper(&k)?));
                }
                if paper.added == DateTime::<Utc>::UNIX_EPOCH {
                    paper.added = now;
                }
                paper.needs_review = needs_review;
                match svc.add_paper_with(paper, None, &pattern)? {
                    Added::Added { citekey } => {
                        apply_collections(&svc, &citekey, &opts.collections)?;
                        let paper = svc.paper(&citekey)?;
                        Ok((citekey.clone(), true, paper))
                    }
                    Added::Duplicate { citekey } => {
                        let paper = svc.paper(&citekey)?;
                        Ok((citekey.clone(), false, paper))
                    }
                }
            })
            .await?;
            let message = entry_message
                .or_else(|| (paper.needs_review && entry_present(&paper)).then(|| CHECK_DETAILS.to_string()));
            if pasted && !created {
                pasted_ignored = true;
            }
            (key, created, paper, message)
        };

        on_paper(&BrowserPaper::of(&paper, created));

        let mut contributions: Vec<BrowserContribution> = Vec::new();
        if created {
            merge_contribution(&mut contributions, &citekey, true, None);
        }
        let mut outcome =
            if created || item_added_paper { BrowserOutcome::Added } else { BrowserOutcome::AlreadyThere };
        let mut pdf_ok = paper.primary_pdf().is_some();

        let mut conflict = false;
        if let Some(pdf) = pdf.as_ref() {
            conflict = pdf_conflicts(&paper, pdf);
            if conflict {
                let (separate, added) = self.save_separate_pdf(pdf, opts, &citekey).await?;
                match separate {
                    Separate::Offline => return Ok(BrowserSaveResult::Offline),
                    Separate::Done => {}
                }
                contributions.extend(added);
                message = Some(DIFFERENT_PAPER.to_string());
            } else if paper.primary_pdf().is_none() {
                let root = root.clone();
                let key = citekey.clone();
                let p = pdf.clone_for_call();
                let join = blocking(move || LibraryService::new(&root).add_pdf_to_paper(&key, &p.0, p.1, p.2)).await?;
                match join {
                    PdfJoin::Added { sha } => {
                        pdf_ok = true;
                        merge_contribution(&mut contributions, &citekey, false, Some(sha));
                        if !created {
                            outcome = BrowserOutcome::PdfAdded;
                        }
                    }
                    PdfJoin::AlreadyHasPdf => {
                        pdf_ok = true;
                    }
                }
            } else {
                pdf_ok = true;
            }
        } else if paper.primary_pdf().is_none() && opts.fetch_open_access {
            let meta = meta_of_paper(&paper);
            match self.fetch_pdf(&meta).await {
                Ok(Some((path, _, url))) => {
                    let root = root.clone();
                    let key = citekey.clone();
                    let path2 = path.clone();
                    let display = Some(file_name_of(&path2));
                    let join = blocking(move || {
                        let svc = LibraryService::new(&root);
                        let result = svc.add_pdf_to_paper(&key, &path2, Some(url), display);
                        let _ = std::fs::remove_file(&path2);
                        result
                    })
                    .await?;
                    match join {
                        PdfJoin::Added { sha } => {
                            pdf_ok = true;
                            merge_contribution(&mut contributions, &citekey, false, Some(sha));
                            if !created {
                                outcome = BrowserOutcome::PdfAdded;
                            }
                        }
                        PdfJoin::AlreadyHasPdf => {
                            pdf_ok = true;
                        }
                    }
                }
                Ok(None) => {}
                Err(_) => {
                    if message.is_none() {
                        message = Some(COULD_NOT_DOWNLOAD.to_string());
                    }
                }
            }
        }

        if pasted_ignored && !conflict {
            message = Some(ENTRY_NOT_CHANGED.to_string());
        }
        let root = root.clone();
        let key = citekey.clone();
        let paper = blocking(move || LibraryService::new(&root).paper(&key)).await?;
        let mut facts = BrowserPaper::of(&paper, created);
        facts.has_pdf = pdf_ok || facts.has_pdf;
        Ok(BrowserSaveResult::Done(BrowserDone { outcome, message, paper: facts, contributions, paper_changed }))
    }

    /// The PDF's own DOI differs from the entry's: do not join it. It becomes its own
    /// paper (or gets added to the paper it already belongs to).
    async fn save_separate_pdf(
        &self,
        pdf: &CheckedPdf,
        opts: &ItemOptions,
        main_key: &str,
    ) -> AppResult<(Separate, Vec<BrowserContribution>)> {
        let (meta, needs_review) = match resolve_pdf_entry(self, pdf).await {
            EntryResolution::Entry(boxed) => match boxed.source.clone() {
                EntrySource::Meta { meta, needs_review } => (meta, needs_review),
                EntrySource::Paper(p) => (meta_of_paper(&p), false),
            },
            EntryResolution::Offline => return Ok((Separate::Offline, Vec::new())),
            EntryResolution::Failed(_) | EntryResolution::Nothing => {
                let mut meta = Meta::new(MetadataSource::Pdf, String::new());
                meta.doi = pdf.doi.clone();
                meta.arxiv = pdf.arxiv.clone();
                (meta, false)
            }
        };
        let now = opts.now.unwrap_or_else(Utc::now);
        let root = self.root.clone();
        let opts = opts.clone();
        let sha16 = pdf.sha16.clone();
        let pdf = pdf.clone_for_call();
        let main_key = main_key.to_string();
        let added = blocking(move || {
            let svc = LibraryService::new(&root);
            let pattern = pattern_of(&opts);
            let mut added = Vec::new();
            if let Some(existing) =
                find_existing(&svc, meta.doi.as_deref(), meta.arxiv.as_deref(), Some(&sha16), &meta.title)?
            {
                if existing == main_key {
                    return Ok(added);
                }
                let paper = svc.paper(&existing)?;
                if paper.primary_pdf().is_none()
                    && let PdfJoin::Added { sha } =
                        svc.add_pdf_to_paper(&existing, &pdf.0, pdf.1.clone(), pdf.2.clone())?
                {
                    merge_contribution(&mut added, &existing, false, Some(sha));
                }
                return Ok(added);
            }
            let mut paper = paper_from_meta(&meta, now);
            paper.needs_review = needs_review;
            match svc.add_paper_with(paper, None, &pattern)? {
                Added::Added { citekey } => {
                    apply_collections(&svc, &citekey, &opts.collections)?;
                    match svc.add_pdf_to_paper(&citekey, &pdf.0, pdf.1.clone(), pdf.2.clone())? {
                        PdfJoin::Added { sha } => {
                            merge_contribution(&mut added, &citekey, true, Some(sha));
                        }
                        PdfJoin::AlreadyHasPdf => {
                            merge_contribution(&mut added, &citekey, true, None);
                        }
                    }
                }
                Added::Duplicate { citekey } => {
                    if citekey != main_key {
                        let paper = svc.paper(&citekey)?;
                        if paper.primary_pdf().is_none()
                            && let PdfJoin::Added { sha } = svc.add_pdf_to_paper(&citekey, &pdf.0, pdf.1, pdf.2)?
                        {
                            merge_contribution(&mut added, &citekey, false, Some(sha));
                        }
                    }
                }
            }
            Ok(added)
        })
        .await?;
        Ok((Separate::Done, added))
    }
}

impl CheckedPdf {
    /// Path, source URL and display name for the blocking join calls.
    fn clone_for_call(&self) -> (PathBuf, Option<String>, Option<String>) {
        (self.path.clone(), self.source_url.clone(), self.display_name.clone())
    }
}
