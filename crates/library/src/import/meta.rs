//! Metadata as a resolver returns it, before it becomes a [`PaperFile`].

use std::collections::BTreeMap;

use crate::citekey;
use crate::model::{Author, PaperFile};

use super::types::MetadataSource;

/// One resolver's answer (Crossref work, arXiv entry, Semantic Scholar paper, PDF, …).
#[derive(Debug, Clone, PartialEq)]
pub struct Meta {
    pub source: MetadataSource,
    pub title: String,
    pub authors: Vec<Author>,
    pub year: Option<i32>,
    pub venue: Option<String>,
    /// BibTeX entry type (`article`, `inproceedings`, `misc`, …).
    pub entry_type: String,
    pub doi: Option<String>,
    pub arxiv: Option<String>,
    pub url: Option<String>,
    pub pages: Option<String>,
    pub abstract_text: Option<String>,
    /// `volume`, `number`, `publisher`, … (BibTeX field names).
    pub extra: BTreeMap<String, String>,
    /// Open-access PDF location (arXiv PDF, `openAccessPdf`, Unpaywall).
    pub pdf_url: Option<String>,
}

impl Meta {
    pub fn new(source: MetadataSource, title: impl Into<String>) -> Meta {
        Meta {
            source,
            title: title.into(),
            authors: Vec::new(),
            year: None,
            venue: None,
            entry_type: "article".into(),
            doi: None,
            arxiv: None,
            url: None,
            pages: None,
            abstract_text: None,
            extra: BTreeMap::new(),
            pdf_url: None,
        }
    }

    /// Fill the paper's bibliographic fields (keeps reading state, highlights, collections).
    pub fn apply_to(&self, p: &mut PaperFile) {
        p.title = self.title.clone();
        p.authors = self.authors.clone();
        p.year = self.year;
        p.venue = self.venue.clone();
        p.entry_type = self.entry_type.clone();
        if self.doi.is_some() {
            p.doi = self.doi.clone();
        }
        if self.arxiv.is_some() {
            p.arxiv = self.arxiv.clone();
        }
        if self.url.is_some() {
            p.url = self.url.clone();
        }
        if self.pages.is_some() {
            p.pages = self.pages.clone();
        }
        if self.abstract_text.is_some() {
            p.abstract_text = self.abstract_text.clone();
        }
        for (k, v) in &self.extra {
            p.bibtex_extra.insert(k.clone(), v.clone());
        }
    }

    /// Fill only what the paper is missing (Citations "Fetch from Crossref").
    pub fn fill_missing(&self, p: &mut PaperFile) -> Vec<&'static str> {
        let mut filled = Vec::new();
        if p.title.trim().is_empty() && !self.title.is_empty() {
            p.title = self.title.clone();
            filled.push("title");
        }
        if p.authors.is_empty() && !self.authors.is_empty() {
            p.authors = self.authors.clone();
            filled.push("author");
        }
        macro_rules! fill {
            ($field:ident, $name:literal) => {
                if p.$field.is_none() && self.$field.is_some() {
                    p.$field = self.$field.clone();
                    filled.push($name);
                }
            };
        }
        fill!(year, "year");
        fill!(venue, "venue");
        fill!(doi, "doi");
        fill!(arxiv, "eprint");
        fill!(url, "url");
        fill!(pages, "pages");
        fill!(abstract_text, "abstract");
        for (k, v) in &self.extra {
            if !p.bibtex_extra.contains_key(k) {
                p.bibtex_extra.insert(k.clone(), v.clone());
            }
        }
        filled
    }

    /// Take the venue/pages/DOI/type of a published version (arXiv → Crossref), keeping
    /// the arXiv id and PDF.
    pub fn merge_published(&mut self, published: Meta) {
        let arxiv = self.arxiv.take();
        let pdf = self.pdf_url.take();
        let abstract_text = self.abstract_text.take();
        *self = Meta {
            arxiv,
            pdf_url: pdf,
            abstract_text: published.abstract_text.clone().or(abstract_text),
            authors: if published.authors.is_empty() { std::mem::take(&mut self.authors) } else { published.authors },
            ..published
        };
    }
}

/// "Xenia Dunsmore" → family `Dunsmore`, given `Xenia`; particles stay with the family name
/// ("Aäron van den Oord" → `van den Oord`); "Abernathy, Dario" is read as family-first.
pub fn split_name(name: &str) -> Author {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some((family, given)) = name.split_once(',') {
        let given = given.trim();
        return Author { family: family.trim().to_string(), given: (!given.is_empty()).then(|| given.to_string()) };
    }
    let words: Vec<&str> = name.split(' ').collect();
    if words.len() < 2 {
        return Author { family: name, given: None };
    }
    // Suffixes belong to the family name ("Martin Luther King Jr.").
    let mut end = words.len();
    if end > 2 && matches!(words[end - 1].trim_end_matches('.'), "Jr" | "Sr" | "II" | "III" | "IV") {
        end -= 1;
    }
    let mut start = end - 1;
    while start > 1 && is_particle(words[start - 1]) {
        start -= 1;
    }
    Author { family: words[start..].join(" "), given: Some(words[..start].join(" ")) }
}

fn is_particle(w: &str) -> bool {
    matches!(
        w,
        "van"
            | "von"
            | "de"
            | "der"
            | "den"
            | "del"
            | "della"
            | "di"
            | "da"
            | "le"
            | "la"
            | "du"
            | "dos"
            | "das"
            | "ter"
            | "ten"
            | "zu"
            | "af"
            | "bin"
            | "al"
            | "el"
    )
}

/// Collapse whitespace and drop stray markup (`<i>…</i>`, JATS) from titles/abstracts.
pub fn clean_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            _ if in_tag => {}
            _ => out.push(c),
        }
    }
    let out = out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"");
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    // "Title ." left by removed tags.
    out.replace(" .", ".").replace(" ,", ",").replace(" :", ":")
}

/// Normalized title for similarity: folded, lowercase, non-alphanumerics → single spaces.
pub fn norm_title(t: &str) -> String {
    let folded = citekey::fold(t).to_lowercase();
    let mut out = String::with_capacity(folded.len());
    for c in folded.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with(' ') && !out.is_empty() {
            out.push(' ');
        }
    }
    out.trim_end().to_string()
}

/// Title similarity in `[0, 1]` (normalized Levenshtein on normalized titles). A
/// subtitle-less match ("Quarry" vs "Quarry: Retrieval-Augmented …") counts as the shorter title.
pub fn title_similarity(a: &str, b: &str) -> f64 {
    let (a, b) = (norm_title(a), norm_title(b));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    strsim::normalized_levenshtein(&a, &b)
}

/// Required title similarity for accepting a search hit (§2.2 step 3).
pub const TITLE_THRESHOLD: f64 = 0.92;

/// What we know about the authors of the thing being resolved.
#[derive(Debug, Clone, Copy)]
pub enum AuthorEvidence<'a> {
    /// Parsed names (BibTeX, Zotero, PDF metadata).
    Names(&'a [Author]),
    /// Free text where the first author's name must appear (PDF pages 1–2, info dict author).
    Text(&'a str),
    /// A typed title (01C): the user confirms the card, no author check.
    None,
}

/// Does the candidate's first author match the evidence (folded family names)?
pub fn first_author_matches(candidate: &[Author], evidence: AuthorEvidence<'_>) -> bool {
    let Some(first) = candidate.first() else {
        return matches!(evidence, AuthorEvidence::None);
    };
    let fam = name_key(&first.family);
    if fam.is_empty() {
        return false;
    }
    match evidence {
        AuthorEvidence::None => true,
        AuthorEvidence::Names(names) => names.first().is_some_and(|a| {
            let other = name_key(&a.family);
            // "van den Oord" vs "Oord"; hyphenated names split by some sources.
            !other.is_empty() && (other == fam || other.ends_with(&fam) || fam.ends_with(&other))
        }),
        AuthorEvidence::Text(text) => {
            let hay = name_key_spaced(text);
            hay.split(' ').any(|w| w == fam) || hay.contains(&name_key_spaced(&first.family))
        }
    }
}

fn name_key(s: &str) -> String {
    citekey::fold(s).chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect()
}

fn name_key_spaced(s: &str) -> String {
    let mut out = String::new();
    for c in citekey::fold(s).chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if c == '-' || c == '\'' {
            // "Selwyn-Ross" stays one word.
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out
}

/// Accept a search hit for `title` (§2.2: similarity ≥ 0.92 and first author matches).
pub fn accept(candidate: &Meta, title: &str, evidence: AuthorEvidence<'_>) -> bool {
    title_similarity(&candidate.title, title) >= TITLE_THRESHOLD && first_author_matches(&candidate.authors, evidence)
}

/// Best acceptable hit of a search.
pub fn best_match(hits: Vec<Meta>, title: &str, evidence: AuthorEvidence<'_>) -> Option<Meta> {
    hits.into_iter()
        .filter(|m| accept(m, title, evidence))
        .max_by(|a, b| title_similarity(&a.title, title).total_cmp(&title_similarity(&b.title, title)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(family: &str) -> Author {
        Author { family: family.into(), given: None }
    }

    #[test]
    fn names() {
        let cases = [
            ("Xenia Dunsmore", "Dunsmore", Some("Xenia")),
            ("Aäron van den Oord", "van den Oord", Some("Aäron")),
            ("Abernathy, Dario", "Abernathy", Some("Dario")),
            ("Wen-tau Yih", "Yih", Some("Wen-tau")),
            ("Plato", "Plato", None),
            ("Martin Luther King Jr.", "King Jr.", Some("Martin Luther")),
            ("  Sven   Selwyn-Ross ", "Selwyn-Ross", Some("Sven")),
        ];
        for (input, family, given) in cases {
            let au = split_name(input);
            assert_eq!(au.family, family, "{input}");
            assert_eq!(au.given.as_deref(), given, "{input}");
        }
    }

    #[test]
    fn title_match_logic() {
        let t = "External Interfaces Learned from Self-Labelled Text";
        assert_eq!(title_similarity(t, "external interfaces learned from self-labelled text!"), 1.0);
        assert!(title_similarity(t, "External Interface Learned from Self-Labelled Text") >= TITLE_THRESHOLD);
        assert!(title_similarity(t, "Language Models Can Teach Themselves to Use Tools") < TITLE_THRESHOLD);
        assert!(
            title_similarity("Layered Query-Key Networks for Sequence Transduction", "Attention Is Not All You Need")
                < 1.0
        );
        assert_eq!(title_similarity("", t), 0.0);

        let mut m = Meta::new(MetadataSource::Crossref, t);
        m.authors = vec![a("Dunsmore"), a("Selwyn")];
        assert!(accept(&m, t, AuthorEvidence::Names(&[a("Dunsmore")])));
        assert!(!accept(&m, t, AuthorEvidence::Names(&[a("Selwyn")])));
        assert!(accept(&m, t, AuthorEvidence::Text("Xenia Dunsmore* Sven Selwyn Dilip Ulverston")));
        assert!(!accept(&m, t, AuthorEvidence::Text("Sven Selwyn Dilip Ulverston")));
        assert!(accept(&m, t, AuthorEvidence::None));
        // Diacritics and particles.
        m.authors = vec![a("Brückner")];
        assert!(first_author_matches(&m.authors, AuthorEvidence::Text("Heinrich Bruckner, UCL")));
        m.authors = vec![a("Oord")];
        assert!(first_author_matches(&m.authors, AuthorEvidence::Names(&[a("van den Oord")])));
        // No authors on a hit: only acceptable for a typed title.
        m.authors.clear();
        assert!(!accept(&m, t, AuthorEvidence::Text("Xenia Dunsmore")));
    }

    #[test]
    fn best_match_picks_closest_acceptable() {
        let t = "Two-Tower Models for Open-Domain Passage Search";
        let mut good = Meta::new(MetadataSource::Crossref, t);
        good.authors = vec![a("Ballard")];
        let mut other = Meta::new(MetadataSource::Crossref, "Passage Search for Open Domain QA");
        other.authors = vec![a("Ballard")];
        let got = best_match(vec![other, good.clone()], t, AuthorEvidence::Text("Rosa Ballard")).unwrap();
        assert_eq!(got.title, t);
        assert!(best_match(vec![good], t, AuthorEvidence::Text("Someone Else")).is_none());
    }

    #[test]
    fn cleans_markup() {
        assert_eq!(
            clean_text("<jats:p>Open-domain  QA <i>relies</i> on\n retrieval.</jats:p>"),
            "Open-domain QA relies on retrieval."
        );
        assert_eq!(clean_text("A &amp; B"), "A & B");
    }
}
