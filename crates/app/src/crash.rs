//! Crash reports: Rust panics and uncaught UI errors land in
//! `~/Library/Logs/Paper Writer/crash/`; the next launch shows a dismissible
//! banner ("Paper Writer quit unexpectedly · Show log"). A `session` marker is
//! written at startup and removed on a clean quit, so a `kill -9` also leaves a
//! report without a panic.
//!
//! Reports are plain JSON files (one per crash). Dismissing moves the file to
//! `crash/seen/`, so the banner shows once per crash.
//! Demo runs (`--demo`) skip the session marker: snapshots must be deterministic.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::{AppResult, Paths, product};

use crate::state::AppState;

const CRASH_DIR: &str = "crash";
const SEEN_DIR: &str = "seen";
const SESSION_FILE: &str = "session.json";
/// A broken RPC loop must not fill the disk with identical reports.
const MAX_REPORTS: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum CrashKind {
    /// Rust panic (panic hook).
    Panic,
    /// Uncaught exception / unhandled rejection in the UI (`window.onerror`).
    Ui,
    /// The previous run ended without its clean-exit marker (`kill -9`, power loss).
    UncleanExit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct CrashReport {
    /// File stem in `crash/` (stable for `crash_dismiss`).
    pub id: String,
    pub kind: CrashKind,
    pub message: String,
    pub at: DateTime<Utc>,
    pub session: String,
    pub version: String,
    pub detail: Option<String>,
    /// The run could not continue: an unclean exit or a panic on the main thread.
    /// UI errors and background-task panics are logged here but never shown in the
    /// banner (owner review 5 #8).
    #[serde(default = "fatal_by_default")]
    pub fatal: bool,
}

fn fatal_by_default() -> bool {
    // Reports written before this field existed were banners.
    true
}

#[derive(Debug, Serialize, Deserialize)]
struct Session {
    id: String,
    started: DateTime<Utc>,
}

fn crash_dir(paths: &Paths) -> PathBuf {
    paths.logs.join(CRASH_DIR)
}

fn report_path(paths: &Paths, id: &str) -> PathBuf {
    crash_dir(paths).join(format!("{id}.json"))
}

fn session_path(paths: &Paths) -> PathBuf {
    crash_dir(paths).join(SESSION_FILE)
}

fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

static INSTALLED: AtomicBool = AtomicBool::new(false);

/// Install the panic hook and start the session marker. Call once at startup.
/// Demo runs skip both: a killed demo process must not change the next snapshot.
pub fn install(paths: &Paths, demo: bool) {
    if demo {
        return;
    }
    let _ = std::fs::create_dir_all(crash_dir(paths));
    begin_session(paths);
    if INSTALLED.swap(true, Ordering::SeqCst) {
        return;
    }
    let logs = paths.logs.clone();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "Panic".into());
        let location = info.location().map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()));
        let backtrace = backtrace();
        // A panic on the main thread ends the run; a task panic does not.
        let fatal = std::thread::current().name() == Some("main");
        match write_report(&logs, CrashKind::Panic, &message, location.as_deref(), Some(&backtrace), fatal) {
            Ok(path) => tracing::error!(report = %path.display(), "panic written to the crash report"),
            Err(e) => tracing::error!(error = %e, "could not write the panic report"),
        }
        previous(info);
    }));
}

/// Clean shutdown: remove the session marker, so the next launch shows no banner.
pub fn mark_clean_exit(paths: &Paths) {
    let _ = std::fs::remove_file(session_path(paths));
}

fn begin_session(paths: &Paths) {
    let _ = std::fs::create_dir_all(crash_dir(paths));
    let previous =
        std::fs::read_to_string(session_path(paths)).ok().and_then(|text| serde_json::from_str::<Session>(&text).ok());
    if let Some(previous) = previous
        && !has_report_for(paths, &previous.id)
    {
        let started = previous.started.to_rfc3339();
        let _ = write_report(
            &paths.logs,
            CrashKind::UncleanExit,
            &format!("{} quit unexpectedly", product::NAME),
            None,
            Some(&format!("The previous run (session {}) ended without a clean exit at {started}.", previous.id)),
            true,
        );
    }
    let session = Session { id: ulid::Ulid::new().to_string(), started: Utc::now() };
    if let Ok(json) = serde_json::to_vec_pretty(&session) {
        let _ = tw_core::fsutil::write_atomic(&session_path(paths), &json);
    }
}

fn has_report_for(paths: &Paths, session: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(crash_dir(paths)) else { return false };
    entries.flatten().any(|e| {
        let path = e.path();
        path.extension().is_some_and(|x| x == "json")
            && path.file_name().and_then(|n| n.to_str()) != Some(SESSION_FILE)
            && std::fs::read_to_string(&path)
                .ok()
                .and_then(|t| serde_json::from_str::<CrashReport>(&t).ok())
                .is_some_and(|r| r.session == session)
    })
}

fn backtrace() -> String {
    std::backtrace::Backtrace::force_capture().to_string()
}

/// Write one report file. Returns the file path.
fn write_report(
    logs: &Path,
    kind: CrashKind,
    message: &str,
    location: Option<&str>,
    detail: Option<&str>,
    fatal: bool,
) -> std::io::Result<PathBuf> {
    let id = ulid::Ulid::new().to_string();
    let session = current_session(logs).unwrap_or_default();
    let mut detail = detail.map(str::to_string);
    if let Some(location) = location {
        let line = format!("at {location}");
        detail = Some(match detail {
            Some(d) => format!("{line}\n{d}"),
            None => line,
        });
    }
    let report = CrashReport {
        id: id.clone(),
        kind,
        message: message.to_string(),
        at: Utc::now(),
        session,
        version: version(),
        detail,
        fatal,
    };
    let dir = logs.join(CRASH_DIR);
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{id}.json"));
    let json = serde_json::to_vec_pretty(&report).map_err(std::io::Error::other)?;
    tw_core::fsutil::write_atomic(&path, &json)?;
    Ok(path)
}

fn current_session(logs: &Path) -> Option<String> {
    let text = std::fs::read_to_string(logs.join(CRASH_DIR).join(SESSION_FILE)).ok()?;
    serde_json::from_str::<Session>(&text).ok().map(|s| s.id)
}

/// Write a panic report (the hook calls this; tests call it directly).
pub fn write_panic_report(paths: &Paths, message: &str, backtrace: &str) -> std::io::Result<PathBuf> {
    write_report(&paths.logs, CrashKind::Panic, message, None, Some(backtrace), true)
}

/// A panic on a background task: logged, no banner.
#[cfg(test)]
fn write_task_panic_report(paths: &Paths, message: &str) -> std::io::Result<PathBuf> {
    write_report(&paths.logs, CrashKind::Panic, message, None, Some("worker"), false)
}

/// Uncaught UI error (`window.onerror`, `unhandledrejection`): logged only, never a
/// banner. The benign ResizeObserver loop warning is not a crash at all.
pub fn write_ui_error(paths: &Paths, message: &str, stack: Option<&str>) -> AppResult<Option<CrashReport>> {
    if message.trim().is_empty() || message.contains("ResizeObserver loop") {
        return Ok(None);
    }
    if !claim_ui_slot(message) {
        return Ok(None);
    }
    let path = write_report(&paths.logs, CrashKind::Ui, message, None, stack, false)?;
    let text = std::fs::read_to_string(&path)?;
    Ok(serde_json::from_str(&text).ok())
}

/// Reports that still need a banner (dismissed ones live in `crash/seen/`).
pub fn pending(paths: &Paths) -> Vec<CrashReport> {
    let Ok(entries) = std::fs::read_dir(crash_dir(paths)) else { return Vec::new() };
    let mut reports: Vec<CrashReport> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter(|e| e.file_name().to_str() != Some(SESSION_FILE))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|text| serde_json::from_str(&text).ok())
        .collect();
    reports.sort_by_key(|r| std::cmp::Reverse(r.at));
    reports
}

/// Banner dismissed: keep the report for "Show log", stop listing it.
pub fn dismiss(paths: &Paths, id: &str) -> AppResult<bool> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(tw_core::AppError::invalid("Unknown crash report"));
    }
    let from = report_path(paths, id);
    if !from.is_file() {
        return Ok(false);
    }
    let to = crash_dir(paths).join(SEEN_DIR).join(format!("{id}.json"));
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir)?;
    }
    tw_core::fsutil::rename(&from, &to)?;
    Ok(true)
}

// ── UI error rate limit (in-process) ───────────────────────────────────────

static UI_REPORTS: AtomicU32 = AtomicU32::new(0);
static UI_SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn claim_ui_slot(message: &str) -> bool {
    let mut seen = UI_SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.iter().any(|m| m == message) {
        return false;
    }
    if UI_REPORTS.load(Ordering::SeqCst) >= MAX_REPORTS {
        return false;
    }
    UI_REPORTS.fetch_add(1, Ordering::SeqCst);
    seen.push(message.to_string());
    true
}

/// "Show log": reveal the crash report file (or the newest report / the logs
/// folder when there is none) in Finder.
pub fn log_target(paths: &Paths, id: Option<&str>) -> PathBuf {
    if let Some(id) = id
        && id.chars().all(|c| c.is_ascii_alphanumeric())
    {
        let report = report_path(paths, id);
        if report.is_file() {
            return report;
        }
        let seen = crash_dir(paths).join(SEEN_DIR).join(format!("{id}.json"));
        if seen.is_file() {
            return seen;
        }
    }
    if let Some(newest) = pending(paths).into_iter().next() {
        return report_path(paths, &newest.id);
    }
    let Ok(entries) = std::fs::read_dir(&paths.logs) else { return paths.logs.clone() };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "log"))
        .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
        .unwrap_or_else(|| paths.logs.clone())
}

#[cfg(test)]
fn reset_ui_limit() {
    UI_REPORTS.store(0, Ordering::SeqCst);
    UI_SEEN.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// The UI error limit is process-global: the tests that reset it take turns.
#[cfg(test)]
static UI_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

// ── Commands ────────────────────────────────────────────────────────────────

/// Reports waiting for their banner, newest first.
#[tauri::command]
#[specta::specta]
pub async fn crash_pending(state: State<'_, AppState>) -> AppResult<Vec<CrashReport>> {
    Ok(banners(&state.paths))
}

/// The reports that deserve the 00L banner (an unclean exit or a fatal main-thread
/// panic). UI errors and task panics stay in the log only.
pub fn banners(paths: &Paths) -> Vec<CrashReport> {
    pending(paths).into_iter().filter(|r| r.fatal).collect()
}

/// Dismiss a banner (the report stays on disk under `crash/seen/`).
#[tauri::command]
#[specta::specta]
pub async fn crash_dismiss(state: State<'_, AppState>, id: String) -> AppResult<bool> {
    dismiss(&state.paths, &id)
}

/// Uncaught UI error → crash report. Suppressed duplicates return `None`.
#[tauri::command]
#[specta::specta]
pub async fn crash_report_ui(
    state: State<'_, AppState>,
    message: String,
    stack: Option<String>,
) -> AppResult<Option<CrashReport>> {
    if state.cli.demo {
        // `cargo xtask snap` fails a screen that logs this.
        tracing::error!("uncaught UI error: {message}");
        return Ok(None);
    }
    write_ui_error(&state.paths, &message, stack.as_deref())
}

/// "Show log": reveal the crash log file in Finder.
#[tauri::command]
#[specta::specta]
pub async fn crash_open_logs(state: State<'_, AppState>, id: Option<String>) -> AppResult<()> {
    let target = log_target(&state.paths, id.as_deref());
    std::fs::create_dir_all(&state.paths.logs)?;
    tauri_plugin_opener::reveal_item_in_dir(&target)
        .map_err(|e| tw_core::AppError::internal("Could not open the crash log").with_detail(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(tmp: &tempfile::TempDir) -> Paths {
        Paths::under(tmp.path())
    }

    #[test]
    fn panic_writes_a_report() {
        let tmp = tempfile::tempdir().unwrap();
        let p = paths(&tmp);
        p.ensure().unwrap();
        write_panic_report(&p, "boom", "frame 0\nframe 1").unwrap();
        let reports = pending(&p);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].kind, CrashKind::Panic);
        assert_eq!(reports[0].message, "boom");
        assert!(reports[0].detail.as_deref().unwrap_or_default().contains("frame 1"));
    }

    #[test]
    fn unclean_exit_is_reported_once_and_clean_exit_is_not() {
        let tmp = tempfile::tempdir().unwrap();
        let p = paths(&tmp);
        p.ensure().unwrap();
        begin_session(&p);
        begin_session(&p); // previous run never removed its marker
        let reports = pending(&p);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].kind, CrashKind::UncleanExit);
        // A clean quit removes the marker: no new report.
        assert!(dismiss(&p, &reports[0].id).unwrap());
        mark_clean_exit(&p);
        begin_session(&p);
        assert!(pending(&p).is_empty());
    }

    #[test]
    fn banner_shows_once_after_dismiss() {
        let tmp = tempfile::tempdir().unwrap();
        let p = paths(&tmp);
        p.ensure().unwrap();
        write_panic_report(&p, "first", "").unwrap();
        write_panic_report(&p, "second", "").unwrap();
        let reports = pending(&p);
        assert_eq!(reports.len(), 2);
        assert!(dismiss(&p, &reports[0].id).unwrap());
        assert_eq!(pending(&p).len(), 1);
        assert!(!dismiss(&p, &reports[0].id).unwrap(), "already seen");
        begin_session(&p);
        mark_clean_exit(&p);
        begin_session(&p);
        assert_eq!(pending(&p).len(), 1, "dismissed stays dismissed");
        assert!(dismiss(&p, "../nope").is_err());
    }

    #[test]
    fn only_an_unclean_exit_or_a_main_thread_panic_shows_the_banner() {
        let _turn = UI_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::tempdir().unwrap();
        let p = paths(&tmp);
        p.ensure().unwrap();
        reset_ui_limit();
        // UI errors and task panics are logged, never banners.
        assert!(write_ui_error(&p, "TypeError: x is not a function", Some("at app.js:1")).unwrap().is_some());
        write_task_panic_report(&p, "worker task panicked").unwrap();
        assert_eq!(pending(&p).len(), 2, "both are kept in the log");
        assert!(banners(&p).is_empty(), "no banner for a UI error or a task panic");
        // A main-thread panic (the run died) and an unclean exit are banners.
        write_panic_report(&p, "main boom", "").unwrap();
        assert_eq!(banners(&p).len(), 1);
        begin_session(&p); // start: writes the marker
        begin_session(&p); // next launch: the marker is still there → unclean exit
        assert_eq!(banners(&p).len(), 2, "unclean exit joins the fatal panic");
        reset_ui_limit();
    }

    #[test]
    fn resize_observer_loop_errors_are_ignored() {
        let _turn = UI_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::tempdir().unwrap();
        let p = paths(&tmp);
        p.ensure().unwrap();
        reset_ui_limit();
        assert!(
            write_ui_error(&p, "ResizeObserver loop completed with undelivered notifications.", None)
                .unwrap()
                .is_none()
        );
        assert!(pending(&p).is_empty(), "the benign loop warning writes no report");
        reset_ui_limit();
    }

    #[test]
    fn ui_errors_are_capped_and_deduplicated() {
        let _turn = UI_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::tempdir().unwrap();
        let p = paths(&tmp);
        p.ensure().unwrap();
        reset_ui_limit();
        assert!(write_ui_error(&p, "same", Some("at x")).unwrap().is_some());
        assert!(write_ui_error(&p, "same", Some("at x")).unwrap().is_none(), "duplicate suppressed");
        for i in 0..(MAX_REPORTS + 5) {
            let _ = write_ui_error(&p, &format!("distinct {i}"), None).unwrap();
        }
        assert_eq!(pending(&p).len() as u32, MAX_REPORTS);
        reset_ui_limit();
    }

    #[test]
    fn show_log_prefers_the_report_file() {
        let tmp = tempfile::tempdir().unwrap();
        let p = paths(&tmp);
        p.ensure().unwrap();
        let path = write_panic_report(&p, "boom", "").unwrap();
        let report: CrashReport = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(log_target(&p, Some(&report.id)), path);
        assert_eq!(log_target(&p, Some("nope")), path, "falls back to the newest report");
        assert!(dismiss(&p, &report.id).unwrap());
        assert_eq!(log_target(&p, Some(&report.id)), crash_dir(&p).join(SEEN_DIR).join(format!("{}.json", report.id)));
    }

    #[test]
    fn demo_mode_writes_no_session_marker() {
        let tmp = tempfile::tempdir().unwrap();
        let p = paths(&tmp);
        p.ensure().unwrap();
        install(&p, true); // hook install is global; the demo path skips the session file
        assert!(!session_path(&p).exists());
    }
}
