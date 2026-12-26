//! Issue 4 IPC contract (slice `vcs`): History (05A), Save Milestone (⌘S, 05C), Restore
//! (05B) + Undo, the sidebar version badge and the editor's "changed since last version" dot.
//! Copy never says "commit"; ids are git commit ids but the UI treats them as opaque.
//!
//! Event: `vcs://history` ([`HistoryChanged`]) after every new history entry (autosave,
//! version, library/import batch, restore, sync merge): refetch the list / badge / dots.

use serde::{Deserialize, Serialize};
use tauri::State;
use tauri_specta::Event;
use tw_core::{AppResult, ProjectId};

use crate::services::vcs as svc;
use crate::state::AppState;

/// What a history entry means (Issue 4 §3.1). `progress` points are never listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum HistoryKind {
    Autosave,
    Milestone,
    Import,
    Restore,
    Sync,
    Migrate,
    Other,
}

/// 05A segmented control: Writing | Notes | Papers (Issue 4 §6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum HistoryArea {
    #[default]
    Writing,
    Notes,
    Papers,
}

/// A milestone (annotated tag `milestone/vNN`) on a version row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct MilestoneDto {
    /// `milestone/v22`.
    pub tag: String,
    pub title: String,
    pub note: Option<String>,
    /// Project-relative export path from the tag (`exports/Thesis_v22_review.pdf`).
    pub export_path: Option<String>,
    /// Absolute path when the PDF still exists (click opens it), else `None` → "Re-export from v22".
    pub export_file: Option<String>,
    pub pages: Option<u32>,
    /// Pill text: "PDF · 38 pp" (`None` without an export).
    pub pill: Option<String>,
}

/// One row of the 05A timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct HistoryEntry {
    /// Commit id (opaque cursor / compare target).
    pub id: String,
    /// The History tab the row belongs to.
    pub area: HistoryArea,
    pub kind: HistoryKind,
    /// "Drafted Table 3.1 and §3.1", "Autosave", "Annotated Abernathy et al. 2020", "Restored Chapter 3 from v23".
    pub title: String,
    /// "v24" / "v24.2" (per area) or `None` before the first milestone.
    pub label: Option<String>,
    /// RFC 3339.
    pub time: String,
    /// Local "14:32".
    pub time_label: String,
    /// Local date `2026-11-05`: rows with the same `day` form one group.
    pub day: String,
    /// Group eyebrow: "Today", "Yesterday", "28 October" (UI uppercases).
    pub day_label: String,
    pub words_added: u32,
    pub words_removed: u32,
    /// Changed paths (project-relative).
    pub files: Vec<String>,
    /// Meta suffix: "03-retrieval.typ" (one file) / "2 files" / `None`.
    pub files_label: Option<String>,
    /// Ready meta line for non-version rows: "14 highlights · 3 notes · Library",
    /// "Retrieval · Evaluation", "+88 words" (autosave); `None` for versions (UI composes v/+/−).
    pub meta: Option<String>,
    pub milestone: Option<MilestoneDto>,
    /// Library rows: citekeys (`Thesis-Papers`).
    pub papers: Vec<String>,
    pub highlights: Option<u32>,
    pub notes: Option<u32>,
    /// Import rows: `Thesis-Count`, `Thesis-Source` ("zotero").
    pub count: Option<u32>,
    pub source: Option<String>,
    /// Restore rows: "v23".
    pub restore_of: Option<String>,
    /// First parent (default compare base); `None` for the first entry.
    pub parent: Option<String>,
    /// Two parents = sync merge.
    pub merge: bool,
    pub author: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct HistoryPage {
    /// Newest first (≤ `limit`, default 100). Autosave collapsing is a UI concern.
    pub entries: Vec<HistoryEntry>,
    /// Pass as `cursor` for the next page; `None` = end.
    pub next_cursor: Option<String>,
    /// Latest version number ("24 versions" in the subtitle).
    pub latest_version: Option<u32>,
    /// "24 versions".
    pub versions_label: String,
}

/// ⌘S popover (05C): suggestion + summary, or "No changes since v24".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct MilestonePreview {
    pub has_changes: bool,
    /// "v25".
    pub next_label: String,
    /// Prefilled, selected title (≤ 48 chars).
    pub suggested_title: String,
    /// "v25 · Writing +412 −36 words · 2 notes · 3 highlights" / "No changes since v24".
    pub summary: String,
    /// "v24" (the milestone the summary compares with).
    pub previous_label: Option<String>,
    /// "Drafted Table 3.1 and §3.1" (the previous milestone's title).
    pub previous_title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SaveMilestoneRequest {
    pub title: String,
    /// Optional milestone note (tag message body).
    pub note: Option<String>,
}

/// Toast "Saved v25 · Backing up…" uses `entry.label`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SavedMilestone {
    pub entry: HistoryEntry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum RestoreScope {
    /// The whole area.
    All,
    /// One chapter / one note / one paper file (project-relative paths).
    Paths(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct RestoreRequest {
    /// Commit id or "v23" / "v23.2".
    pub target: String,
    pub area: HistoryArea,
    pub scope: RestoreScope,
}

/// "Compared with now · −412 words · −1 table · −2 citations".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CompareStats {
    pub words_added: u32,
    pub words_removed: u32,
    /// Tables/figures added (+) or removed (−) by the restore (diffmark; 0 until available).
    pub tables: i32,
    pub citations: i32,
    /// "−412 words · −1 table · −2 citations" ("No differences" when empty).
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct RestoreFileOption {
    pub path: String,
    /// "Only Chapter 3 · Retrieval Strategies" / "Only this note · Sequence vs. token retrieval" /
    /// "Only this paper · highlights, margin notes, paper note".
    pub label: String,
    /// Checked by default (the comparison involves this one chapter).
    pub default_checked: bool,
}

/// 05B sheet content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct RestorePreview {
    pub target_id: String,
    /// "v23" (or short id for unnumbered entries).
    pub target_label: String,
    /// Scope-adapted title for the only-file scope: "Restore this note to v23.1?"
    /// (falls back to `title_all`).
    pub title: String,
    /// "Restore your writing to v23?" (the whole-area scope).
    pub title_all: String,
    /// "Chapter 3 will go back to how it was on 5 Nov, 11:02. Your current text is kept as v25, so you
    /// can undo this anytime." (only-file scope; with `only_file` unset use `body_all`).
    pub body: String,
    /// Body for the full scope: "Your thesis will go back …".
    pub body_all: String,
    pub compared_with_now: CompareStats,
    pub only_file: Option<RestoreFileOption>,
    /// "All of my writing · every chapter and the document settings" / "All notes · 3 notes change, 1 comes back" /
    /// "The whole paper list · 3 papers change".
    pub all_label: String,
    /// Paths the restore would change (full scope).
    pub paths: Vec<String>,
    /// "Restore v23".
    pub button_label: String,
    /// The "Before restoring" version number (25).
    pub before_version: u32,
}

/// Where the editor puts the cursor after a restore.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ChangeLocation {
    pub path: String,
    /// 0-based line of the first changed line.
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct RestoreResult {
    /// The "Before restoring v23" version (`None` on undo / when nothing had changed).
    pub before_version: Option<u32>,
    /// The `restore` history entry.
    pub entry: HistoryEntry,
    /// Pass to `history_undo_restore` (toast "Undo").
    pub undo_token: String,
    /// Files rewritten/removed (open buffers were reloaded).
    pub paths: Vec<String>,
    pub first_change: Option<ChangeLocation>,
    /// "Restored v23".
    pub toast_title: String,
}

/// Sidebar History badge ("v24").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct LatestVersion {
    pub version: u32,
    pub label: String,
    pub title: String,
    pub time: String,
    pub id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum FileChangeStatus {
    Added,
    Modified,
    Deleted,
}

/// One file of a comparison (Source diff file switcher).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FileChangeDto {
    pub path: String,
    pub status: FileChangeStatus,
    pub words_added: u32,
    pub words_removed: u32,
}

// ── Notes compare (05F) ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum CompareStatus {
    Added,
    Modified,
    Removed,
    /// Unchanged context (Paper view shows it with its normal highlight fill).
    Unchanged,
}

/// One word-level segment of a markdown / highlight diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum DiffSpanKind {
    Equal,
    Insert,
    Delete,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct DiffSpanDto {
    pub kind: DiffSpanKind,
    pub text: String,
}

/// One changed note in the 05F list and its rendered-markdown diff.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NoteChangeDto {
    /// Project-relative `notes/<ulid>-<slug>.md`.
    pub path: String,
    /// Title from the frontmatter (target, else base).
    pub title: String,
    pub status: CompareStatus,
    pub words_added: u32,
    pub words_removed: u32,
    /// Raw markdown on both sides (`Source` view).
    pub base_body: String,
    pub target_body: String,
    /// Word-level diff of the markdown (`Rendered` view).
    pub spans: Vec<DiffSpanDto>,
    /// `@paper` the note is about (chip meta).
    pub paper: Option<String>,
    /// Paper title for the 05F "Source" row.
    pub paper_title: Option<String>,
    /// "Abernathy et al. 2020".
    pub paper_authors: Option<String>,
    pub paper_year: Option<i32>,
    /// 0-based PDF page of the note.
    pub paper_page: Option<u32>,
    /// "edited today 14:12" (relative to the History clock, from the commit time).
    pub edited_label: String,
    /// "Idea" / "Supervisor" / "Note".
    pub kind: String,
    pub pinned: bool,
    /// Manuscript `[[links]]` in the target, else base.
    pub links: u32,
    /// Frontmatter also changed (title/kind/tags/pinned).
    pub meta_changed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NotesCompareDto {
    /// In history order: added, edited, removed.
    pub notes: Vec<NoteChangeDto>,
    pub words_added: u32,
    pub words_removed: u32,
    /// "3 notes · 1 linked to Ch 3".
    pub summary: String,
    /// Links added by the change (pill "1 link added").
    pub links_added: u32,
}

// ── Papers compare (05G/05H) ────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct HighlightChangeDto {
    pub status: CompareStatus,
    pub id: String,
    pub color: library::model::HighlightColor,
    pub kind: library::model::HighlightKind,
    pub page: u32,
    /// The quote (target text; base text for a removed highlight).
    pub quote: String,
    /// Word diff of the quote (edited highlights).
    pub spans: Vec<DiffSpanDto>,
    pub section: Option<String>,
    pub note: Option<String>,
    /// Page rects in pt for the Paper view (`x0, y0, x1, y1`).
    pub rects: Vec<pdf::model::Rect>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct MarginNoteChangeDto {
    pub status: CompareStatus,
    pub highlight_id: String,
    pub page: u32,
    /// The quote the note belongs to.
    pub quote: String,
    pub old_note: Option<String>,
    pub new_note: Option<String>,
    pub spans: Vec<DiffSpanDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PaperChangeDto {
    pub citekey: String,
    /// Project path of the paper file, for a restore of this paper alone.
    pub file: String,
    pub title: String,
    /// "Corrigan et al. 2024".
    pub authors: String,
    pub year: Option<i32>,
    pub venue: Option<String>,
    pub status: CompareStatus,
    /// Collection names ("Retrieval", "Evaluation").
    pub collections: Vec<String>,
    /// Highlight / margin-note totals in the target (else base).
    pub highlight_count: u32,
    pub note_count: u32,
    /// Changed highlights (NEW / EDITED / REMOVED).
    pub highlights: Vec<HighlightChangeDto>,
    /// Every highlight on the paper in the target (else base), including unchanged
    /// context for the 05H Paper view.
    pub all_highlights: Vec<HighlightChangeDto>,
    pub margin_notes: Vec<MarginNoteChangeDto>,
    /// First changed page (0-based; Paper view scroll target).
    pub first_change_page: u32,
    /// Primary PDF sha16 (target, else base).
    pub pdf_sha: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PapersCompareDto {
    /// Annotated papers first, then added, then removed.
    pub papers: Vec<PaperChangeDto>,
    pub papers_added: u32,
    pub papers_removed: u32,
    pub highlights_added: u32,
    pub highlights_removed: u32,
    pub highlights_edited: u32,
    pub notes_added: u32,
    pub notes_removed: u32,
    pub notes_edited: u32,
}

/// `vcs://history`: a new history entry exists (or history was rewritten by sync).
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "vcs://history")]
pub struct HistoryChanged {
    pub project_id: String,
    pub kind: HistoryKind,
    /// New HEAD commit id.
    pub head: String,
    pub latest_version: Option<u32>,
}

/// 05A list page. `cursor` = previous page's `next_cursor`.
#[tauri::command]
#[specta::specta]
pub async fn history_list(
    state: State<'_, AppState>,
    project_id: ProjectId,
    area: HistoryArea,
    cursor: Option<String>,
    limit: Option<u32>,
) -> AppResult<HistoryPage> {
    svc::list(&state, project_id, area, cursor, limit).await
}

/// One entry by commit id or "v23".
#[tauri::command]
#[specta::specta]
pub async fn history_entry(state: State<'_, AppState>, project_id: ProjectId, rev: String) -> AppResult<HistoryEntry> {
    svc::entry(&state, project_id, rev).await
}

/// ⌘S popover content (flushes unsaved buffers first).
#[tauri::command]
#[specta::specta]
pub async fn history_milestone_preview(
    state: State<'_, AppState>,
    project_id: ProjectId,
) -> AppResult<MilestonePreview> {
    svc::milestone_preview(&state, project_id).await
}

/// Save a milestone (`milestone/vN`). Errors with `invalid` "No changes since v24".
#[tauri::command]
#[specta::specta]
pub async fn history_save_milestone(
    state: State<'_, AppState>,
    project_id: ProjectId,
    title: String,
    note: Option<String>,
) -> AppResult<SavedMilestone> {
    // Issue 4 §4.1 (sync slice): leave out files GitHub would reject before staging.
    crate::services::sync::before_version(&state, project_id).await?;
    let saved = svc::save_milestone(&state, project_id, SaveMilestoneRequest { title, note }).await?;
    // Issue 4 §4.1: milestones push in the background.
    crate::services::sync::after_version(&state, project_id);
    Ok(saved)
}

/// 05B sheet content.
#[tauri::command]
#[specta::specta]
pub async fn history_restore_preview(
    state: State<'_, AppState>,
    project_id: ProjectId,
    request: RestoreRequest,
) -> AppResult<RestorePreview> {
    svc::restore_preview(&state, project_id, request).await
}

/// Restore (atomic): version "Before restoring vNN", checkout, reload buffers, `restore` entry.
#[tauri::command]
#[specta::specta]
pub async fn history_restore(
    state: State<'_, AppState>,
    project_id: ProjectId,
    request: RestoreRequest,
) -> AppResult<RestoreResult> {
    svc::restore(&state, project_id, request).await
}

/// Undo a restore: back to the "Before restoring" version, without another "Before restoring".
#[tauri::command]
#[specta::specta]
pub async fn history_undo_restore(
    state: State<'_, AppState>,
    project_id: ProjectId,
    undo_token: String,
) -> AppResult<RestoreResult> {
    svc::undo_restore(&state, project_id, undo_token).await
}

/// Sidebar badge; `None` = no history (e.g. not a git project yet).
#[tauri::command]
#[specta::specta]
pub async fn history_latest_version(
    state: State<'_, AppState>,
    project_id: ProjectId,
) -> AppResult<Option<LatestVersion>> {
    svc::latest_version(&state, project_id).await
}

/// Files changed since the last **version** (editor tab / file-tree dot), incl. unsaved buffers.
#[tauri::command]
#[specta::specta]
pub async fn history_changed_files(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<Vec<String>> {
    svc::changed_files(&state, project_id).await
}

/// Text of a file at a version (`None` = absent). Source diff (CodeMirror merge).
#[tauri::command]
#[specta::specta]
pub async fn history_file_text(
    state: State<'_, AppState>,
    project_id: ProjectId,
    rev: String,
    path: String,
) -> AppResult<Option<String>> {
    svc::file_text(&state, project_id, rev, path).await
}

/// Files that differ between `base` and `target` (`None` = the current text).
#[tauri::command]
#[specta::specta]
pub async fn history_compare_files(
    state: State<'_, AppState>,
    project_id: ProjectId,
    base: String,
    target: Option<String>,
) -> AppResult<Vec<FileChangeDto>> {
    svc::compare_files(&state, project_id, base, target).await
}

/// Changed notes between two revisions with a word-level markdown diff (05F).
#[tauri::command]
#[specta::specta]
pub async fn history_notes_compare(
    state: State<'_, AppState>,
    project_id: ProjectId,
    base: String,
    target: String,
) -> AppResult<NotesCompareDto> {
    svc::notes_compare(&state, project_id, base, target).await
}

/// Changed papers (highlights, margin notes, added/removed papers) between two
/// revisions (05G Changes view, 05H Paper view).
#[tauri::command]
#[specta::specta]
pub async fn history_papers_compare(
    state: State<'_, AppState>,
    project_id: ProjectId,
    base: String,
    target: String,
) -> AppResult<PapersCompareDto> {
    svc::papers_compare(&state, project_id, base, target).await
}
