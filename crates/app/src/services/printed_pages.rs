//! Printed page numbers of a paper (Issue 11 §5): one label per PDF page plus where
//! the labels come from. Order: PDF page labels → the number printed on the page
//! (text layer) → the entry's `pages` range when it matches the PDF page count →
//! the PDF page number.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use library::LibraryService;
use library::model::{Attachment, PaperFile};
use pdf::{MemoryLru, PdfEngine, PdfInfo, TextLayer, TextLine};
use serde::{Deserialize, Serialize};
use tw_core::{AppResult, ProjectId};

use crate::services::blocking;
use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum PrintedPageSource {
    Label,
    Text,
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

// ── Printed numbers read from page text (Issue 11 §5) ─────────────────────────

/// Top/bottom fraction of the page where headers, footers and page numbers live.
const STRIP: f32 = 0.16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Numeral {
    Arabic,
    Roman,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Candidate {
    kind: Numeral,
    value: u32,
    lower: bool,
}

/// A number token or canonical Roman numeral. Punctuation around it is ignored.
fn parse_number_token(token: &str) -> Option<Candidate> {
    let text = token
        .trim()
        .trim_matches(|c: char| matches!(c, '.' | ',' | ';' | ':' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '·'));
    if text.is_empty() {
        return None;
    }
    if text.bytes().all(|b| b.is_ascii_digit()) {
        let value: u32 = text.parse().ok()?;
        return (value > 0).then_some(Candidate { kind: Numeral::Arabic, value, lower: false });
    }
    let value = roman_value(text)?;
    let lower = text.chars().all(|c| c.is_ascii_lowercase());
    (value > 0).then_some(Candidate { kind: Numeral::Roman, value, lower })
}

fn in_strip(line: &TextLine, h: f32) -> bool {
    h > 0.0 && (line.y1 <= h * STRIP || line.y0 >= h * (1.0 - STRIP))
}

/// Numbers on one line: a number alone in the line, at an outer end of a header or
/// footer, or the page number in "Page 3 of 12" (never the total).
fn line_candidates(line: &TextLine) -> Vec<Candidate> {
    let mut tokens: Vec<&pdf::TextWord> = line.words.iter().filter(|w| !w.text.trim().is_empty()).collect();
    tokens.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    let words: Vec<&str> = tokens.iter().map(|w| w.text.trim()).collect();
    if words.is_empty() {
        return Vec::new();
    }
    for i in 0..words.len().saturating_sub(3) {
        let is_page = words[i].eq_ignore_ascii_case("page") || words[i].eq_ignore_ascii_case("seite");
        let is_of = words[i + 2].eq_ignore_ascii_case("of") || words[i + 2].eq_ignore_ascii_case("von");
        if is_page
            && is_of
            && let Some(c) = parse_number_token(words[i + 1])
        {
            return vec![c];
        }
    }
    if words.len() == 1 {
        return parse_number_token(words[0]).into_iter().collect();
    }
    let mut out = Vec::new();
    if let Some(c) = parse_number_token(words[0]) {
        out.push(c);
    }
    if let Some(c) = parse_number_token(words[words.len() - 1])
        && !out.contains(&c)
    {
        out.push(c);
    }
    out
}

fn page_candidates(layer: &TextLayer) -> Vec<Candidate> {
    layer.lines.iter().filter(|l| in_strip(l, layer.h)).flat_map(line_candidates).collect()
}

#[derive(Debug, Clone, Copy)]
struct Run {
    kind: Numeral,
    offset: i64,
    lower: bool,
    first: usize,
    last: usize,
}

fn run_label(run: &Run, value: u32) -> String {
    match run.kind {
        Numeral::Arabic => value.to_string(),
        Numeral::Roman => {
            let sample = if run.lower { "i" } else { "I" };
            roman_case(sample, value).unwrap_or_default()
        }
    }
}

/// Read the printed page numbers from the text layer of every page. A run is
/// accepted when the same `printed − page` offset covers most pages that have a
/// candidate and at least 3 pages (2 for PDFs of only 2 or 3 pages). Roman front
/// matter and Arabic body are two runs, each with its own offset.
fn detect_text_labels(layers: &[TextLayer]) -> Option<Vec<String>> {
    let page_count = layers.len();
    if page_count == 0 {
        return None;
    }
    let min_pages = if page_count <= 3 { 2 } else { 3 };
    let mut groups: HashMap<(Numeral, i64), Vec<usize>> = HashMap::new();
    let mut lower: HashMap<(Numeral, i64), bool> = HashMap::new();
    let mut candidate_pages: HashMap<Numeral, HashSet<usize>> = HashMap::new();
    for (index, layer) in layers.iter().enumerate() {
        for c in page_candidates(layer) {
            candidate_pages.entry(c.kind).or_default().insert(index);
            let key = (c.kind, c.value as i64 - index as i64);
            let pages = groups.entry(key).or_default();
            if pages.last().copied() != Some(index) {
                pages.push(index);
            }
            let l = lower.entry(key).or_insert(false);
            *l = *l || c.lower;
        }
    }
    let mut runs: Vec<Run> = Vec::new();
    // One run per numeral kind: Roman front matter and Arabic body can each have one.
    for kind in [Numeral::Roman, Numeral::Arabic] {
        let total = candidate_pages.get(&kind).map_or(0, HashSet::len);
        let best = groups
            .iter()
            .filter(|((k, _), _)| *k == kind)
            .max_by(|((_, a), pa), ((_, b), pb)| pa.len().cmp(&pb.len()).then(b.cmp(a)));
        let Some(((k, offset), pages)) = best else { continue };
        if pages.len() >= min_pages && pages.len() * 2 > total {
            runs.push(Run {
                kind: *k,
                offset: *offset,
                lower: *lower.get(&(*k, *offset)).unwrap_or(&false),
                first: pages[0],
                last: *pages.last().unwrap(),
            });
        }
    }
    if runs.is_empty() {
        return None;
    }
    runs.sort_by_key(|r| (r.first, r.last));
    let mut starts = vec![0usize; runs.len()];
    for i in 1..runs.len() {
        starts[i] = (runs[i - 1].last + 1).min(runs[i].first).max(starts[i - 1]);
    }
    let mut labels = vec![String::new(); page_count];
    for (i, run) in runs.iter().enumerate() {
        let start = starts[i];
        let end = starts.get(i + 1).copied().unwrap_or(page_count);
        for (page, label) in labels.iter_mut().enumerate().take(end).skip(start) {
            let value = run.offset + page as i64;
            if value >= 1 {
                *label = run_label(run, value as u32);
            }
        }
    }
    Some(labels)
}

fn scan_text_labels(path: &Path, page_count: u32) -> Option<Vec<String>> {
    if page_count == 0 {
        return None;
    }
    let engine = PdfEngine::global();
    engine.library_path()?;
    let mut layers = Vec::with_capacity(page_count as usize);
    for index in 0..page_count {
        match engine.text_layer(path, index) {
            Ok(layer) => layers.push(layer),
            Err(e) => {
                tracing::warn!(page = index, error = %e, "skipping PDF text for printed page numbers");
                return None;
            }
        }
    }
    detect_text_labels(&layers)
}

type Stamp = (u64, Option<SystemTime>);
type TextCache = MemoryLru<PathBuf, (Stamp, Option<Vec<String>>)>;
const TEXT_CACHE: usize = 64;
static TEXT_CACHE_LRU: OnceLock<Mutex<TextCache>> = OnceLock::new();

fn text_cache() -> &'static Mutex<TextCache> {
    TEXT_CACHE_LRU.get_or_init(|| Mutex::new(MemoryLru::new(TEXT_CACHE)))
}

fn file_stamp(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()))
}

fn cache_get(path: &Path, stamp: &Stamp) -> Option<Option<Vec<String>>> {
    let mut cache = text_cache().lock().unwrap_or_else(|e| e.into_inner());
    match cache.get(&path.to_path_buf()) {
        Some((s, labels)) if s == *stamp => Some(labels),
        _ => None,
    }
}

fn cache_put(path: PathBuf, stamp: Stamp, labels: Option<Vec<String>>) {
    let mut cache = text_cache().lock().unwrap_or_else(|e| e.into_inner());
    cache.put(path, (stamp, labels));
}

/// Printed labels from page text, cached per PDF path + size + modified time.
/// Runs on the blocking pool and reads each page once; the PDF engine keeps visible
/// tiles ahead of these background jobs in its queue.
async fn text_labels_for(root: &Path, sha: &str, page_count: u32) -> Option<Vec<String>> {
    let path = root.join(library::model::pdf_rel_path(sha));
    let stamp = file_stamp(&path)?;
    if let Some(cached) = cache_get(&path, &stamp) {
        return cached;
    }
    let p = path.clone();
    let labels = blocking(move || Ok(scan_text_labels(&p, page_count))).await.ok().flatten();
    cache_put(path, stamp, labels.clone());
    labels
}

fn labels_for(
    paper: &PaperFile,
    pdf_labels: Option<&[String]>,
    text_labels: Option<&[String]>,
    page_count: u32,
) -> PrintedPages {
    if page_count == 0 {
        return PrintedPages::none();
    }
    if !has_printed_page(&paper.entry_type) {
        return PrintedPages::none();
    }
    if let Some(labels) = pdf_labels.filter(|l| l.len() == page_count as usize) {
        return PrintedPages::of(labels.iter().map(|l| printed_pdf_label(l)).collect(), PrintedPageSource::Label);
    }
    if let Some(labels) = text_labels.filter(|l| l.len() == page_count as usize) {
        return PrintedPages::of(labels.to_vec(), PrintedPageSource::Text);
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
async fn probe_pdf(state: &AppState, root: &Path, attachment: &Attachment) -> PdfProbe {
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

async fn read_paper(root: &Path, citekey: String) -> AppResult<PaperFile> {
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
    let has_labels = probe.labels.as_ref().is_some_and(|l| l.len() == probe.page_count as usize);
    let text = if has_labels || !has_printed_page(&paper.entry_type) || probe.page_count == 0 {
        None
    } else {
        text_labels_for(&root, &attachment.sha, probe.page_count).await
    };
    Ok(labels_for(&paper, probe.labels.as_deref(), text.as_deref(), probe.page_count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::frontmatter::tests::demo;

    fn paper_with(entry_type: &str, pages: Option<&str>) -> PaperFile {
        let mut p = PaperFile::new("k", chrono::DateTime::UNIX_EPOCH);
        p.entry_type = entry_type.into();
        p.pages = pages.map(str::to_string);
        p
    }

    fn line(text: &str, y: f32) -> TextLine {
        let words = text
            .split_whitespace()
            .enumerate()
            .map(|(i, word)| pdf::TextWord {
                x0: 40.0 + i as f32 * 30.0,
                x1: 65.0 + i as f32 * 30.0,
                text: word.to_string(),
            })
            .collect();
        TextLine { y0: y, y1: y + 10.0, words }
    }

    /// Synthetic text layers: one optional top-strip line (y 40) and one optional
    /// bottom-strip line (y 750) per page.
    fn layers(specs: &[(&str, &str)]) -> Vec<TextLayer> {
        specs
            .iter()
            .enumerate()
            .map(|(i, (top, bottom))| {
                let mut lines = Vec::new();
                if !top.is_empty() {
                    lines.push(line(top, 40.0));
                }
                if !bottom.is_empty() {
                    lines.push(line(bottom, 750.0));
                }
                TextLayer { page: i as u32, w: 612.0, h: 792.0, lines }
            })
            .collect()
    }

    // ── Text-layer table test ──────────────────────────────────────────────

    #[test]
    fn text_candidates_read_numbers_printed_on_the_page() {
        // Standalone footer numbers.
        let l = layers(&[("", "4452"), ("", "4453"), ("", "4454"), ("", "4455")]);
        assert_eq!(
            detect_text_labels(&l),
            Some(vec!["4452", "4453", "4454", "4455"].into_iter().map(String::from).collect())
        );

        // Outer ends of header/footer lines ("Khan et al.   4452", "4453 | Journal of X").
        let l = layers(&[
            ("Khan et al. 4452", ""),
            ("4453 | Journal of X", ""),
            ("Khan et al. 4454", ""),
            ("4455 | Journal of X", ""),
        ]);
        assert_eq!(
            detect_text_labels(&l),
            Some(vec!["4452", "4453", "4454", "4455"].into_iter().map(String::from).collect())
        );

        // Pages without their own number between numbered pages follow the offset.
        let l = layers(&[("", ""), ("", "2"), ("", ""), ("", "4"), ("", "5")]);
        assert_eq!(detect_text_labels(&l), Some(vec!["1", "2", "3", "4", "5"].into_iter().map(String::from).collect()));

        // Pages before printed page 1 get "" (cover sheets).
        let l = layers(&[("", ""), ("", ""), ("", "1"), ("", "2"), ("", "3")]);
        assert_eq!(detect_text_labels(&l), Some(vec!["", "", "1", "2", "3"].into_iter().map(String::from).collect()));

        // Roman front matter, then Arabic body: two runs with their own offsets.
        let l = layers(&[("", "i"), ("", "ii"), ("", "iii"), ("", "1"), ("", "2"), ("", "3"), ("", "4")]);
        assert_eq!(
            detect_text_labels(&l),
            Some(vec!["i", "ii", "iii", "1", "2", "3", "4"].into_iter().map(String::from).collect())
        );

        // Roman front matter starting after covers, then Arabic.
        let l = layers(&[("", ""), ("", ""), ("", "i"), ("", "ii"), ("", "iii"), ("", "1"), ("", "2"), ("", "3")]);
        assert_eq!(
            detect_text_labels(&l),
            Some(vec!["", "", "i", "ii", "iii", "1", "2", "3"].into_iter().map(String::from).collect())
        );

        // "Page 3 of 12": 3 is right, 12 is not.
        let l = layers(&[("", "Page 3 of 12"), ("", "Page 4 of 12"), ("", "Page 5 of 12"), ("", "Page 6 of 12")]);
        assert_eq!(detect_text_labels(&l), Some(vec!["3", "4", "5", "6"].into_iter().map(String::from).collect()));
    }

    #[test]
    fn text_candidates_ignore_numbers_that_do_not_rise_by_one() {
        // Years, volumes, dates, arXiv ids.
        assert_eq!(
            detect_text_labels(&layers(&[("Journal 2020", ""), ("Journal 2020", ""), ("Journal 2020", "")])),
            None
        );
        assert_eq!(
            detect_text_labels(&layers(&[("Vol. 12", ""), ("Vol. 12", ""), ("Vol. 12", ""), ("Vol. 12", "")])),
            None
        );
        assert_eq!(
            detect_text_labels(&layers(&[("12 March 2024", ""), ("12 March 2024", ""), ("12 March 2024", "")])),
            None
        );
        assert_eq!(
            detect_text_labels(&layers(&[
                ("", "arXiv:2101.00001"),
                ("", "arXiv:2101.00002"),
                ("", "arXiv:2101.00003")
            ])),
            None
        );
        // Footnote numbers ("1 Note text") restart every page; they do not win.
        assert_eq!(detect_text_labels(&layers(&[("", "1 Note text"), ("", "1 Note text"), ("", "1 Note text")])), None);
        // Page numbers still win beside footnote numbers.
        let l = layers(&[("10", "1 Note text"), ("11", "1 Note text"), ("12", "1 Note text")]);
        assert_eq!(detect_text_labels(&l), Some(vec!["10", "11", "12"].into_iter().map(String::from).collect()));

        // One outlier does not break a run that covers most candidate pages.
        let l = layers(&[("", "10"), ("", "11"), ("", "99"), ("", "13")]);
        assert_eq!(detect_text_labels(&l), Some(vec!["10", "11", "12", "13"].into_iter().map(String::from).collect()));
        // Two equal runs: neither is most pages that have a candidate.
        let l = layers(&[("", "10"), ("", "11"), ("", "12"), ("", "20"), ("", "21"), ("", "22")]);
        assert_eq!(detect_text_labels(&l), None);
    }

    #[test]
    fn text_candidates_need_enough_pages() {
        // Four-page PDF: only 2 pages share an offset → not enough (min 3).
        assert_eq!(detect_text_labels(&layers(&[("", "1"), ("", "2"), ("", ""), ("", "")])), None);
        // Four pages, 3 share the offset → accepted, fills the missing page.
        let l = layers(&[("", "10"), ("", "11"), ("", ""), ("", "13")]);
        assert_eq!(detect_text_labels(&l), Some(vec!["10", "11", "12", "13"].into_iter().map(String::from).collect()));
        // Two-page PDF: min 2.
        let l = layers(&[("", "1"), ("", "2")]);
        assert_eq!(detect_text_labels(&l), Some(vec!["1", "2"].into_iter().map(String::from).collect()));
        // Three-page PDF: min 2.
        let l = layers(&[("", "1"), ("", "2"), ("", "")]);
        assert_eq!(detect_text_labels(&l), Some(vec!["1", "2", "3"].into_iter().map(String::from).collect()));
        // Two-page PDF with one candidate only → not enough.
        assert_eq!(detect_text_labels(&layers(&[("", "1"), ("", "")])), None);
        // Empty / scanned layers → no text labels.
        assert_eq!(detect_text_labels(&[]), None);
        assert_eq!(detect_text_labels(&layers(&[("", ""), ("", ""), ("", "")])), None);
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
    fn word_labels_have_no_printed_number() {
        let p = paper_with("article", None);
        let pdf_labels = vec!["Cover".into(), "Title".into(), "A-3".into(), "iv".into(), "e1005".into()];
        let got = labels_for(&p, Some(&pdf_labels), None, 5);
        assert_eq!(got.source, Some(PrintedPageSource::Label));
        assert_eq!(got.labels, ["", "", "A-3", "iv", "e1005"]);
        // All words: still one empty label per page, never "p. Cover".
        let p = paper_with("article", Some("1--2"));
        let got = labels_for(&p, Some(&["Cover".into(), "Title".into()]), None, 2);
        assert_eq!(got.source, Some(PrintedPageSource::Label));
        assert_eq!(got.labels, ["", ""]);
    }

    #[test]
    fn source_order_is_label_text_entry_pdf() {
        let p = paper_with("article", Some("4452--4455"));
        let pdf_labels = vec!["i".into(), "ii".into(), "4455".into(), "4456".into()];
        let text_labels = vec!["9".into(), "10".into(), "11".into(), "12".into()];
        let got = labels_for(&p, Some(&pdf_labels), Some(&text_labels), 4);
        assert_eq!(got.source, Some(PrintedPageSource::Label));
        assert_eq!(got.labels, pdf_labels);

        let got = labels_for(&p, None, Some(&text_labels), 4);
        assert_eq!(got.source, Some(PrintedPageSource::Text));
        assert_eq!(got.labels, text_labels);

        let got = labels_for(&p, None, None, 4);
        assert_eq!(got.source, Some(PrintedPageSource::Entry));
        assert_eq!(got.labels, ["4452", "4453", "4454", "4455"]);

        let mismatch = paper_with("article", Some("4452--4467"));
        let got = labels_for(&mismatch, None, None, 4);
        assert_eq!(got.source, Some(PrintedPageSource::Pdf));
        assert_eq!(got.labels, ["1", "2", "3", "4"]);
    }

    #[test]
    fn web_pages_have_no_printed_page() {
        let web = paper_with("online", None);
        let got = labels_for(&web, Some(&["1".into(), "2".into()]), Some(&["1".into(), "2".into()]), 2);
        assert_eq!(got, PrintedPages::none());
    }

    #[test]
    fn text_cache_checks_path_and_stamp() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cached.pdf");
        let stamp = (10, None);
        cache_put(path.clone(), stamp, Some(vec!["1".into(), "2".into()]));
        assert_eq!(cache_get(&path, &stamp), Some(Some(vec!["1".into(), "2".into()])));
        assert_eq!(cache_get(&path, &(11, None)), None, "changed size invalidates");
        assert_eq!(cache_get(&path, &(10, Some(SystemTime::UNIX_EPOCH))), None, "changed mtime invalidates");
        text_cache().lock().unwrap().retain(|k| k != &path);
    }

    #[tokio::test]
    async fn service_reads_demo_papers_in_source_order() {
        let d = demo();
        // Entry range matches the PDF page count: 1672--1682 = 11 pages.
        let got = printed_pages(&d.state, d.thesis, "ashcombe2017layered".into()).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Entry));
        assert_eq!(got.labels.len(), 11);
        assert_eq!(got.labels.first().map(String::as_str), Some("1672"));
        assert_eq!(got.labels.last().map(String::as_str), Some("1682"));

        // Range mismatch (4452--4467 = 16 pages, PDF has 19): no printed number in
        // the demo footer? Footer numbers 1..19 do not prove a different offset → PDF pages.
        let got = printed_pages(&d.state, d.thesis, "abernathy2020selecting".into()).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Pdf));
        assert_eq!(got.labels.len(), 19);
        assert_eq!(got.labels[0], "1");

        // Demo paper whose PDF has /PageLabels: labels win over footer text and entry range.
        let got = printed_pages(&d.state, d.thesis, "brattle2024input".into()).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Label));
        assert_eq!(got.labels.len(), 17);
        assert_eq!((got.labels[0].as_str(), got.labels[16].as_str()), ("6791", "6807"));

        // Footer-only demo paper: no PDF labels, no entry `pages`; text gives 4452..4479.
        let got = printed_pages(&d.state, d.thesis, "cresswell2022conditioning".into()).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Text));
        assert_eq!(got.labels.len(), 28);
        assert_eq!((got.labels[0].as_str(), got.labels[27].as_str()), ("4452", "4479"));
        // Second call is cached and identical.
        let again = printed_pages(&d.state, d.thesis, "cresswell2022conditioning".into()).await.unwrap();
        assert_eq!(again, got);
    }

    #[tokio::test]
    async fn page_labels_from_the_pdf_win_over_text_and_entry() {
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
        let paper_path = root.join(library::model::PaperFile::rel_path(&key));
        let mut paper = LibraryService::new(&root).paper(&key).unwrap();
        let a = paper.attachments.first_mut().unwrap();
        a.sha = sha.into();
        a.pages = 4;
        std::fs::write(paper_path, paper.to_toml()).unwrap();
        let got = printed_pages(&d.state, d.thesis, "ashcombe2017layered".into()).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Label));
        assert_eq!(got.labels, ["i", "ii", "4455", "4456"]);
    }

    #[tokio::test]
    async fn scanned_pdf_without_text_falls_through_to_entry_and_pdf() {
        let d = demo();
        let sha = "bbbbbbbbbbbbbbbb";
        std::fs::write(
            d.thesis_root.join(library::model::pdf_rel_path(sha)),
            include_bytes!("../../../pdf/tests/fixtures/scanned.pdf"),
        )
        .unwrap();
        let key = "ashcombe2017layered".to_string();
        let root = d.thesis_root.clone();
        let paper_path = root.join(library::model::PaperFile::rel_path(&key));
        let mut paper = LibraryService::new(&root).paper(&key).unwrap();
        let a = paper.attachments.first_mut().unwrap();
        a.sha = sha.into();
        a.pages = 1;
        paper.pages = Some("4452".into());
        std::fs::write(paper_path, paper.to_toml()).unwrap();

        let got = printed_pages(&d.state, d.thesis, "ashcombe2017layered".into()).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Entry));
        assert_eq!(got.labels, ["4452"]);

        // Without an entry range it falls through to the PDF page number.
        let mut paper = LibraryService::new(&root).paper(&key).unwrap();
        paper.pages = None;
        std::fs::write(root.join(library::model::PaperFile::rel_path(&key)), paper.to_toml()).unwrap();
        let got = printed_pages(&d.state, d.thesis, "ashcombe2017layered".into()).await.unwrap();
        assert_eq!(got.source, Some(PrintedPageSource::Pdf));
        assert_eq!(got.labels, ["1"]);
    }

    #[tokio::test]
    async fn web_page_gets_no_printed_page() {
        let d = demo();
        let key = "ashcombe2017layered".to_string();
        let root = d.thesis_root.clone();
        let paper_path = root.join(library::model::PaperFile::rel_path(&key));
        let mut paper = LibraryService::new(&root).paper(&key).unwrap();
        paper.entry_type = "online".into();
        std::fs::write(paper_path, paper.to_toml()).unwrap();
        let got = printed_pages(&d.state, d.thesis, "ashcombe2017layered".into()).await.unwrap();
        assert_eq!(got, PrintedPages::none());
    }
}
