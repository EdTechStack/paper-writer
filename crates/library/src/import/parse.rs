//! What the user pasted or typed (⌘V in the Library, the 01C field): DOI, doi.org URL,
//! arXiv URL/id, BibTeX text, or a title.

use pdf::detect::{detect_arxiv, detect_doi};

use crate::service::{normalize_arxiv, normalize_doi};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Query {
    /// Normalized (lowercase, no `https://doi.org/`).
    Doi(String),
    /// Version stripped (`9912.11370`, `cs/0112017`).
    Arxiv(String),
    /// One or more BibTeX entries.
    Bibtex(String),
    Title(String),
    /// Too short / not recognizable yet.
    Invalid,
}

impl Query {
    /// Stable cache key (`doi:…`, `arxiv:…`, `title:…`).
    pub fn key(&self) -> String {
        match self {
            Query::Doi(d) => format!("doi:{d}"),
            Query::Arxiv(a) => format!("arxiv:{a}"),
            Query::Bibtex(b) => format!("bibtex:{}", b.len()),
            Query::Title(t) => format!("title:{}", super::meta::norm_title(t)),
            Query::Invalid => "invalid".into(),
        }
    }

    /// Label of a pending row ("9912.11370", "10.1145/…").
    pub fn label(&self) -> String {
        match self {
            Query::Doi(d) => d.clone(),
            Query::Arxiv(a) => format!("arXiv:{a}"),
            Query::Bibtex(_) => "BibTeX".into(),
            Query::Title(t) => t.clone(),
            Query::Invalid => String::new(),
        }
    }
}

/// arXiv's own DOIs (`10.48550/arXiv.9912.11370`) are DataCite, not Crossref: resolve via arXiv.
fn arxiv_doi(doi: &str) -> Option<String> {
    let rest = doi.strip_prefix("10.48550/arxiv.")?;
    Some(normalize_arxiv(rest))
}

fn looks_like_bibtex(text: &str) -> bool {
    let t = text.trim_start();
    t.starts_with('@') && t.contains('{') && t[1..].chars().take_while(|c| c.is_ascii_alphabetic()).count() >= 3
}

/// Classify one query (the 01C field).
pub fn classify(text: &str) -> Query {
    let t = text.trim();
    if t.is_empty() {
        return Query::Invalid;
    }
    if looks_like_bibtex(t) {
        return Query::Bibtex(t.to_string());
    }
    // A DOI anywhere in a short input (doi.org URL, "doi:10.…", bare).
    let one_token = !t.contains(char::is_whitespace) || t.to_ascii_lowercase().starts_with("doi:");
    if one_token && let Some(doi) = detect_doi(t) {
        let doi = normalize_doi(&doi);
        return match arxiv_doi(&doi) {
            Some(a) => Query::Arxiv(a),
            None => Query::Doi(doi),
        };
    }
    if let Some(id) = detect_arxiv(t)
        && (one_token || t.to_ascii_lowercase().starts_with("arxiv"))
    {
        return Query::Arxiv(normalize_arxiv(&id));
    }
    if one_token && (t.starts_with("http://") || t.starts_with("https://") || t.starts_with("www.")) {
        // Other URLs are not supported (yet): nothing to look up.
        return Query::Invalid;
    }
    let words = t.split_whitespace().count();
    if words >= 3 || (words >= 2 && t.chars().count() >= 12) || t.chars().count() >= 20 {
        Query::Title(t.split_whitespace().collect::<Vec<_>>().join(" "))
    } else {
        Query::Invalid
    }
}

/// ⌘V in the Library: BibTeX text is one item; otherwise every line that is a DOI or
/// arXiv id becomes one item (a pasted list of references), else the whole text as one query.
pub fn paste_items(text: &str) -> Vec<Query> {
    let t = text.trim();
    if t.is_empty() {
        return Vec::new();
    }
    if looks_like_bibtex(t) {
        return vec![Query::Bibtex(t.to_string())];
    }
    let lines: Vec<&str> = t.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.len() > 1 {
        let ids: Vec<Query> =
            lines.iter().map(|l| classify(l)).filter(|q| matches!(q, Query::Doi(_) | Query::Arxiv(_))).collect();
        if !ids.is_empty() {
            let mut seen = std::collections::HashSet::new();
            return ids.into_iter().filter(|q| seen.insert(q.key())).collect();
        }
    }
    match classify(t) {
        Query::Invalid => Vec::new(),
        q => vec![q],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_queries() {
        let cases: &[(&str, Query)] = &[
            ("https://arxiv.org/abs/9912.11370", Query::Arxiv("9912.11370".into())),
            ("arxiv.org/pdf/9912.11370v2.pdf", Query::Arxiv("9912.11370".into())),
            ("arXiv:9912.10000v4", Query::Arxiv("9912.10000".into())),
            ("9912.11370", Query::Arxiv("9912.11370".into())),
            ("9912.11370v3", Query::Arxiv("9912.11370".into())),
            ("https://arxiv.org/abs/cs/0112017", Query::Arxiv("cs/0112017".into())),
            ("10.48550/arXiv.9912.11370", Query::Arxiv("9912.11370".into())),
            ("https://doi.org/10.48550/arXiv.9912.10000", Query::Arxiv("9912.10000".into())),
            ("https://doi.org/10.5555/2020.1211", Query::Doi("10.5555/2020.1211".into())),
            ("http://dx.doi.org/10.5555/2020.1857", Query::Doi("10.5555/2020.1857".into())),
            ("doi: 10.1016/S0140-6736(20)30183-5", Query::Doi("10.1016/s0140-6736(20)30183-5".into())),
            ("10.5555/2020.1211.", Query::Doi("10.5555/2020.1211".into())),
            (
                "Two-Tower Models for Open-Domain Passage Search",
                Query::Title("Two-Tower Models for Open-Domain Passage Search".into()),
            ),
            ("Gadget", Query::Invalid),
            ("10.1", Query::Invalid),
            ("https://example.com/paper", Query::Invalid),
            ("", Query::Invalid),
        ];
        for (input, want) in cases {
            assert_eq!(&classify(input), want, "{input}");
        }
        assert!(matches!(classify("@article{x2020, title={X}}"), Query::Bibtex(_)));
        // A title that mentions arXiv is still a title.
        assert!(matches!(classify("Notes on arXiv:9912.11370 and other papers"), Query::Title(_)));
    }

    #[test]
    fn paste_lists() {
        let list = "10.5555/2020.1211\nhttps://arxiv.org/abs/9912.11370\n\n9912.11370v2\nnot an id";
        assert_eq!(paste_items(list), vec![Query::Doi("10.5555/2020.1211".into()), Query::Arxiv("9912.11370".into())]);
        let bib = "@inproceedings{abernathy2020selecting,\n  title = {RAG},\n}\n@misc{b, title={B}}";
        assert_eq!(paste_items(bib).len(), 1);
        assert_eq!(paste_items("  "), Vec::<Query>::new());
        assert_eq!(paste_items("hello"), Vec::<Query>::new());
    }
}
