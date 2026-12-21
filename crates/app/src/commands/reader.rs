//! Issue 3 IPC: the PDF reader (02A/02B, 03H Paper pane). Owner: slice `pdf`.
//! Page images come from `twpdf://` (overview §6):
//! `twpdf://<project-id>/<sha>/<page>/<scale>/<tx>_<ty>.png` (512 px tiles at
//! `scale = zoom × devicePixelRatio`, scale formatted with 2 decimals) and
//! `twpdf://<project-id>/<sha>/<page>/low.png` (instant low-res page, scale 0.25);
//! thumbnails `twthumb://paper/<project-id>/<sha>`. Pages are 0-based; geometry in
//! page points, top-left origin.

use pdf::{FindHit, PageSize, PdfSection, TextLayer};
use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::{AppResult, ProjectId};

use crate::services::reader as svc;
use crate::state::AppState;

/// What the reader needs to lay out a paper before any tile arrives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ReaderDoc {
    pub project_id: ProjectId,
    pub citekey: String,
    /// Primary attachment (sha16); other attachments via `library_paper`.
    pub sha: String,
    pub page_count: u32,
    pub pages: Vec<PageSize>,
    /// `false` → "This PDF has no text layer. Highlights are area-only."
    pub has_text: bool,
    pub sections: Vec<PdfSection>,
    /// Where the user left off (0-based).
    pub last_page: u32,
}

/// Open a paper's primary PDF (or `sha` for another attachment).
#[tauri::command]
#[specta::specta]
pub async fn reader_open(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
    sha: Option<String>,
) -> AppResult<ReaderDoc> {
    svc::open(&state, project_id, citekey, sha).await
}

/// Text layer of one page (visible pages ± 1), cached per page.
#[tauri::command]
#[specta::specta]
pub async fn reader_text_layer(
    state: State<'_, AppState>,
    project_id: ProjectId,
    sha: String,
    page: u32,
) -> AppResult<TextLayer> {
    svc::text_layer(&state, project_id, sha, page).await
}

/// ⌘F in the PDF.
#[tauri::command]
#[specta::specta]
pub async fn reader_find(
    state: State<'_, AppState>,
    project_id: ProjectId,
    sha: String,
    query: String,
) -> AppResult<Vec<FindHit>> {
    svc::find(&state, project_id, sha, query).await
}

/// Section label ("§2 Methods") at a point, for new highlights' meta line.
#[tauri::command]
#[specta::specta]
pub async fn reader_section_at(
    state: State<'_, AppState>,
    project_id: ProjectId,
    sha: String,
    page: u32,
    y: f32,
) -> AppResult<Option<String>> {
    svc::section_at(&state, project_id, sha, page, y).await
}
