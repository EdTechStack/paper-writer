use tauri::State;
use tw_core::{AppResult, fsutil, profile::Profile, settings::Settings};

use crate::state::AppState;

#[tauri::command]
#[specta::specta]
pub async fn settings_get(state: State<'_, AppState>) -> AppResult<Settings> {
    Ok(state.settings())
}

/// Keep the stored `[shortcuts]` table: a settings page with an old copy must not undo
/// a key the user changed in the meantime (Issue 13).
pub(crate) fn keep_shortcuts(settings: &mut Settings, stored: &Settings) {
    settings.shortcuts = stored.shortcuts.clone();
}

/// Save an edited settings copy through the one settings lock (the UI copy may be old:
/// its shortcut table is replaced with the stored one under the lock).
pub(crate) fn update_settings_in_state(state: &AppState, settings: Settings) -> AppResult<(Settings, Settings)> {
    state.update_settings(|current| {
        let previous = current.clone();
        let mut next = settings;
        keep_shortcuts(&mut next, &previous);
        next.note_user_change(&previous);
        *current = next;
        Ok((current.clone(), previous))
    })
}

/// Replace the whole settings document (UI sends the edited copy). Persisted atomically.
#[tauri::command]
#[specta::specta]
pub async fn settings_update(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> AppResult<Settings> {
    let (settings, previous) = update_settings_in_state(&state, settings)?;
    crate::services::reader::set_cache_limit_mb(&state, settings.library.pdf_cache_limit_mb);
    if settings.general.app_icon != previous.general.app_icon {
        crate::app_icon::apply(&app, settings.general.app_icon);
    }
    Ok(settings)
}

#[tauri::command]
#[specta::specta]
pub async fn profile_get(state: State<'_, AppState>) -> AppResult<Profile> {
    Ok(state.profile())
}

#[tauri::command]
#[specta::specta]
pub async fn profile_update(state: State<'_, AppState>, profile: Profile) -> AppResult<Profile> {
    fsutil::write_toml_atomic(&state.paths.profile(), &profile)?;
    *state.profile.write().expect("profile lock") = profile.clone();
    Ok(profile)
}
