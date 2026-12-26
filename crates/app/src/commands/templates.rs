use tauri::State;
use templates::{TemplateInfo, UniversityMatch};
use tw_core::AppResult;

use crate::state::AppState;

/// Template gallery (00D): Münster variants, Plain Report, Typst and LaTeX
/// templates, plus other installed templates.
#[tauri::command]
#[specta::specta]
pub async fn templates_list(state: State<'_, AppState>) -> AppResult<Vec<TemplateInfo>> {
    let dir = state.paths.components.clone();
    let sizes = state.components.download_sizes();
    crate::services::blocking(move || Ok(templates::list(&dir, &sizes))).await
}

/// Onboarding 11B chip / 00C default: case-insensitive aliases + fuzzy match.
#[tauri::command]
#[specta::specta]
pub async fn templates_match_university(
    _state: State<'_, AppState>,
    university: String,
) -> AppResult<Option<UniversityMatch>> {
    Ok(templates::match_university(&university))
}

/// "Import template…" (00D): a `.typ` file or folder becomes an installed
/// template (`.cls` import is deferred to 6b). Returns its gallery entry.
#[tauri::command]
#[specta::specta]
pub async fn templates_import(state: State<'_, AppState>, path: std::path::PathBuf) -> AppResult<TemplateInfo> {
    let dir = state.paths.components.clone();
    let sizes = state.components.download_sizes();
    let imported = crate::services::blocking(move || templates::import(&dir, &path)).await?;
    // LaTeX templates get a real first-page preview once TeX is available
    // (best effort: a failed render keeps the import and the card's fallback).
    if let Err(e) = crate::services::template_preview::render(&state, &imported).await {
        tracing::warn!(error = %e, id = %imported.id, "template preview not rendered");
    }
    let dir = state.paths.components.clone();
    let info = crate::services::blocking(move || {
        templates::list(&dir, &sizes)
            .into_iter()
            .find(|t| t.id == imported.id)
            .ok_or_else(|| tw_core::AppError::internal("Imported template is missing from the gallery"))
    })
    .await?;
    state.projects_changed(); // sidebar "Templates" count
    Ok(info)
}

/// "Show in Finder" (00D): reveal the installed templates folder.
#[tauri::command]
#[specta::specta]
pub async fn templates_reveal_folder(state: State<'_, AppState>) -> AppResult<()> {
    let dir = state.paths.components.join("templates");
    std::fs::create_dir_all(&dir)?;
    tauri_plugin_opener::reveal_item_in_dir(&dir).map_err(|e| {
        tw_core::AppError::internal(format!("Could not open {}", tw_core::words::FILE_MANAGER))
            .with_detail(e.to_string())
    })
}
