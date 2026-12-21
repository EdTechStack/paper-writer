use std::sync::Arc;

use components::{ComponentsOverview, InstallPlan, InstallProgress};
use tauri::{State, ipc::Channel};
use tw_core::AppResult;

use crate::state::AppState;

/// Status for the first paint (`app_bootstrap`): no network, uses the cached manifest.
pub fn overview(state: &AppState) -> ComponentsOverview {
    state.components.overview_now()
}

/// Background work at startup: refresh the manifest (UI refetches on
/// `components://changed`) and render missing project thumbnails.
pub fn spawn_startup(state: &AppState) {
    let manager = state.components.clone();
    let notifier = state.notifier();
    // Demo world with a local dev manifest: install the design's components so
    // screens show real Typst thumbnails (11D/onboarding review keeps them pending).
    let demo_install = state.cli.demo && !state.cli.onboarding && manager.config().dev_override;
    let thumbs = crate::services::thumbnails::ThumbJob::from_state(state);
    tauri::async_runtime::spawn(async move {
        let online = manager.refresh().await;
        tracing::info!(online, "components manifest refreshed");
        if demo_install {
            let missing: Vec<String> = DEMO_COMPONENTS
                .iter()
                .filter(|id| manager.installed_version(id).is_none())
                .map(|s| s.to_string())
                .collect();
            if !missing.is_empty() {
                for (id, r) in manager.install(&missing, Arc::new(|_| {})).await {
                    if let Err(e) = r {
                        tracing::warn!(%id, error = %e, "demo component install failed");
                    }
                }
            }
        }
        notifier.components_changed();
        thumbs.render_all().await;
    });
}

/// What the demo world has installed (matches the design: Typst + fonts + styles +
/// Münster) plus the LaTeX component, so `--demo` opens the seminar paper with a
/// working pdfLaTeX/biber toolchain.
const DEMO_COMPONENTS: [&str; 5] = ["typst-engine", "fonts-thesis", "styles-csl", "template:uni-ms-thesis", "tex"];

/// `--screen` runs must not snapshot mid-install: the UI would open the project
/// before the engine exists ("Typst not installed", placeholder preview). Install
/// the demo set before the window exists. A no-op for normal launches.
pub fn install_demo_before_window(state: &AppState) {
    let manager = state.components.clone();
    if !state.cli.demo || state.cli.screen.is_none() || state.cli.onboarding || !manager.config().dev_override {
        return;
    }
    tauri::async_runtime::block_on(async {
        let online = manager.refresh().await;
        tracing::info!(online, "screens: demo manifest refreshed before window");
        let missing: Vec<String> = DEMO_COMPONENTS
            .iter()
            .filter(|id| manager.installed_version(id).is_none())
            .map(|s| s.to_string())
            .collect();
        if missing.is_empty() {
            return;
        }
        for (id, r) in manager.install(&missing, Arc::new(|_| {})).await {
            if let Err(e) = r {
                tracing::warn!(%id, error = %e, "screens: demo component install failed");
            }
        }
    });
}

#[tauri::command]
#[specta::specta]
pub async fn components_status(state: State<'_, AppState>) -> AppResult<ComponentsOverview> {
    Ok(state.components.overview().await)
}

/// Resolve what `ids` (e.g. `["typst-engine", "fonts-thesis", "template:uni-ms-thesis"]`,
/// optionally `id@version`) still needs, including dependencies.
#[tauri::command]
#[specta::specta]
pub async fn components_plan(state: State<'_, AppState>, ids: Vec<String>) -> AppResult<InstallPlan> {
    Ok(state.components.plan(&ids).await)
}

/// Install components; progress is streamed on `on_progress`. Returns when all are
/// done or failed (failures are `failed { reason }` progress states, not errors).
#[tauri::command]
#[specta::specta]
pub async fn components_install(
    state: State<'_, AppState>,
    ids: Vec<String>,
    on_progress: Channel<InstallProgress>,
) -> AppResult<()> {
    let results = state
        .components
        .install(
            &ids,
            Arc::new(move |p: InstallProgress| {
                // The UI may have navigated away (11D "Continue"): keep installing.
                let _ = on_progress.send(p);
            }),
        )
        .await;
    for (id, r) in &results {
        if let Err(e) = r {
            tracing::warn!(%id, error = %e, "component install failed");
        }
    }
    state.notifier().components_changed();
    if results.iter().any(|(id, r)| r.is_ok() && (id == "typst-engine" || id == "fonts-thesis")) {
        crate::services::thumbnails::spawn_all(&state);
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn components_cancel(state: State<'_, AppState>, id: Option<String>) -> AppResult<()> {
    state.components.cancel(id.as_deref());
    Ok(())
}

/// Remove `id` (all versions) or `id@version` from disk.
#[tauri::command]
#[specta::specta]
pub async fn components_remove(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let manager = state.components.clone();
    crate::services::blocking(move || manager.remove(&id).map_err(Into::into)).await?;
    state.notifier().components_changed();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `--demo` opens the seminar paper with a working pdfLaTeX/biber toolchain.
    #[test]
    fn demo_installs_the_latex_component() {
        assert!(DEMO_COMPONENTS.contains(&latex_host::dist::COMPONENT_ID));
        assert_eq!(DEMO_COMPONENTS.len(), 5);
    }
}
