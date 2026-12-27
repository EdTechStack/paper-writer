//! Settings › This project (Issue 13 §4): read `thesis.toml` through the contract
//! types, validate one change, write it through the comment-preserving manifest
//! path, refresh the registry and let History follow it like any other manifest edit.

use tw_core::{
    AppError, AppResult, ProjectId,
    project::{Manifest, ManifestChange, ProjectKind, read_manifest},
};

use crate::commands::project_settings::{ProjectSettingChange, ProjectSettings};
use crate::services::blocking;
use crate::services::write::spell;
use crate::state::AppState;

/// Field of study length limit: the same 200 characters New Project allows.
pub const MAX_FIELD_CHARS: usize = 200;
pub const MIN_PAGE_LIMIT: u32 = 1;
pub const MAX_PAGE_LIMIT: u32 = 9999;

fn view(folder: std::path::PathBuf, m: &Manifest) -> ProjectSettings {
    ProjectSettings {
        kind: m.kind,
        field: m.field.clone(),
        due: m.due,
        page_limit: m.page_limit,
        status: m.status,
        folder,
        spell_languages: m.writing.spell_languages.clone(),
        default_preset: m.export.project_default(),
    }
}

pub async fn get(state: &AppState, project_id: ProjectId) -> AppResult<ProjectSettings> {
    let rec = state.store.require_project(project_id)?;
    let folder = rec.path.clone();
    let manifest = blocking(move || read_manifest(&folder)).await?;
    Ok(view(rec.path, &manifest))
}

/// Validate one IPC change and turn it into the domain edit.
fn validate(change: ProjectSettingChange) -> AppResult<ManifestChange> {
    use ProjectSettingChange as C;
    Ok(match change {
        C::Kind(kind) => {
            if !ProjectKind::ALL.contains(&kind) {
                return Err(AppError::invalid("Unknown kind of project"));
            }
            ManifestChange::Kind(kind)
        }
        C::Field(field) => {
            let trimmed = field.map(|f| f.trim().to_string()).filter(|f| !f.is_empty());
            if let Some(f) = &trimmed
                && f.chars().count() > MAX_FIELD_CHARS
            {
                return Err(AppError::invalid(format!(
                    "That field of study is too long. Keep it under {MAX_FIELD_CHARS} characters."
                )));
            }
            ManifestChange::Field(trimmed)
        }
        C::Due(due) => ManifestChange::Due(due),
        C::PageLimit(limit) => {
            if let Some(n) = limit
                && !(MIN_PAGE_LIMIT..=MAX_PAGE_LIMIT).contains(&n)
            {
                return Err(AppError::invalid("Page limit must be between 1 and 9,999").with_detail(n.to_string()));
            }
            ManifestChange::PageLimit(limit)
        }
        C::Status(status) => ManifestChange::Status(status),
        C::SpellLanguages(langs) => {
            if let Some(langs) = &langs {
                for lang in langs {
                    if !spell::is_known_language(lang) {
                        return Err(AppError::invalid(format!("Unknown spell-check language: {lang}"))
                            .with_detail(lang.clone()));
                    }
                }
            }
            ManifestChange::SpellLanguages(langs)
        }
        C::DefaultPreset(id) => ManifestChange::DefaultPreset(id),
    })
}

pub async fn update(
    state: &AppState,
    project_id: ProjectId,
    change: ProjectSettingChange,
) -> AppResult<ProjectSettings> {
    if let ProjectSettingChange::Status(status) = change {
        // Status keeps its own registry path and history behaviour.
        crate::services::projects::set_status(state, project_id, status).await?;
        return get(state, project_id).await;
    }
    let edit = validate(change)?;
    let root = state.store.require_project(project_id)?.path;
    let root_write = root.clone();
    blocking(move || tw_core::project::edit_manifest(&root_write, &edit)).await?;
    // Registry follows at once (due date on All Projects, kind label, …).
    state.store.reindex_and_upsert(&root)?;
    state.vcs.note_paths(project_id, &[tw_core::project::MANIFEST_FILE.to_string()]);
    state.projects_changed();
    get(state, project_id).await
}

#[cfg(test)]
#[path = "project_settings_tests.rs"]
mod tests;
