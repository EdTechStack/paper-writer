//! Crossref (`api.crossref.org`): `/works/{doi}` and `/works?query.bibliographic=`.

use serde_json::Value;

use super::meta::{Meta, clean_text};
use super::types::MetadataSource;
use crate::bib::venue_field;
use crate::model::Author;
use crate::service::normalize_doi;

pub const BASE: &str = "https://api.crossref.org";

/// Fields asked for in searches (keeps responses small).
const SELECT: &str = "DOI,title,subtitle,author,issued,published-print,published-online,created,container-title,type,page,volume,issue,publisher,URL,abstract,article-number";

pub fn work_url(base: &str, doi: &str) -> String {
    format!("{base}/works/{}", super::http::encode_path(doi))
}

pub fn search_url(base: &str, query: &str, rows: u32) -> String {
    format!("{base}/works?query.bibliographic={}&rows={rows}&select={SELECT}", super::http::encode_query(query))
}

/// `{"status":"ok","message":{…work…}}`.
pub fn parse_work(json: &Value) -> Option<Meta> {
    work(json.get("message")?)
}

/// `{"message":{"items":[…]}}`.
pub fn parse_search(json: &Value) -> Vec<Meta> {
    json.pointer("/message/items")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(work).collect())
        .unwrap_or_default()
}

fn first_str(v: &Value, key: &str) -> Option<String> {
    let s = match v.get(key)? {
        Value::Array(a) => a.first()?.as_str()?,
        Value::String(s) => s.as_str(),
        _ => return None,
    };
    let s = clean_text(s);
    (!s.is_empty()).then_some(s)
}

fn year_of(v: &Value) -> Option<i32> {
    ["issued", "published-print", "published-online", "published", "created"]
        .iter()
        .find_map(|k| v.get(*k)?.pointer("/date-parts/0/0")?.as_i64())
        .map(|y| y as i32)
}

/// Crossref `type` → BibTeX entry type.
pub fn entry_type(kind: &str) -> &'static str {
    match kind {
        "journal-article" => "article",
        "proceedings-article" => "inproceedings",
        "book-chapter" | "book-section" | "book-part" | "reference-entry" => "incollection",
        "book" | "monograph" | "edited-book" | "reference-book" => "book",
        "dissertation" => "phdthesis",
        "report" | "report-component" => "techreport",
        _ => "misc",
    }
}

fn work(v: &Value) -> Option<Meta> {
    let mut title = first_str(v, "title")?;
    if let Some(sub) = first_str(v, "subtitle")
        && !title.contains(':')
    {
        title = format!("{title}: {sub}");
    }
    let mut m = Meta::new(MetadataSource::Crossref, title);
    m.authors = v
        .get("author")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let family = p.get("family").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
                    let given = p.get("given").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
                    match (family, p.get("name").and_then(Value::as_str)) {
                        (Some(f), _) => Some(Author { family: f.to_string(), given: given.map(str::to_string) }),
                        // Consortium authors ("The Example Consortium").
                        (None, Some(n)) => Some(Author { family: n.trim().to_string(), given: None }),
                        (None, None) => None,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    m.year = year_of(v);
    let kind = v.get("type").and_then(Value::as_str).unwrap_or("");
    m.entry_type = entry_type(kind).to_string();
    let publisher = first_str(v, "publisher");
    m.venue = match venue_field(&m.entry_type) {
        "publisher" => publisher.clone(),
        _ if kind == "posted-content" => publisher.clone(),
        _ => first_str(v, "container-title"),
    };
    m.doi = v.get("DOI").and_then(Value::as_str).map(normalize_doi);
    m.url = m.doi.as_ref().map(|d| format!("https://doi.org/{d}"));
    m.pages = first_str(v, "page").map(|p| bib_pages(&p));
    m.abstract_text = first_str(v, "abstract").map(|a| a.trim_start_matches("Abstract").trim().to_string());
    for (key, field) in [("volume", "volume"), ("issue", "number")] {
        if let Some(s) = first_str(v, key) {
            m.extra.insert(field.into(), s);
        }
    }
    if m.pages.is_none()
        && let Some(n) = first_str(v, "article-number")
    {
        m.extra.insert("eid".into(), n);
    }
    if venue_field(&m.entry_type) != "publisher"
        && let Some(p) = publisher
        && matches!(m.entry_type.as_str(), "inproceedings" | "incollection" | "techreport")
    {
        m.extra.insert("publisher".into(), p);
    }
    Some(m)
}

/// "6372-6384" → "6372--6384".
pub fn bib_pages(p: &str) -> String {
    let p = p.trim();
    match p.split_once(['-', '–', '—']) {
        Some((a, b)) if !a.is_empty() && !b.trim_start_matches('-').is_empty() => {
            format!("{}--{}", a.trim(), b.trim_start_matches('-').trim())
        }
        _ => p.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Value {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/http/crossref/");
        serde_json::from_str(&std::fs::read_to_string(format!("{path}{name}")).unwrap()).unwrap()
    }

    #[test]
    fn parses_proceedings_work() {
        let m = parse_work(&fixture("work-dps.json")).unwrap();
        assert_eq!(m.title, "Two-Tower Models for Open-Domain Passage Search");
        assert_eq!(m.entry_type, "inproceedings");
        assert_eq!(m.year, Some(2020));
        assert_eq!(m.authors[0], Author { family: "Ballard".into(), given: Some("Rosa".into()) });
        assert_eq!(m.authors.len(), 4);
        assert_eq!(m.doi.as_deref(), Some("10.5555/2020.1857"));
        assert_eq!(m.pages.as_deref(), Some("6372--6384"));
        assert!(
            m.venue.as_deref().unwrap().contains("Empirical Methods in Natural Language Processing"),
            "{:?}",
            m.venue
        );
        assert_eq!(m.extra.get("publisher").map(String::as_str), Some("Northgate Academic Press"));
    }

    #[test]
    fn parses_journal_work() {
        let m = parse_work(&fixture("work-harbor.json")).unwrap();
        assert_eq!(m.entry_type, "article");
        assert_eq!(m.venue.as_deref(), Some("Array"));
        assert_eq!(m.extra.get("volume").map(String::as_str), Some("32"));
        assert_eq!(m.pages.as_deref(), Some("101399"));
        assert_eq!(m.year, Some(2026));
        assert_eq!(m.authors[0].family, "Northcott");
    }

    #[test]
    fn parses_search() {
        let hits = parse_search(&fixture("search-dps.json"));
        assert_eq!(hits.len(), 5);
        assert!(hits.iter().any(|h| h.doi.as_deref() == Some("10.5555/2020.1857")));
        let best = super::super::meta::best_match(
            hits,
            "Two-Tower Models for Open-Domain Passage Search",
            super::super::meta::AuthorEvidence::Text("Rosa Ballard, Caspar Rothwell"),
        )
        .unwrap();
        assert_eq!(best.doi.as_deref(), Some("10.5555/2020.1857"));
    }

    #[test]
    fn urls_and_pages() {
        assert_eq!(
            work_url(BASE, "10.1016/S0140-6736(20)30183-5"),
            "https://api.crossref.org/works/10.1016/S0140-6736%2820%2930183-5"
        );
        assert!(
            search_url(BASE, "Dense Passage", 5)
                .starts_with("https://api.crossref.org/works?query.bibliographic=Dense+Passage&rows=5")
        );
        assert_eq!(bib_pages("1457-1466"), "1457--1466");
        assert_eq!(bib_pages("e1001"), "e1001");
        assert_eq!(entry_type("posted-content"), "misc");
    }
}
