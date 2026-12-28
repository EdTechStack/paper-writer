//! Typed events (Rust → UI), named `domain://what` (overview §6).

use serde::{Deserialize, Serialize};
use tauri_specta::Event;

/// The project registry changed (create/archive/status/thumbnail). UI refetches `projects_list`.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "projects://changed")]
pub struct ProjectsChanged;

/// A native menu item or global shortcut was triggered; the UI dispatches the same action.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "menu://action")]
pub struct MenuAction {
    pub id: String,
}

/// The native button over the page's maximize button (Windows, `caption.rs`), sent only to
/// its own window.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "window://caption")]
pub struct CaptionEvent {
    pub state: CaptionState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum CaptionState {
    None,
    Hover,
    Pressed,
    /// Pressed and released on the button; `Hover` came just before.
    Click,
}

/// External file change in the open project (debounced 150 ms).
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "fs://changed")]
pub struct FsChanged {
    pub project_id: String,
    pub paths: Vec<String>,
}

/// Background git status (push progress, errors).
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "vcs://status")]
pub struct VcsStatus {
    pub project_id: String,
    pub state: String,
    pub message: Option<String>,
}

/// Component status changed outside an install channel (e.g. background install finished).
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "components://changed")]
pub struct ComponentsChanged;

/// A block was saved, imported, deleted or restored; UI refetches `blocks_list`.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "blocks://changed")]
pub struct BlocksChanged;

// ── Issue 2: documents (conventions: `commands::write`) ──────────────────────

/// A file open in the `DocumentStore` changed outside the editor.
/// `reloaded`: buffer was clean, replaced silently (`snapshot` = new text; keep
/// cursor/scroll via diff mapping). `conflict`: buffer dirty → show the bar.
/// `deleted` without a snapshot: file removed on disk. `deleted` with a snapshot
/// whose `path` differs: the buffer moved (rename/move on disk, trash undo), so
/// editors follow `snapshot.path`; with the same `path` the file was deleted
/// while dirty and the buffer is kept until the user saves or discards it.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "doc://external")]
pub struct DocExternal {
    pub project_id: String,
    pub path: String,
    pub kind: DocExternalKind,
    pub snapshot: Option<crate::commands::write::DocSnapshot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum DocExternalKind {
    Reloaded,
    Conflict,
    Deleted,
}

/// Rust-originated edit of an open document (Front Matter form, outline rename,
/// server-side fixes). Editors showing `path` at `base_rev` apply `changes` as
/// one undoable transaction; otherwise they re-sync with `doc_open`.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "doc://patched")]
pub struct DocPatched {
    pub project_id: String,
    pub path: String,
    pub base_rev: u64,
    pub rev: u64,
    pub changes: Vec<crate::commands::write::DocChange>,
}

/// Buffer written to disk (tab dot = unsaved until Issue 4).
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "doc://saved")]
pub struct DocSaved {
    pub project_id: String,
    pub path: String,
    pub rev: u64,
}

/// Every Issue 2 event, so background services emit through one [`crate::state::Notifier`] method.
#[derive(Debug, Clone)]
pub enum WriteEvent {
    Compiled(crate::commands::engine::CompileEvent),
    ProjectWarnings(crate::commands::engine::ProjectWarningsEvent),
    EngineStatus(crate::commands::engine::EngineStatusEvent),
    PackageProgress(crate::commands::engine::PackageProgressEvent),
    OutlineChanged(crate::commands::outline::OutlineChanged),
    DocExternal(DocExternal),
    DocPatched(DocPatched),
    DocSaved(DocSaved),
    ExportProgress(crate::commands::export::ExportProgress),
    ExportFinished(crate::commands::export::ExportFinished),
}

// ── Issue 3: research (library, import, notes) ──────────────────────────────

/// `library://changed`: papers/collections/highlights/citation health of a project
/// changed (UI refetches what it shows; `citekeys` empty = refetch everything).
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "library://changed")]
pub struct LibraryChanged {
    pub project_id: String,
    pub kind: LibraryChangeKind,
    pub citekeys: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum LibraryChangeKind {
    /// New papers (rows get the "NEW" badge + accent flash).
    Added,
    Updated,
    Removed,
    Collections,
    Highlights,
    /// Citation usages/health changed (manuscript edits, refs.bib edits).
    Citations,
    /// Full reindex (refs.bib merge, external edits).
    Reindexed,
}

/// `import://progress` (≤ 1 per frame per batch).
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "import://progress")]
pub struct ImportProgressEvent {
    pub progress: library::import::ImportProgress,
}

/// Every Issue 3 event, so background services emit through one [`crate::state::Notifier`] method.
#[derive(Debug, Clone)]
pub enum ResearchEvent {
    LibraryChanged(LibraryChanged),
    ImportProgress(ImportProgressEvent),
    NotesChanged(crate::commands::notes::NotesChanged),
    NotesWindow(crate::commands::notes::NotesWindowEvent),
}
