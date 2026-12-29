//! IPC view types of the Library, Reading queue, Reader side panels and Citations
//! (`specta::Type`). Produced by [`crate::LibraryService`], returned by
//! `crates/app/src/commands/{library,reader,citations}.rs`. Pages are 0-based;
//! timestamps are UTC (`DateTime<Utc>` → ISO string); the UI formats "2h ago" with `now()`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tw_core::ProjectId;

use crate::health::CitationIssue;
use crate::model::{Author, HighlightColor, HighlightKind, ManuscriptAnchor, Question, ReadingState, Relevance};

// ── Library (01A, 01B, 01E, 00G) ────────────────────────────────────────────

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum LibraryFilter {
    #[default]
    All,
    Unread,
    Annotated,
    Cited,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum LibrarySort {
    /// "sorted by recently added" (default, newest first).
    #[default]
    Added,
    Title,
    Year,
    Read,
}

/// 01E "Search in [Title] [Authors] [Abstract] [Highlights]".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum SearchScope {
    Title,
    Authors,
    Abstract,
    Highlights,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct LibraryQuery {
    pub filter: LibraryFilter,
    /// Collection id from the sidebar; `None` = whole library.
    pub collection: Option<String>,
    pub sort: LibrarySort,
    /// Reverse the sort's natural direction.
    pub reverse: bool,
    /// 01E live search (FTS5 + nucleo re-rank); `None`/empty = no search.
    pub search: Option<String>,
    /// Empty = all scopes.
    pub scopes: Vec<SearchScope>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct LibraryPage {
    pub rows: Vec<PaperRow>,
    /// "of 128 papers".
    pub total: u32,
    /// Toolbar subtitle "1,412 highlights".
    pub highlight_count: u32,
    /// Segmented filter counts (for the current collection).
    pub counts: FilterCounts,
    /// "2 importing" (pending rows are part of `rows`, on top).
    pub importing: u32,
    /// "12 PDFs not on this Mac" in the toolbar subtitle.
    pub missing_pdfs: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FilterCounts {
    pub all: u32,
    pub unread: u32,
    pub annotated: u32,
    pub cited: u32,
}

/// One library table row (also used by grid cards, All Papers, batch actions).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PaperRow {
    pub project_id: ProjectId,
    pub citekey: String,
    pub title: String,
    /// "Abernathy, Ferraro, Hargrove, et al."
    pub authors_short: String,
    pub year: Option<i32>,
    pub venue: Option<String>,
    pub reading: ReadingState,
    /// 0–100.
    pub percent: u32,
    /// "Ch 2", "Ch 3" chips in chapter order.
    pub cited_in: Vec<CitedChip>,
    pub highlight_count: u32,
    pub note_count: u32,
    pub added: DateTime<Utc>,
    /// `twthumb://paper/<sha>?h=…` once a PDF exists.
    pub thumb_url: Option<String>,
    pub has_pdf: bool,
    /// `library/pdf/<sha>.pdf` exists on this Mac (or the paper has no PDF at all).
    pub attachment_status: AttachmentStatus,
    /// Primary attachment id (`library/pdf/<sha>.pdf`); `None` = no PDF.
    pub pdf_sha: Option<String>,
    /// Added in this session ("NEW" badge + accent flash, overview §8 rule 7).
    pub is_new: bool,
    pub needs_review: bool,
    /// All Papers (00G): the project's title for the PROJECT column.
    pub project_title: Option<String>,
    /// 01E: what matched.
    pub search_match: Option<SearchMatch>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CitedChip {
    /// "Ch 3" (or the file name for non-chapter files).
    pub label: String,
    pub file: String,
    /// 1-based lines of the citations in that file.
    pub lines: Vec<u32>,
}

/// Highlighted ranges are `[start, end)` in UTF-16 code units of the shown string.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SearchMatch {
    pub title: Vec<[u32; 2]>,
    pub authors: Vec<[u32; 2]>,
    /// Row matched through a highlight: "Highlight: '…retrieval over a document index…' p. 3".
    pub highlight: Option<HighlightMatch>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct HighlightMatch {
    pub highlight_id: String,
    /// Snippet around the match (with "…").
    pub text: String,
    pub ranges: Vec<[u32; 2]>,
    pub page: u32,
    pub color: HighlightColor,
}

/// Inspector (01A/01B/01E), Reader header, Citations "Open Paper".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PaperDetail {
    pub row: PaperRow,
    pub authors: Vec<Author>,
    pub entry_type: String,
    pub doi: Option<String>,
    pub arxiv: Option<String>,
    pub url: Option<String>,
    /// BibTeX `pages` field ("4452--4467").
    pub pages: Option<String>,
    pub abstract_text: Option<String>,
    /// Collection ids.
    pub collections: Vec<String>,
    /// "arXiv v4 → camera-ready".
    pub attachments: Vec<AttachmentDto>,
    /// PDF page count ("PAGES 19 · added 3 Oct").
    pub page_count: Option<u32>,
    /// First highlights in page order (inspector shows 3; Reading inspector: nearest to `reading.page`).
    pub highlights: Vec<HighlightDto>,
    pub reading: ReadingDto,
    pub note: PaperNoteDto,
    /// Generated BibTeX entry (01B "BibTeX · Generated · Copy").
    pub bibtex: String,
    /// Freshly imported: inspector shows the BibTeX section instead of Highlights (01B).
    pub fresh: bool,
    /// Primary PDF (`library/pdf/<sha>.pdf`), for the reader and `twpdf://`.
    pub pdf_sha: Option<String>,
    /// The primary PDF file is on this Mac or not (§8, 02D placeholder).
    pub attachment_status: AttachmentStatus,
    /// The primary PDF was replaced by a different version (§8): show the notice.
    pub version_changed: bool,
    /// Manuscript places that cite it ("Ch 2 · §2.3"), for the paper note's "Used in".
    pub used_in: Vec<UsageDto>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum AttachmentStatus {
    /// The PDF file is in `library/pdf/` (or the paper has no PDF).
    #[default]
    Present,
    /// The paper records a PDF, but its file is not on this Mac (§8).
    Missing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct AttachmentDto {
    pub sha: String,
    pub label: Option<String>,
    pub pages: u32,
    pub primary: bool,
    pub source_url: Option<String>,
    pub file_name: Option<String>,
    pub status: AttachmentStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ReadingDto {
    pub state: ReadingState,
    pub page: u32,
    pub max_page: u32,
    pub percent: u32,
    pub last_opened: Option<DateTime<Utc>>,
    pub seconds_read: u64,
    pub queue_position: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PaperNoteDto {
    pub headline: Option<String>,
    pub relevance: Relevance,
    pub summary: Option<String>,
    pub questions: Vec<Question>,
    pub edited: Option<DateTime<Utc>>,
}

/// Field-level patch of the 02A paper note (`None` = unchanged).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PaperNotePatch {
    pub headline: Option<String>,
    pub relevance: Option<Relevance>,
    pub summary: Option<String>,
    pub questions: Option<Vec<Question>>,
}

/// Metadata edit (inspector, Edit Entry sheet). `None` = unchanged; `Some("")` clears.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PaperPatch {
    pub title: Option<String>,
    pub authors: Option<Vec<Author>>,
    /// Digits; `""` clears.
    pub year: Option<String>,
    pub venue: Option<String>,
    pub entry_type: Option<String>,
    pub doi: Option<String>,
    pub arxiv: Option<String>,
    pub url: Option<String>,
    pub pages: Option<String>,
    pub abstract_text: Option<String>,
    /// Extra BibTeX fields to set (`""` removes the field).
    pub bibtex_extra: Option<Vec<(String, String)>>,
}

/// Cite key validation (01C pencil, inspector).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CitekeyCheck {
    pub key: String,
    pub valid: bool,
    /// "Only letters, digits and _ : - ." / "Already used by …".
    pub message: Option<String>,
    /// Citations of the *old* key in the manuscript ("Update 3 citations in the manuscript").
    pub usages: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CitekeyRenamed {
    pub citekey: String,
    pub updated_citations: u32,
}

/// Undo token of a removal ("Removed 2 papers · Undo").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct RemovedPapers {
    pub token: String,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CollectionDto {
    pub id: String,
    pub name: String,
    /// `None` = ring dot (special "To Read" queue).
    pub color: Option<String>,
    pub queue: bool,
    pub count: u32,
}

// ── Highlights (02A, 02B) ───────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct HighlightDto {
    pub id: String,
    pub citekey: String,
    pub page: u32,
    pub color: HighlightColor,
    pub kind: HighlightKind,
    pub text: String,
    pub rects: Vec<pdf::Rect>,
    pub section: Option<String>,
    pub note: Option<String>,
    /// Cite keys mentioned in the note (`@ballard2020twotower`).
    pub note_cites: Vec<String>,
    /// "Used in Ch 3 · §3.1".
    pub used_in: Vec<UsageDto>,
    pub created: DateTime<Utc>,
    pub edited: Option<DateTime<Utc>>,
    /// Re-placing this highlight in a different PDF version failed (older DTOs omit it).
    #[specta(optional)]
    pub not_found: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NewHighlight {
    pub page: u32,
    pub color: HighlightColor,
    pub kind: HighlightKind,
    pub text: String,
    pub rects: Vec<pdf::Rect>,
    pub prefix: String,
    pub suffix: String,
    pub section: Option<String>,
    pub note: Option<String>,
}

/// `None` = unchanged; `note: Some("")` removes the note.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct HighlightPatch {
    pub color: Option<HighlightColor>,
    pub note: Option<String>,
    /// Record a quote insertion (`quote()` helper): anchor in the manuscript.
    pub add_used_in: Option<ManuscriptAnchor>,
}

/// A place in the manuscript (cite usage, quote, note link), resolved for display.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct UsageDto {
    /// "Ch 3 · §3.1" / "2.3 Retrieval-augmented models".
    pub label: String,
    pub file: String,
    /// 1-based line.
    pub line: u32,
    /// UTF-16 offset of the usage in the file (editor jump).
    pub offset: u32,
    /// The anchor could not be re-resolved ("anchor lost").
    pub lost: bool,
}

// ── Reading queue (01D) ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ReadingQueue {
    /// Most recently opened first.
    pub in_progress: Vec<ReadingRow>,
    /// To Read collection in `queue_position` order.
    pub up_next: Vec<ReadingRow>,
    /// "17 to read" (may exceed `up_next.len()` when the UI asked for a limit).
    pub to_read_total: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ReadingRow {
    pub paper: PaperRow,
    pub reading: ReadingDto,
    pub page_count: Option<u32>,
    /// Colors of highlights for the thumbnail hints (01D), in page order, max 6.
    pub highlight_hints: Vec<HighlightColor>,
}

// ── Citations (08A, 08B) ────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum CitationFilter {
    #[default]
    All,
    Cited,
    Uncited,
    NeedsFix,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CitationsPage {
    pub rows: Vec<CitationRow>,
    pub counts: CitationCounts,
    /// "64 cited of 128 in Library".
    pub library_total: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CitationCounts {
    pub all: u32,
    pub cited: u32,
    pub uncited: u32,
    pub needs_fix: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CitationRow {
    pub citekey: String,
    /// Order in the compiled bibliography (`[14]`); `None` = "[?]" (unknown key) or uncited.
    pub number: Option<u32>,
    pub title: Option<String>,
    /// "Corrigan et al."
    pub authors_short: Option<String>,
    pub venue: Option<String>,
    pub year: Option<i32>,
    pub used_in: Vec<UsageChip>,
    /// Empty = "✓ Complete".
    pub issues: Vec<CitationIssue>,
    /// `false` for foreign refs.bib entries and unknown keys.
    pub in_library: bool,
}

/// "Ch 3" chip; `broken` = red "Ch 3 · l. 58".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct UsageChip {
    pub label: String,
    pub file: String,
    pub line: u32,
    pub broken: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CitationDetail {
    pub row: CitationRow,
    pub authors: Vec<Author>,
    /// IN YOUR BIBLIOGRAPHY: formatted by the engine (`FormatReferences`) in the document's style.
    pub formatted: Vec<StyledRun>,
    /// The document's citation style id (`apa`, `chicago-author-date`, `styles/own.csl`).
    pub style: String,
    /// Style name shown in the inspector (unknown ids as they are).
    pub style_name: String,
    /// USED IN: manuscript places + notes that cite it.
    pub used_in: Vec<UsageDto>,
    pub notes: Vec<NoteRef>,
    /// BIBTEX block (syntax colored by the UI).
    pub bibtex: String,
}

/// A run of formatted reference text (Libertinus 15/22; italic venue).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct StyledRun {
    pub text: String,
    pub italic: bool,
    pub bold: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NoteRef {
    pub id: String,
    pub title: String,
}

/// 08B Edit Entry sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct EntryForm {
    pub citekey: String,
    pub entry_type: String,
    /// Field rows for this entry type (required first).
    pub fields: Vec<EntryField>,
    /// The "BibTeX" tab.
    pub bibtex: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct EntryField {
    /// BibTeX name (`title`, `author`, `booktitle`, `pages`, …).
    pub name: String,
    /// "Venue / Booktitle".
    pub label: String,
    pub value: String,
    pub required: bool,
    /// Validation/health hint ("Missing pages").
    pub issue: Option<CitationIssue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "mode", rename_all = "kebab-case")]
pub enum EntrySave {
    /// Field values by BibTeX name (+ `entry_type`, `citekey`).
    Fields { entry_type: String, fields: Vec<(String, String)> },
    /// Raw BibTeX tab (validated with `biblatex`).
    Raw { bibtex: String },
}

/// `@` provider candidate (03I): library papers of the project (fuzzy-matched in the UI).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CiteCandidate {
    pub citekey: String,
    pub title: String,
    /// "Corrigan et al."
    pub authors_short: String,
    /// Family names for matching.
    pub authors: Vec<String>,
    pub venue: Option<String>,
    pub year: Option<i32>,
    pub highlight_count: u32,
    pub has_pdf: bool,
    /// 03I meta "· Unread" for papers without highlights.
    pub reading: ReadingState,
}
