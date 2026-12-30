//! Issue 14, slice `connect`: build a [`browser::connect::Machine`] from the app's
//! paths, run the connection work, and watch `seen/` for the extension's hello.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use browser::browsers::{self, DemoSystem, Layout, LocalSystem, Platform, System};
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

fn system(state: &AppState) -> Box<dyn System> {
    if state.cli.demo { Box::new(DemoSystem::new(&state.paths.data)) } else { Box::new(LocalSystem) }
}

fn machine(app: &tauri::AppHandle, state: &AppState) -> Machine {
    let mut exe = std::env::current_exe().unwrap_or_default();
    let mut read_only_volume = connect::volume_is_read_only(&exe);
    if state.cli.demo && browsers::demo_world(&state.paths.data).move_app_first {
        // Demo seam (loud on purpose): the fake system cannot be a disk image, so the
        // board state "app runs from the disk image" points at a translocated app path.
        exe = PathBuf::from("/AppTranslocation/demo/Paper Writer.app/Contents/MacOS/paper-writer");
        read_only_volume = false;
    }
    Machine {
        layout: layout(state),
        read_only_volume,
        exe,
        appimage: std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()).map(PathBuf::from),
        source: extension_source(app),
        system: system(state),
        now: state.now(),
    }
}

pub fn connections(app: &tauri::AppHandle, state: &AppState) -> BrowserConnections {
    let machine = machine(app, state);
    if connect::refresh_allowed(cfg!(debug_assertions), state.cli.demo)
        && let Err(e) = connect::admit(&machine)
    {
        tracing::warn!(error = %e, "browser registrations were not brought up to date");
    }
    connect::connections(&machine)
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

#[derive(Debug, PartialEq, Eq)]
struct LaunchPlan {
    program: PathBuf,
    args: Vec<OsString>,
}

fn try_plan(
    demo: bool,
    platform: Platform,
    browser: BrowserId,
    installed: Option<PathBuf>,
) -> AppResult<Option<LaunchPlan>> {
    if demo {
        return Ok(None);
    }
    if !browsers::supported(platform, browser) {
        return Err(AppError::invalid(format!("{} is not supported on this computer", browsers::spec(browser).name)));
    }
    let installed =
        installed.ok_or_else(|| AppError::not_found(format!("{} is not installed", browsers::spec(browser).name)))?;
    let plan = if platform == Platform::Macos {
        LaunchPlan {
            program: PathBuf::from("/usr/bin/open"),
            args: vec![OsString::from("-a"), installed.into_os_string(), OsString::from(connect::TRY_URL)],
        }
    } else {
        LaunchPlan { program: installed, args: vec![OsString::from(connect::TRY_URL)] }
    };
    Ok(Some(plan))
}

/// "Try it with this paper": open an arXiv page in that browser. Demo runs open nothing.
pub fn try_page(state: &AppState, browser: BrowserId) -> AppResult<()> {
    let layout = layout(state);
    let installed = if state.cli.demo { None } else { system(state).installed(browser, &layout) };
    let Some(plan) = try_plan(state.cli.demo, layout.platform, browser, installed)? else {
        return Ok(());
    };
    let mut cmd = Command::new(plan.program);
    cmd.args(plan.args);
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    tw_core::process::clean_env(&mut cmd, &["PATH"]);
    tw_core::process::launch_detached(&mut cmd).map_err(|e| {
        AppError::internal(format!("Could not open {}", browsers::spec(browser).name)).with_detail(e.to_string())
    })
}

/// After the first paint: refresh connected browsers and start watching `seen/`.
/// A developer build outside a demo does not refresh (it would register `target/debug`).
pub fn startup(app: &tauri::AppHandle, state: &AppState) {
    if connect::refresh_allowed(cfg!(debug_assertions), state.cli.demo) {
        let machine = machine(app, state);
        if let Err(e) = connect::refresh(&machine) {
            tracing::warn!(error = %e, "browser connections were not refreshed");
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_try_opens_nothing_and_real_try_plans_the_browser() {
        let chrome = PathBuf::from("/Applications/Google Chrome.app");
        assert!(try_plan(true, Platform::Macos, BrowserId::Chrome, Some(chrome.clone())).unwrap().is_none());

        let plan = try_plan(false, Platform::Macos, BrowserId::Chrome, Some(chrome.clone())).unwrap().unwrap();
        assert_eq!(plan.program, Path::new("/usr/bin/open"));
        assert_eq!(plan.args, vec![OsString::from("-a"), chrome.into_os_string(), OsString::from(connect::TRY_URL)]);

        let edge = PathBuf::from("/usr/bin/microsoft-edge");
        let plan = try_plan(false, Platform::Linux, BrowserId::Edge, Some(edge.clone())).unwrap().unwrap();
        assert_eq!(plan.program, edge);
        assert_eq!(plan.args, vec![OsString::from(connect::TRY_URL)]);

        let err = try_plan(false, Platform::Linux, BrowserId::Search, Some(PathBuf::from("/x"))).unwrap_err();
        assert_eq!(err.kind, tw_core::ErrorKind::Invalid);
        let err = try_plan(false, Platform::Macos, BrowserId::Chrome, None).unwrap_err();
        assert_eq!(err.kind, tw_core::ErrorKind::NotFound);
    }
}
