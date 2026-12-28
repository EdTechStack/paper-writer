//! Issue 14 IPC: connect a browser so that papers can be saved from it. Owner: slice `connect`.

use browser::connect::{BrowserConnection, BrowserConnections, BrowserId};
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};
use tauri_specta::Event;
use tw_core::{AppError, AppResult};

use crate::services::browser_connect as svc;
use crate::state::AppState;

/// A browser was connected, removed, or its extension said hello.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "browser://changed")]
pub struct BrowserChanged(pub BrowserConnections);

/// "Show in Paper Writer" in the browser's panel: open this paper in the Library.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "browser://show-paper")]
pub struct BrowserShowPaper {
    pub project_id: String,
    /// `None`: only bring the project's Library to the front.
    pub citekey: Option<String>,
}

fn changed(app: &tauri::AppHandle, list: BrowserConnections) {
    crate::probe::event("browser://changed");
    if let Err(e) = BrowserChanged(list).emit(app) {
        tracing::warn!("emit browser://changed failed: {e}");
    }
}

/// File work for browser commands runs on the blocking pool, never on an async worker.
async fn off_async<T: Send + 'static>(f: impl FnOnce() -> AppResult<T> + Send + 'static) -> AppResult<T> {
    crate::services::blocking(f).await
}

/// Installed browsers and whether they are connected.
#[tauri::command]
#[specta::specta]
pub async fn browser_connections(app: tauri::AppHandle, _state: State<'_, AppState>) -> AppResult<BrowserConnections> {
    let app_for_work = app.clone();
    off_async(move || {
        let state = app_for_work.state::<AppState>();
        Ok(svc::connections(&app_for_work, &state))
    })
    .await
}

/// Write the browser's registration and the extension folder (nothing is written before this).
#[tauri::command]
#[specta::specta]
pub async fn browser_connect(
    app: tauri::AppHandle,
    _state: State<'_, AppState>,
    browser: BrowserId,
) -> AppResult<BrowserConnection> {
    let app_for_work = app.clone();
    let (connection, list) = off_async(move || {
        let state = app_for_work.state::<AppState>();
        let connection = svc::connect(&app_for_work, &state, browser)?;
        let list = svc::connections(&app_for_work, &state);
        Ok((connection, list))
    })
    .await?;
    changed(&app, list);
    Ok(connection)
}

#[tauri::command]
#[specta::specta]
pub async fn browser_disconnect(
    app: tauri::AppHandle,
    _state: State<'_, AppState>,
    browser: BrowserId,
) -> AppResult<BrowserConnection> {
    let app_for_work = app.clone();
    let (connection, list) = off_async(move || {
        let state = app_for_work.state::<AppState>();
        let connection = svc::disconnect(&app_for_work, &state, browser)?;
        let list = svc::connections(&app_for_work, &state);
        Ok((connection, list))
    })
    .await?;
    changed(&app, list);
    Ok(connection)
}

/// Step 1: copy the address of the extensions page (browsers don't let other apps open it).
#[tauri::command]
#[specta::specta]
pub async fn browser_copy_address(
    app: tauri::AppHandle,
    _state: State<'_, AppState>,
    browser: BrowserId,
) -> AppResult<()> {
    let address = svc::address(browser)?;
    copy_to_clipboard(&app, &address)
}

/// Same clipboard path as the GitHub device-code copy (`commands/github.rs`).
fn copy_to_clipboard(app: &tauri::AppHandle, text: &str) -> AppResult<()> {
    #[cfg(target_os = "linux")]
    {
        use tauri_plugin_clipboard_manager::ClipboardExt;
        app.clipboard()
            .write_text(text)
            .map_err(|e| AppError::internal("Couldn’t copy to the clipboard").with_detail(e.to_string()))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = app;
        use std::io::Write;
        use std::process::{Command, Stdio};
        let fail = || AppError::internal("Couldn’t copy to the clipboard");
        let program = if cfg!(target_os = "macos") {
            std::path::PathBuf::from("/usr/bin/pbcopy")
        } else {
            let system = std::env::var_os("SystemRoot").ok_or_else(|| fail().with_detail("SystemRoot is not set"))?;
            std::path::PathBuf::from(system).join("System32").join("clip.exe")
        };
        let mut cmd = Command::new(program);
        tw_core::process::isolate(&mut cmd);
        let mut child = cmd.stdin(Stdio::piped()).spawn().map_err(|e| fail().with_detail(e.to_string()))?;
        let wrote = child.stdin.take().is_some_and(|mut stdin| stdin.write_all(text.as_bytes()).is_ok());
        let status = child.wait().map_err(|e| fail().with_detail(e.to_string()))?;
        if wrote && status.success() { Ok(()) } else { Err(fail()) }
    }
}

/// Step 3: show the extension folder, selected, in the file manager.
#[tauri::command]
#[specta::specta]
pub async fn browser_show_folder(state: State<'_, AppState>, browser: BrowserId) -> AppResult<()> {
    let folder = svc::folder(&state, browser)?;
    crate::services::files::reveal_item(&folder)
}

/// "Try it with this paper": open an arXiv page in that browser.
#[tauri::command]
#[specta::specta]
pub async fn browser_try(state: State<'_, AppState>, browser: BrowserId) -> AppResult<()> {
    svc::try_page(&state, browser)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn browser_file_work_runs_on_the_blocking_pool() {
        let caller = std::thread::current().id();
        let worker = off_async(|| Ok(std::thread::current().id())).await.unwrap();
        assert_ne!(worker, caller, "file work must not run on the async worker");
    }
}
