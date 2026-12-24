use github::{DeviceCode, DeviceFlowEvent, GithubAccount, NameCheck, RepoAccessEvent, RepoInfo, RepoList, RepoSetup};
use tauri::{State, ipc::Channel};
use tw_core::{AppError, AppResult};

use crate::state::AppState;

/// Current signed-in account (remembered locally; token in Keychain), if any.
#[tauri::command]
#[specta::specta]
pub async fn github_account(state: State<'_, AppState>) -> AppResult<Option<GithubAccount>> {
    Ok(state.github.account())
}

/// Start the device flow: requests a code, copies it, opens the browser, then
/// polls until success/expiry/denial/cancel. Every state change is sent on `on_event`.
#[tauri::command]
#[specta::specta]
pub async fn github_sign_in(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    on_event: Channel<DeviceFlowEvent>,
) -> AppResult<GithubAccount> {
    let account = state
        .github
        .sign_in(
            move |code| open_and_copy(&app, code),
            move |ev| {
                let _ = on_event.send(ev);
            },
        )
        .await?;
    // The backup scheduler waits for a sign-in when the remote needs the token.
    state.sync.wake();
    Ok(account)
}

/// Copy the user code (plain ASCII) to the clipboard and open github.com/login/device.
fn open_and_copy(app: &tauri::AppHandle, code: &DeviceCode) -> bool {
    if let Err(e) = tauri_plugin_opener::open_url(&code.verification_uri, None::<&str>) {
        tracing::warn!("could not open the browser: {e}");
    }
    copy_to_clipboard(app, &code.user_code)
}

fn copy_to_clipboard(app: &tauri::AppHandle, text: &str) -> bool {
    #[cfg(target_os = "linux")]
    {
        use tauri_plugin_clipboard_manager::ClipboardExt;
        match app.clipboard().write_text(text) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!("could not copy to the clipboard: {e}");
                false
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = app;
        use std::io::Write;
        use std::process::{Command, Stdio};
        let program = if cfg!(target_os = "macos") {
            std::path::PathBuf::from("/usr/bin/pbcopy")
        } else {
            let Some(system) = std::env::var_os("SystemRoot") else { return false };
            std::path::PathBuf::from(system).join("System32").join("clip.exe")
        };
        let mut cmd = Command::new(program);
        tw_core::process::isolate(&mut cmd);
        let Ok(mut child) = cmd.stdin(Stdio::piped()).spawn() else { return false };
        let ok = child.stdin.take().is_some_and(|mut s| s.write_all(text.as_bytes()).is_ok());
        ok && child.wait().is_ok_and(|s| s.success())
    }
}

#[tauri::command]
#[specta::specta]
pub async fn github_cancel_sign_in(state: State<'_, AppState>) -> AppResult<()> {
    state.github.cancel_sign_in();
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn github_sign_out(state: State<'_, AppState>) -> AppResult<()> {
    state.github.sign_out()?;
    state.sync.wake();
    Ok(())
}

/// The user continued past the Keychain note (Settings › Account "Allow access…" or
/// the sheet after an update): read the sign-in, which shows the macOS prompt once.
#[tauri::command]
#[specta::specta]
pub async fn github_allow_keychain(state: State<'_, AppState>) -> AppResult<Option<GithubAccount>> {
    let github = state.github.clone();
    let account = crate::services::blocking(move || github.allow_keychain()).await?;
    state.sync.wake();
    Ok(account)
}

/// 11F name field: GitHub naming rules + availability (`GET /repos/{login}/{name}`).
/// A private repository the app can't access also reads as available; creation then
/// reports the conflict.
#[tauri::command]
#[specta::specta]
pub async fn github_check_name(state: State<'_, AppState>, name: String) -> AppResult<NameCheck> {
    state.github.check_name(&name).await
}

/// 11F "Create repository & continue": creates the repo when the GitHub App may, else
/// returns the browser steps (`needs-browser`) for `github_wait_repo_access`.
#[tauri::command]
#[specta::specta]
pub async fn github_create_repo(state: State<'_, AppState>, name: String, is_private: bool) -> AppResult<RepoSetup> {
    state.github.create_repo(&name, is_private).await
}

/// Poll every 3 s (up to 15 min) until Paper Writer can access `<login>/<name>`.
/// Cancel with `github_cancel_wait`.
#[tauri::command]
#[specta::specta]
pub async fn github_wait_repo_access(
    state: State<'_, AppState>,
    name: String,
    on_event: Channel<RepoAccessEvent>,
) -> AppResult<RepoInfo> {
    state
        .github
        .wait_repo_access(&name, move |ev| {
            let _ = on_event.send(ev);
        })
        .await
}

#[tauri::command]
#[specta::specta]
pub async fn github_cancel_wait(state: State<'_, AppState>) -> AppResult<()> {
    state.github.cancel_wait();
    Ok(())
}

/// "Use an existing repository…": repositories the app can access + where to add more.
#[tauri::command]
#[specta::specta]
pub async fn github_list_repos(state: State<'_, AppState>) -> AppResult<RepoList> {
    state.github.list_repos().await
}

/// Settings › Account "Repository access": the GitHub page to choose repositories.
#[tauri::command]
#[specta::specta]
pub async fn github_access_url(state: State<'_, AppState>) -> AppResult<String> {
    state.github.access_url().await
}

/// Open a github.com page (new repository, app installation) in the default browser.
#[tauri::command]
#[specta::specta]
pub async fn github_open_url(url: String) -> AppResult<()> {
    if !is_github_page(&url) {
        return Err(AppError::invalid("Only github.com pages can be opened here"));
    }
    tauri_plugin_opener::open_url(&url, None::<&str>)
        .map_err(|e| AppError::internal("Couldn't open the browser").with_detail(e.to_string()))
}

fn is_github_page(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.host_str() == Some("github.com"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn opens_only_github_pages() {
        assert!(super::is_github_page("https://github.com/new?owner=%40me&name=x"));
        assert!(super::is_github_page("https://github.com/apps/paper-writer/installations/new"));
        assert!(!super::is_github_page("http://github.com/new"));
        assert!(!super::is_github_page("https://github.com.evil.example/"));
        assert!(!super::is_github_page("file:///etc/passwd"));
    }
}
