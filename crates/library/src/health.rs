//! Citation health checks (Issue 3 §7; owner: slice `library`), recomputed on library
//! and manuscript changes.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum IssueKind {
    /// Cited but not in the library or refs.bib (red).
    KeyNotFound,
    MissingDoi,
    MissingPages,
    MissingVenue,
    MissingYear,
    /// Same DOI as another entry.
    Duplicate,
    /// A refs.bib entry that is not in the library ("Not in library · Add").
    NotInLibrary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum Severity {
    /// Orange dot.
    Warning,
    /// Red dot.
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CitationIssue {
    pub kind: IssueKind,
    pub severity: Severity,
    /// "Missing pages", "Key not found".
    pub label: String,
    /// "No entry with this key." (inspector text).
    pub message: Option<String>,
    /// "Did you mean dagnino2023fewshot?" → the suggested key.
    pub suggestion: Option<String>,
    /// One-click fix offered for this issue.
    pub fix: Option<FixKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum FixKind {
    FetchCrossref,
    FixKey,
    Merge,
    AddToLibrary,
}

/// `citations_fix` request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum CitationFix {
    /// Fill missing fields from Crossref.
    FetchCrossref,
    /// Replace `@<citekey>` with `@to` in the manuscript (all usages; one undoable edit per file).
    FixKey { to: String },
    /// Merge this entry into `into` (duplicates).
    Merge { into: String },
    /// Add a foreign refs.bib entry to the library.
    AddToLibrary,
}

// ── Checks ──────────────────────────────────────────────────────────────────

/// Entry types that should carry a DOI (or an arXiv id) and pages.
fn is_published(entry_type: &str) -> bool {
    matches!(entry_type.to_ascii_lowercase().as_str(), "article" | "inproceedings" | "conference" | "incollection")
}

fn warn(kind: IssueKind, label: &str, message: Option<String>, fix: Option<FixKind>) -> CitationIssue {
    CitationIssue { kind, severity: Severity::Warning, label: label.into(), message, suggestion: None, fix }
}

/// Field checks of one entry (library paper or foreign refs.bib entry), in display order.
pub fn entry_issues(
    entry_type: &str,
    doi: Option<&str>,
    arxiv: Option<&str>,
    pages: Option<&str>,
    venue: Option<&str>,
    year: Option<i32>,
) -> Vec<CitationIssue> {
    let blank = |v: Option<&str>| v.is_none_or(|s| s.trim().is_empty());
    let mut out = Vec::new();
    if is_published(entry_type) && blank(pages) {
        out.push(warn(
            IssueKind::MissingPages,
            "Missing pages",
            Some("This entry has no page range.".into()),
            Some(FixKind::FetchCrossref),
        ));
    }
    if is_published(entry_type) && blank(doi) && blank(arxiv) {
        out.push(warn(
            IssueKind::MissingDoi,
            "Missing DOI",
            Some("Neither a DOI nor an arXiv id.".into()),
            Some(FixKind::FetchCrossref),
        ));
    }
    if blank(venue) {
        out.push(warn(IssueKind::MissingVenue, "Missing venue", None, Some(FixKind::FetchCrossref)));
    }
    if year.is_none() {
        out.push(warn(IssueKind::MissingYear, "Missing year", None, Some(FixKind::FetchCrossref)));
    }
    out
}

/// Checks of a library paper.
pub fn paper_issues(p: &crate::model::PaperFile) -> Vec<CitationIssue> {
    entry_issues(&p.entry_type, p.doi.as_deref(), p.arxiv.as_deref(), p.pages.as_deref(), p.venue.as_deref(), p.year)
}

/// Cited key that is in neither the library nor refs.bib ("Did you mean …?").
pub fn key_not_found<'a>(key: &str, known: impl IntoIterator<Item = &'a str>) -> CitationIssue {
    let suggestion = did_you_mean(key, known);
    CitationIssue {
        kind: IssueKind::KeyNotFound,
        severity: Severity::Error,
        label: "Key not found".into(),
        message: Some("No entry with this key.".into()),
        fix: suggestion.as_ref().map(|_| FixKind::FixKey),
        suggestion,
    }
}

/// Same DOI as `other`.
pub fn duplicate_of(other: &str) -> CitationIssue {
    CitationIssue {
        kind: IssueKind::Duplicate,
        severity: Severity::Warning,
        label: "Duplicate".into(),
        message: Some(format!("Same DOI as @{other}.")),
        suggestion: Some(other.to_string()),
        fix: Some(FixKind::Merge),
    }
}

/// A refs.bib entry that is not in the library ("Not in library · Add").
pub fn not_in_library() -> CitationIssue {
    CitationIssue {
        kind: IssueKind::NotInLibrary,
        severity: Severity::Warning,
        label: "Not in library".into(),
        message: Some("This entry is only in refs.bib.".into()),
        suggestion: None,
        fix: Some(FixKind::AddToLibrary),
    }
}

/// The closest known key to a mistyped one (typos, a dropped/extra letter, swapped
/// year), or `None` if nothing is close enough.
pub fn did_you_mean<'a>(key: &str, known: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let lower = key.to_lowercase();
    let max = (key.chars().count() / 4).clamp(1, 3);
    known
        .into_iter()
        .filter(|k| *k != key)
        .map(|k| (strsim::damerau_levenshtein(&lower, &k.to_lowercase()), k))
        .filter(|(d, _)| *d <= max)
        .min_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(b.1)))
        .map(|(_, k)| k.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn did_you_mean_finds_typos() {
        let known = ["dagnino2023fewshot", "hargrove2021evidence", "abernathy2020selecting", "bellweather2020hidden"];
        assert_eq!(did_you_mean("dagnino2023fewshots", known).as_deref(), Some("dagnino2023fewshot"));
        assert_eq!(did_you_mean("abernathy2020selectin", known).as_deref(), Some("abernathy2020selecting"));
        assert_eq!(did_you_mean("bellweather2020hiden", known).as_deref(), Some("bellweather2020hidden"));
        assert_eq!(did_you_mean("smith2019", known), None);
        let issue = key_not_found("dagnino2023fewshots", known);
        assert_eq!(issue.severity, Severity::Error);
        assert_eq!(issue.fix, Some(FixKind::FixKey));
        assert_eq!(key_not_found("zzz", known).fix, None);
    }

    #[test]
    fn entry_checks() {
        let kinds = |v: Vec<CitationIssue>| v.into_iter().map(|i| i.kind).collect::<Vec<_>>();
        assert_eq!(
            kinds(entry_issues("inproceedings", None, None, None, Some("ICLR"), Some(2024))),
            [IssueKind::MissingPages, IssueKind::MissingDoi]
        );
        assert!(
            entry_issues("inproceedings", None, Some("9912.10685"), Some("1--2"), Some("V"), Some(2024)).is_empty()
        );
        assert_eq!(
            kinds(entry_issues("misc", None, None, None, None, None)),
            [IssueKind::MissingVenue, IssueKind::MissingYear]
        );
    }
}
