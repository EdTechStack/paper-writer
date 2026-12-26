//! Dev-only performance stats (`--perf-script <name>`, Perf HUD ⌃⌥⌘P).
//!
//! The UI measures frames, long tasks, IPC round-trips and compile latency; the
//! backend adds process memory (app, webview helper, engine) from `ps` on macOS
//! and writes the JSON report the scripts produce. Every command refuses to run
//! outside `--screen` mode, so release builds never expose it.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tw_core::{AppError, AppResult};

use crate::state::AppState;

/// `--perf-script <name>` configuration, read by the UI after boot.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct PerfConfig {
    pub script: Option<String>,
    /// CI runs the shortened soak / typing durations.
    pub short: bool,
}

/// Resident memory of the app's process tree, split like the budget table
/// (overview §9: app + webview ≤ 250 MB, engine ≤ 300 MB).
#[derive(Debug, Clone, Default, Serialize, Deserialize, specta::Type)]
pub struct PerfStats {
    /// Main app process (Rust + UI code in the same address space).
    pub app_mb: f64,
    /// WebKit content/GPU/networking helpers spawned for the window.
    pub webview_mb: f64,
    /// `tw-typst-engine` child process (0 when no project is open).
    pub engine_mb: f64,
    pub total_mb: f64,
    pub processes: u32,
    pub engine_running: bool,
}

#[tauri::command]
#[specta::specta]
pub async fn dev_perf_config(state: State<'_, AppState>) -> AppResult<PerfConfig> {
    Ok(PerfConfig { script: state.cli.perf_script.clone(), short: state.cli.perf_short })
}

#[tauri::command]
#[specta::specta]
pub async fn dev_perf_stats(app: AppHandle, state: State<'_, AppState>) -> AppResult<PerfStats> {
    // The HUD is a dev-build tool: memory sampling is always on there, and never
    // exposed by a release build (whose `--screen` mode does not exist).
    if !cfg!(debug_assertions) && state.cli.screen.is_none() {
        return Err(AppError::invalid("performance stats are only available in dev builds"));
    }
    Ok(sample_memory(&app))
}

/// Write the perf script's JSON report to `.context/perf/<name>.json` and quit.
#[tauri::command]
#[specta::specta]
pub async fn dev_perf_report(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    json: String,
) -> AppResult<String> {
    if state.cli.screen.is_none() {
        return Err(AppError::invalid("performance reports are only written in --screen mode"));
    }
    let safe: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect();
    let dir =
        std::env::current_dir().map(|d| d.join(".context/perf")).unwrap_or_else(|_| state.paths.data.join("perf"));
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{safe}.json"));
    std::fs::write(&path, json)?;
    println!("perf: {}", path.display());
    app.exit(0);
    Ok(path.display().to_string())
}

/// Resident set of this process tree: app, WebKit content process, engine.
pub fn sample_memory(app: &AppHandle) -> PerfStats {
    sample_tree(std::process::id(), webview_pid(app))
}

/// WebKit's content process (where the UI's JS heap lives) is an XPC service with
/// `ppid = 1`, so it is not part of the app's `ps` tree. `WKWebView` keeps the pid
/// on a private selector; this is a dev-only probe, so that is acceptable here.
#[cfg(target_os = "macos")]
fn webview_pid(app: &AppHandle) -> Option<u32> {
    use tauri::Manager;

    let (tx, rx) = std::sync::mpsc::sync_channel::<i32>(1);
    let window = app.get_webview_window("main")?;
    let _ = window.with_webview(move |wv| unsafe {
        use objc2::msg_send;
        use objc2_web_kit::WKWebView;
        let wk: &WKWebView = &*(wv.inner() as *const WKWebView);
        let pid: i32 = msg_send![wk, _webProcessIdentifier];
        let _ = tx.send(pid);
    });
    rx.recv_timeout(std::time::Duration::from_millis(800)).ok().filter(|p| *p > 0).map(|p| p as u32)
}

#[cfg(not(target_os = "macos"))]
fn webview_pid(_app: &AppHandle) -> Option<u32> {
    None
}

#[cfg(target_os = "macos")]
fn sample_tree(pid: u32, webview: Option<u32>) -> PerfStats {
    use std::collections::HashMap;

    let Ok(out) = std::process::Command::new("ps").args(["-axo", "pid=,ppid=,rss=,comm="]).output() else {
        return PerfStats::default();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    // pid → (ppid, rss kB, command)
    let mut procs: HashMap<u32, (u32, u64, String)> = HashMap::new();
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let (Some(p), Some(pp), Some(rss)) = (it.next(), it.next(), it.next()) else { continue };
        let (Ok(p), Ok(pp), Ok(rss)) = (p.parse(), pp.parse(), rss.parse::<u64>()) else { continue };
        procs.insert(p, (pp, rss, it.collect::<Vec<_>>().join(" ")));
    }
    let mut stats = PerfStats::default();
    for (&p, (_, rss, comm)) in &procs {
        let mb = *rss as f64 / 1024.0;
        if Some(p) == webview {
            stats.processes += 1;
            stats.webview_mb += mb;
        } else if !descends_from(&procs, p, pid) {
            continue;
        } else if comm.contains("tw-typst-engine") {
            stats.processes += 1;
            stats.engine_mb += mb;
            stats.engine_running = true;
        } else if comm.contains("WebContent") || comm.contains("WebKit") {
            // A WebKit helper that happens to be a child of the app (newer WebKit).
            stats.processes += 1;
            stats.webview_mb += mb;
        } else {
            stats.processes += 1;
            stats.app_mb += mb;
        }
    }
    round(&mut stats);
    stats
}

#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
fn descends_from(procs: &std::collections::HashMap<u32, (u32, u64, String)>, pid: u32, root: u32) -> bool {
    // Bounded walk: a corrupt ppid chain must not loop forever.
    let mut cur = pid;
    for _ in 0..32 {
        if cur == root {
            return true;
        }
        match procs.get(&cur) {
            Some((pp, _, _)) if *pp != 0 && *pp != cur => cur = *pp,
            _ => return false,
        }
    }
    false
}

/// WebView2's processes are children of the app, so the tree is complete without `webview`.
#[cfg(windows)]
fn sample_tree(pid: u32, _webview: Option<u32>) -> PerfStats {
    use std::collections::HashMap;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    let mut procs: HashMap<u32, (u32, u64, String)> = HashMap::new();
    // SAFETY: every struct carries its size, every handle is closed once.
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return PerfStats::default() };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(list, &mut entry).is_ok();
        while more {
            let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
            procs.insert(entry.th32ProcessID, (entry.th32ParentProcessID, 0, name));
            more = Process32NextW(list, &mut entry).is_ok();
        }
        let _ = CloseHandle(list);
    }
    let mut stats = PerfStats::default();
    for (&p, (_, _, name)) in procs.iter().filter(|(p, _)| descends_from(&procs, **p, pid)) {
        let mut memory = PROCESS_MEMORY_COUNTERS::default();
        // SAFETY: as above.
        unsafe {
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, p) else { continue };
            let _ = GetProcessMemoryInfo(process, &mut memory, size_of::<PROCESS_MEMORY_COUNTERS>() as u32);
            let _ = CloseHandle(process);
        }
        let mb = memory.WorkingSetSize as f64 / (1024.0 * 1024.0);
        stats.processes += 1;
        if name.contains("tw-typst-engine") {
            stats.engine_mb += mb;
            stats.engine_running = true;
        } else if name.contains("msedgewebview2") {
            stats.webview_mb += mb;
        } else {
            stats.app_mb += mb;
        }
    }
    round(&mut stats);
    stats
}

/// `/proc` gives the same tree on Linux: main app, WebKitGTK helpers and the
/// `tw-typst-engine` sidecar. RSS is in kB.
#[cfg(target_os = "linux")]
fn sample_tree(pid: u32, _webview: Option<u32>) -> PerfStats {
    use std::collections::HashMap;

    let Ok(rd) = std::fs::read_dir("/proc") else { return PerfStats::default() };
    // pid → (ppid, rss kB, comm)
    let mut procs: HashMap<u32, (u32, u64, String)> = HashMap::new();
    for entry in rd.flatten() {
        let Some(p) = entry.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
        let Ok(status) = std::fs::read_to_string(entry.path().join("status")) else { continue };
        let (mut ppid, mut rss, mut comm) = (0u32, 0u64, String::new());
        for line in status.lines() {
            if let Some(v) = line.strip_prefix("Name:") {
                comm = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("PPid:") {
                ppid = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("VmRSS:") {
                rss = v.split_whitespace().next().and_then(|n| n.parse().ok()).unwrap_or(0);
            }
        }
        procs.insert(p, (ppid, rss, comm));
    }
    let mut stats = PerfStats::default();
    for (&p, (_, rss, comm)) in &procs {
        if p != pid && !descends_from(&procs, p, pid) {
            continue;
        }
        let mb = *rss as f64 / 1024.0;
        stats.processes += 1;
        if comm.contains("tw-typst-engine") {
            stats.engine_mb += mb;
            stats.engine_running = true;
        } else if comm.contains("WebKit") {
            stats.webview_mb += mb;
        } else {
            stats.app_mb += mb;
        }
    }
    round(&mut stats);
    stats
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
fn sample_tree(pid: u32, webview: Option<u32>) -> PerfStats {
    let _ = (pid, webview);
    PerfStats::default()
}

#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
fn round(s: &mut PerfStats) {
    let one = |v: f64| (v * 10.0).round() / 10.0;
    s.app_mb = one(s.app_mb);
    s.webview_mb = one(s.webview_mb);
    s.engine_mb = one(s.engine_mb);
    s.total_mb = one(s.app_mb + s.webview_mb + s.engine_mb);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_has_this_process() {
        let s = sample_tree(std::process::id(), None);
        if cfg!(any(target_os = "macos", windows, target_os = "linux")) {
            assert!(s.app_mb > 0.0, "{s:?}");
            assert!(s.total_mb >= s.app_mb);
        }
    }
}
