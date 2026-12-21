//! Issue 3 IPC: Settings › Library & PDFs maintenance rows (§10). Owner: slice `cite-ui`.
//! Thin wrappers over the `library` index and the `pdf` tile cache services.

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::{AppResult, ProjectId};

use crate::events::LibraryChangeKind;
use crate::services::library_index::{Ctx, ensure_indexed};
use crate::services::reader;
use crate::state::AppState;

/// "PDF cache · 312 MB of 1 GB".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PdfCacheInfo {
    /// Bytes on disk (rendered tiles; thumbnails are not counted and survive Clear).
    pub bytes: u64,
    pub limit_mb: u32,
}

#[tauri::command]
#[specta::specta]
pub async fn pdf_cache_info(state: State<'_, AppState>) -> AppResult<PdfCacheInfo> {
    let limit_mb = state.settings().library.pdf_cache_limit_mb;
    Ok(PdfCacheInfo { bytes: reader::cache_size(&state), limit_mb })
}

/// "Clear": drops rendered tiles (memory + disk). Returns the new info.
#[tauri::command]
#[specta::specta]
pub async fn pdf_cache_clear(state: State<'_, AppState>) -> AppResult<PdfCacheInfo> {
    let limit_mb = state.settings().library.pdf_cache_limit_mb;
    reader::clear_cache(&state)?;
    Ok(PdfCacheInfo { bytes: reader::cache_size(&state), limit_mb })
}

/// "Rebuild search index": drop and re-read the library index (papers, highlights,
/// collections + FTS) of one project, or of every registered project (`None`).
/// Returns the number of projects rebuilt.
#[tauri::command]
#[specta::specta]
pub async fn library_rebuild_index(state: State<'_, AppState>, project_id: Option<ProjectId>) -> AppResult<u32> {
    let projects: Vec<(ProjectId, std::path::PathBuf)> = match project_id {
        Some(id) => vec![(id, state.store.require_project(id)?.path)],
        None => state.store.all_projects()?.into_iter().filter(|p| !p.missing).map(|p| (p.id, p.path)).collect(),
    };
    let ctx = Ctx::from_state(&state);
    let mut n = 0;
    for (id, root) in projects {
        state.store.library_clear(id)?;
        ctx.lib.invalidate(id);
        ensure_indexed(&ctx, id, &root).await?;
        ctx.emit(id, LibraryChangeKind::Reindexed, Vec::new());
        n += 1;
    }
    Ok(n)
}
