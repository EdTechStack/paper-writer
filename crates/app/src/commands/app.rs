use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{Manager, State};
use tw_core::{
    AppResult, ProjectId, profile::Profile, project::ProjectList, project::ProjectSummary, settings::Settings,
};

use crate::state::AppState;

/// Version of `<data>/bootstrap.json`. A different version is ignored (rebuilt after paint).
const CACHE_VERSION: u32 = 1;
const CACHE_FILE: &str = "bootstrap.json";

/// Everything the first paint needs, in one call.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct Bootstrap {
    pub profile: Profile,
    pub settings: Settings,
    /// The user's own shortcuts, so the first paint already shows the right keys.
    pub shortcuts: crate::commands::shortcuts::ShortcutChanges,
    pub recent_project: Option<ProjectSummary>,
    pub components: components::ComponentsOverview,
    pub github: Option<github::GithubAccount>,
    pub demo: bool,
    /// `--screen <code>` deep link (e.g. "00C"), if any.
    pub screen: Option<String>,
    /// Frozen "now" (RFC 3339) in `--screen` mode so relative dates are reproducible.
    pub frozen_now: Option<String>,
    pub app_version: String,
    /// "macos" | "windows" | "linux"
    pub platform: String,
    /// Where new projects go without a choice in Settings, as people read it ("~/Thesis").
    pub default_folder: String,
    /// Typst version a new project starts with (`tw_core::project::DEFAULT_TYPST_VERSION`).
    pub default_typst_version: String,
}

/// Cached first-paint data of the last run (write-after-paint, read-next-launch).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct BootstrapCache {
    pub version: u32,
    /// Home cards (`projects_list` default filter/sort).
    pub home: Option<ProjectList>,
    /// Sidebar counts, collections, outline and first chapter pages of the last project.
    pub nav: Option<CachedNav>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CachedNav {
    pub project_id: ProjectId,
    pub counts: CachedCounts,
    /// Same shape as `library_collections` (the sidebar publishes it as-is).
    pub collections: Vec<library::view::CollectionDto>,
    pub chapters: Vec<CachedChapter>,
    pub parts_before: Vec<CachedPart>,
    pub parts_after: Vec<CachedPart>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct CachedCounts {
    pub library: u32,
    pub reading: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CachedChapter {
    pub number: u32,
    pub title: String,
    pub done: bool,
    pub sections: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CachedPart {
    pub key: String,
    pub title: String,
}

#[tauri::command]
#[specta::specta]
pub async fn app_bootstrap(state: State<'_, AppState>) -> AppResult<Bootstrap> {
    let started = std::time::Instant::now();
    tracing::info!(ms = state.started.elapsed().as_millis() as u64, "startup: bootstrap called");
    let out = Ok(Bootstrap {
        profile: state.profile(),
        settings: state.settings(),
        shortcuts: tw_core::settings::readable_shortcuts(&state.settings().shortcuts),
        recent_project: state.store.recent_project()?,
        components: crate::commands::components::overview(&state),
        github: state.github.account(),
        demo: state.cli.demo,
        screen: state.cli.screen.clone(),
        frozen_now: state.frozen_now().map(|_| tw_demo::SEED_NOW.to_string()),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        platform: std::env::consts::OS.to_string(),
        default_folder: tw_core::paths::display(&tw_core::Paths::system().projects_default),
        default_typst_version: tw_core::project::DEFAULT_TYPST_VERSION.to_string(),
    });
    tracing::info!(
        ms = state.started.elapsed().as_millis() as u64,
        took_us = started.elapsed().as_micros() as u64,
        "startup: bootstrap done"
    );
    out
}

/// First-paint snapshot of the previous run (read in parallel with `app_bootstrap`):
/// home cards + the last project's sidebar counts, collections, outline and pages.
#[tauri::command]
#[specta::specta]
pub async fn app_bootstrap_cache(state: State<'_, AppState>) -> AppResult<Option<BootstrapCache>> {
    Ok(read_cache(&state.paths.data.join(CACHE_FILE)))
}

fn read_cache(path: &Path) -> Option<BootstrapCache> {
    let bytes = std::fs::read(path).ok()?;
    let cache: BootstrapCache = serde_json::from_slice(&bytes).ok()?;
    (cache.version == CACHE_VERSION).then_some(cache)
}

fn write_cache(path: &Path, cache: &BootstrapCache) -> AppResult<()> {
    tw_core::fsutil::write_atomic(path, &serde_json::to_vec(cache)?)?;
    Ok(())
}

/// Build the cache from disk/DB only (no engine, no network).
async fn collect_cache(state: &AppState) -> Option<BootstrapCache> {
    let home = state
        .store
        .list_projects(tw_core::project::ProjectFilter::All, tw_core::project::ProjectSort::Recent)
        .ok()
        .map(|projects| ProjectList { projects, counts: state.store.project_counts().unwrap_or_default() });
    let recent = state.store.recent_project().ok().flatten()?;
    let root = &recent.path;
    let outline = crate::services::write::outline_get(state, recent.id).await.ok();
    let queue = library::service::LibraryService::new(root).queue_collection().ok().flatten();
    let reading = state.store.library_reading_keys(recent.id, queue).map(|(a, _)| a.len() as u32).unwrap_or(0);
    let library = state
        .store
        .library_list(Some(recent.id), &library::view::LibraryQuery::default())
        .map(|p| p.total)
        .unwrap_or(0);
    let per_collection = state.store.library_collection_counts(recent.id).unwrap_or_default();
    let collections = library::service::LibraryService::new(root)
        .collections()
        .unwrap_or_default()
        .into_iter()
        .map(|c| library::view::CollectionDto {
            count: per_collection.get(&c.id).copied().unwrap_or(0),
            queue: c.special.is_some(),
            id: c.id,
            name: c.name,
            color: c.color,
        })
        .collect();

    let (chapters, parts_before, parts_after) = match outline {
        Some(o) => {
            let chapters: Vec<CachedChapter> = o
                .chapters
                .iter()
                .map(|c| CachedChapter {
                    number: c.number,
                    title: c.title.clone(),
                    done: c.done,
                    sections: c.sections.iter().map(|s| s.title.clone()).collect(),
                })
                .collect();
            let parts = |v: &[crate::commands::outline::OutlinePartDto]| -> Vec<CachedPart> {
                v.iter().map(|p| CachedPart { key: p.key.clone(), title: p.label.clone() }).collect()
            };
            (chapters, parts(&o.parts_before), parts(&o.parts_after))
        }
        None => (Vec::new(), Vec::new(), Vec::new()),
    };

    Some(BootstrapCache {
        version: CACHE_VERSION,
        home,
        nav: Some(CachedNav {
            project_id: recent.id,
            counts: CachedCounts { library, reading },
            collections,
            chapters,
            parts_before,
            parts_after,
        }),
    })
}

/// After the first paint: refresh the component manifest and thumbnails (one 3 s
/// idle wake, not a polling timer).
pub fn spawn_deferred_startup(app: tauri::AppHandle) {
    crate::services::browser_inbox::start(&app);
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        let state = app.state::<AppState>();
        crate::commands::components::spawn_startup(&state);
        // Issue 14: refresh connected browsers and watch for the extension's hello.
        crate::services::browser_connect::startup(&app, &state);
    });
}

/// After the first paint: refresh `<data>/bootstrap.json` for the next launch.
pub fn spawn_cache_refresh(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        if state.frozen_now().is_some() {
            return; // deterministic screens: never touch the seeded world from the background
        }
        if let Some(cache) = collect_cache(&state).await {
            let path = state.paths.data.join(CACHE_FILE);
            if let Err(e) = write_cache(&path, &cache) {
                tracing::debug!(error = %e, "bootstrap cache write failed");
            } else {
                tracing::info!(
                    project = %cache.nav.as_ref().map(|n| n.project_id.to_string()).unwrap_or_default(),
                    "bootstrap cache refreshed"
                );
            }
        }
    });
}

/// Windows: where the page draws its maximize button, so the native one lies over it.
#[tauri::command]
#[specta::specta]
pub async fn caption_place(window: tauri::WebviewWindow, rect: crate::caption::CaptionRect) -> AppResult<()> {
    crate::caption::place(&window, rect)
}

/// Edit commands of the drawn app menu: presses the real keys for the focused field.
#[tauri::command]
#[specta::specta]
pub async fn edit_press_key(edit: crate::edit_keys::EditKey) -> AppResult<()> {
    crate::edit_keys::press(edit);
    Ok(())
}

/// Called by the UI when its first paint is committed: shows the (initially hidden)
/// window, so there is never a white flash. Returns ms since process start (launch budget).
#[tauri::command]
#[specta::specta]
pub async fn app_ready(app: tauri::AppHandle, state: State<'_, AppState>, ui: Option<String>) -> AppResult<u32> {
    let ms = state.started.elapsed().as_millis() as u32;
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
    tracing::info!(first_paint_ms = ms, ui = ?ui, "first paint");
    // The graphics fallback marker only survives starts that never painted.
    crate::graphics::clear_pending(&state.paths);
    // A snapshot run has no background work: manifest + demo components were
    // installed before the window, and a thumbnail compile racing the capture
    // hangs WebKit's takeSnapshot.
    if state.cli.snapshot.is_none() {
        spawn_deferred_startup(app.clone());
    }
    spawn_cache_refresh(app);
    Ok(ms)
}

/// Linux safe graphics state of this run (board 17C): env set outside, and
/// whether safe graphics is active until the next restart.
#[tauri::command]
#[specta::specta]
pub async fn graphics_status(state: State<'_, AppState>) -> AppResult<crate::graphics::GraphicsStatus> {
    let mut status = crate::graphics::status();
    // Deep links force the running state for board 17C side frames.
    match state.cli.screen.as_deref() {
        Some("17C") | Some("17C-changed") => {
            status.env_set = false;
            status.running_safe = false;
        }
        Some("17C-auto") => {
            status.env_set = false;
            status.running_safe = true;
        }
        _ => {}
    }
    Ok(status)
}

/// "Restart" next to the safe graphics switch (board 17C): saves everything
/// on exit, quits and opens the app again.
#[tauri::command]
#[specta::specta]
pub async fn app_restart(app: tauri::AppHandle) -> AppResult<()> {
    app.request_restart();
    Ok(())
}

/// Called once the shell is interactive (bootstrap + project list loaded): the
/// end of the startup trace, next to `first paint`.
#[tauri::command]
#[specta::specta]
pub async fn app_interactive(state: State<'_, AppState>, ui: Option<String>) -> AppResult<u32> {
    let ms = state.started.elapsed().as_millis() as u32;
    tracing::info!(interactive_ms = ms, ui = ?ui, "interactive");
    Ok(ms)
}

/// The UI calls this when the current screen is fully rendered (data loaded,
/// fonts ready, entrance animations settled). In `--snapshot` mode this triggers
/// the PNG capture and quits; otherwise it is a no-op.
#[tauri::command]
#[specta::specta]
pub async fn dev_screen_ready(app: tauri::AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    tracing::info!(snapshot = ?state.cli.snapshot, "dev_screen_ready");
    if let Some(out) = state.cli.snapshot.clone() {
        crate::snapshot::capture_and_exit(&app, out);
    }
    Ok(())
}

/// End-to-end tests (`--screen 02A-e2e`): a native mouse drag through `points`
/// (CSS px of the main webview's viewport), ⌥ held when `alt`. See `devinput.rs`.
#[tauri::command]
#[specta::specta]
pub async fn dev_native_drag(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    points: Vec<[f64; 2]>,
    alt: bool,
) -> AppResult<()> {
    if state.cli.screen.is_none() {
        return Err(tw_core::AppError::invalid("native input is only available in --screen mode"));
    }
    tauri::async_runtime::spawn_blocking(move || crate::devinput::drag(&app, points, alt))
        .await
        .map_err(|e| tw_core::AppError::invalid(e.to_string()))?
        .map_err(tw_core::AppError::invalid)
}

/// End-to-end tests: print `e2e: PASS|FAIL <report>` and quit with exit code 0 / 1.
#[tauri::command]
#[specta::specta]
pub async fn dev_e2e_result(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    ok: bool,
    report: String,
) -> AppResult<()> {
    if state.cli.screen.is_none() {
        return Ok(());
    }
    println!("e2e: {} {report}", if ok { "PASS" } else { "FAIL" });
    app.exit(if ok { 0 } else { 1 });
    Ok(())
}

/// Typing probe: one real key press (NSEvent) with the given characters.
#[tauri::command]
#[specta::specta]
pub async fn dev_key(app: tauri::AppHandle, state: State<'_, AppState>, text: String) -> AppResult<()> {
    if state.cli.screen.is_none() {
        return Err(tw_core::AppError::invalid("native keys are only available in --screen mode"));
    }
    tauri::async_runtime::spawn_blocking(move || crate::devinput::key(&app, &text))
        .await
        .map_err(|e| tw_core::AppError::invalid(e.to_string()))?
        .map_err(tw_core::AppError::invalid)
}

/// Typing-stall probe (`--screen typing-perf-*`): write the JSON report to
/// `.context/04/<name>.json` and return the path (the run prints it).
#[tauri::command]
#[specta::specta]
pub async fn dev_typing_report(state: State<'_, AppState>, name: String, json: String) -> AppResult<String> {
    if state.cli.screen.is_none() {
        return Err(tw_core::AppError::invalid("typing reports are only written in --screen mode"));
    }
    let safe: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect();
    let dir =
        std::env::current_dir().map(|d| d.join(".context/04")).unwrap_or_else(|_| state.paths.data.join("typing-perf"));
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{safe}.json"));
    std::fs::write(&path, json)?;
    println!("typing-perf: {}", path.display());
    Ok(path.display().to_string())
}

/// Backend event counts since start (probe only): JSON object `name → count`.
#[tauri::command]
#[specta::specta]
pub async fn dev_probe_stats(state: State<'_, AppState>) -> AppResult<String> {
    if state.cli.screen.is_none() {
        return Ok("{}".into());
    }
    Ok(crate::probe::events_json())
}

/// Force the autosave path (flush + commit every pending area) in the middle of
/// a probe run, the way the 10 s idle timer would.
#[tauri::command]
#[specta::specta]
pub async fn dev_probe_autosave(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<String> {
    if state.cli.screen.is_none() {
        return Err(tw_core::AppError::invalid("autosave forcing is only available in --screen mode"));
    }
    Ok(crate::services::vcs::autosave_now(&state, project_id).await?.unwrap_or_default())
}

/// Dev aid: the UI forwards `console.warn/error`, uncaught errors and unhandled
/// rejections here (debug builds only), so they show up in the Rust log next to
/// backend output — agents can't open the WebKit inspector.
#[tauri::command]
#[specta::specta]
pub async fn dev_log(level: String, message: String) -> AppResult<()> {
    match level.as_str() {
        "error" => tracing::error!(target: "ui", "{message}"),
        "warn" => tracing::warn!(target: "ui", "{message}"),
        _ => tracing::info!(target: "ui", "{message}"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> BootstrapCache {
        BootstrapCache {
            version: CACHE_VERSION,
            home: None,
            nav: Some(CachedNav {
                project_id: "01JC8ZK6Q3MZ2T5YH0A1B2C3D4".parse().unwrap(),
                counts: CachedCounts { library: 128, reading: 3 },
                collections: vec![library::view::CollectionDto {
                    id: "retrieval".into(),
                    name: "Retrieval".into(),
                    color: Some("#0A84FF".into()),
                    queue: false,
                    count: 34,
                }],
                chapters: vec![CachedChapter {
                    number: 1,
                    title: "Introduction".into(),
                    done: true,
                    sections: vec!["1.1 Motivation".into()],
                }],
                parts_before: vec![CachedPart { key: "abstract".into(), title: "Abstract".into() }],
                parts_after: vec![],
            }),
        }
    }

    #[test]
    fn cache_round_trips_through_the_data_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CACHE_FILE);
        assert_eq!(read_cache(&path), None, "first launch: no cache");
        write_cache(&path, &sample()).unwrap();
        assert_eq!(read_cache(&path), Some(sample()));
    }

    #[test]
    fn other_cache_versions_and_corrupt_files_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CACHE_FILE);
        let mut old = sample();
        old.version = CACHE_VERSION + 1;
        write_cache(&path, &old).unwrap();
        assert_eq!(read_cache(&path), None, "version mismatch");
        std::fs::write(&path, b"{not json").unwrap();
        assert_eq!(read_cache(&path), None, "corrupt cache never breaks startup");
    }
}
