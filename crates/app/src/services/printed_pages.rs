//! Printed page numbers of a paper (Issue 11 §5): one label per PDF page plus where
//! the labels come from. Order: manual `first_page` → PDF page labels → the entry's
//! `pages` range when it matches the PDF page count → the PDF page number.

use library::LibraryService;
use library::model::{Attachment, PaperFile};
use pdf::PdfInfo;
use serde::{Deserialize, Serialize};
use tw_core::{AppError, AppResult, ProjectId};

use crate::events::LibraryChangeKind as Kind;
use crate::services::blocking;
use crate::services::library::{changed, open, with_svc};
use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum PrintedPageSource {
    Manual,
    Label,
    Entry,
    Pdf,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct PrintedPages {
    /// One label per PDF page; `""` = no printed number on that page (cover sheet,
    /// word label). Empty Vec = no printed pages at all (web page, no PDF).
    pub labels: Vec<String>,
    /// Which rule produced the labels; `None` when there are no labels.
    pub source: Option<PrintedPageSource>,
}

impl PrintedPages {
    fn none() -> Self {
        Self::default()
    }

    fn of(labels: Vec<String>, source: PrintedPageSource) -> Self {
        Self { labels, source: Some(source) }
    }
}

/// "4452--4467", "4452–4467", "4452-4467" or a single "4452": only when the range has
/// exactly `page_count` pages.
fn entry_labels(pages: &str, page_count: u32) -> Option<Vec<String>> {
    let text = pages.trim();
    if text.is_empty() || page_count == 0 {
        return None;
    }
    let parts: Vec<&str> = if text.contains("--") {
        text.split("--").collect()
    } else if text.contains('–') {
        text.split('–').collect()
    } else if text.contains('—') {
        text.split('—').collect()
    } else if text.contains('-') {
        text.split('-').collect()
    } else {
        vec![text]
    };
    let number = |s: &str| -> Option<u64> {
        let s = s.trim();
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then_some(s)?.parse().ok()
    };
    if parts.len() == 1 {
        let only = number(parts[0])?;
        return (page_count == 1).then(|| vec![only.to_string()]);
    }
    if parts.len() != 2 {
        return None;
    }
    let (start, end) = (number(parts[0])?, number(parts[1])?);
    if end < start || end - start + 1 != page_count as u64 {
        return None;
    }
    Some((start..=end).map(|n| n.to_string()).collect())
}

/// Roman numeral value; only canonical forms ("iv", "IV", "xii") are accepted.
fn roman_value(s: &str) -> Option<u32> {
    if s.is_empty() || !s.chars().all(|c| matches!(c.to_ascii_uppercase(), 'I' | 'V' | 'X' | 'L' | 'C' | 'D' | 'M')) {
        return None;
    }
    let mut total = 0u32;
    let mut prev = 0u32;
    for c in s.chars().rev() {
        let v = match c.to_ascii_uppercase() {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            'L' => 50,
            'C' => 100,
            'D' => 500,
            'M' => 1000,
            _ => return None,
        };
        if v < prev {
            total = total.checked_sub(v)?;
        } else {
            total = total.checked_add(v)?;
            prev = v;
        }
    }
    (to_roman(total).as_deref().is_some_and(|r| r.eq_ignore_ascii_case(s))).then_some(total)
}

fn to_roman(mut n: u32) -> Option<String> {
    if n == 0 || n > 3999 {
        return None;
    }
    const TABLE: &[(u32, &str)] = &[
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for &(v, s) in TABLE {
        while n >= v {
            out.push_str(s);
            n -= v;
        }
    }
    Some(out)
}

fn roman_case(s: &str, value: u32) -> Option<String> {
    let r = to_roman(value)?;
    if s.chars().all(|c| c.is_ascii_lowercase()) { Some(r.to_ascii_lowercase()) } else { Some(r) }
}

/// Labels for a manual `first_page` ("4452", "iv") at `first_page_pdf` (1-based,
/// `None` = 1); pages before it have no printed number.
fn manual_labels(first_page: &str, first_page_pdf: Option<u32>, page_count: u32) -> Option<Vec<String>> {
    let first = first_page.trim();
    if first.is_empty() || page_count == 0 {
        return None;
    }
    let start = first_page_pdf.unwrap_or(1).max(1) as usize - 1;
    if start >= page_count as usize {
        return None;
    }
    let mut labels = vec![String::new(); start];
    if first.bytes().all(|b| b.is_ascii_digit()) {
        let n: u32 = first.parse().ok()?;
        labels.extend(
            (start..page_count as usize)
                .map(|i| n.checked_add((i - start) as u32).map(|v| v.to_string()))
                .collect::<Option<Vec<_>>>()?,
        );
        return Some(labels);
    }
    let n = roman_value(first)?;
    labels.extend(
        (start..page_count as usize)
            .map(|i| roman_case(first, n.checked_add((i - start) as u32)?))
            .collect::<Option<Vec<_>>>()?,
    );
    Some(labels)
}

/// The manual start derived from "PDF page `pdf_page` is printed as `printed`":
/// the label of the first numbered PDF page (decimal without zero padding, or Roman)
/// and its 1-based PDF page when that is not page 1.
/// Example: page 4 (index 3) printed as 2 → first printed page 1 sits on PDF page 3,
/// pages 1–2 are cover sheets with no printed number.
fn first_from_printed(printed: &str, pdf_page: u32) -> AppResult<(String, Option<u32>)> {
    let text = printed.trim();
    if text.is_empty() {
        return Err(AppError::invalid("Enter a printed page number"));
    }
    let value = if text.bytes().all(|b| b.is_ascii_digit()) {
        let v: u64 = text.parse().map_err(|_| AppError::invalid("Use a page number or Roman numeral"))?;
        if v < 1 || v > u32::MAX as u64 {
            return Err(AppError::invalid("Page numbers start at 1"));
        }
        v as u32
    } else {
        roman_value(text).ok_or_else(|| AppError::invalid("Use a page number or Roman numeral"))?
    };
    if value < 1 {
        return Err(AppError::invalid("Page numbers start at 1"));
    }
    let offset = value as i64 - pdf_page as i64;
    if offset > 0 {
        let label = if text.bytes().all(|b| b.is_ascii_digit()) {
            offset.to_string()
        } else {
            roman_case(text, offset as u32).ok_or_else(|| AppError::invalid("Use a page number or Roman numeral"))?
        };
        return Ok((label, None));
    }
    // The page sits before printed page 1 (offset ≤ 0): printed page 1 is on a later PDF page.
    let first_index = pdf_page as i64 - (value as i64 - 1);
    let first_pdf = first_index as u32 + 1;
    let one = if text.chars().all(|c| c.is_ascii_lowercase()) { "i" } else { "I" };
    let label = if text.bytes().all(|b| b.is_ascii_digit()) { "1".to_string() } else { one.to_string() };
    Ok((label, Some(first_pdf)))
}

/// A PDF page label only counts as a printed page number when it has a digit
/// ("A-3", "e1005") or is a canonical Roman numeral ("iv"). Words like "Cover" and
/// "Title" have no printed number.
fn printed_pdf_label(label: &str) -> String {
    let text = label.trim();
    if text.is_empty() {
        return String::new();
    }
    if text.bytes().any(|b| b.is_ascii_digit()) || roman_value(text).is_some() {
        text.to_string()
    } else {
        String::new()
    }
}

/// Web pages and similar have no printed page number.
fn has_printed_page(entry_type: &str) -> bool {
    !matches!(
        entry_type.to_ascii_lowercase().as_str(),
        "online"
            | "webpage"
            | "www"
            | "electronic"
            | "blog"
            | "forum"
            | "software"
            | "dataset"
            | "video"
            | "audio"
            | "movie"
            | "music"
            | "artwork"
            | "map"
    )
}

fn labels_for(
    paper: &PaperFile,
    attachment: &Attachment,
    pdf_labels: Option<&[String]>,
    page_count: u32,
) -> PrintedPages {
    if page_count == 0 {
        return PrintedPages::none();
    }
    if let Some(labels) =
        attachment.first_page.as_deref().and_then(|f| manual_labels(f, attachment.first_page_pdf, page_count))
    {
        return PrintedPages::of(labels, PrintedPageSource::Manual);
    }
    if !has_printed_page(&paper.entry_type) {
        return PrintedPages::none();
    }
    if let Some(labels) = pdf_labels.filter(|l| l.len() == page_count as usize) {
        return PrintedPages::of(labels.iter().map(|l| printed_pdf_label(l)).collect(), PrintedPageSource::Label);
    }
    if let Some(labels) = entry_labels(paper.pages.as_deref().unwrap_or(""), page_count) {
        return PrintedPages::of(labels, PrintedPageSource::Entry);
    }
    PrintedPages::of((1..=page_count).map(|n| n.to_string()).collect(), PrintedPageSource::Pdf)
}

struct PdfProbe {
    page_count: u32,
    labels: Option<Vec<String>>,
}

/// Page count and labels from the PDF when it is on disk; `attachment.pages` otherwise.
async fn probe_pdf(state: &AppState, root: &std::path::Path, attachment: &Attachment) -> PdfProbe {
    let path = root.join(library::model::pdf_rel_path(&attachment.sha));
    if path.is_file() {
        match crate::services::reader::info(state, path).await {
            Ok(info) => return probe_from_info(&info, attachment.pages),
            Err(e) => tracing::warn!(sha = %attachment.sha, error = %e, "PDF info unavailable for printed pages"),
        }
    }
    PdfProbe { page_count: attachment.pages, labels: None }
}

fn probe_from_info(info: &PdfInfo, fallback_pages: u32) -> PdfProbe {
    let page_count = if info.page_count > 0 { info.page_count } else { fallback_pages };
    PdfProbe { page_count, labels: info.page_labels.clone() }
}

async fn read_paper(root: &std::path::Path, citekey: String) -> AppResult<PaperFile> {
    let root = root.to_path_buf();
    blocking(move || LibraryService::new(&root).paper(&citekey)).await
}

/// `library_printed_pages`: one label per PDF page and the source of those labels.
pub async fn printed_pages(state: &AppState, project_id: ProjectId, citekey: String) -> AppResult<PrintedPages> {
    let root = state.store.require_project(project_id)?.path;
    let paper = read_paper(&root, citekey).await?;
    let Some(attachment) = paper.primary_pdf().cloned() else {
        return Ok(PrintedPages::none());
    };
    let probe = probe_pdf(state, &root, &attachment).await;
    Ok(labels_for(&paper, &attachment, probe.labels.as_deref(), probe.page_count))
}

/// `library_set_first_page`: the user says what `pdf_page` (0-based) is printed as.
/// `printed = None` (or empty) clears the manual value and resets to the derived labels.
pub async fn set_first_page(
    state: &AppState,
    project_id: ProjectId,
    citekey: String,
    pdf_page: u32,
    printed: Option<String>,
) -> AppResult<PrintedPages> {
    let (ctx, root) = open(state, project_id).await?;
    let current = read_paper(&root, citekey.clone()).await?;
    let attachment = current.primary_pdf().cloned().ok_or_else(|| AppError::invalid("This paper has no PDF"))?;
    let probe = probe_pdf(state, &root, &attachment).await;
    if probe.page_count == 0 || pdf_page >= probe.page_count {
        return Err(AppError::invalid("Page not in this PDF").with_detail(pdf_page.to_string()));
    }
    let (first, first_pdf) = match printed.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(text) => {
            let (label, pdf_start) = first_from_printed(text, pdf_page)?;
            (Some(label), pdf_start)
        }
        None => (None, None),
    };
    let key = citekey.clone();
    with_svc(&root, move |svc| {
        svc.update(&key, |paper| {
            let attachment = paper.primary_pdf_mut().ok_or_else(|| AppError::invalid("This paper has no PDF"))?;
            attachment.first_page = first;
            attachment.first_page_pdf = first_pdf;
            Ok(())
        })?;
        Ok(())
    })
    .await?;
    changed(&ctx, project_id, &root, Kind::Updated, vec![citekey.clone()], false).await;
    let paper = read_paper(&root, citekey).await?;
    let Some(attachment) = paper.primary_pdf().cloned() else {
        return Ok(PrintedPages::none());
    };
    Ok(labels_for(&paper, &attachment, probe.labels.as_deref(), probe.page_count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::frontmatter::tests::demo;

    fn paper_with(entry_type: &str, pages: Option<&str>, first_page: Option<&str>) -> (PaperFile, Attachment) {
        let mut p = PaperFile::new("k", chrono::DateTime::UNIX_EPOCH);
        p.entry_type = entry_type.into();
        p.pages = pages.map(str::to_string);
        let a = Attachment {
            sha: "0123456789abcdef".into(),
            pages: 4,
            first_page: first_page.map(str::to_string),
            ..Default::default()
        };
        p.attachments.push(a.clone());
        (p, a)
    }

    #[test]
    fn entry_range_matches_only_the_exact_page_count() {
        assert_eq!(entry_labels("4452--4467", 16), Some((4452..=4467).map(|n| n.to_string()).collect()));
        assert_eq!(entry_labels("4452--4467", 19), None);
        assert_eq!(entry_labels("4452", 1), Some(vec!["4452".into()]));
        assert_eq!(entry_labels("4452", 2), None);
        assert_eq!(
            entry_labels("4452–4455", 4),
            Some(vec!["4452".into(), "4453".into(), "4454".into(), "4455".into()])
        );
        assert_eq!(entry_labels("4455--4452", 4), None);
        assert_eq!(entry_labels("S4452--S4455", 4), None);
    }

    #[test]
    fn manual_labels_increment_decimal_and_roman() {
        assert_eq!(manual_labels("4452", None, 3), Some(vec!["4452".into(), "4453".into(), "4454".into()]));
        assert_eq!(manual_labels("iv", None, 4), Some(vec!["iv".into(), "v".into(), "vi".into(), "vii".into()]));
        assert_eq!(manual_labels("IX", None, 2), Some(vec!["IX".into(), "X".into()]));
        assert_eq!(manual_labels("iiii", None, 2), None, "not a canonical Roman numeral");
        assert_eq!(manual_labels("", None, 2), None);
        // Cover sheets before the first numbered page stay empty.
        assert_eq!(manual_labels("1", Some(3), 4), Some(vec!["".into(), "".into(), "1".into(), "2".into()]));
        assert_eq!(manual_labels("i", Some(3), 4), Some(vec!["".into(), "".into(), "i".into(), "ii".into()]));
        assert_eq!(manual_labels("1", Some(5), 4), None, "start past the PDF end");
    }

    #[test]
    fn printed_page_setter_derives_the_first_page() {
        // Returns (first numbered label, 1-based PDF start page when not 1).
        assert_eq!(first_from_printed("4455", 3).unwrap(), ("4452".into(), None));
        assert_eq!(first_from_printed("4455", 0).unwrap(), ("4455".into(), None));
        assert_eq!(first_from_printed("100", 4).unwrap(), ("96".into(), None), "no zero padding");
        assert_eq!(first_from_printed("004", 2).unwrap(), ("2".into(), None), "no zero padding");
        assert_eq!(first_from_printed("v", 2).unwrap(), ("iii".into(), None));
        assert_eq!(first_from_printed("V", 2).unwrap(), ("III".into(), None));
        // Cover sheets: PDF page 4 (index 3) printed as page 2 → page 1 is PDF page 3.
        assert_eq!(first_from_printed("2", 3).unwrap(), ("1".into(), Some(3)));
        assert_eq!(first_from_printed("ii", 3).unwrap(), ("i".into(), Some(3)));
        // First printed page 1 on PDF page 4: three cover sheets before it.
        assert_eq!(first_from_printed("i", 3).unwrap(), ("i".into(), Some(4)));
        assert_eq!(first_from_printed("1", 1).unwrap(), ("1".into(), Some(2)));
        assert!(first_from_printed("0", 0).is_err());
        assert!(first_from_printed("Cover", 0).is_err());
        assert!(first_from_printed("", 0).is_err());
    }

    #[test]
    fn word_labels_have_no_printed_number() {
        let (p, a) = paper_with("article", None, None);
        let pdf_labels = vec!["Cover".into(), "Title".into(), "A-3".into(), "iv".into(), "e1005".into()];
        let got = labels_for(&p, &a, Some(&pdf_labels), 5);
        assert_eq!(got.source, Some(PrintedPageSource::Label));
        assert_eq!(got.labels, ["", "", "A-3", "iv", "e1005"]);
        // All words: still one empty label per page, never "p. Cover".
        let (p, a) = paper_with("article", Some("1--2"), None);
        let got = labels_for(&p, &a, Some(&["Cover".into(), "Title".into()]), 2);
        assert_eq!(got.source, Some(PrintedPageSource::Label));
        assert_eq!(got.labels, ["", ""]);
    }

    #[test]
    fn source_order_is_manual_label_entry_pdf() {
        let (p, a) = paper_with("article", Some("4452--4455"), None);
        let pdf_labels = vec!["i".into(), "ii".into(), "4455".into(), "4456".into()];
        let got = labels_for(&p, &a, Some(&pdf_labels), 4);
        assert_eq!(got.source, Some(PrintedPageSource::Label));
        assert_eq!(got.labels, pdf_labels);

        let mut manual = a.clone();
        manual.first_page = Some("990".into());
        let got = labels_for(&p, &manual, Some(&pdf_labels), 4);
        assert_eq!(got.source, Some(PrintedPageSource::Manual));
        assert_eq!(got.labels, ["990", "991", "992", "993"]);

        let got = labels_for(&p, &a, None, 4);
        assert_eq!(got.source, Some(PrintedPageSource::Entry));
        assert_eq!(got.labels, ["4452", "4453", "4454", "4455"]);

        let (mismatch, _) = paper_with("article", Some("4452--4467"), None);
        let got = labels_for(&mismatch, &a, None, 4);
        assert_eq!(got.source, Some(PrintedPageSource::Pdf));
        assert_eq!(got.labels, ["1", "2", "3", "4"]);
    }

    #[test]
    fn web_pages_have_no_printed_page_but_manual_wins() {
        let (mut web, mut a) = paper_with("online", None, None);
        let got = labels_for(&web, &a, None, 4);
        assert_eq!(got, PrintedPages::none());
        a.first_page = Some("3".into());
        web.pages = None;
        let got = labels_for(&web, &a, None, 4);
        assert_eq!(got.source, Some(PrintedPageSource::Manual));
        assert_eq!(got.labels, ["3", "4", "5", "6"]);
    }

    #[tokio::test]
    async fn service_reads_demo_papers_and_sets_and_resets_first_page() {
        let d = demo();
        // Entry range matches the PDF page count: 1672--1682 = 11 pages.
        let got = printed_pages(&d.state, d.thesis, "ashcombe2017layered".into()).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Entry));
        assert_eq!(got.labels.len(), 11);
        assert_eq!(got.labels.first().map(String::as_str), Some("1672"));
        assert_eq!(got.labels.last().map(String::as_str), Some("1682"));

        // Range mismatch (4452--4467 = 16 pages, PDF has 19): ignored → PDF pages.
        let got = printed_pages(&d.state, d.thesis, "abernathy2020selecting".into()).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Pdf));
        assert_eq!(got.labels.len(), 19);
        assert_eq!(got.labels[0], "1");

        // Demo paper whose PDF has /PageLabels: labels win over the entry range.
        let got = printed_pages(&d.state, d.thesis, "brattle2024input".into()).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Label));
        assert_eq!(got.labels.len(), 17);
        assert_eq!((got.labels[0].as_str(), got.labels[16].as_str()), ("6791", "6807"));
        assert_eq!(got.labels[3], "6794");

        // Set "page 4 is printed as 4455" (PDF page index 3) → first page 4452.
        let got =
            set_first_page(&d.state, d.thesis, "abernathy2020selecting".into(), 3, Some("4455".into())).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Manual));
        assert_eq!(got.labels[0], "4452");
        assert_eq!(got.labels[3], "4455");
        assert_eq!(got.labels.len(), 19);

        // Printed 100 on PDF page 5 (index 4): stored without zero padding, labels 96…
        let got =
            set_first_page(&d.state, d.thesis, "abernathy2020selecting".into(), 4, Some("100".into())).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Manual));
        assert_eq!((got.labels[0].as_str(), got.labels[4].as_str()), ("96", "100"));
        let saved = std::fs::read_to_string(d.thesis_root.join("library/papers/abernathy2020selecting.toml")).unwrap();
        assert!(saved.contains("first_page = \"96\""), "{saved}");
        assert!(!saved.contains("096"), "{saved}");

        // Manual wins over the entry range too.
        let got = set_first_page(&d.state, d.thesis, "ashcombe2017layered".into(), 2, Some("iv".into())).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Manual));
        assert_eq!(&got.labels[..4], ["ii", "iii", "iv", "v"]);

        // Cover sheets: PDF page 4 (index 3) printed as page 2 → pages 1 and 2 have no number.
        let got = set_first_page(&d.state, d.thesis, "ashcombe2017layered".into(), 3, Some("2".into())).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Manual));
        assert_eq!(&got.labels[..5], ["", "", "1", "2", "3"]);
        assert_eq!(got.labels.len(), 11);
        let saved = std::fs::read_to_string(d.thesis_root.join("library/papers/ashcombe2017layered.toml")).unwrap();
        assert!(saved.contains("first_page = \"1\""), "{saved}");
        assert!(saved.contains("first_page_pdf = 3"), "{saved}");
        // Reading it back gives the same empty cover pages.
        let again = printed_pages(&d.state, d.thesis, "ashcombe2017layered".into()).await.unwrap();
        assert_eq!(again, got);

        // Reset returns to the derived source (and clears both stored fields).
        let got = set_first_page(&d.state, d.thesis, "ashcombe2017layered".into(), 2, None).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Entry));
        assert_eq!(got.labels[0], "1672");
        let saved = std::fs::read_to_string(d.thesis_root.join("library/papers/ashcombe2017layered.toml")).unwrap();
        assert!(!saved.contains("first_page"), "{saved}");
    }

    #[tokio::test]
    async fn page_labels_from_the_pdf_win_over_the_entry_range() {
        let d = demo();
        // Give a demo paper the labeled fixture PDF (i, ii, 4455, 4456).
        let sha = "aaaaaaaaaaaaaaaa";
        std::fs::write(
            d.thesis_root.join(library::model::pdf_rel_path(sha)),
            include_bytes!("../../../pdf/tests/fixtures/labels.pdf"),
        )
        .unwrap();
        let key = "ashcombe2017layered".to_string();
        let root = d.thesis_root.clone();
        with_svc(&root, move |svc| {
            svc.update(&key, |p| {
                let a = p.attachments.first_mut().unwrap();
                a.sha = sha.into();
                a.pages = 4;
                Ok(())
            })?;
            Ok(())
        })
        .await
        .unwrap();
        let got = printed_pages(&d.state, d.thesis, "ashcombe2017layered".into()).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Label));
        assert_eq!(got.labels, ["i", "ii", "4455", "4456"]);
        // A hopeless setter input changes nothing.
        let err = set_first_page(&d.state, d.thesis, "ashcombe2017layered".into(), 0, Some("Cover".into()))
            .await
            .unwrap_err();
        assert_eq!(err.kind, tw_core::ErrorKind::Invalid);
        let got = printed_pages(&d.state, d.thesis, "ashcombe2017layered".into()).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Label));
        let err =
            set_first_page(&d.state, d.thesis, "ashcombe2017layered".into(), 4, Some("9".into())).await.unwrap_err();
        assert_eq!(err.kind, tw_core::ErrorKind::Invalid);
    }

    #[tokio::test]
    async fn web_page_gets_no_printed_page() {
        let d = demo();
        let key = "ashcombe2017layered".to_string();
        let root = d.thesis_root.clone();
        with_svc(&root, move |svc| {
            svc.update(&key, |p| {
                p.entry_type = "online".into();
                Ok(())
            })?;
            Ok(())
        })
        .await
        .unwrap();
        let got = printed_pages(&d.state, d.thesis, "ashcombe2017layered".into()).await.unwrap();
        assert_eq!(got, PrintedPages::none());
    }
}
