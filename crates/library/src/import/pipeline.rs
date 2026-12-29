//! One import item through §2.2: ingest (hash, dedupe) → extract (`pdf`) → resolve →
//! open-access PDF → write (cite key, collections). Blocking disk/PDFium work runs on
//! `spawn_blocking`; the caller (`crates/app` services/import) runs items on a pool of 4,
//! reports progress, indexes the result and requeues `Offline` items.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use pdf::{PdfEngine, PdfInfo};
use tw_core::{AppError, AppResult};

use super::meta::{AuthorEvidence, Meta, split_name};
use super::parse::Query;
use super::resolve::{Hints, Resolution, Resolver, is_pdf_file};
use super::types::{LookupCandidate, LookupStatus, PdfAvailability};
use super::{ImportedPaper, SourceAnnotation};
use crate::model::{Attachment, PaperFile};
use crate::service::{Added, LibraryService};
use crate::{dto, model::Author};

/// What one pending row imports.
#[derive(Debug, Clone)]
pub enum ItemInput {
    /// A dropped/chosen PDF.
    Pdf(PathBuf),
    /// A DOI, arXiv id or title (paste, 01C).
    Query(Query),
    /// Metadata already resolved by the 01C lookup (+ the PDF it downloaded and its URL).
    Resolved { meta: Box<Meta>, pdf: Option<PathBuf>, source_url: Option<String> },
    /// BibTeX / Zotero: written as given.
    Imported(Box<ImportedPaper>),
}

impl ItemInput {
    /// File name, DOI or arXiv id as given (pending row label).
    pub fn label(&self) -> String {
        match self {
            ItemInput::Pdf(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            ItemInput::Query(q) => q.label(),
            ItemInput::Resolved { meta, .. } => meta.title.clone(),
            ItemInput::Imported(p) => p.label.clone(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ItemOptions {
    /// Settings › Citations pattern.
    pub pattern: String,
    /// Settings › Library & PDFs "Fetch open-access PDFs automatically".
    pub fetch_open_access: bool,
    /// Our collection ids every item joins (01C collection, To Read queue).
    pub collections: Vec<String>,
    /// 01C pencil: the key the user typed.
    pub citekey: Option<String>,
    /// Source collection id → our collection id ("Import collections as collections").
    pub collection_map: HashMap<String, String>,
    pub import_annotations: bool,
    pub now: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Added {
        citekey: String,
        /// "Couldn't download the PDF", "Check details" …
        message: Option<String>,
    },
    /// "Already in library".
    Duplicate {
        citekey: String,
    },
    /// No network: retry later (the item keeps its input).
    Offline,
    Failed(String),
}

pub struct Pipeline {
    pub root: PathBuf,
    pub resolver: Arc<Resolver>,
    /// Where open-access PDFs are downloaded before they are stored.
    pub tmp_dir: PathBuf,
}

pub(super) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> AppResult<T> + Send + 'static) -> AppResult<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| AppError::internal("Background task failed").with_detail(e.to_string()))?
}

fn engine_missing(e: &AppError) -> bool {
    e.message.contains("not available")
}

/// PDF info, or `None` when PDFium is not available (import still works from the file name).
pub fn pdf_info(path: &Path) -> AppResult<Option<PdfInfo>> {
    match PdfEngine::global().info(path) {
        Ok(i) => Ok(Some(i)),
        Err(e) if engine_missing(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

/// `%PDF-` + PDFium can open it (PDFium missing: magic only). Returns the page count if known.
pub fn verify_pdf(path: &Path) -> AppResult<Option<u32>> {
    if !is_pdf_file(path) {
        return Err(AppError::invalid("This file is not a PDF"));
    }
    match PdfEngine::global().validate(path) {
        Ok(n) => Ok(Some(n)),
        Err(e) if engine_missing(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Paper from resolved metadata.
pub fn paper_from_meta(meta: &Meta, now: DateTime<Utc>) -> PaperFile {
    let mut p = PaperFile::new("", now);
    meta.apply_to(&mut p);
    p
}

/// "Abernathy, Dario; Ferraro, Sven" / "Dario Abernathy and Sven Ferraro" / "A, B, C".
pub(super) fn authors_from_meta(s: &str) -> Vec<Author> {
    let s = s.trim();
    if s.is_empty() {
        return Vec::new();
    }
    let parts: Vec<&str> = if s.contains(';') {
        s.split(';').collect()
    } else if s.contains(" and ") {
        s.split(" and ").flat_map(|p| p.split(", ")).collect()
    } else if s.matches(',').count() >= 2 || !s.contains(',') {
        s.split(',').collect()
    } else {
        vec![s]
    };
    // PDFs name authors like "()" or "-": a name has a letter.
    parts.into_iter().map(str::trim).filter(|p| p.chars().any(char::is_alphabetic)).map(split_name).collect()
}

/// What a PDF says about itself when no resolver knows it (marked `needs_review`).
fn paper_from_pdf(info: Option<&PdfInfo>, path: &Path, now: DateTime<Utc>) -> PaperFile {
    let mut p = PaperFile::new("", now);
    let stem = path.file_stem().map(|s| s.to_string_lossy().replace(['_', '-'], " ")).unwrap_or_default();
    let title = info
        .and_then(|i| i.title_candidate.clone().or_else(|| i.meta_title.clone()))
        .filter(|t| t.split_whitespace().count() >= 2)
        .unwrap_or(stem);
    p.title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some(i) = info {
        p.authors = i.meta_author.as_deref().map(authors_from_meta).unwrap_or_default();
        p.doi = i.doi.clone();
        p.arxiv = i.arxiv.clone();
    }
    p.needs_review = true;
    p
}

impl Pipeline {
    fn svc(&self) -> LibraryService {
        LibraryService::new(&self.root)
    }

    /// Run one item. Never panics on bad input: errors become [`Outcome::Failed`].
    pub async fn process(&self, input: &ItemInput, opts: &ItemOptions) -> Outcome {
        let result = match input {
            ItemInput::Pdf(path) => self.pdf(path, opts).await,
            ItemInput::Query(q) => self.query(q, opts).await,
            ItemInput::Resolved { meta, pdf, source_url } => {
                self.resolved((**meta).clone(), pdf.clone(), opts, source_url.clone()).await
            }
            ItemInput::Imported(p) => self.imported((**p).clone(), opts).await,
        };
        result.unwrap_or_else(|e| Outcome::Failed(e.message))
    }

    async fn pdf(&self, path: &Path, opts: &ItemOptions) -> AppResult<Outcome> {
        let root = self.root.clone();
        let p = path.to_path_buf();
        // Ingest: verify, hash, dedupe by hash; extract.
        let (dup, info) = blocking(move || {
            if !p.is_file() {
                return Err(AppError::not_found("File not found").with_detail(p.display().to_string()));
            }
            verify_pdf(&p)?;
            let (_, sha) = pdf::hash_file(&p)?;
            let svc = LibraryService::new(&root);
            if let Some(k) = svc.find_duplicate(None, None, Some(&sha))? {
                return Ok((Some(k), None));
            }
            let info = pdf_info(&p)?;
            // An arXiv file name ("9912.11370v1.pdf") identifies the paper when its text doesn't.
            let from_name = p.file_stem().and_then(|s| pdf::detect_arxiv(&s.to_string_lossy()));
            let (doi, arxiv) = match &info {
                Some(i) => (i.doi.clone(), i.arxiv.clone().or(from_name)),
                None => (None, from_name),
            };
            let dup = svc.find_duplicate(doi.as_deref(), arxiv.as_deref(), None)?;
            let info = info.map(|mut i| {
                i.arxiv = i.arxiv.or(arxiv.clone());
                i
            });
            Ok((dup, Some((info, arxiv))))
        })
        .await?;
        if let Some(citekey) = dup {
            return Ok(Outcome::Duplicate { citekey });
        }
        let (info, arxiv) = info.expect("set when not a duplicate");
        let title = info.as_ref().and_then(|i| i.title_candidate.clone().or_else(|| i.meta_title.clone()));
        let text = info
            .as_ref()
            .map(|i| format!("{}\n{}", i.meta_author.clone().unwrap_or_default(), i.first_pages_text))
            .unwrap_or_default();
        let hints = Hints {
            doi: info.as_ref().and_then(|i| i.doi.as_deref()),
            arxiv: arxiv.as_deref().or(info.as_ref().and_then(|i| i.arxiv.as_deref())),
            title: title.as_deref(),
            authors: if text.trim().is_empty() { AuthorEvidence::None } else { AuthorEvidence::Text(&text) },
            verify_text: info.as_ref().map(|i| i.first_pages_text.as_str()).filter(|t| !t.trim().is_empty()),
        };
        // A PDF without text gives no author evidence: then a title match is not trusted.
        let hints = if matches!(hints.authors, AuthorEvidence::None) { Hints { title: None, ..hints } } else { hints };
        let now = opts.now.unwrap_or_else(Utc::now);
        let paper = match self.resolver.resolve(hints).await {
            Resolution::Found(meta) => {
                let mut p = paper_from_meta(&meta, now);
                // Keep ids the PDF told us about.
                if p.arxiv.is_none() {
                    p.arxiv = arxiv.clone();
                }
                p
            }
            Resolution::Offline => return Ok(Outcome::Offline),
            Resolution::NotFound => paper_from_pdf(info.as_ref(), path, now),
        };
        let review = paper.needs_review;
        let out = self.write(paper, vec![path.to_path_buf()], Vec::new(), opts, None).await?;
        Ok(match out {
            Outcome::Added { citekey, .. } if review => {
                Outcome::Added { citekey, message: Some("Check details".into()) }
            }
            o => o,
        })
    }

    async fn query(&self, q: &Query, opts: &ItemOptions) -> AppResult<Outcome> {
        let (doi, arxiv) = match q {
            Query::Doi(d) => (Some(d.clone()), None),
            Query::Arxiv(a) => (None, Some(a.clone())),
            Query::Title(_) => (None, None),
            Query::Bibtex(text) => return self.bibtex_text(text, opts).await,
            Query::Invalid => return Ok(Outcome::Failed("Not a DOI, arXiv link or title".into())),
        };
        let root = self.root.clone();
        let (d2, a2) = (doi.clone(), arxiv.clone());
        if let Some(citekey) =
            blocking(move || LibraryService::new(&root).find_duplicate(d2.as_deref(), a2.as_deref(), None)).await?
        {
            return Ok(Outcome::Duplicate { citekey });
        }
        let hints = match q {
            Query::Doi(d) => Hints::doi(d),
            Query::Arxiv(a) => Hints::arxiv(a),
            Query::Title(t) => Hints::title(t, AuthorEvidence::None),
            _ => unreachable!(),
        };
        match self.resolver.resolve(hints).await {
            Resolution::Found(meta) => self.resolved(*meta, None, opts, None).await,
            Resolution::Offline => Ok(Outcome::Offline),
            Resolution::NotFound => Ok(Outcome::Failed("No match: add manually".into())),
        }
    }

    /// Pasted BibTeX text: every entry is written (first key reported).
    async fn bibtex_text(&self, text: &str, opts: &ItemOptions) -> AppResult<Outcome> {
        let (papers, failed) =
            super::bibtex_file::papers_from_bib_text(text, &self.root, opts.now.unwrap_or_else(Utc::now));
        let mut first = None;
        let mut dups = 0;
        for p in papers {
            match self.imported(p, opts).await? {
                Outcome::Added { citekey, .. } => {
                    first.get_or_insert(citekey);
                }
                Outcome::Duplicate { citekey } => {
                    dups += 1;
                    first.get_or_insert(citekey);
                }
                _ => {}
            }
        }
        match first {
            Some(citekey) if dups > 0 && failed.is_empty() => Ok(Outcome::Duplicate { citekey }),
            Some(citekey) => Ok(Outcome::Added {
                citekey,
                message: (!failed.is_empty()).then(|| format!("{} entries didn't parse", failed.len())),
            }),
            None => Ok(Outcome::Failed("This BibTeX doesn't parse".into())),
        }
    }

    /// Download an open-access PDF for `meta` into the temp dir (verified). `Ok(None)` = none found.
    pub async fn fetch_pdf(
        &self,
        meta: &Meta,
    ) -> Result<Option<(PathBuf, Option<u32>, String)>, super::http::HttpError> {
        let Some(url) = self.resolver.open_access_pdf(meta).await? else { return Ok(None) };
        let name = format!("{}.pdf", ulid::Ulid::new());
        let dest = self.tmp_dir.join(name);
        self.resolver.download_pdf(&url, &dest).await?;
        let d = dest.clone();
        match blocking(move || verify_pdf(&d)).await {
            Ok(pages) => Ok(Some((dest, pages, url))),
            Err(e) => {
                let _ = std::fs::remove_file(&dest);
                Err(super::http::HttpError::Other(e.message))
            }
        }
    }

    async fn resolved(
        &self,
        meta: Meta,
        pdf: Option<PathBuf>,
        opts: &ItemOptions,
        known_source: Option<String>,
    ) -> AppResult<Outcome> {
        let now = opts.now.unwrap_or_else(Utc::now);
        let mut paper = paper_from_meta(&meta, now);
        if let Some(k) = &opts.citekey {
            paper.citekey = k.trim().to_string();
        }
        let mut message = None;
        let mut pdfs = Vec::new();
        let mut downloaded = None;
        let mut source_url = known_source;
        match pdf {
            Some(p) if p.is_file() => pdfs.push(p),
            _ if opts.fetch_open_access => match self.fetch_pdf(&meta).await {
                Ok(Some((p, _, url))) => {
                    downloaded = Some(p.clone());
                    pdfs.push(p);
                    source_url = Some(url);
                }
                Ok(None) => {}
                Err(e) => {
                    tracing::debug!(error = %e, "open-access PDF download failed");
                    message = Some("Couldn't download the PDF".into());
                }
            },
            _ => {}
        }
        let out = self.write(paper, pdfs, Vec::new(), opts, source_url).await;
        if let Some(d) = downloaded {
            let _ = std::fs::remove_file(d);
        }
        Ok(match out? {
            Outcome::Added { citekey, .. } => Outcome::Added { citekey, message },
            o => o,
        })
    }

    async fn imported(&self, item: ImportedPaper, opts: &ItemOptions) -> AppResult<Outcome> {
        let mut paper = item.paper;
        if paper.added == DateTime::<Utc>::UNIX_EPOCH {
            paper.added = opts.now.unwrap_or_else(Utc::now);
        }
        let mut extra: Vec<String> =
            item.collections.iter().filter_map(|c| opts.collection_map.get(c).cloned()).collect();
        extra.dedup();
        let anns = if opts.import_annotations { item.annotations } else { Vec::new() };
        let opts = ItemOptions { collections: opts.collections.iter().cloned().chain(extra).collect(), ..opts.clone() };
        self.write(paper, item.pdfs, anns, &opts, None).await
    }

    /// Write the paper (+ PDFs, highlights from annotations), then add it to collections.
    async fn write(
        &self,
        mut paper: PaperFile,
        pdfs: Vec<PathBuf>,
        annotations: Vec<SourceAnnotation>,
        opts: &ItemOptions,
        source_url: Option<String>,
    ) -> AppResult<Outcome> {
        let root = self.root.clone();
        let pattern =
            if opts.pattern.is_empty() { crate::citekey::DEFAULT_PATTERN.to_string() } else { opts.pattern.clone() };
        let collections = opts.collections.clone();
        blocking(move || {
            let svc = LibraryService::new(&root);
            // Highlights need each PDF's page heights (Zotero stores bottom-left coordinates).
            if !annotations.is_empty() {
                let mut heights: HashMap<usize, Vec<f32>> = HashMap::new();
                for a in &annotations {
                    let Some(pdf) = pdfs.get(a.pdf) else { continue };
                    let hs = heights.entry(a.pdf).or_insert_with(|| {
                        pdf_info(pdf).ok().flatten().map(|i| i.pages.iter().map(|p| p.h).collect()).unwrap_or_default()
                    });
                    // Only highlights on the primary PDF are shown by the reader.
                    if a.pdf == 0
                        && let Some(h) = hs.get(a.page as usize)
                    {
                        paper.highlights.push(a.to_highlight(*h));
                    }
                }
            }
            let first = pdfs.first().map(PathBuf::as_path);
            let key = match svc.add_paper_with(paper, first, &pattern)? {
                Added::Duplicate { citekey } => return Ok(Outcome::Duplicate { citekey }),
                Added::Added { citekey } => citekey,
            };
            if let Some(url) = source_url {
                svc.update(&key, |p| {
                    if let Some(a) = p.primary_pdf_mut()
                        && a.source_url.is_none()
                    {
                        a.source_url = Some(url);
                    }
                    Ok(())
                })?;
            }
            if pdfs.len() > 1 {
                let mut extra = Vec::new();
                for p in &pdfs[1..] {
                    let sha = svc.store_pdf(p)?;
                    let pages = pdf_info(&svc.pdf_path(&sha)).ok().flatten().map_or(0, |i| i.page_count);
                    extra.push(Attachment {
                        sha,
                        label: None,
                        pages,
                        primary: false,
                        file_name: Some(crate::service::file_name_of(p)),
                        ..Default::default()
                    });
                }
                svc.update(&key, |p| {
                    for a in extra {
                        if !p.attachments.iter().any(|x| x.sha == a.sha) {
                            p.attachments.push(a);
                        }
                    }
                    Ok(())
                })?;
            }
            if !collections.is_empty() {
                let known: Vec<String> = svc.collections()?.into_iter().map(|c| c.id).collect();
                let add: Vec<String> = collections.into_iter().filter(|c| known.contains(c)).collect();
                svc.set_collections(std::slice::from_ref(&key), &add, &[])?;
            }
            Ok(Outcome::Added { citekey: key, message: None })
        })
        .await
    }

    // ── 01C lookup ─────────────────────────────────────────────────────────

    /// Existing paper with the ids/title of `meta`.
    pub async fn existing(&self, meta: &Meta) -> AppResult<Option<String>> {
        let root = self.root.clone();
        let (doi, arxiv, title) = (meta.doi.clone(), meta.arxiv.clone(), meta.title.clone());
        blocking(move || {
            let svc = LibraryService::new(&root);
            match svc.find_duplicate(doi.as_deref(), arxiv.as_deref(), None)? {
                Some(k) => Ok(Some(k)),
                None => svc.find_by_title(&title),
            }
        })
        .await
    }

    /// The key `meta` would get with `pattern`.
    pub async fn proposed_key(&self, meta: &Meta, pattern: &str) -> AppResult<String> {
        let paper = paper_from_meta(meta, Utc::now());
        let pattern =
            if pattern.is_empty() { crate::citekey::DEFAULT_PATTERN.to_string() } else { pattern.to_string() };
        let svc = self.svc();
        blocking(move || Ok(svc.generate_key(&pattern, &paper))).await
    }

    /// Resolve a 01C query: status + metadata (not written).
    pub async fn lookup(&self, q: &Query) -> AppResult<(LookupStatus, Option<Meta>, Option<String>)> {
        let hints = match q {
            Query::Doi(d) => Hints::doi(d),
            Query::Arxiv(a) => Hints::arxiv(a),
            Query::Title(t) => Hints::title(t, AuthorEvidence::None),
            Query::Bibtex(_) | Query::Invalid => return Ok((LookupStatus::Invalid, None, None)),
        };
        let (doi, arxiv) = (hints.doi.map(str::to_string), hints.arxiv.map(str::to_string));
        let root = self.root.clone();
        if let Some(k) =
            blocking(move || LibraryService::new(&root).find_duplicate(doi.as_deref(), arxiv.as_deref(), None)).await?
        {
            let meta = blocking({
                let root = self.root.clone();
                let k = k.clone();
                move || LibraryService::new(&root).paper(&k)
            })
            .await
            .ok()
            .map(|p| meta_of_paper(&p));
            return Ok((LookupStatus::Duplicate, meta, Some(k)));
        }
        match self.resolver.resolve(hints).await {
            Resolution::Found(meta) => match self.existing(&meta).await? {
                Some(k) => Ok((LookupStatus::Duplicate, Some(*meta), Some(k))),
                None => Ok((LookupStatus::Found, Some(*meta), None)),
            },
            Resolution::NotFound => Ok((LookupStatus::NotFound, None, None)),
            Resolution::Offline => Ok((LookupStatus::Offline, None, None)),
        }
    }
}

/// A library paper as metadata (01C duplicate card).
pub fn meta_of_paper(p: &PaperFile) -> Meta {
    let mut m = Meta::new(super::types::MetadataSource::Bibtex, p.title.clone());
    m.authors = p.authors.clone();
    m.year = p.year;
    m.venue = p.venue.clone();
    m.entry_type = p.entry_type.clone();
    m.doi = p.doi.clone();
    m.arxiv = p.arxiv.clone();
    m
}

/// 01C result card.
pub fn candidate(
    meta: &Meta,
    citekey: String,
    pdf: Option<PdfAvailability>,
    thumb_url: Option<String>,
) -> LookupCandidate {
    LookupCandidate {
        source: meta.source,
        title: meta.title.clone(),
        authors_short: dto::authors_short(&meta.authors),
        venue: meta.venue.clone(),
        year: meta.year,
        citekey,
        pdf,
        thumb_url,
        bibtex_ready: !meta.title.is_empty() && !meta.authors.is_empty() && meta.year.is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::http::{Http, HttpConfig};
    use crate::import::resolve::Endpoints;
    use std::time::Duration;
    use tw_core::settings::MetadataSources;
    use wiremock::matchers::{path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn fx(rel: &str) -> String {
        std::fs::read_to_string(format!("{}/../../fixtures/http/{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    /// A tiny valid one-page PDF.
    pub(crate) fn tiny_pdf() -> Vec<u8> {
        std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../pdf/tests/fixtures/text.pdf")).unwrap()
    }

    pub(crate) async fn pipeline(server: &MockServer, root: &Path) -> Pipeline {
        let cfg = HttpConfig {
            backoff: Duration::from_millis(5),
            timeout: Duration::from_millis(500),
            ..HttpConfig::new(None, None)
        };
        let mut r = Resolver::new(Arc::new(Http::new(cfg)), MetadataSources::default(), None);
        r.endpoints = Endpoints {
            crossref: server.uri(),
            arxiv: server.uri(),
            semantic_scholar: server.uri(),
            unpaywall: server.uri(),
            arxiv_pdf: server.uri(),
        };
        Pipeline { root: root.to_path_buf(), resolver: Arc::new(r), tmp_dir: root.join(".thesis/tmp/import") }
    }

    fn project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let manifest = include_str!("../../tests/fixtures/thesis.toml");
        let queue = "\n[[collections]]\nid = \"to-read\"\nname = \"To Read\"\nspecial = \"queue\"\n";
        std::fs::write(dir.path().join("thesis.toml"), format!("{manifest}{queue}")).unwrap();
        dir
    }

    async fn mount(server: &MockServer) {
        Mock::given(path("/api/query"))
            .and(query_param("id_list", "9912.11370"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(fx("arxiv/toolwright.xml"), "application/atom+xml"))
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn arxiv_query_dedupes_and_queues() {
        let server = MockServer::start().await;
        mount(&server).await;
        let dir = project();
        let p = pipeline(&server, dir.path()).await;
        let opts = ItemOptions { collections: vec!["to-read".into()], ..Default::default() };
        let q = Query::Arxiv("9912.11370".into());
        let out = p.process(&ItemInput::Query(q.clone()), &opts).await;
        assert_eq!(out, Outcome::Added { citekey: "dunsmore2023external".into(), message: None });
        let paper = LibraryService::new(dir.path()).paper("dunsmore2023external").unwrap();
        assert_eq!(paper.collections, vec!["to-read"]);
        assert_eq!(paper.reading.queue_position, Some(0));
        assert_eq!(paper.arxiv.as_deref(), Some("9912.11370"));
        // Same id again → duplicate, before any request.
        let n = server.received_requests().await.unwrap().len();
        assert_eq!(
            p.process(&ItemInput::Query(q.clone()), &opts).await,
            Outcome::Duplicate { citekey: "dunsmore2023external".into() }
        );
        assert_eq!(server.received_requests().await.unwrap().len(), n);
        let (status, _, key) = p.lookup(&q).await.unwrap();
        assert_eq!((status, key.as_deref()), (LookupStatus::Duplicate, Some("dunsmore2023external")));
    }

    #[tokio::test]
    async fn open_access_pdf_is_downloaded_and_verified() {
        let server = MockServer::start().await;
        mount(&server).await;
        let dir = project();
        let p = pipeline(&server, dir.path()).await;
        let mut meta = Meta::new(crate::import::MetadataSource::Crossref, "A Paper With A PDF");
        meta.authors = vec![Author { family: "Doe".into(), given: None }];
        meta.year = Some(2024);
        meta.pdf_url = Some(format!("{}/oa.pdf", server.uri()));
        Mock::given(path("/oa.pdf"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(tiny_pdf()))
            .mount(&server)
            .await;
        Mock::given(path("/bad.pdf"))
            .respond_with(ResponseTemplate::new(200).set_body_string("<html>paywall</html>"))
            .mount(&server)
            .await;
        let opts = ItemOptions { fetch_open_access: true, ..Default::default() };
        let out =
            p.process(&ItemInput::Resolved { meta: Box::new(meta.clone()), pdf: None, source_url: None }, &opts).await;
        let Outcome::Added { citekey, message: None } = out else { panic!("{out:?}") };
        assert_eq!(citekey, "doe2024paper");
        let paper = LibraryService::new(dir.path()).paper(&citekey).unwrap();
        assert_eq!(paper.attachments.len(), 1);
        assert!(LibraryService::new(dir.path()).pdf_path(&paper.attachments[0].sha).is_file());
        // An HTML "PDF" is refused; the paper is still added, without PDF.
        meta.title = "Another Paper Behind A Paywall".into();
        meta.pdf_url = Some(format!("{}/bad.pdf", server.uri()));
        let out = p.process(&ItemInput::Resolved { meta: Box::new(meta), pdf: None, source_url: None }, &opts).await;
        assert!(matches!(out, Outcome::Added { message: Some(_), .. }), "{out:?}");
    }

    #[tokio::test]
    async fn offline_and_not_found() {
        let server = MockServer::start().await;
        Mock::given(path("/api/query"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(fx("arxiv/not-found.xml"), "application/atom+xml"))
            .mount(&server)
            .await;
        let dir = project();
        let p = pipeline(&server, dir.path()).await;
        let opts = ItemOptions::default();
        assert_eq!(
            p.process(&ItemInput::Query(Query::Arxiv("9999.99999".into())), &opts).await,
            Outcome::Failed("No match: add manually".into())
        );
        let mut off = pipeline(&server, dir.path()).await;
        let mut r = Resolver::new(off.resolver.http.clone(), MetadataSources::default(), None);
        r.endpoints = Endpoints {
            crossref: "http://127.0.0.1:9".into(),
            arxiv: "http://127.0.0.1:9".into(),
            semantic_scholar: "http://127.0.0.1:9".into(),
            unpaywall: "http://127.0.0.1:9".into(),
            arxiv_pdf: "http://127.0.0.1:9".into(),
        };
        off.resolver = Arc::new(r);
        assert_eq!(off.process(&ItemInput::Query(Query::Arxiv("9912.11370".into())), &opts).await, Outcome::Offline);
        // A PDF named after its arXiv id resolves even without PDFium; offline it waits.
        let pdf = dir.path().join("9912.11370v1.pdf");
        std::fs::write(&pdf, tiny_pdf()).unwrap();
        assert_eq!(off.process(&ItemInput::Pdf(pdf.clone()), &opts).await, Outcome::Offline);
        assert!(LibraryService::new(dir.path()).papers().unwrap().is_empty());
        assert_eq!(
            p.process(&ItemInput::Pdf(dir.path().join("missing.pdf")), &opts).await,
            Outcome::Failed("File not found".into())
        );
        let not_pdf = dir.path().join("x.pdf");
        std::fs::write(&not_pdf, "hello").unwrap();
        assert_eq!(p.process(&ItemInput::Pdf(not_pdf), &opts).await, Outcome::Failed("This file is not a PDF".into()));
    }

    #[tokio::test]
    async fn pdf_drop_resolves_and_dedupes_by_hash() {
        let server = MockServer::start().await;
        mount(&server).await;
        let dir = project();
        let p = pipeline(&server, dir.path()).await;
        let pdf = dir.path().join("9912.11370v1.pdf");
        std::fs::write(&pdf, tiny_pdf()).unwrap();
        let out = p.process(&ItemInput::Pdf(pdf.clone()), &ItemOptions::default()).await;
        // With PDFium the fixture PDF's own text decides; without it the file name does.
        if let Outcome::Added { citekey, .. } = &out {
            let paper = LibraryService::new(dir.path()).paper(citekey).unwrap();
            assert_eq!(paper.attachments.len(), 1);
            let copy = dir.path().join("copy.pdf");
            std::fs::copy(&pdf, &copy).unwrap();
            assert_eq!(
                p.process(&ItemInput::Pdf(copy), &ItemOptions::default()).await,
                Outcome::Duplicate { citekey: citekey.clone() }
            );
        } else {
            panic!("{out:?}");
        }
    }

    #[tokio::test]
    async fn zotero_items_with_collections_and_annotations() {
        let server = MockServer::start().await;
        let zdir = crate::import::zotero::tests::fixture_dir(true);
        let lib = crate::import::zotero::open(zdir.path()).unwrap();
        let dir = project();
        let svc = LibraryService::new(dir.path());
        let retrieval = svc.collection_create("Retrieval", None).unwrap();
        let p = pipeline(&server, dir.path()).await;
        let opts = ItemOptions {
            collection_map: HashMap::from([("1".to_string(), retrieval.id.clone())]),
            import_annotations: true,
            ..Default::default()
        };
        let mut keys = Vec::new();
        for item in lib.selected(&[]) {
            let out = p.process(&ItemInput::Imported(Box::new(lib.to_imported(item, true))), &opts).await;
            let Outcome::Added { citekey, .. } = out else { panic!("{out:?}") };
            keys.push(citekey);
        }
        keys.sort();
        assert!(keys.contains(&"dunsmore2023external".to_string()));
        assert!(keys.contains(&"ballard2020dense".to_string()));
        assert!(keys.contains(&"harrow2009foundations".to_string()));
        assert!(keys.contains(&"student2025retrievalgrounded".to_string()), "{keys:?}");
        let tool = svc.paper("dunsmore2023external").unwrap();
        assert_eq!(tool.collections, vec![retrieval.id.clone()]);
        assert_eq!(tool.attachments.len(), 1);
        if PdfEngine::global().library_path().is_some() {
            assert_eq!(tool.highlights.len(), 3);
            assert!(tool.highlights.iter().all(|h| h.rects.iter().all(|r| r[1] < r[3])));
        }
        // Importing again: everything is a duplicate.
        for item in lib.selected(&[]) {
            let out = p.process(&ItemInput::Imported(Box::new(lib.to_imported(item, false))), &opts).await;
            assert!(matches!(out, Outcome::Duplicate { .. }), "{out:?}");
        }
    }

    #[test]
    fn meta_authors() {
        let fams = |s: &str| authors_from_meta(s).into_iter().map(|a| a.family).collect::<Vec<_>>();
        assert_eq!(fams("Abernathy, Dario; Ferraro, Sven"), ["Abernathy", "Ferraro"]);
        assert_eq!(fams("Dario Abernathy and Sven Ferraro"), ["Abernathy", "Ferraro"]);
        assert_eq!(fams("Dario Abernathy, Sven Ferraro, Dilip Hargrove"), ["Abernathy", "Ferraro", "Hargrove"]);
        assert_eq!(fams("Abernathy, Dario"), ["Abernathy"]);
    }
}
