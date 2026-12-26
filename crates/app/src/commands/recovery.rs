//! Recovery IPC (Issue 5 §5): repairs recorded while reading project files
//! (`thesis.toml`, paper TOMLs) and the missing-folder "Locate…" state.
//!
//! The repair notes themselves live in `tw_core::recovery` (one JSON file per
//! repair under `<project>/.thesis/recovery/`).

use tauri::State;
use tw_core::{AppResult, ProjectId, recovery::RepairNote};

use crate::state::AppState;

/// Open repairs of a project, newest first. The banner shows until dismissed.
#[tauri::command]
#[specta::specta]
pub async fn recovery_repairs(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<Vec<RepairNote>> {
    let project = state.store.require_project(project_id)?;
    Ok(tw_core::recovery::list(&project.path))
}

/// Dismiss one repair banner (deletes its note).
#[tauri::command]
#[specta::specta]
pub async fn recovery_dismiss_repair(state: State<'_, AppState>, project_id: ProjectId, id: String) -> AppResult<bool> {
    let project = state.store.require_project(project_id)?;
    tw_core::recovery::dismiss(&project.path, &id)
}

/// "Show in Finder" for a file named by a repair note (the damaged copy).
#[tauri::command]
#[specta::specta]
pub async fn recovery_reveal(state: State<'_, AppState>, project_id: ProjectId, path: String) -> AppResult<()> {
    let project = state.store.require_project(project_id)?;
    let abs = safe_project_path(&project.path, &path)?;
    if !abs.exists() {
        return Err(tw_core::AppError::not_found("That file is no longer there"));
    }
    tauri_plugin_opener::reveal_item_in_dir(&abs).map_err(|e| {
        tw_core::AppError::internal(format!("Could not open {}", tw_core::words::FILE_MANAGER))
            .with_detail(e.to_string())
    })
}

/// Join a project-relative path, refusing absolute paths and `..` escapes.
fn safe_project_path(root: &std::path::Path, rel: &str) -> AppResult<std::path::PathBuf> {
    use std::path::Component;
    let path = std::path::Path::new(rel);
    if rel.is_empty() || path.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err(tw_core::AppError::invalid("That file is outside the project"));
    }
    let root = dunce::canonicalize(root).map_err(|_| tw_core::AppError::not_found("Project folder not found"))?;
    Ok(root.join(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reveal_paths_stay_inside_the_project() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = dunce::canonicalize(tmp.path()).unwrap();
        assert_eq!(safe_project_path(&dir, "thesis.toml.corrupt").unwrap(), dir.join("thesis.toml.corrupt"));
        assert!(safe_project_path(&dir, "../escape").is_err());
        assert!(safe_project_path(&dir, "/etc/passwd").is_err());
        assert!(safe_project_path(&dir, "").is_err());
    }
}
