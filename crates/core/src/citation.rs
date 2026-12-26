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

/// Every citation style, in the order the UI shows them.
pub fn styles() -> Vec<CitationStyle> {
    use CitationKind::*;
    use PageWording::*;
    vec![
        style("apa", "APA 7", Some("apa"), Some(("apa", Some("biblatex-apa"))), AuthorDate, Labelled),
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
        style("mla", "MLA 9", Some("mla"), Some(("mla", Some("biblatex-mla"))), AuthorPage, Bare),
        style("authoryear", "Author and year", None, Some(("authoryear", None)), AuthorDate, Bare),
        style("numeric", "Numbers", None, Some(("numeric", None)), Numeric, Bare),
        style("alphabetic", "Letters and year", None, Some(("alphabetic", None)), Label, Bare),
    ]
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
        assert_eq!(all.iter().find(|s| s.id == "mla").unwrap().name, "MLA 9");
        assert_eq!(all.iter().find(|s| s.id == "numeric").unwrap().name, "Numbers");
        assert_eq!(style_by_id("apa").unwrap().biblatex.unwrap().package.as_deref(), Some("biblatex-apa"));
        assert_eq!(style_by_id("chicago-author-date").unwrap().biblatex.unwrap().style, "chicago-authordate");
        assert_eq!(style_by_id("harvard-cite-them-right").unwrap().biblatex, None);
        assert_eq!(style_by_id("apa").unwrap().typst_name.as_deref(), Some("apa"));
        assert_eq!(style_by_id("authoryear").unwrap().typst_name, None);
        assert_eq!(page_wording("chicago-author-date"), PageWording::Bare);
        assert_eq!(page_wording("unknown"), PageWording::Labelled);
    }
}
