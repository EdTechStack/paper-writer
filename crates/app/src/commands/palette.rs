use search::{PaletteResults, PaletteSection};
use tauri::{AppHandle, Manager, State};
use tw_core::{AppResult, ProjectId};

use crate::state::AppState;

/// ⌘K: fuzzy search over Actions + Projects, and (Issue 3) Papers, Highlights, Notes and
/// Manuscript of `project_id` (the open project; `None` on the home screen = all projects).
/// `scope` = the Tab filter chip (`None` = all sections, top 3 each; a section = its top 50).
/// A newer query of the same section cancels an older one (`ErrorKind::Cancelled`).
#[tauri::command]
#[specta::specta]
pub async fn palette_search(
    app: AppHandle,
    state: State<'_, AppState>,
    query: String,
    project_id: Option<ProjectId>,
    scope: Option<PaletteSection>,
) -> AppResult<PaletteResults> {
    if query.trim().is_empty() && scope.is_none() {
        // The palette just opened: prepare the research indexes for the first keystroke.
        tauri::async_runtime::spawn(async move {
            let state = app.state::<AppState>();
            crate::services::search::warm(&state, project_id).await;
        });
    }
    crate::services::search::palette(&state, &query, project_id, scope).await
}
