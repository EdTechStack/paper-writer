//! arXiv (`export.arxiv.org/api/query?id_list=`): Atom feed parsed with `quick-xml`.

use quick_xml::Reader;
use quick_xml::events::Event;

use super::meta::{Meta, clean_text, split_name};
use super::types::MetadataSource;
use crate::service::{normalize_arxiv, normalize_doi};

pub const BASE: &str = "https://export.arxiv.org";
pub const PDF_BASE: &str = "https://arxiv.org";

pub fn query_url(base: &str, ids: &[&str]) -> String {
    format!("{base}/api/query?id_list={}&max_results={}", ids.join(","), ids.len().max(1))
}

/// PDF of the latest version (`https://arxiv.org/pdf/9912.11370`).
pub fn pdf_url(id: &str) -> String {
    format!("{PDF_BASE}/pdf/{id}")
}

/// One `<entry>`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    /// Version stripped.
    pub id: String,
    pub title: String,
    pub summary: String,
    pub authors: Vec<String>,
    /// `2023-02-09T18:59:15Z`.
    pub published: String,
    /// Published version (`<arxiv:doi>`).
    pub doi: Option<String>,
    pub journal_ref: Option<String>,
    pub comment: Option<String>,
    pub pdf: Option<String>,
}

impl Entry {
    pub fn to_meta(&self) -> Meta {
        let mut m = Meta::new(MetadataSource::Arxiv, clean_text(&self.title));
        m.authors = self.authors.iter().map(|a| split_name(a)).collect();
        m.year = self.published.get(..4).and_then(|y| y.parse().ok());
        m.entry_type = "misc".into();
        m.venue = Some("arXiv".into());
        m.arxiv = Some(self.id.clone());
        m.url = Some(format!("https://arxiv.org/abs/{}", self.id));
        let abs = clean_text(&self.summary);
        m.abstract_text = (!abs.is_empty()).then_some(abs);
        m.pdf_url = Some(pdf_url(&self.id));
        m
    }
}

/// Entries of a feed; an empty feed (unknown id) or arXiv's "Error" entry gives none.
pub fn parse_feed(xml: &str) -> Vec<Entry> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut out = Vec::new();
    let mut cur: Option<Entry> = None;
    let mut path: Vec<String> = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.name().as_ref().to_string();
                if name == "entry" {
                    cur = Some(Entry::default());
                }
                if name == "link" {
                    link(&e, cur.as_mut());
                }
                path.push(name);
            }
            Ok(Event::Empty(e)) => {
                if e.name().as_ref() == "link" {
                    link(&e, cur.as_mut());
                }
            }
            Ok(Event::Text(t)) => {
                let Some(entry) = cur.as_mut() else { continue };
                let raw = t.into_inner();
                let text =
                    quick_xml::escape::unescape(&raw).map(|s| s.into_owned()).unwrap_or_else(|_| raw.into_owned());
                push_text(entry, &path, &text);
            }
            Ok(Event::GeneralRef(r)) => {
                // `&amp;` etc. arrive separately from the text around them in quick-xml ≥ 0.38.
                let Some(entry) = cur.as_mut() else { continue };
                let ch = match r.as_ref() {
                    "amp" => "&".to_string(),
                    "lt" => "<".into(),
                    "gt" => ">".into(),
                    "quot" => "\"".into(),
                    "apos" => "'".into(),
                    _ => match r.resolve_char_ref() {
                        Ok(Some(c)) => c.to_string(),
                        _ => String::new(),
                    },
                };
                push_text(entry, &path, &ch);
            }
            Ok(Event::CData(t)) => {
                if let Some(entry) = cur.as_mut() {
                    push_text(entry, &path, t.as_ref());
                }
            }
            Ok(Event::End(e)) => {
                path.pop();
                if e.name().as_ref() == "entry"
                    && let Some(entry) = cur.take()
                    && !entry.id.is_empty()
                    && entry.title.trim() != "Error"
                {
                    out.push(entry);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                tracing::debug!(error = %e, "bad arXiv feed");
                break;
            }
            _ => {}
        }
    }
    out
}

fn push_text(entry: &mut Entry, path: &[String], text: &str) {
    let leaf = path.last().map(String::as_str).unwrap_or("");
    let parent = path.len().checked_sub(2).and_then(|i| path.get(i)).map(String::as_str);
    let append = |s: &mut String| {
        s.push_str(text);
    };
    match (parent, leaf) {
        (Some("entry"), "id") => {
            let raw = text.trim();
            let id = raw.rsplit_once("/abs/").map(|(_, id)| id).unwrap_or(raw);
            entry.id = normalize_arxiv(id);
        }
        (Some("entry"), "title") => append(&mut entry.title),
        (Some("entry"), "summary") => append(&mut entry.summary),
        (Some("entry"), "published") => append(&mut entry.published),
        (Some("entry"), "arxiv:doi") => entry.doi = Some(normalize_doi(text)),
        (Some("entry"), "arxiv:journal_ref") => {
            entry.journal_ref.get_or_insert_with(String::new).push_str(text);
        }
        (Some("entry"), "arxiv:comment") => {
            entry.comment.get_or_insert_with(String::new).push_str(text);
        }
        (Some("author"), "name") => {
            if text.trim().is_empty() {
                return;
            }
            entry.authors.push(text.trim().to_string());
        }
        _ => {}
    }
}

fn link(e: &quick_xml::events::BytesStart<'_>, entry: Option<&mut Entry>) {
    let Some(entry) = entry else { return };
    let mut href = None;
    let mut title = None;
    for a in e.attributes().flatten() {
        let v = a.value.to_string();
        match a.key.as_ref() {
            "href" => href = Some(v),
            "title" => title = Some(v),
            _ => {}
        }
    }
    match title.as_deref() {
        Some("pdf") => entry.pdf = href,
        Some("doi") if entry.doi.is_none() => {
            entry.doi = href.map(|h| normalize_doi(&h));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!("{}/../../fixtures/http/arxiv/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn parses_toolwright() {
        let entries = parse_feed(&fixture("toolwright.xml"));
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(e.id, "9912.11370");
        assert_eq!(e.title, "External Interfaces Learned from Self-Labelled Text");
        assert_eq!(e.authors[0], "Xenia Dunsmore");
        assert!(e.authors.iter().any(|a| a == "Sven Selwyn"), "{:?}", e.authors);
        let m = e.to_meta();
        assert_eq!(m.year, Some(2023));
        assert_eq!(m.authors[0].family, "Dunsmore");
        assert_eq!(m.arxiv.as_deref(), Some("9912.11370"));
        assert_eq!(m.pdf_url.as_deref(), Some("https://arxiv.org/pdf/9912.11370"));
        assert_eq!(m.entry_type, "misc");
        assert!(m.abstract_text.as_deref().unwrap().starts_with("We describe a small"));
        // The cite key the acceptance test expects.
        let mut p = crate::model::PaperFile::new("", chrono::Utc::now());
        m.apply_to(&mut p);
        let input = crate::citekey::CitekeyInput { authors: &p.authors, year: p.year, title: &p.title };
        assert_eq!(
            crate::citekey::generate(crate::citekey::DEFAULT_PATTERN, &input, &|_| false),
            "dunsmore2023external"
        );
    }

    #[test]
    fn parses_others() {
        let dpr = &parse_feed(&fixture("dps.xml"))[0];
        assert_eq!(dpr.id, "9912.10274");
        assert_eq!(dpr.authors[1], "Caspar Rothwell");
        assert_eq!(
            dpr.comment.as_deref(),
            Some("Proceedings of the 2020 Conference on Empirical Methods in Natural Language Processing (EMNLP)")
        );
        assert_eq!(dpr.doi, None);
        let rag = &parse_feed(&fixture("grounded.xml"))[0];
        assert_eq!(rag.id, "9912.10000");
        assert_eq!(rag.to_meta().authors[3].family, "Jessup");
        let published = &parse_feed(&fixture("published-doi.xml"))[0];
        assert_eq!(published.doi.as_deref(), Some("10.5555/2026.4444"));
        assert_eq!(published.journal_ref.as_deref(), Some("Array 32 (2026) 101399"));
        assert!(parse_feed(&fixture("not-found.xml")).is_empty());
        assert!(parse_feed("<not xml").is_empty());
    }

    #[test]
    fn keeps_entities_cdata_and_whitespace() {
        let feed = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom" xmlns:arxiv="http://arxiv.org/schemas/atom">
  <entry>
    <id>http://arxiv.org/abs/2401.00001v2</id>
    <title>  A&amp;B:&#233;tude  </title>
    <summary><![CDATA[We test <tags> & raw text.]]></summary>
    <author><name>Renée O'Neill</name></author>
    <published>2024-01-02T03:04:05Z</published>
    <arxiv:doi>10.5555/2024.0001</arxiv:doi>
    <arxiv:journal_ref>
  Array 32 (2026) 101399
</arxiv:journal_ref>
    <link href="https://arxiv.org/pdf/2401.00001v2" title="pdf"/>
  </entry>
</feed>"#;
        let entries = parse_feed(feed);
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(e.id, "2401.00001");
        assert_eq!(e.title, "A&B:étude");
        assert_eq!(e.summary, "We test <tags> & raw text.");
        assert_eq!(e.authors, vec!["Renée O'Neill"]);
        assert_eq!(e.published, "2024-01-02T03:04:05Z");
        assert_eq!(e.doi.as_deref(), Some("10.5555/2024.0001"));
        assert_eq!(e.journal_ref.as_deref(), Some("Array 32 (2026) 101399"));
        assert_eq!(e.pdf.as_deref(), Some("https://arxiv.org/pdf/2401.00001v2"));
    }

    #[test]
    fn urls() {
        assert_eq!(
            query_url(BASE, &["9912.11370"]),
            "https://export.arxiv.org/api/query?id_list=9912.11370&max_results=1"
        );
    }
}
