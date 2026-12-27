//! Issue 14, slice `connect`: build a [`browser::connect::Machine`] from the app's
//! paths, run the connection work, and watch `seen/` for the extension's hello.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use browser::browsers::{self, Layout, LocalSystem, Platform, System};
use browser::connect::{self, BrowserConnection, BrowserConnections, BrowserId, Machine};
use browser::inbox::Inbox;
use tauri::Manager;
use tauri_specta::Event;
use tw_core::{AppError, AppResult};

use crate::commands::browser::BrowserChanged;
use crate::state::AppState;

/// Holds the `seen/` watcher so it lives as long as the app.
#[derive(Default)]
pub struct BrowserService {
    watcher: Mutex<Option<store::ProjectWatcher>>,
}

/// Where browsers live on this run: the real home, or the demo world's own root so a
/// demo never writes into the user's real browser folders.
pub fn layout(state: &AppState) -> Layout {
    let platform = Platform::current();
    let home = if state.cli.demo {
        state.paths.data.parent().map(Path::to_path_buf).unwrap_or_else(|| state.paths.data.clone())
    } else {
        dirs::home_dir().unwrap_or_default()
    };
    let config_home = if state.cli.demo {
        home.join(".config")
    } else {
        browsers::config_home(platform, &home, std::env::var_os("XDG_CONFIG_HOME").as_deref())
    };
    Layout {
        platform,
        home,
        data: state.paths.data.clone(),
        config_home,
        path_var: std::env::var_os("PATH").unwrap_or_default(),
    }
}

/// Extension folder to copy. Dev: `TW_EXTENSION_DIR`, else `extension/dist` in the repo.
/// Release builds: `extension` in the app's resources.
fn extension_source(app: &tauri::AppHandle) -> PathBuf {
    if cfg!(debug_assertions) {
        if let Some(dir) = std::env::var_os("TW_EXTENSION_DIR").filter(|v| !v.is_empty()) {
            return PathBuf::from(dir);
        }
        return Path::new(env!("CARGO_MANIFEST_DIR")).join("../../extension/dist");
    }
    app.path().resource_dir().map(|dir| dir.join("extension")).unwrap_or_else(|_| PathBuf::from("extension"))
}

fn machine(app: &tauri::AppHandle, state: &AppState) -> Machine {
    Machine {
        layout: layout(state),
        exe: std::env::current_exe().unwrap_or_default(),
        appimage: std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()).map(PathBuf::from),
        source: extension_source(app),
        system: Box::new(LocalSystem),
        now: state.now(),
    }
}

pub fn connections(app: &tauri::AppHandle, state: &AppState) -> BrowserConnections {
    connect::connections(&machine(app, state))
}

pub fn connect(app: &tauri::AppHandle, state: &AppState, browser: BrowserId) -> AppResult<BrowserConnection> {
    connect::connect(&machine(app, state), browser)
}

pub fn disconnect(app: &tauri::AppHandle, state: &AppState, browser: BrowserId) -> AppResult<BrowserConnection> {
    connect::disconnect(&machine(app, state), browser)
}

/// Step 1: the browser's own extensions page address.
pub fn address(browser: BrowserId) -> AppResult<String> {
    browsers::spec(browser)
        .extensions_address
        .map(str::to_string)
        .ok_or_else(|| AppError::invalid(format!("{} has no extensions page address", browsers::spec(browser).name)))
}

/// Step 3: the extension folder to show in the file manager.
pub fn folder(state: &AppState, browser: BrowserId) -> AppResult<PathBuf> {
    let folder = browsers::extension_folder(&layout(state), browser);
    if !folder.is_dir() {
        return Err(AppError::not_found(format!("Connect {} first", browsers::spec(browser).name)));
    }
    Ok(folder)
}

/// "Try it with this paper": open an arXiv page in that browser.
pub fn try_page(state: &AppState, browser: BrowserId) -> AppResult<()> {
    let layout = layout(state);
    if !browsers::supported(layout.platform, browser) {
        return Err(AppError::invalid(format!("{} is not supported on this computer", browsers::spec(browser).name)));
    }
    let system = LocalSystem;
    let installed = system
        .installed(browser, &layout)
        .ok_or_else(|| AppError::not_found(format!("{} is not installed", browsers::spec(browser).name)))?;
    let mut cmd = Command::new(if layout.platform == Platform::Macos {
        PathBuf::from("/usr/bin/open")
    } else {
        installed.clone()
    });
    if layout.platform == Platform::Macos {
        cmd.arg("-a").arg(&installed);
    }
    cmd.arg(connect::TRY_URL);
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    tw_core::process::clean_env(&mut cmd, &["PATH"]);
    tw_core::process::launch_detached(&mut cmd).map_err(|e| {
        AppError::internal(format!("Could not open {}", browsers::spec(browser).name)).with_detail(e.to_string())
    })
}

/// After the first paint: refresh connected browsers and start watching `seen/`.
pub fn startup(app: &tauri::AppHandle, state: &AppState) {
    let machine = machine(app, state);
    if let Err(e) = connect::refresh(&machine) {
        tracing::warn!(error = %e, "browser connections were not refreshed");
    }
    start_watcher(app, state);
}

fn start_watcher(app: &tauri::AppHandle, state: &AppState) {
    let mut guard = match state.browser.watcher.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    if guard.is_some() {
        return;
    }
    let seen = Inbox::new(&state.paths.data).seen_folder();
    if let Err(e) = std::fs::create_dir_all(&seen) {
        tracing::warn!(error = %e, "could not create the browser seen folder");
        return;
    }
    let app_for_watch = app.clone();
    match store::ProjectWatcher::start(&seen, move |_paths| {
        let state = app_for_watch.state::<AppState>();
        let list = connections(&app_for_watch, &state);
        crate::probe::event("browser://changed");
        if let Err(e) = BrowserChanged(list).emit(&app_for_watch) {
            tracing::warn!("emit browser://changed failed: {e}");
        }
    }) {
        Ok(watcher) => *guard = Some(watcher),
        Err(e) => tracing::warn!(error = %e, "could not watch the browser seen folder"),
    }
}
