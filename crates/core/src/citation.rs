//! Citation styles: the one list of styles the app offers (Issue 11).
//!
//! Every engine reads this table: Typst uses `typst_name`, LaTeX uses the
//! biblatex style and its TeX package. `kind` and `page_wording` decide how a
//! page is written in the text; biblatex adds "p." or "S." itself, so its
//! styles always use bare pages.

use serde::{Deserialize, Serialize};

/// How a style names its sources in the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum CitationKind {
    /// (Khan, 2018, p. 4)
    AuthorDate,
    /// (Khan 4)
    AuthorPage,
    /// [1, p. 4]
    Numeric,
    /// (Hof26)
    Label,
    /// Footnote ending in 4.
    Notes,
}

/// How the app writes a page inside the citation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum PageWording {
    /// "p. 4" / "pp. 4–5" (or "S." in German).
    Labelled,
    /// "4" / "4–5".
    Bare,
}

/// The biblatex style and the TeX package that provides it (`None` = base biblatex).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct BiblatexStyle {
    pub style: String,
    pub package: Option<String>,
}

/// One citation style (see the table in `docs/plan/11-citation-helper.md` §7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct CitationStyle {
    pub id: String,
    /// Name shown in the UI (styles, picker, Document Settings).
    pub name: String,
    /// CSL name Typst understands (`None` = Typst cannot do this style).
    #[specta(optional)]
    pub typst_name: Option<String>,
    /// biblatex style + TeX package (`None` = LaTeX cannot do this style).
    #[specta(optional)]
    pub biblatex: Option<BiblatexStyle>,
    pub kind: CitationKind,
    pub page_wording: PageWording,
}

fn style(
    id: &str,
    name: &str,
    typst: Option<&str>,
    biblatex: Option<(&str, Option<&str>)>,
    kind: CitationKind,
    page_wording: PageWording,
) -> CitationStyle {
    CitationStyle {
        id: id.into(),
        name: name.into(),
        typst_name: typst.map(Into::into),
        biblatex: biblatex
            .map(|(style, package)| BiblatexStyle { style: style.into(), package: package.map(Into::into) }),
        kind,
        page_wording,
    }
}

/// The engine the target file uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum CiteSyntax {
    Typst,
    Latex,
}

/// The citation machinery declared by a LaTeX document (`None` = plain BibTeX).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum BibPackage {
    Biblatex,
    Natbib,
    None,
}

/// Everything an insertion needs (Issue 11). Read from the live document text
/// of the open project, never from a UI cache.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct CiteContext {
    /// Typst or LaTeX, decided by the target file.
    pub syntax: CiteSyntax,
    /// LaTeX bibliography package (`None` for Typst or plain BibTeX).
    #[specta(optional)]
    pub bib_package: Option<BibPackage>,
    /// csquotes is loaded (LaTeX only).
    pub csquotes: bool,
    /// Current style id of the document (unknown ids are shown as they are).
    pub style: String,
    /// Page wording already resolved (biblatex is always `bare`).
    pub page_wording: PageWording,
    /// Main document language (`en`, `de`).
    pub language: String,
}

/// One recognised page text: a single page or a range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageNumber {
    /// `4`, `iv`
    Single(String),
    /// `4–5`, `xii–xiv` (numbers keep their case)
    Range(String, String),
}

impl PageNumber {
    /// `4` or `4–5` (ranges always use an en dash).
    pub fn bare(&self) -> String {
        match self {
            PageNumber::Single(n) => n.clone(),
            PageNumber::Range(a, b) => format!("{a}–{b}"),
        }
    }
}

/// Parse a recognised page text: `p. N`, `pp. N–M`, `S. N`, `S. N–M`, `N`, `N–M`
/// (hyphen or en dash; N/M are Arabic digits or Roman numerals). Everything else is `None`.
pub fn parse_page_text(text: &str) -> Option<PageNumber> {
    let t = text.trim();
    if let Some(rest) = labelled(t, "pp.") {
        let (a, b) = split_range(rest)?;
        return Some(PageNumber::Range(a, b));
    }
    if let Some(rest) = labelled(t, "p.") {
        return is_page_number(rest).then(|| PageNumber::Single(rest.to_string()));
    }
    if let Some(rest) = labelled(t, "S.") {
        if let Some((a, b)) = split_range(rest) {
            return Some(PageNumber::Range(a, b));
        }
        return is_page_number(rest).then(|| PageNumber::Single(rest.to_string()));
    }
    if let Some((a, b)) = split_range(t) {
        return Some(PageNumber::Range(a, b));
    }
    is_page_number(t).then(|| PageNumber::Single(t.to_string()))
}

/// Text after a label prefix that must be followed by whitespace (`p. 4`, not `p.4`).
fn labelled<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(prefix)?;
    let first = rest.chars().next()?;
    first.is_whitespace().then(|| rest.trim())
}

fn split_range(text: &str) -> Option<(String, String)> {
    let (a, b) = text.split_once(['–', '-'])?;
    let (a, b) = (a.trim(), b.trim());
    (is_page_number(a) && is_page_number(b)).then(|| (a.to_string(), b.to_string()))
}

fn is_page_number(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    if text.bytes().all(|b| b.is_ascii_digit()) {
        return true;
    }
    is_roman(text)
}

/// Strict Roman numeral check (case-insensitive): `i`, `iv`, `xii`, `mcmxciv` …
fn is_roman(text: &str) -> bool {
    let vals = |c: char| match c.to_ascii_uppercase() {
        'I' => Some(1u32),
        'V' => Some(5),
        'X' => Some(10),
        'L' => Some(50),
        'C' => Some(100),
        'D' => Some(500),
        'M' => Some(1000),
        _ => None,
    };
    let mut total = 0u32;
    let mut prev = 0u32;
    let mut count = 0u32;
    for c in text.chars() {
        let Some(v) = vals(c) else { return false };
        if v == prev {
            count += 1;
            // No numeral repeats four times (IIII, VV, …).
            if count > 3 || matches!(v, 5 | 50 | 500) && count > 1 {
                return false;
            }
        } else {
            count = 1;
        }
        if v > prev {
            total += v - prev;
        } else {
            total += v;
        }
        prev = v;
    }
    // A canonical numeral never needs more than a handful of thousands.
    total > 0 && total <= 3999
}

/// Rewrite a recognised page text into the wording of another style.
///
/// `from` and `to` are the page wordings of the old and new style; `lang` is
/// the document language (`de` writes `S.`, everything else `p.`/`pp.`).
/// Returns `None` for every text that is not recognised.
pub fn rewrite_page_text(text: &str, _from: PageWording, to: PageWording, lang: &str) -> Option<String> {
    let page = parse_page_text(text)?;
    Some(format_page_text(&page, to, lang))
}

/// The page text of a parsed page in `wording` for `lang`.
pub fn format_page_text(page: &PageNumber, wording: PageWording, lang: &str) -> String {
    match wording {
        PageWording::Bare => page.bare(),
        PageWording::Labelled => {
            let german = lang.to_ascii_lowercase().starts_with("de");
            match page {
                PageNumber::Single(n) => format!("{}{n}", if german { "S. " } else { "p. " }),
                PageNumber::Range(a, b) => {
                    if german {
                        format!("S. {a}–{b}")
                    } else {
                        format!("pp. {a}–{b}")
                    }
                }
            }
        }
    }
}

/// The style id a `citation-style` config path stands for: our own `styles/mla.csl`
/// is MLA; another `.csl` file is an own style named by its project path.
pub fn style_id_from_path(path: &str) -> String {
    let stem = std::path::Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or(path);
    if style_by_id(stem).is_some_and(|s| s.typst_name.as_deref() == Some(stem)) {
        stem.to_string()
    } else {
        path.to_string()
    }
}

/// Name shown for a style id (built-in name; own styles from the file name; unknown as is).
pub fn style_name(id: &str) -> String {
    if let Some(style) = style_by_id(id) {
        return style.name;
    }
    if id.to_ascii_lowercase().ends_with(".csl") {
        return std::path::Path::new(id).file_stem().and_then(|s| s.to_str()).unwrap_or(id).to_string();
    }
    id.to_string()
}

/// A page text that could not be rewritten (or restored), for the toast detail list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct StylePlace {
    /// Project-relative file (`chapters/03-retrieval.typ`).
    pub file: String,
    /// Chapter label ("Ch 3") or the file stem.
    pub chapter: String,
    /// 1-based line of the page text.
    pub line: u32,
    /// The page text as written.
    pub text: String,
}

/// What `citations_set_style` changed (Issue 11 §2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct StyleChange {
    pub old_style: String,
    pub new_style: String,
    /// Number of recognised page texts rewritten.
    pub adjusted: u32,
    /// Page texts that are not one of the recognised forms.
    pub unrecognised: Vec<StylePlace>,
    /// Token for `citations_undo_style`.
    pub undo_token: String,
}

/// What `citations_undo_style` restored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct StyleUndo {
    pub restored: u32,
    /// Places whose text changed after the style change (never overwritten).
    pub failed: Vec<StylePlace>,
}

/// One row of the style picker for a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct PickerStyle {
    /// Style id to pass to `citations_set_style` (`apa`, `styles/own.csl`, …).
    pub id: String,
    /// Name shown in the picker (CSL title for own files).
    pub name: String,
    /// How the style cites in the text.
    pub kind: CitationKind,
    /// Is this the document's current style?
    pub current: bool,
    /// The template sets the style (ACL, IEEE); the row is read-only.
    pub set_by_template: bool,
}

/// What the style picker needs for a document: the styles this document can
/// use in display order, plus own CSL files (Typst only). Same shape for both engines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct StylePicker {
    pub styles: Vec<PickerStyle>,
    pub own_files: Vec<StyleFile>,
    /// Current style id.
    pub current: String,
    /// The template locks the citation style.
    pub set_by_template: bool,
}

/// A style file added to the project (`styles/<name>.csl`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct StyleFile {
    /// Style id to pass to `citations_set_style` (`styles/<name>.csl`).
    pub id: String,
    /// Name shown in the picker (from the file name).
    pub name: String,
    /// Project-relative path (`styles/<name>.csl`).
    pub path: String,
}

/// Field → suggested citation style (Issue 11 C9). English and German field
/// names; unknown fields give no hint.
pub fn field_hint(field: &str) -> Option<&'static str> {
    let norm = field.trim().to_lowercase();
    let norm = norm.split(['(', '/', ',']).next().unwrap_or(&norm).trim();
    let has = |words: &[&str]| words.iter().any(|w| norm.contains(w));
    const PSYCHOLOGY: &[&str] = &[
        "psychology",
        "psychologie",
        "education",
        "pädagogik",
        "pedagogy",
        "social sciences",
        "sozialwissenschaften",
        "soziologie",
        "sociology",
        "business",
        "wirtschaftswissenschaften",
        "bwl",
        "economics",
        "volkswirtschaftslehre",
        "vwl",
    ];
    const COMPUTER: &[&str] = &[
        "computer science",
        "informatics",
        "informatik",
        "wirtschaftsinformatik",
        "engineering",
        "ingenieurwesen",
        "ingenieurwissenschaften",
        "electrical engineering",
        "elektrotechnik",
        "software engineering",
        "computer engineering",
        "data science",
    ];
    const LANGUAGES: &[&str] = &[
        "languages",
        "sprachen",
        "literature",
        "literatur",
        "literaturwissenschaft",
        "linguistics",
        "linguistik",
        "language and literature",
        "englisch",
        "germanistik",
        "anglistik",
        "romanistik",
    ];
    const HISTORY: &[&str] =
        &["history", "geschichte", "geschichtswissenschaft", "art history", "kunstgeschichte", "theology", "theologie"];
    if has(PSYCHOLOGY) {
        Some("apa")
    } else if has(COMPUTER) {
        Some("ieee")
    } else if has(LANGUAGES) {
        Some("mla")
    } else if has(HISTORY) {
        Some("chicago-notes")
    } else {
        None
    }
}

/// Every citation style, in the order the UI shows them.
pub fn styles() -> Vec<CitationStyle> {
    use CitationKind::*;
    use PageWording::*;
    vec![
        style("apa", "APA 7th", Some("apa"), Some(("apa", Some("biblatex-apa"))), AuthorDate, Labelled),
        style("ieee", "IEEE", Some("ieee"), Some(("ieee", Some("biblatex-ieee"))), Numeric, Labelled),
        style(
            "chicago-author-date",
            "Chicago author-date",
            Some("chicago-author-date"),
            Some(("chicago-authordate", Some("biblatex-chicago"))),
            AuthorDate,
            Bare,
        ),
        style("harvard-cite-them-right", "Harvard", Some("harvard-cite-them-right"), None, AuthorDate, Labelled),
        style(
            "chicago-notes",
            "Chicago notes",
            Some("chicago-notes"),
            Some(("chicago-notes", Some("biblatex-chicago"))),
            Notes,
            Bare,
        ),
        style("mla", "MLA 9th", Some("mla"), Some(("mla", Some("biblatex-mla"))), AuthorPage, Bare),
        style("authoryear", "Author and year", None, Some(("authoryear", None)), AuthorDate, Bare),
        style("numeric", "Numbers", None, Some(("numeric", None)), Numeric, Bare),
        style("alphabetic", "Letters and year", None, Some(("alphabetic", None)), Label, Bare),
    ]
}

/// TeX package that provides the biblatex style `style` (`apa` → `biblatex-apa`).
/// `None` for the base biblatex styles or an unknown name.
pub fn biblatex_package_for_style(style: &str) -> Option<String> {
    styles()
        .into_iter()
        .find(|s| s.biblatex.as_ref().is_some_and(|b| b.style == style))
        .and_then(|s| s.biblatex.and_then(|b| b.package))
}

/// Find a style by id.
pub fn style_by_id(id: &str) -> Option<CitationStyle> {
    styles().into_iter().find(|s| s.id == id)
}

/// The page wording of a style; unknown ids use labelled pages ("p. 4").
pub fn page_wording(id: &str) -> PageWording {
    style_by_id(id).map(|s| s.page_wording).unwrap_or(PageWording::Labelled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_has_every_style_once() {
        let all = styles();
        let ids: Vec<&str> = all.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "apa",
                "ieee",
                "chicago-author-date",
                "harvard-cite-them-right",
                "chicago-notes",
                "mla",
                "authoryear",
                "numeric",
                "alphabetic"
            ]
        );
        assert_eq!(all.iter().find(|s| s.id == "ieee").unwrap().name, "IEEE");
        assert_eq!(all.iter().find(|s| s.id == "mla").unwrap().name, "MLA 9th");
        assert_eq!(all.iter().find(|s| s.id == "numeric").unwrap().name, "Numbers");
        assert_eq!(style_by_id("apa").unwrap().biblatex.unwrap().package.as_deref(), Some("biblatex-apa"));
        assert_eq!(style_by_id("chicago-author-date").unwrap().biblatex.unwrap().style, "chicago-authordate");
        assert_eq!(style_by_id("harvard-cite-them-right").unwrap().biblatex, None);
        assert_eq!(style_by_id("apa").unwrap().typst_name.as_deref(), Some("apa"));
        assert_eq!(style_by_id("authoryear").unwrap().typst_name, None);
        assert_eq!(page_wording("chicago-author-date"), PageWording::Bare);
        assert_eq!(page_wording("unknown"), PageWording::Labelled);
    }

    #[test]
    fn page_texts_are_recognised_and_rewritten() {
        use PageWording::*;
        assert_eq!(rewrite_page_text("p. 4", Labelled, Bare, "en").as_deref(), Some("4"));
        assert_eq!(rewrite_page_text("pp. 4–5", Labelled, Bare, "en").as_deref(), Some("4–5"));
        assert_eq!(rewrite_page_text("pp. 4-5", Labelled, Bare, "en").as_deref(), Some("4–5"));
        assert_eq!(rewrite_page_text("S. 4", Labelled, Bare, "de").as_deref(), Some("4"));
        assert_eq!(rewrite_page_text("S. 4–5", Labelled, Bare, "de").as_deref(), Some("4–5"));
        assert_eq!(rewrite_page_text("4", Bare, Labelled, "en").as_deref(), Some("p. 4"));
        assert_eq!(rewrite_page_text("4–5", Bare, Labelled, "en").as_deref(), Some("pp. 4–5"));
        assert_eq!(rewrite_page_text("4-5", Bare, Labelled, "en").as_deref(), Some("pp. 4–5"));
        assert_eq!(rewrite_page_text("4", Bare, Labelled, "de").as_deref(), Some("S. 4"));
        assert_eq!(rewrite_page_text("4–5", Bare, Labelled, "de").as_deref(), Some("S. 4–5"));
        assert_eq!(rewrite_page_text("iv", Bare, Labelled, "en").as_deref(), Some("p. iv"));
        assert_eq!(rewrite_page_text("xii–xiv", Bare, Labelled, "en").as_deref(), Some("pp. xii–xiv"));
        assert_eq!(rewrite_page_text("p. IV", Labelled, Bare, "en").as_deref(), Some("IV"));
        assert_eq!(rewrite_page_text("pp. xii-xiv", Labelled, Bare, "de").as_deref(), Some("xii–xiv"));
        for bad in ["", " ", "p. 4–5", "pp. 4", "4a", "see 4", "p. 4, 6", "chapter 4", "p.4", "hello"] {
            assert_eq!(parse_page_text(bad), None, "{bad:?}");
        }
        assert_eq!(parse_page_text("0"), Some(PageNumber::Single("0".into())));
    }

    #[test]
    fn config_path_style_ids_and_names() {
        assert_eq!(style_id_from_path("styles/mla.csl"), "mla");
        assert_eq!(style_id_from_path("styles/uni-bonn.csl"), "styles/uni-bonn.csl");
        assert_eq!(style_name("mla"), "MLA 9th");
        assert_eq!(style_name("styles/uni-bonn.csl"), "uni-bonn");
        assert_eq!(style_name("weird-id"), "weird-id");
    }

    #[test]
    fn field_hints_cover_english_and_german_names() {
        assert_eq!(field_hint("Computer Science"), Some("ieee"));
        assert_eq!(field_hint("Informatics"), Some("ieee"));
        assert_eq!(field_hint("Informatik"), Some("ieee"));
        assert_eq!(field_hint("Psychology"), Some("apa"));
        assert_eq!(field_hint("Psychologie"), Some("apa"));
        assert_eq!(field_hint("Education"), Some("apa"));
        assert_eq!(field_hint("Business Administration"), Some("apa"));
        assert_eq!(field_hint("VWL"), Some("apa"));
        assert_eq!(field_hint("Wirtschaftsinformatik"), Some("ieee"));
        assert_eq!(field_hint("English Literature"), Some("mla"));
        assert_eq!(field_hint("Literaturwissenschaft"), Some("mla"));
        assert_eq!(field_hint("History"), Some("chicago-notes"));
        assert_eq!(field_hint("Kunstgeschichte"), Some("chicago-notes"));
        assert_eq!(field_hint("Theologie"), Some("chicago-notes"));
        assert_eq!(field_hint("Chemistry"), None);
        assert_eq!(field_hint(""), None);
        assert_eq!(field_hint("Unbekannt"), None);
    }
}
