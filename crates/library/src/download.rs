//! Getting a paper's PDF back on another Mac (§8): fetch from `source_url`, the
//! arXiv id or an open-access DOI (Unpaywall), then accept the file. A file with the
//! same sha is used as is; a different version re-places highlights by their text.
//!
//! The commands in `crates/app` schedule this in the background and emit
//! `import://progress`; this module is the blocking/domain part.

use std::path::{Path, PathBuf};

use pdf::PdfEngine;
use tw_core::{AppError, AppResult};

use crate::import::http::HttpError;
use crate::import::pipeline::meta_of_paper;
use crate::import::resolve::{Resolver, is_pdf_file};
use crate::model::PaperFile;
use crate::reanchor::{Reanchored, reanchor};
use crate::service::{LibraryService, file_name_of};

/// A downloaded PDF in a temp location, with the URL it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Downloaded {
    pub path: PathBuf,
    pub source_url: String,
    /// The name the file had at the source ("9912.10000v4.pdf"), not the temp name.
    pub file_name: String,
}

/// Where `paper`'s PDF can be fetched from, most specific first.
pub fn source_urls(paper: &PaperFile, resolver: &Resolver) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(url) = paper.primary_pdf().and_then(|a| a.source_url.as_deref()).filter(|u| is_http(u)) {
        out.push(url.to_string());
    }
    if let Some(id) = paper.arxiv.as_deref().filter(|s| !s.trim().is_empty()) {
        out.push(format!("{}/pdf/{}", resolver.endpoints.arxiv_pdf, id.trim()));
    }
    out
}

fn is_http(s: &str) -> bool {
    s.starts_with("https://") || s.starts_with("http://")
}

/// Download `paper`'s PDF into `dest_dir` (a temp file). `Ok(None)` = no known source.
pub async fn fetch(paper: &PaperFile, resolver: &Resolver, dest_dir: &Path) -> Result<Option<Downloaded>, HttpError> {
    let mut urls = source_urls(paper, resolver);
    // DOI without arXiv: ask Unpaywall/Semantic Scholar for an open-access file.
    if urls.is_empty() && paper.doi.is_some() {
        let meta = meta_of_paper(paper);
        if let Some(url) = resolver.open_access_pdf(&meta).await? {
            urls.push(url);
        }
    }
    let mut last_err = None;
    for url in urls {
        let name = paper
            .primary_pdf()
            .and_then(|a| a.file_name.clone())
            .filter(|n| !n.trim().is_empty())
            .or_else(|| url_file_name(&url))
            .unwrap_or_else(|| format!("{}.pdf", paper.citekey));
        let dest = dest_dir.join(format!("{}-{name}", ulid::Ulid::new()));
        match resolver.download_pdf(&url, &dest).await {
            Ok(_) => return Ok(Some(Downloaded { path: dest, source_url: url, file_name: name })),
            Err(e) => {
                // A broken first source must not stop the chain; a stale partial file
                // must not be mistaken for the next source's download.
                let _ = std::fs::remove_file(&dest);
                last_err = Some(e);
            }
        }
    }
    match last_err {
        Some(e) => Err(e),
        None => Ok(None),
    }
}

fn url_file_name(url: &str) -> Option<String> {
    let last = url::Url::parse(url).ok()?.path_segments()?.next_back()?.to_string();
    let name = last.trim();
    if name.is_empty() {
        return None;
    }
    Some(if name.to_ascii_lowercase().ends_with(".pdf") { name.to_string() } else { format!("{name}.pdf") })
}

/// A file was copied into `library/pdf/` and the paper updated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptedPdf {
    pub sha: String,
    pub pages: u32,
    /// The file had the attachment's shas already; highlights untouched.
    pub same: bool,
    /// A different file replaced an existing PDF: show "This is a different version…".
    pub version_changed: bool,
    pub reanchored: Reanchored,
}

/// Store `file` as the paper's primary PDF and re-place highlights when it is a
/// different version. A same-sha file is used as is (no re-anchoring, no notice).
pub fn accept(
    svc: &LibraryService,
    citekey: &str,
    file: &Path,
    source_url: Option<String>,
    file_name: Option<String>,
) -> AppResult<AcceptedPdf> {
    if !is_pdf_file(file) {
        return Err(AppError::invalid("This file is not a PDF"));
    }
    let sha = svc.store_pdf(file)?;
    let pages = PdfEngine::global().info(&svc.pdf_path(&sha)).map(|i| i.page_count).unwrap_or(0);
    let mut paper = svc.paper(citekey)?;
    let old = paper.primary_pdf().map(|a| a.sha.clone());
    if old.as_deref() == Some(sha.as_str()) {
        if let Some(a) = paper.primary_pdf_mut() {
            a.pages = pages.max(a.pages);
            if a.file_name.is_none() {
                a.file_name = file_name;
            }
            if a.source_url.is_none() {
                a.source_url = source_url;
            }
        }
        svc.save(&paper)?;
        return Ok(AcceptedPdf { sha, pages, same: true, version_changed: false, reanchored: Reanchored::default() });
    }
    let reanchored = reanchor(&mut paper, &svc.pdf_path(&sha))?;
    let changed = old.is_some();
    let arxiv_url = paper.arxiv.as_deref().map(|id| format!("https://arxiv.org/pdf/{id}"));
    if let Some(a) = paper.primary_pdf_mut() {
        a.sha = sha.clone();
        a.pages = pages;
        a.version_changed = changed;
        if source_url.is_some() {
            a.source_url = source_url;
        } else if a.source_url.is_none() {
            a.source_url = arxiv_url;
        }
        if file_name.is_some() {
            a.file_name = file_name;
        } else if a.file_name.is_none() {
            a.file_name = Some(file_name_of(file));
        }
    } else {
        paper.attachments.push(crate::model::Attachment {
            sha: sha.clone(),
            pages,
            primary: true,
            source_url,
            file_name: file_name.or_else(|| Some(file_name_of(file))),
            ..Default::default()
        });
    }
    svc.save(&paper)?;
    Ok(AcceptedPdf { sha, pages, same: false, version_changed: changed, reanchored })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::http::{Http, HttpConfig};
    use crate::import::resolve::Endpoints;
    use crate::model::{Attachment, Highlight, HighlightColor, HighlightKind, QuoteAnchor};
    use chrono::Utc;
    use std::sync::Arc;
    use std::time::Duration;
    use tw_core::settings::MetadataSources;
    use wiremock::matchers::path;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../pdf/tests/fixtures/text.pdf")
    }

    fn pdfium() -> bool {
        PdfEngine::global().library_path().is_some()
    }

    fn temp_library() -> (tempfile::TempDir, LibraryService, PaperFile) {
        let dir = tempfile::tempdir().unwrap();
        let svc = LibraryService::new(dir.path());
        std::fs::create_dir_all(dir.path().join("library/papers")).unwrap();
        let mut p = PaperFile::new("a2020", Utc::now());
        p.title = "A paper".into();
        p.arxiv = Some("9912.10000".into());
        p.highlights.push(Highlight {
            id: "h1".into(),
            color: HighlightColor::Yellow,
            kind: HighlightKind::Text,
            page: 0,
            created: Utc::now(),
            edited: None,
            text: "We combine retrieval with generation".into(),
            rects: vec![[1.0, 2.0, 3.0, 4.0]],
            anchor: Some(QuoteAnchor::default()),
            section: None,
            note: None,
            used_in: Vec::new(),
            not_found: false,
        });
        p.highlights.push(Highlight {
            id: "h2".into(),
            color: HighlightColor::Green,
            kind: HighlightKind::Text,
            page: 0,
            created: Utc::now(),
            edited: None,
            text: "not in this version at all".into(),
            rects: vec![[1.0, 2.0, 3.0, 4.0]],
            anchor: Some(QuoteAnchor::default()),
            section: None,
            note: Some("keep this note".into()),
            used_in: Vec::new(),
            not_found: false,
        });
        svc.save(&p).unwrap();
        (dir, svc, p)
    }

    #[test]
    fn same_sha_is_used_as_is() {
        let (_d, svc, mut p) = temp_library();
        let sha = svc.store_pdf(&fixture()).unwrap();
        p.attachments.push(Attachment { sha: sha.clone(), pages: 2, primary: true, ..Default::default() });
        p.highlights[0].rects = vec![[9.0, 9.0, 10.0, 10.0]];
        p.highlights[0].page = 1;
        svc.save(&p).unwrap();
        let out = accept(&svc, "a2020", &fixture(), None, Some("text.pdf".into())).unwrap();
        assert!(out.same);
        assert!(!out.version_changed);
        let after = svc.paper("a2020").unwrap();
        assert_eq!(after.highlights[0].rects, vec![[9.0, 9.0, 10.0, 10.0]]);
        assert_eq!(after.highlights[0].page, 1);
        assert_eq!(after.attachments[0].sha, sha);
    }

    #[test]
    fn different_file_reanchors_and_keeps_unfindable() {
        if !pdfium() {
            eprintln!("PDFium not found: skipping");
            return;
        }
        let (_d, svc, mut p) = temp_library();
        p.attachments.push(Attachment {
            sha: "0000000000000000".into(),
            pages: 1,
            primary: true,
            source_url: Some("https://example.org/old.pdf".into()),
            ..Default::default()
        });
        svc.save(&p).unwrap();
        let out = accept(&svc, "a2020", &fixture(), Some("https://example.org/new.pdf".into()), None).unwrap();
        assert!(!out.same);
        assert!(out.version_changed);
        assert_eq!(out.reanchored, Reanchored { placed: 1, not_found: 1 });
        let after = svc.paper("a2020").unwrap();
        assert_eq!(after.attachments[0].sha, out.sha);
        assert_eq!(after.attachments[0].source_url.as_deref(), Some("https://example.org/new.pdf"));
        assert!(after.attachments[0].version_changed);
        assert_eq!(after.highlights[0].page, 0);
        assert!(!after.highlights[0].rects.is_empty());
        assert!(!after.highlights[0].not_found);
        assert!(after.highlights[1].not_found);
        assert!(after.highlights[1].rects.is_empty());
        assert_eq!(after.highlights[1].note.as_deref(), Some("keep this note"));
    }

    #[tokio::test]
    async fn downloads_from_local_arxiv_server() {
        let server = MockServer::start().await;
        let bytes = std::fs::read(fixture()).unwrap();
        Mock::given(path("/pdf/9912.10000"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes))
            .mount(&server)
            .await;
        let cfg = HttpConfig { backoff: Duration::from_millis(5), ..HttpConfig::new(None, None) };
        let mut r = Resolver::new(Arc::new(Http::new(cfg)), MetadataSources::default(), None);
        r.endpoints = Endpoints { arxiv_pdf: server.uri(), ..Endpoints::default() };
        let mut p = PaperFile::new("a2020", Utc::now());
        p.title = "A paper".into();
        p.arxiv = Some("9912.10000".into());
        let dir = tempfile::tempdir().unwrap();
        let got = fetch(&p, &r, dir.path()).await.unwrap().expect("downloaded");
        assert!(got.source_url.ends_with("/pdf/9912.10000"));
        assert!(got.path.is_file());
        assert_eq!(got.file_name, "9912.10000.pdf");
    }

    #[tokio::test]
    async fn a_broken_first_source_falls_back_to_the_next() {
        let server = MockServer::start().await;
        let bytes = std::fs::read(fixture()).unwrap();
        Mock::given(path("/old.pdf"))
            .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
            .mount(&server)
            .await;
        Mock::given(path("/pdf/9912.10000"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes))
            .mount(&server)
            .await;
        let cfg = HttpConfig { backoff: Duration::from_millis(5), ..HttpConfig::new(None, None) };
        let mut r = Resolver::new(Arc::new(Http::new(cfg)), MetadataSources::default(), None);
        r.endpoints = Endpoints { arxiv_pdf: server.uri(), ..Endpoints::default() };
        let mut p = PaperFile::new("a2020", Utc::now());
        p.title = "A paper".into();
        p.arxiv = Some("9912.10000".into());
        p.attachments.push(Attachment {
            sha: "0".into(),
            pages: 1,
            primary: true,
            source_url: Some(format!("{}/old.pdf", server.uri())),
            file_name: Some("Tessera.pdf".into()),
            ..Default::default()
        });
        let dir = tempfile::tempdir().unwrap();
        let got = fetch(&p, &r, dir.path()).await.unwrap().expect("second source works");
        assert!(got.source_url.ends_with("/pdf/9912.10000"));
        assert_eq!(got.file_name, "Tessera.pdf", "the paper keeps its original file name");
        assert!(got.path.is_file());
        // No partial file of the failed attempt is left behind.
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains("old.pdf"))
            .collect();
        assert!(leftovers.is_empty());
    }

    #[tokio::test]
    async fn no_known_source_is_none() {
        let cfg = HttpConfig { backoff: Duration::from_millis(5), ..HttpConfig::new(None, None) };
        let r = Resolver::new(Arc::new(Http::new(cfg)), MetadataSources::default(), None);
        let p = PaperFile::new("a2020", Utc::now());
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(fetch(&p, &r, dir.path()).await.unwrap(), None);
    }
}
