//! In-app updates (Issue 7 §2). Owns the state machine, the launch/daily
//! scheduler and the demo states; `commands::updater` stays thin.
//!
//! The network work is `tauri-plugin-updater` (endpoint + pubkey from
//! `tauri.conf.json` `plugins.updater`, `TW_UPDATER_ENDPOINT` overrides it for
//! local tests). Nothing here runs in demo mode: the seeded state is the truth.

#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use chrono::Utc;
use tauri::Manager;
use tauri_plugin_updater::UpdaterExt;
use tauri_specta::Event;
use tw_core::product;

use crate::commands::updater::{UpdateState, UpdateStatus, UpdaterChanged};
use crate::state::AppState;

/// First check: 3 s after launch, once the app is idle for another 3 s.
pub const FIRST_CHECK_DELAY: Duration = Duration::from_secs(3);
/// Quiet period before a background check (no keystroke).
pub const IDLE_DELAY: Duration = Duration::from_secs(3);
/// Background check interval while the app runs.
pub const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// User-facing error copy from the board; the real error goes to the log.
const ERROR_TEXT: &str = "Couldn't check for updates. Try again later.";

/// When the next automatic check is due. Pure so the scheduler is unit-tested.
#[derive(Debug, Clone)]
pub struct CheckClock {
    next: Instant,
    interval: Duration,
}

impl CheckClock {
    pub fn new(now: Instant) -> Self {
        Self { next: now + FIRST_CHECK_DELAY, interval: CHECK_INTERVAL }
    }

    /// Due when the interval elapsed **and** the user has not typed for 3 s.
    pub fn due(&self, now: Instant, last_activity: Instant) -> bool {
        now >= self.next && now.saturating_duration_since(last_activity) >= IDLE_DELAY
    }

    /// A finished check moves the next automatic one a day out.
    pub fn completed(&mut self, now: Instant) {
        self.next = now + self.interval;
    }
}

pub struct UpdaterService {
    demo: bool,
    status: Mutex<UpdateStatus>,
    /// One check at a time (manual + scheduler never overlap).
    checking: AtomicBool,
    clock: Mutex<CheckClock>,
    last_activity: Mutex<Instant>,
    /// Windows: the verified installer, held until "Restart to Update".
    staged: Mutex<Option<StagedUpdate>>,
}

struct StagedUpdate {
    update: tauri_plugin_updater::Update,
    bytes: Vec<u8>,
    /// Linux: which package the bytes are (AppImage replaces itself; deb/rpm
    /// install through `pkexec`). `None` on Windows.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    package: Option<LinuxBundle>,
    /// The user asked for it: run the installer once the app has saved everything.
    wanted: bool,
}

/// Linux package kinds the updater can install in place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
enum LinuxBundle {
    AppImage,
    Deb,
    Rpm,
}

/// In-place update is possible for an AppImage, or for a deb/rpm when `pkexec`
/// is available. Unknown package types and missing `pkexec` fall back to the
/// Download button instead of a failed install.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn linux_installer(bundle: Option<LinuxBundle>, pkexec: bool) -> Option<LinuxBundle> {
    match bundle? {
        LinuxBundle::AppImage => Some(LinuxBundle::AppImage),
        bundle @ (LinuxBundle::Deb | LinuxBundle::Rpm) => pkexec.then_some(bundle),
    }
}

#[cfg(target_os = "linux")]
fn current_linux_bundle() -> Option<LinuxBundle> {
    use tauri::utils::config::BundleType;
    match tauri::utils::platform::bundle_type()? {
        BundleType::AppImage => Some(LinuxBundle::AppImage),
        BundleType::Deb => Some(LinuxBundle::Deb),
        BundleType::Rpm => Some(LinuxBundle::Rpm),
        _ => None,
    }
}

/// `pkexec` on `PATH` (or in the usual system folders, for minimal desktops).
#[cfg(target_os = "linux")]
fn pkexec_path() -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> =
        std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    dirs.extend([PathBuf::from("/usr/bin"), PathBuf::from("/bin")]);
    dirs.into_iter().map(|d| d.join("pkexec")).find(|p| is_executable(p))
}

#[cfg(target_os = "linux")]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

impl UpdaterService {
    pub fn new(demo: bool, screen: Option<&str>, last_checked: Option<String>) -> Self {
        let current = env!("CARGO_PKG_VERSION").to_string();
        let status = if demo {
            demo_status(screen, &current, last_checked)
        } else {
            UpdateStatus { state: UpdateState::UpToDate, current, last_checked }
        };
        let now = Instant::now();
        Self {
            demo,
            status: Mutex::new(status),
            checking: AtomicBool::new(false),
            clock: Mutex::new(CheckClock::new(now)),
            last_activity: Mutex::new(now),
            staged: Mutex::new(None),
        }
    }

    /// "Restart to Update". The Mac bundle is already replaced, so a relaunch is
    /// enough. The Windows installer ends the app the moment it starts, so it
    /// waits for the regular quit, which saves open text first
    /// (see [`Self::install_on_exit`]).
    pub fn restart<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>) {
        if let Some(staged) = self.staged.lock().expect("staged update lock").as_mut() {
            staged.wanted = true;
            app.exit(0);
            return;
        }
        app.restart()
    }

    /// Last step of a quit: run the installer the user asked for. It starts the
    /// new version itself. When it can't run, the current version comes back.
    pub fn install_on_exit<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>) {
        let staged = self.staged.lock().expect("staged update lock").take();
        let Some(staged) = staged.filter(|s| s.wanted) else { return };
        #[cfg(target_os = "linux")]
        {
            let result = match staged.package {
                Some(bundle @ (LinuxBundle::Deb | LinuxBundle::Rpm)) => {
                    install_linux_package(app, bundle, &staged.bytes)
                }
                _ => staged.update.install(&staged.bytes).map_err(|e| InstallEnd::Failed(e.to_string())),
            };
            match result {
                Ok(()) => tracing::info!("updater: update installed; restarting"),
                // Not an error screen: the current version opens again quietly and the next
                // check offers the update again.
                Err(InstallEnd::Cancelled) => tracing::info!("updater: the password prompt was closed"),
                Err(InstallEnd::Failed(e)) => {
                    tracing::warn!(error = %e, "updater: install failed; offering the download");
                    let marker = failed_marker(app);
                    if let Err(e) = tw_core::fsutil::write_atomic(&marker, staged.update.version.as_bytes()) {
                        tracing::warn!(error = %e, "updater: could not remember the failed install");
                    }
                }
            }
            tauri::process::restart(&app.env());
        }
        #[cfg(not(target_os = "linux"))]
        {
            if let Err(e) = staged.update.install(&staged.bytes) {
                tracing::warn!(error = %e, "updater: install failed");
                tauri::process::restart(&app.env());
            }
        }
    }

    /// Typing resets the idle gate.
    pub fn note_activity(&self) {
        *self.last_activity.lock().expect("updater activity lock") = Instant::now();
    }

    /// Current state. A build without a real key reports `not_configured` and
    /// the UI stays quiet; demo keeps whatever the deep link seeded.
    pub fn status<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>) -> UpdateStatus {
        if !self.demo && !configured(app) {
            let mut s = self.status.lock().expect("updater status lock");
            s.state = UpdateState::NotConfigured;
        }
        self.snapshot()
    }

    fn has_update(&self) -> bool {
        matches!(
            self.status.lock().expect("updater status lock").state,
            UpdateState::Ready { .. } | UpdateState::Download { .. }
        )
    }

    fn snapshot(&self) -> UpdateStatus {
        self.status.lock().expect("updater status lock").clone()
    }

    fn set<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>, state: UpdateState) {
        let status = {
            let mut s = self.status.lock().expect("updater status lock");
            s.state = state;
            s.clone()
        };
        let _ = UpdaterChanged(status).emit(app);
    }

    /// Manual check ("Check Now", app menu). Returns once the check started.
    pub fn check_now<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>) -> UpdateStatus {
        self.note_activity();
        if self.demo {
            return self.status(app);
        }
        if !configured(app) {
            self.set(app, UpdateState::NotConfigured);
            return self.status(app);
        }
        // A downloaded update waits for "Restart to Update"; a new check would
        // hide that row and download the same version again.
        if self.has_update() || self.checking.swap(true, Ordering::SeqCst) {
            return self.status(app);
        }
        self.set(app, UpdateState::Checking);
        let handle = app.clone();
        let service = app.state::<AppState>().updater.clone();
        tauri::async_runtime::spawn(async move {
            service.run(&handle, true).await;
            service.finish(&handle);
        });
        self.status(app)
    }

    /// Scheduler: one background check when due and the app is idle.
    pub fn tick<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>) {
        if self.demo || !app.state::<AppState>().settings().general.check_updates_automatically {
            return;
        }
        let now = Instant::now();
        let due = {
            let clock = self.clock.lock().expect("updater clock lock");
            let last = *self.last_activity.lock().expect("updater activity lock");
            clock.due(now, last)
        };
        if !due || self.has_update() {
            return;
        }
        if !configured(app) {
            // Quiet: no errors, no row noise before the owner's key exists.
            let mut clock = self.clock.lock().expect("updater clock lock");
            clock.completed(now);
            return;
        }
        // Claim the single check slot atomically (a manual check may race us).
        if self.checking.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return;
        }
        self.set(app, UpdateState::Checking);
        let app = app.clone();
        let service = app.state::<AppState>().updater.clone();
        tauri::async_runtime::spawn(async move {
            service.run(&app, true).await;
            service.finish(&app);
        });
    }

    /// Start the 1 s scheduler loop (called once from `setup`).
    pub fn spawn_scheduler<R: tauri::Runtime>(self: &std::sync::Arc<Self>, app: tauri::AppHandle<R>) {
        let service = self.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                service.tick(&app);
                tokio::time::sleep(Duration::from_millis(1000)).await;
            }
        });
    }

    /// Check, download and (in a real app) install. `Ready` means "Restart to
    /// Update" has everything it needs: the Mac bundle is replaced, the Windows
    /// installer is downloaded and verified.
    async fn run<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>, install: bool) {
        match build_updater(app) {
            Some(updater) => self.run_updater(app, updater, install).await,
            None => self.set(app, UpdateState::Error { message: ERROR_TEXT.into() }),
        }
    }

    /// One check with a built updater; any failure ends in the board's error row.
    async fn run_updater<R: tauri::Runtime>(
        &self,
        app: &tauri::AppHandle<R>,
        updater: tauri_plugin_updater::Updater,
        install: bool,
    ) {
        if self.attempt(app, updater, install).await.is_err() {
            self.set(app, UpdateState::Error { message: ERROR_TEXT.into() });
        }
    }

    async fn attempt<R: tauri::Runtime>(
        &self,
        app: &tauri::AppHandle<R>,
        updater: tauri_plugin_updater::Updater,
        install: bool,
    ) -> Result<(), ()> {
        let update = match updater.check().await {
            Ok(Some(update)) => update,
            Ok(None) => {
                self.set(app, UpdateState::UpToDate);
                return Ok(());
            }
            Err(e) => {
                tracing::warn!(error = %e, "updater: check failed");
                return Err(());
            }
        };
        let version = update.version.clone();
        // Linux: an unknown package type, missing pkexec or an install of this version that
        // failed before shows Download instead of bytes that could not be installed.
        #[cfg(target_os = "linux")]
        let package = linux_installer(current_linux_bundle(), pkexec_path().is_some())
            .filter(|_| !std::fs::read_to_string(failed_marker(app)).is_ok_and(|v| v == version));
        #[cfg(target_os = "linux")]
        if install && package.is_none() {
            tracing::info!(%version, "updater: showing Download instead of an in-place install");
            self.set(app, UpdateState::Download { version: version.clone(), notes_url: Some(release_url(&version)) });
            return Ok(());
        }
        #[cfg(not(target_os = "linux"))]
        let package: Option<LinuxBundle> = None;
        self.set(
            app,
            UpdateState::Downloading { version: version.clone(), progress: None, downloaded: None, total: None },
        );
        let mut downloaded = 0u64;
        let mut total_seen: Option<u64> = None;
        let mut last_pct = 255u8;
        let bytes = update
            .download(
                |chunk, total| {
                    downloaded += chunk as u64;
                    total_seen = total.or(total_seen);
                    let progress = total_seen.map(|t| (downloaded as f32 / t.max(1) as f32).clamp(0.0, 1.0));
                    let pct = progress.map(|p| (p * 100.0) as u8).unwrap_or(255);
                    if pct != last_pct {
                        last_pct = pct;
                        self.set(
                            app,
                            UpdateState::Downloading {
                                version: version.clone(),
                                progress,
                                downloaded: Some(downloaded),
                                total: total_seen,
                            },
                        );
                    }
                },
                || {},
            )
            .await;
        let bytes = match bytes {
            Ok(bytes) => bytes,
            Err(e) => {
                tracing::warn!(error = %e, "updater: download failed");
                return Err(());
            }
        };
        if install && (cfg!(windows) || cfg!(target_os = "linux")) {
            *self.staged.lock().expect("staged update lock") =
                Some(StagedUpdate { update, bytes, package, wanted: false });
        } else if install && let Err(e) = update.install(&bytes) {
            tracing::warn!(error = %e, "updater: install failed");
            return Err(());
        }
        self.set(app, UpdateState::Ready { version: version.clone(), notes_url: Some(release_url(&version)) });
        #[cfg(target_os = "linux")]
        if install {
            self.auto_install_once(app);
        }
        Ok(())
    }

    /// Throwaway local update tests drive "Restart to Update" without a
    /// pointer. `TW_UPDATER_AUTO_INSTALL=1` only acts together with the local
    /// endpoint override (`TW_UPDATER_ENDPOINT`), and only once per data folder:
    /// after the app restarts (the new version, or the old one when the password
    /// prompt was cancelled) it stays open. A normal release ignores the flag,
    /// and the downloaded bytes still need a valid signature.
    #[cfg(target_os = "linux")]
    fn auto_install_once<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>) {
        let flag = std::env::var("TW_UPDATER_AUTO_INSTALL").ok();
        let endpoint = std::env::var_os("TW_UPDATER_ENDPOINT").is_some();
        if !auto_install_armed(flag.as_deref(), endpoint) {
            return;
        }
        let data = &app.state::<AppState>().paths.data;
        let marker = data.join("updater-auto-install-used");
        if std::fs::create_dir_all(data).is_err() || marker.exists() {
            return;
        }
        if let Err(e) = std::fs::write(&marker, b"1") {
            tracing::warn!(error = %e, "updater: could not write the auto-install marker");
            return;
        }
        tracing::info!("updater: auto-install (local test hook)");
        self.restart(app);
    }

    /// Shared tail after a check: clear the guard, stamp the time, reschedule.
    fn finish<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>) {
        self.checking.store(false, Ordering::SeqCst);
        let now = Instant::now();
        self.clock.lock().expect("updater clock lock").completed(now);
        let at = Utc::now();
        {
            let mut s = self.status.lock().expect("updater status lock");
            s.last_checked = Some(at.to_rfc3339());
        }
        app.state::<AppState>().record_update_check(at);
        let status = self.status.lock().expect("updater status lock").clone();
        let _ = UpdaterChanged(status).emit(app);
    }
}

/// Why a Linux package was not installed.
#[cfg(target_os = "linux")]
#[derive(Debug, PartialEq, Eq)]
enum InstallEnd {
    /// The user closed the password prompt.
    Cancelled,
    /// No password prompt on this desktop, the package manager is busy, …
    Failed(String),
}

/// Holds the version whose install failed (`<data>/update-failed`).
#[cfg(target_os = "linux")]
fn failed_marker<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> PathBuf {
    app.state::<AppState>().paths.data.join("update-failed")
}

/// `pkexec` ends with 126 when the prompt was closed, 127 when it could not ask, else with
/// the package manager's own code.
#[cfg(target_os = "linux")]
fn install_end(code: Option<i32>, program: &str) -> Result<(), InstallEnd> {
    match code {
        Some(0) => Ok(()),
        Some(126) => Err(InstallEnd::Cancelled),
        code => Err(InstallEnd::Failed(format!("{program} ended with {code:?}"))),
    }
}

/// Program and arguments that install a verified update package. RPM packages
/// are not GPG-signed here (the updater checks the minisign signature of the
/// bytes first); Fedora's `rpm` otherwise refuses them ("no signature").
#[cfg(any(target_os = "linux", test))]
fn package_installer(bundle: LinuxBundle) -> Option<(&'static str, &'static [&'static str], &'static str)> {
    match bundle {
        LinuxBundle::Deb => Some(("dpkg", &["-i"], ".deb")),
        LinuxBundle::Rpm => Some(("rpm", &["-U", "--nosignature", "--nodigest"], ".rpm")),
        LinuxBundle::AppImage => None,
    }
}

/// Linux deb/rpm in-place install: write the verified package and run the
/// system installer through `pkexec` (the desktop password prompt).
#[cfg(target_os = "linux")]
fn install_linux_package<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    bundle: LinuxBundle,
    bytes: &[u8],
) -> Result<(), InstallEnd> {
    use std::io::Write as _;
    let Some((program, args, suffix)) = package_installer(bundle) else {
        return Err(InstallEnd::Failed("AppImage is not a package".into()));
    };
    let failed = |what: &str, e: std::io::Error| InstallEnd::Failed(format!("{what}: {e}"));
    let cache = app.state::<AppState>().paths.cache.clone();
    let dir = cache.join("updates");
    std::fs::create_dir_all(&dir).map_err(|e| failed("create the updates folder", e))?;
    let mut file = tempfile::Builder::new()
        .prefix("paper-writer-")
        .suffix(suffix)
        .tempfile_in(&dir)
        .map_err(|e| failed("create the update file", e))?;
    file.write_all(bytes).and_then(|()| file.flush()).map_err(|e| failed("write the update file", e))?;
    let path = file.path();
    let pkexec = pkexec_path().ok_or_else(|| InstallEnd::Failed("pkexec is missing".into()))?;
    let status = std::process::Command::new(pkexec)
        .arg(program)
        .args(args)
        .arg(path)
        .status()
        .map_err(|e| failed("run pkexec", e))?;
    install_end(status.code(), program)
}

/// "What's new" target: the release page of the announced version.
pub fn release_url(version: &str) -> String {
    format!("{}/releases/tag/v{version}", product::REPO_URL)
}

/// The updater with `TW_UPDATER_ENDPOINT` swapped in (local test server).
fn build_updater<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Option<tauri_plugin_updater::Updater> {
    let mut builder = app.updater_builder();
    if let Ok(raw) = std::env::var("TW_UPDATER_ENDPOINT") {
        let url = match raw.parse() {
            Ok(url) => url,
            Err(e) => {
                tracing::warn!(error = %e, "updater: bad TW_UPDATER_ENDPOINT");
                return None;
            }
        };
        builder = match builder.endpoints(vec![url]) {
            Ok(builder) => builder,
            Err(e) => {
                tracing::warn!(error = %e, "updater: endpoint rejected");
                return None;
            }
        };
    }
    // Compare against the Cargo version: the RPM package uses a sanitized
    // package_info version (RPM forbids `-`), while the binary is still the
    // SemVer release from Cargo.toml.
    let current = env!("CARGO_PKG_VERSION");
    builder = builder.version_comparator(move |_, release| is_newer_release(current, &release.version.to_string()));
    match builder.build() {
        Ok(updater) => Some(updater),
        Err(e) => {
            tracing::warn!(error = %e, "updater: build failed");
            None
        }
    }
}

/// The local auto-install hook needs both the flag and the endpoint override.
#[cfg(any(target_os = "linux", test))]
fn auto_install_armed(flag: Option<&str>, endpoint_set: bool) -> bool {
    endpoint_set && flag == Some("1")
}

fn is_newer_release(current: &str, remote: &str) -> bool {
    match (semver::Version::parse(current), semver::Version::parse(remote)) {
        (Ok(current), Ok(remote)) => remote > current,
        _ => false,
    }
}

/// A build is configured when `plugins.updater` has a real pubkey (not the
/// release placeholder) and at least one endpoint (or the env override).
pub fn configured<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> bool {
    if std::env::var("TW_UPDATER_ENDPOINT").is_ok() {
        return true;
    }
    // Dev builds only reach the network through the local test-server override.
    if cfg!(debug_assertions) {
        return false;
    }
    let plugins = &app.config().plugins.0;
    let Some(updater) = plugins.get("updater") else { return false };
    let pubkey = updater.get("pubkey").and_then(|v| v.as_str()).unwrap_or("");
    let endpoints = updater.get("endpoints").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
    !pubkey.is_empty() && !pubkey.contains("REPLACE_WITH") && endpoints > 0
}

fn demo_status(screen: Option<&str>, current: &str, last_checked: Option<String>) -> UpdateStatus {
    let Some(demo) = tw_demo::updater::state_for_screen(screen) else {
        return UpdateStatus { state: UpdateState::UpToDate, current: current.into(), last_checked };
    };
    let state = match (demo.state, demo.version) {
        ("ready", Some(version)) => {
            UpdateState::Ready { version: version.into(), notes_url: Some(release_url(version)) }
        }
        ("downloading", Some(version)) => UpdateState::Downloading {
            version: version.into(),
            progress: demo.progress,
            downloaded: demo.downloaded,
            total: demo.total,
        },
        ("checking", _) => UpdateState::Checking,
        ("error", _) => UpdateState::Error { message: ERROR_TEXT.into() },
        _ => UpdateState::UpToDate,
    };
    UpdateStatus {
        state,
        current: current.into(),
        last_checked: tw_demo::updater::parsed_last_checked(&demo).map(|d| d.to_rfc3339()).or(last_checked),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tw_demo::updater::{parsed_last_checked, state_for_screen};

    fn at(base: Instant, secs: u64) -> Instant {
        base + Duration::from_secs(secs)
    }

    #[test]
    fn first_check_waits_three_seconds_and_for_idle() {
        let launch = Instant::now();
        let clock = CheckClock::new(launch);
        // Still inside the launch delay.
        assert!(!clock.due(at(launch, 2), launch));
        // Due 3 s after launch when the user has not typed.
        assert!(clock.due(at(launch, 3), launch));
        // Typing at 2 s pushes the check to 5 s.
        assert!(!clock.due(at(launch, 4), at(launch, 2)));
        assert!(clock.due(at(launch, 5), at(launch, 2)));
    }

    #[test]
    fn daily_interval_starts_after_a_finished_check() {
        let launch = Instant::now();
        let mut clock = CheckClock::new(launch);
        clock.completed(at(launch, 3));
        assert!(!clock.due(at(launch, 3 + 3600), launch));
        assert!(clock.due(at(launch, 3 + 24 * 3600), launch));
    }

    #[test]
    fn demo_states_match_the_board_and_never_need_a_key() {
        let ready = demo_status(Some("10A-update"), "0.9.0", None);
        assert_eq!(ready.current, "0.9.0");
        assert!(matches!(&ready.state, UpdateState::Ready { version, notes_url }
            if version == "0.9.1" && notes_url.as_deref() == Some(&release_url("0.9.1"))));
        assert!(ready.last_checked.is_some());

        let uptodate = demo_status(Some("10A-update-uptodate"), "0.9.0", None);
        assert_eq!(uptodate.state, UpdateState::UpToDate);

        let downloading = demo_status(Some("10A-update-downloading"), "0.9.0", None);
        assert!(
            matches!(downloading.state, UpdateState::Downloading { ref version, progress: Some(p), total: Some(t), .. }
            if version == "0.9.1" && (p - 18.0 / 42.0).abs() < 1e-6 && t == 42 * 1024 * 1024)
        );

        let error = demo_status(Some("10A-update-error"), "0.9.0", None);
        assert!(matches!(error.state, UpdateState::Error { .. }));
        assert_eq!(state_for_screen(Some("10A-general")), None);
    }

    #[test]
    fn linux_update_mode_uses_appimage_or_pkexec_and_falls_back_to_download() {
        assert_eq!(linux_installer(Some(LinuxBundle::AppImage), false), Some(LinuxBundle::AppImage));
        assert_eq!(linux_installer(Some(LinuxBundle::Deb), true), Some(LinuxBundle::Deb));
        assert_eq!(linux_installer(Some(LinuxBundle::Rpm), true), Some(LinuxBundle::Rpm));
        assert_eq!(linux_installer(Some(LinuxBundle::Deb), false), None);
        assert_eq!(linux_installer(Some(LinuxBundle::Rpm), false), None);
        assert_eq!(linux_installer(None, true), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_closed_password_prompt_is_not_a_failed_install() {
        assert_eq!(install_end(Some(0), "dpkg"), Ok(()));
        assert_eq!(install_end(Some(126), "dpkg"), Err(InstallEnd::Cancelled));
        for code in [Some(127), Some(2), None] {
            assert!(matches!(install_end(code, "dpkg"), Err(InstallEnd::Failed(_))), "{code:?}");
        }
    }

    #[test]
    fn auto_install_hook_needs_flag_and_local_endpoint() {
        assert!(auto_install_armed(Some("1"), true));
        assert!(!auto_install_armed(Some("1"), false));
        assert!(!auto_install_armed(None, true));
        assert!(!auto_install_armed(Some("0"), true));
    }

    #[test]
    fn update_comparison_uses_the_cargo_version_not_the_rpm_package_version() {
        assert!(is_newer_release("0.9.0-rc.5", "0.9.0-rc.6"));
        assert!(is_newer_release("0.9.0-rc.5", "0.9.0"));
        assert!(!is_newer_release("0.9.0-rc.5", "0.9.0-rc.5"));
        assert!(!is_newer_release("0.9.0-rc.5", "0.8.0"));
    }

    #[test]
    fn release_url_points_at_the_version_tag() {
        assert_eq!(release_url("0.9.1"), "https://github.com/EdTechStack/paper-writer/releases/tag/v0.9.1");
    }

    #[test]
    fn demo_timestamps_are_rfc3339() {
        let demo = state_for_screen(Some("10A-update")).unwrap();
        let parsed = parsed_last_checked(&demo).unwrap();
        assert_eq!(parsed.to_rfc3339(), "2026-11-05T08:12:00+00:00");
    }

    #[test]
    fn debug_builds_are_not_configured_without_the_test_server() {
        let app = mock_app();
        if std::env::var("TW_UPDATER_ENDPOINT").is_err() {
            assert!(!configured(app.handle()), "dev builds must not check on their own");
        }
    }

    // ── Local update server (endpoint override, manifest, signature) ──────────

    fn mock_app() -> tauri::App<tauri::test::MockRuntime> {
        let mut context = tauri::test::mock_context(tauri::test::noop_assets());
        context
            .config_mut()
            .plugins
            .0
            .insert("updater".into(), serde_json::json!({ "pubkey": "test-key", "endpoints": [] }));
        let app = tauri::test::mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)
            .expect("mock app");
        // `set()` emits `updater://changed`; the mock app needs the registry.
        let specta = tauri_specta::Builder::<tauri::test::MockRuntime>::new()
            .events(tauri_specta::collect_events![UpdaterChanged]);
        specta.mount_events(&app);
        app
    }

    struct Key {
        public: String,
        secret: minisign::SecretKey,
    }

    fn test_key() -> Key {
        use base64::Engine as _;
        let pair = minisign::KeyPair::generate_unencrypted_keypair().expect("keypair");
        // Like the `.pub` file `tauri signer generate` writes: base64 of the whole box.
        let boxed = pair.pk.to_box().expect("public key box").to_string();
        Key { public: base64::engine::general_purpose::STANDARD.encode(boxed), secret: pair.sk }
    }

    /// Tauri wants base64 of the whole minisign `.sig` box, not just its line.
    fn signature(key: &Key, bytes: &[u8]) -> String {
        use base64::Engine as _;
        let boxed = minisign::sign(None, &key.secret, bytes, None, None).expect("sign").to_string();
        base64::engine::general_purpose::STANDARD.encode(boxed)
    }

    /// Serve `latest.json` + the archive, run the plugin path (no install), and
    /// return the resulting status. `bad_signature` flips only the manifest sig.
    fn run_against_server(version: &str, key: &Key, bad_signature: bool) -> UpdateStatus {
        use wiremock::{
            Mock, ResponseTemplate,
            matchers::{method, path},
        };

        let app = mock_app();
        let bytes = b"fake app archive".to_vec();
        let server = tauri::async_runtime::block_on(wiremock::MockServer::start());
        let asset = format!("{}/app.tar.gz", server.uri());
        let sig = if bad_signature { "not-a-signature".to_string() } else { signature(key, &bytes) };
        let latest = serde_json::json!({
            "version": version,
            "pub_date": "2026-01-01T00:00:00Z",
            "platforms": {
                "darwin-aarch64": { "signature": sig, "url": asset }
            }
        });
        tauri::async_runtime::block_on(async {
            Mock::given(method("GET"))
                .and(path("/latest.json"))
                .respond_with(ResponseTemplate::new(200).set_body_json(latest))
                .mount(&server)
                .await;
            Mock::given(method("GET"))
                .and(path("/app.tar.gz"))
                .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes.clone()))
                .mount(&server)
                .await;
        });
        let updater = app
            .handle()
            .updater_builder()
            .pubkey(key.public.clone())
            .endpoints(vec![format!("{}/latest.json", server.uri()).parse().unwrap()])
            .unwrap()
            .target("darwin-aarch64")
            .build()
            .expect("updater");
        let service = UpdaterService::new(false, None, None);
        tauri::async_runtime::block_on(service.run_updater(app.handle(), updater, false));
        service.snapshot()
    }

    #[test]
    fn rpm_update_skips_gpg_signature_check_after_the_updater_verified_it() {
        assert_eq!(package_installer(LinuxBundle::Deb), Some(("dpkg", &["-i"][..], ".deb")));
        assert_eq!(
            package_installer(LinuxBundle::Rpm),
            Some(("rpm", &["-U", "--nosignature", "--nodigest"][..], ".rpm"))
        );
        assert_eq!(package_installer(LinuxBundle::AppImage), None);
    }

    #[test]
    fn shipped_config_has_one_updater_block_with_the_release_endpoint() {
        let raw = include_str!("../../tauri.conf.json");
        // serde_json keeps the last duplicate key silently; count them first.
        assert_eq!(raw.matches("\"plugins\"").count(), 1, "one plugins block");
        let conf: serde_json::Value = serde_json::from_str(raw).unwrap();
        let endpoints = conf["plugins"]["updater"]["endpoints"].as_array().expect("endpoints array");
        let want = format!("{}/releases/latest/download/latest.json", product::REPO_URL);
        assert_eq!(endpoints, &vec![serde_json::Value::String(want)]);
    }

    #[test]
    fn newer_release_becomes_ready_after_a_verified_download() {
        let key = test_key();
        let status = run_against_server("99.0.0", &key, false);
        assert!(matches!(status.state, UpdateState::Ready { ref version, notes_url: Some(_) } if version == "99.0.0"));
    }

    #[test]
    fn same_or_older_release_is_up_to_date() {
        let key = test_key();
        assert_eq!(run_against_server("0.0.0", &key, false).state, UpdateState::UpToDate);
    }

    #[test]
    fn bad_signature_is_an_error_not_an_install() {
        let key = test_key();
        assert!(matches!(run_against_server("99.0.0", &key, true).state, UpdateState::Error { .. }));
    }
}
