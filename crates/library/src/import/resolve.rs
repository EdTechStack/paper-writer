//! Metadata resolution (§2.2 step 3) and open-access PDFs (step 4) over the shared
//! [`Http`] client: DOI → Crossref; arXiv → arXiv API (+ its published DOI → Crossref
//! for the venue); title → Crossref `query.bibliographic` + Semantic Scholar search,
//! accepted at title similarity ≥ 0.92 with a matching first author.

use std::path::Path;
use std::sync::Arc;

use tw_core::settings::MetadataSources;

use super::http::{Http, HttpError};
use super::meta::{AuthorEvidence, Meta, best_match, norm_title, title_similarity};
use super::{arxiv, crossref, semantic_scholar as s2, unpaywall};

/// API base URLs (tests point them at a mock server).
#[derive(Debug, Clone)]
pub struct Endpoints {
    pub crossref: String,
    pub arxiv: String,
    pub semantic_scholar: String,
    pub unpaywall: String,
    /// `https://arxiv.org` (PDF downloads: `{arxiv_pdf}/pdf/{id}`).
    pub arxiv_pdf: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Endpoints {
            crossref: crossref::BASE.into(),
            arxiv: arxiv::BASE.into(),
            semantic_scholar: s2::BASE.into(),
            unpaywall: unpaywall::BASE.into(),
            arxiv_pdf: arxiv::PDF_BASE.into(),
        }
    }
}

/// What we know before resolving.
#[derive(Debug, Clone, Copy)]
pub struct Hints<'a> {
    pub doi: Option<&'a str>,
    pub arxiv: Option<&'a str>,
    pub title: Option<&'a str>,
    pub authors: AuthorEvidence<'a>,
    /// Ids found in PDF text may belong to a cited paper: a hit must then match this text
    /// (its title appears in it, or is close to `title`).
    pub verify_text: Option<&'a str>,
}

impl<'a> Hints<'a> {
    pub fn doi(doi: &'a str) -> Hints<'a> {
        Hints { doi: Some(doi), arxiv: None, title: None, authors: AuthorEvidence::None, verify_text: None }
    }
    pub fn arxiv(id: &'a str) -> Hints<'a> {
        Hints { doi: None, arxiv: Some(id), title: None, authors: AuthorEvidence::None, verify_text: None }
    }
    pub fn title(title: &'a str, authors: AuthorEvidence<'a>) -> Hints<'a> {
        Hints { doi: None, arxiv: None, title: Some(title), authors, verify_text: None }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Resolution {
    Found(Box<Meta>),
    NotFound,
    /// No network (some source could not be asked): retry later.
    Offline,
}

pub struct Resolver {
    pub http: Arc<Http>,
    pub sources: MetadataSources,
    /// Unpaywall email (Settings); `None` = Unpaywall is never asked.
    pub email: Option<String>,
    pub endpoints: Endpoints,
}

/// Running result of one resolution: remembers whether a source was unreachable.
#[derive(Default)]
struct Attempt {
    offline: bool,
}

impl Attempt {
    fn take<T>(&mut self, r: Result<Option<T>, HttpError>) -> Option<T> {
        match r {
            Ok(v) => v,
            Err(e) => {
                if e.is_offline() {
                    self.offline = true;
                } else if !e.is_not_found() {
                    tracing::debug!(error = %e, "resolver request failed");
                }
                None
            }
        }
    }
}

impl Resolver {
    pub fn new(http: Arc<Http>, sources: MetadataSources, email: Option<String>) -> Resolver {
        Resolver { http, sources, email, endpoints: Endpoints::default() }
    }

    pub async fn crossref_work(&self, doi: &str) -> Result<Option<Meta>, HttpError> {
        let json = self.http.get_json(&crossref::work_url(&self.endpoints.crossref, doi)).await;
        match json {
            Ok(v) => Ok(crossref::parse_work(&v)),
            Err(e) if e.is_not_found() => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub async fn crossref_search(&self, title: &str) -> Result<Vec<Meta>, HttpError> {
        let v = self.http.get_json(&crossref::search_url(&self.endpoints.crossref, title, 5)).await?;
        Ok(crossref::parse_search(&v))
    }

    pub async fn arxiv_entry(&self, id: &str) -> Result<Option<arxiv::Entry>, HttpError> {
        let xml = self.http.get_text(&arxiv::query_url(&self.endpoints.arxiv, &[id]), "application/atom+xml").await?;
        Ok(arxiv::parse_feed(&xml).into_iter().find(|e| e.id == id))
    }

    /// `DOI:10.…` / `arXiv:…`.
    pub async fn s2_paper(&self, id: &str) -> Result<Option<Meta>, HttpError> {
        match self.http.get_json(&s2::paper_url(&self.endpoints.semantic_scholar, id)).await {
            Ok(v) => Ok(s2::parse_paper(&v)),
            Err(e) if e.is_not_found() => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub async fn s2_search(&self, title: &str) -> Result<Vec<Meta>, HttpError> {
        let v = self.http.get_json(&s2::search_url(&self.endpoints.semantic_scholar, title)).await?;
        Ok(s2::parse_search(&v))
    }

    async fn by_doi(&self, doi: &str, att: &mut Attempt) -> Option<Meta> {
        if self.sources.crossref
            && let Some(m) = att.take(self.crossref_work(doi).await)
        {
            return Some(m);
        }
        if self.sources.semantic_scholar {
            return att.take(self.s2_paper(&format!("DOI:{doi}")).await);
        }
        None
    }

    async fn by_arxiv(&self, id: &str, att: &mut Attempt) -> Option<Meta> {
        if self.sources.arxiv {
            if let Some(entry) = att.take(self.arxiv_entry(id).await) {
                let mut meta = entry.to_meta();
                // Published version: Crossref gives the venue, pages and DOI.
                if let Some(doi) = entry.doi.as_deref()
                    && self.sources.crossref
                    && let Some(published) = att.take(self.crossref_work(doi).await)
                {
                    meta.merge_published(published);
                }
                return Some(meta);
            }
        } else if self.sources.semantic_scholar {
            let mut m = att.take(self.s2_paper(&format!("arXiv:{id}")).await)?;
            m.arxiv = Some(id.to_string());
            if m.pdf_url.is_none() {
                m.pdf_url = Some(arxiv::pdf_url(id));
            }
            return Some(m);
        }
        None
    }

    async fn by_title(&self, title: &str, authors: AuthorEvidence<'_>, att: &mut Attempt) -> Option<Meta> {
        let cr = async { if self.sources.crossref { Some(self.crossref_search(title).await) } else { None } };
        let ss = async { if self.sources.semantic_scholar { Some(self.s2_search(title).await) } else { None } };
        let (cr, ss) = tokio::join!(cr, ss);
        let mut hits = Vec::new();
        for r in [cr, ss].into_iter().flatten() {
            if let Some(h) = att.take(r.map(Some)) {
                hits.extend(h);
            }
        }
        let mut best = best_match(hits.clone(), title, authors)?;
        // Prefer the Crossref record (venue, pages) of the same work; keep S2's PDF/arXiv id.
        if best.source == super::types::MetadataSource::SemanticScholar
            && let Some(doi) = best.doi.clone()
            && let Some(cr) = hits
                .iter()
                .find(|h| h.source == super::types::MetadataSource::Crossref && h.doi.as_deref() == Some(&doi))
        {
            let mut cr = cr.clone();
            cr.arxiv = best.arxiv.take();
            cr.pdf_url = best.pdf_url.take();
            best = cr;
        }
        // An arXiv-only S2 hit: the arXiv record is the better source.
        if best.doi.is_none()
            && let Some(id) = best.arxiv.clone()
            && let Some(m) = self.by_arxiv(&id, att).await
        {
            return Some(m);
        }
        Some(best)
    }

    /// Resolve hints in order DOI → arXiv → title.
    pub async fn resolve(&self, h: Hints<'_>) -> Resolution {
        let mut att = Attempt::default();
        let verified = |m: &Meta| match h.verify_text {
            None => true,
            Some(text) => {
                let t = norm_title(&m.title);
                (t.len() >= 8 && norm_title(text).contains(&t))
                    || h.title.is_some_and(|c| title_similarity(c, &m.title) >= 0.8)
            }
        };
        if let Some(doi) = h.doi
            && let Some(m) = self.by_doi(doi, &mut att).await
            && verified(&m)
        {
            return Resolution::Found(Box::new(m));
        }
        if let Some(id) = h.arxiv
            && let Some(m) = self.by_arxiv(id, &mut att).await
            && verified(&m)
        {
            return Resolution::Found(Box::new(m));
        }
        if let Some(t) = h.title.filter(|t| t.split_whitespace().count() >= 2)
            && let Some(m) = self.by_title(t, h.authors, &mut att).await
        {
            return Resolution::Found(Box::new(m));
        }
        if att.offline { Resolution::Offline } else { Resolution::NotFound }
    }

    /// Open-access PDF location: arXiv → Semantic Scholar `openAccessPdf` → Unpaywall
    /// (only with the user's email).
    pub async fn open_access_pdf(&self, meta: &Meta) -> Result<Option<String>, HttpError> {
        if let Some(id) = &meta.arxiv {
            return Ok(Some(format!("{}/pdf/{id}", self.endpoints.arxiv_pdf)));
        }
        if let Some(u) = &meta.pdf_url {
            return Ok(Some(u.clone()));
        }
        let Some(doi) = meta.doi.as_deref() else { return Ok(None) };
        let mut offline = None;
        if self.sources.semantic_scholar {
            match self.s2_paper(&format!("DOI:{doi}")).await {
                Ok(Some(m)) if m.pdf_url.is_some() => return Ok(m.pdf_url),
                Ok(Some(m)) if m.arxiv.is_some() => return Ok(m.arxiv.map(|id| arxiv::pdf_url(&id))),
                Err(e) if e.is_offline() => offline = Some(e),
                _ => {}
            }
        }
        if let Some(email) = self.email.as_deref().map(str::trim).filter(|e| e.contains('@')) {
            match self.http.get_json(&unpaywall::url(&self.endpoints.unpaywall, doi, email)).await {
                Ok(v) => return Ok(unpaywall::parse_pdf(&v)),
                Err(e) if e.is_offline() => offline = Some(e),
                Err(_) => {}
            }
        }
        match offline {
            Some(e) => Err(e),
            None => Ok(None),
        }
    }

    /// Download a PDF to `dest` and check the magic bytes (the caller validates with PDFium).
    pub async fn download_pdf(&self, url: &str, dest: &Path) -> Result<u64, HttpError> {
        let n = self.http.download(url, dest, MAX_PDF_BYTES).await?;
        if !is_pdf_file(dest) {
            let _ = std::fs::remove_file(dest);
            return Err(HttpError::Other("not a PDF".into()));
        }
        Ok(n)
    }
}

/// Larger downloads are refused.
pub const MAX_PDF_BYTES: u64 = 200 * 1024 * 1024;

/// `%PDF-` within the first KiB (some servers prepend whitespace/BOMs).
pub fn is_pdf_file(path: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 1024];
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    let n = f.read(&mut head).unwrap_or(0);
    head[..n].windows(5).any(|w| w == b"%PDF-")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::http::HttpConfig;
    use crate::import::types::MetadataSource;
    use crate::model::Author;
    use std::time::Duration;
    use wiremock::matchers::{path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn fx(rel: &str) -> String {
        std::fs::read_to_string(format!("{}/../../fixtures/http/{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    async fn resolver(server: &MockServer, email: Option<&str>) -> Resolver {
        let cfg = HttpConfig { backoff: Duration::from_millis(5), ..HttpConfig::new(None, None) };
        let mut r = Resolver::new(Arc::new(Http::new(cfg)), MetadataSources::default(), email.map(str::to_string));
        r.endpoints = Endpoints {
            crossref: server.uri(),
            arxiv: server.uri(),
            semantic_scholar: server.uri(),
            unpaywall: server.uri(),
            arxiv_pdf: server.uri(),
        };
        r
    }

    async fn mount(server: &MockServer) {
        let json = |rel: &str| ResponseTemplate::new(200).set_body_raw(fx(rel), "application/json");
        let xml = |rel: &str| ResponseTemplate::new(200).set_body_raw(fx(rel), "application/atom+xml");
        Mock::given(path("/api/query"))
            .and(query_param("id_list", "9912.11370"))
            .respond_with(xml("arxiv/toolwright.xml"))
            .mount(server)
            .await;
        Mock::given(path("/api/query"))
            .and(query_param("id_list", "9912.26101"))
            .respond_with(xml("arxiv/published-doi.xml"))
            .mount(server)
            .await;
        Mock::given(path("/api/query"))
            .and(query_param("id_list", "9999.99999"))
            .respond_with(xml("arxiv/not-found.xml"))
            .mount(server)
            .await;
        Mock::given(path("/works/10.5555/2020.1857")).respond_with(json("crossref/work-dps.json")).mount(server).await;
        Mock::given(path("/works/10.5555/2026.4444"))
            .respond_with(json("crossref/work-harbor.json"))
            .mount(server)
            .await;
        Mock::given(path("/works")).respond_with(json("crossref/search-dps.json")).mount(server).await;
        Mock::given(path("/graph/v1/paper/search"))
            .respond_with(
                ResponseTemplate::new(429)
                    .set_body_raw(fx("semanticscholar/rate-limited.json"), "application/json")
                    .insert_header("Retry-After", "3600"),
            )
            .mount(server)
            .await;
        Mock::given(path("/v2/10.5555/2020.1857")).respond_with(json("unpaywall/dps.json")).mount(server).await;
    }

    #[tokio::test]
    async fn arxiv_with_and_without_published_doi() {
        let server = MockServer::start().await;
        mount(&server).await;
        let r = resolver(&server, None).await;
        let Resolution::Found(m) = r.resolve(Hints::arxiv("9912.11370")).await else { panic!() };
        assert_eq!((m.source, m.year, m.venue.as_deref()), (MetadataSource::Arxiv, Some(2023), Some("arXiv")));
        let Resolution::Found(m) = r.resolve(Hints::arxiv("9912.26101")).await else { panic!() };
        assert_eq!(m.source, MetadataSource::Crossref);
        assert_eq!(m.venue.as_deref(), Some("Array"));
        assert_eq!(m.arxiv.as_deref(), Some("9912.26101"));
        assert_eq!(m.doi.as_deref(), Some("10.5555/2026.4444"));
        assert_eq!(
            r.open_access_pdf(&m).await.unwrap().as_deref(),
            Some(format!("{}/pdf/9912.26101", server.uri()).as_str())
        );
        assert_eq!(r.resolve(Hints::arxiv("9999.99999")).await, Resolution::NotFound);
    }

    #[tokio::test]
    async fn doi_and_title() {
        let server = MockServer::start().await;
        mount(&server).await;
        let r = resolver(&server, Some("me@uni-muenster.de")).await;
        let Resolution::Found(m) = r.resolve(Hints::doi("10.5555/2020.1857")).await else { panic!() };
        assert_eq!(m.authors[0].family, "Ballard");
        // S2 is rate limited (429 + long Retry-After): Unpaywall answers.
        assert_eq!(r.open_access_pdf(&m).await.unwrap().as_deref(), Some("https://example.org/pdf/dps.pdf"));
        let no_mail = resolver(&server, None).await;
        assert_eq!(no_mail.open_access_pdf(&m).await.unwrap(), None);

        let title = "Two-Tower Models for Open-Domain Passage Search";
        let names = [Author { family: "Ballard".into(), given: None }];
        let Resolution::Found(m) = r.resolve(Hints::title(title, AuthorEvidence::Names(&names))).await else {
            panic!()
        };
        assert_eq!(m.doi.as_deref(), Some("10.5555/2020.1857"));
        let wrong = [Author { family: "Smith".into(), given: None }];
        assert_eq!(r.resolve(Hints::title(title, AuthorEvidence::Names(&wrong))).await, Resolution::NotFound);
    }

    #[tokio::test]
    async fn ids_from_pdf_text_must_match_the_paper() {
        let server = MockServer::start().await;
        mount(&server).await;
        let r = resolver(&server, None).await;
        // A DOI of a cited paper in the text of a different paper.
        let h = Hints {
            doi: Some("10.5555/2020.1857"),
            arxiv: None,
            title: Some("Some Unrelated Paper About Graphs"),
            authors: AuthorEvidence::Text("Jane Doe"),
            verify_text: Some("Some Unrelated Paper About Graphs Jane Doe ... [12] Ballard et al. 10.5555/2020.1857"),
        };
        assert_eq!(r.resolve(h).await, Resolution::NotFound);
        let h = Hints { verify_text: Some("Two-Tower Models for Open-Domain Passage Search\nRosa Ballard"), ..h };
        assert!(matches!(r.resolve(h).await, Resolution::Found(_)));
    }

    #[tokio::test]
    async fn offline_is_reported() {
        let cfg = HttpConfig {
            backoff: Duration::from_millis(5),
            timeout: Duration::from_millis(300),
            ..HttpConfig::new(None, None)
        };
        let mut r = Resolver::new(Arc::new(Http::new(cfg)), MetadataSources::default(), None);
        r.endpoints = Endpoints {
            crossref: "http://127.0.0.1:9".into(),
            arxiv: "http://127.0.0.1:9".into(),
            semantic_scholar: "http://127.0.0.1:9".into(),
            unpaywall: "http://127.0.0.1:9".into(),
            arxiv_pdf: "http://127.0.0.1:9".into(),
        };
        assert_eq!(r.resolve(Hints::arxiv("9912.11370")).await, Resolution::Offline);
        assert_eq!(r.resolve(Hints::doi("10.1/x")).await, Resolution::Offline);
    }
}
