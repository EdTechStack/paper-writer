//! Semantic Scholar Graph API: `/graph/v1/paper/search` (title fallback) and
//! `/graph/v1/paper/{DOI:…|arXiv:…}` (`openAccessPdf`). Unauthenticated requests are
//! rate limited hard (429): callers treat any failure as "no answer".

use serde_json::Value;

use super::meta::{Meta, clean_text, split_name};
use super::types::MetadataSource;
use crate::service::{normalize_arxiv, normalize_doi};

pub const BASE: &str = "https://api.semanticscholar.org";
const FIELDS: &str = "title,authors,year,venue,externalIds,openAccessPdf,publicationTypes";

pub fn search_url(base: &str, title: &str) -> String {
    format!("{base}/graph/v1/paper/search?query={}&limit=5&fields={FIELDS}", super::http::encode_query(title))
}

/// `id` = `DOI:10.…` or `arXiv:9912.11370`.
pub fn paper_url(base: &str, id: &str) -> String {
    format!("{base}/graph/v1/paper/{}?fields={FIELDS}", super::http::encode_path(id).replace("%3A", ":"))
}

/// `{"data":[…]}`.
pub fn parse_search(json: &Value) -> Vec<Meta> {
    json.get("data").and_then(Value::as_array).map(|a| a.iter().filter_map(parse_paper).collect()).unwrap_or_default()
}

pub fn parse_paper(v: &Value) -> Option<Meta> {
    let title = clean_text(v.get("title")?.as_str()?);
    if title.is_empty() {
        return None;
    }
    let mut m = Meta::new(MetadataSource::SemanticScholar, title);
    m.authors = v
        .get("authors")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.get("name")?.as_str()).map(split_name).collect())
        .unwrap_or_default();
    m.year = v.get("year").and_then(Value::as_i64).map(|y| y as i32);
    m.venue = v.get("venue").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let ids = v.get("externalIds");
    m.doi = ids.and_then(|i| i.get("DOI")?.as_str()).map(normalize_doi);
    m.arxiv = ids.and_then(|i| i.get("ArXiv")?.as_str()).map(normalize_arxiv);
    // arXiv's own DOIs are not venues.
    if m.doi.as_deref().is_some_and(|d| d.starts_with("10.48550/")) {
        m.doi = None;
    }
    let types: Vec<&str> = v
        .get("publicationTypes")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    m.entry_type = if types.contains(&"Conference") {
        "inproceedings"
    } else if types.contains(&"JournalArticle") && m.doi.is_some() {
        "article"
    } else {
        "misc"
    }
    .into();
    if m.venue.is_none() && m.arxiv.is_some() {
        m.venue = Some("arXiv".into());
    }
    m.pdf_url = open_access_pdf(v);
    Some(m)
}

/// `openAccessPdf.url` (empty strings are common).
pub fn open_access_pdf(v: &Value) -> Option<String> {
    v.pointer("/openAccessPdf/url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|u| u.starts_with("http"))
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Value {
        let p = format!("{}/../../fixtures/http/semanticscholar/{name}", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }

    #[test]
    fn parses_search() {
        let hits = parse_search(&fixture("search-toolwright.json"));
        assert!(!hits.is_empty());
        let t = &hits[0];
        assert_eq!(t.title, "External Interfaces Learned from Self-Labelled Text");
        assert_eq!(t.authors[0].family, "Dunsmore");
        assert_eq!(t.year, Some(2023));
        assert_eq!(t.arxiv.as_deref(), Some("9912.11370"));
        assert_eq!(t.pdf_url.as_deref(), Some("http://arxiv.org/pdf/9912.11370"));
        assert_eq!(t.entry_type, "misc");
    }

    #[test]
    fn parses_paper_and_errors() {
        let p = parse_paper(&fixture("paper-dps.json")).unwrap();
        assert_eq!(p.doi, None, "arXiv DOIs are dropped");
        assert_eq!(p.arxiv.as_deref(), Some("9912.10274"));
        assert_eq!(p.entry_type, "inproceedings");
        assert_eq!(p.pdf_url.as_deref(), Some("https://example.org/pdf/dps.pdf"));
        assert_eq!(p.authors[1].family, "Rothwell");
        assert!(parse_paper(&fixture("not-found.json")).is_none());
        assert!(parse_search(&fixture("rate-limited.json")).is_empty());
    }

    #[test]
    fn urls() {
        assert_eq!(
            paper_url(BASE, "DOI:10.5555/2020.1857"),
            "https://api.semanticscholar.org/graph/v1/paper/DOI:10.5555/2020.1857?fields=title,authors,year,venue,externalIds,openAccessPdf,publicationTypes"
        );
    }
}
