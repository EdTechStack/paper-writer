//! Linux WebKitGTK graphics fallback (Issue 9 §3).
//!
//! WebKitGTK's DMA-BUF renderer shows a blank or flickering window on some
//! NVIDIA drivers, virtual machines without a usable GPU and a few other
//! setups. Before the webview is created (env vars are read once at startup)
//! this module picks an environment:
//!
//! - **Normal**: leave WebKit's defaults.
//! - **DMA-BUF off**: `WEBKIT_DISABLE_DMABUF_RENDERER=1`.
//! - **Compositing off** (last resort, manual safe graphics too):
//!   `WEBKIT_DISABLE_DMABUF_RENDERER=1` + `WEBKIT_DISABLE_COMPOSITING_MODE=1`.
//!
//! A value the user has set in the environment is never overwritten. A marker
//! in the data folder remembers a start that never reached its first paint;
//! it is cleared by `app_ready` and by a quick clean exit, so simply closing the
//! app quickly does not escalate, but closing a blank window does. Snapshot, smoke and demo runs never write it.
//!
//! Limit of the marker: a window can be blank while the page's script runs,
//! and then `app_ready` clears the marker. It only sees a start that never
//! reached first paint at all; the manual switch and the known driver cases
//! cover the rest.
//!
//! Board 17C: the app can turn safe graphics on by itself (blank window or a
//! known bad GPU). That writes the reason to the settings; the student can
//! flip the switch, and their choice wins from then on.
//!
//! The decision is a pure function ([`decide`]); reading `/proc`, `/sys` and the
//! marker is separate and only touches a handful of tiny files.

#[cfg(any(target_os = "linux", test))]
use std::path::Path;
use std::path::PathBuf;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use tw_core::Paths;
use tw_core::settings::SafeGraphicsAuto;
#[cfg(any(target_os = "linux", test))]
use tw_core::settings::Settings;

#[cfg(any(target_os = "linux", test))]
use crate::cli::Cli;
use crate::state::AppState;

/// Environment variable names WebKitGTK reads before creating a webview.
pub const DMABUF_ENV: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
pub const COMPOSITING_ENV: &str = "WEBKIT_DISABLE_COMPOSITING_MODE";

const MARKER_FILE: &str = "graphics-last-start";

/// Names of the two variables above that the app has set itself. "Restart" and updates start
/// the new process with this one's environment, and it must not take them for the user's.
#[cfg(target_os = "linux")]
const OWN_ENV: &str = "TW_GRAPHICS_ENV";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsMode {
    Default,
    DmabufOff,
    NoCompositing,
}

impl GraphicsMode {
    #[cfg(any(target_os = "linux", test))]
    fn marker(self) -> &'static str {
        match self {
            GraphicsMode::Default => "default",
            GraphicsMode::DmabufOff => "dmabuf-off",
            GraphicsMode::NoCompositing => "compositing-off",
        }
    }

    #[cfg(any(target_os = "linux", test))]
    fn from_marker(text: &str) -> Option<Self> {
        match text.trim() {
            "default" => Some(GraphicsMode::Default),
            "dmabuf-off" => Some(GraphicsMode::DmabufOff),
            "compositing-off" => Some(GraphicsMode::NoCompositing),
            _ => None,
        }
    }

    /// Variables set for this mode (empty for `Default`).
    pub fn env_vars(self) -> &'static [(&'static str, &'static str)] {
        match self {
            GraphicsMode::Default => &[],
            GraphicsMode::DmabufOff => &[(DMABUF_ENV, "1")],
            GraphicsMode::NoCompositing => &[(DMABUF_ENV, "1"), (COMPOSITING_ENV, "1")],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GraphicsMode::Default => "normal",
            GraphicsMode::DmabufOff => "dmabuf off",
            GraphicsMode::NoCompositing => "compositing off",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Normal,
    UserEnv,
    UserOff,
    SafeGraphicsSetting,
    NeverPainted,
    StillNeverPainted,
    Nvidia,
    VmNoGpu,
    AutoKnownCase,
    AutoBlankWindow,
}

impl Reason {
    pub fn label(self) -> &'static str {
        match self {
            Reason::Normal => "normal",
            Reason::UserEnv => "user environment respected",
            Reason::UserOff => "safe graphics switched off by the student",
            Reason::SafeGraphicsSetting => "safe graphics mode in settings",
            Reason::NeverPainted => "last start never painted",
            Reason::StillNeverPainted => "last start still never painted",
            Reason::Nvidia => "NVIDIA driver",
            Reason::VmNoGpu => "virtual machine without a usable GPU",
            Reason::AutoKnownCase => "known bad graphics case",
            Reason::AutoBlankWindow => "previous window stayed blank",
        }
    }
}

/// Facts for the pure decision. No filesystem or environment access here.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Facts {
    /// `WEBKIT_DISABLE_DMABUF_RENDERER` or `WEBKIT_DISABLE_COMPOSITING_MODE` is set.
    pub user_env_set: bool,
    /// Settings › General › Use safe graphics mode (wanted state).
    pub safe_graphics_mode: bool,
    /// The student flipped the switch themselves.
    pub safe_graphics_user_set: bool,
    /// Why the app turned safe graphics on by itself.
    pub safe_graphics_auto: Option<SafeGraphicsAuto>,
    /// NVIDIA kernel driver is loaded.
    pub nvidia: bool,
    /// Virtual machine whose DRM cards give no real GPU / render node.
    pub vm_without_gpu: bool,
    /// Marker of the previous start that never painted, with the mode it used.
    pub last_start: Option<GraphicsMode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision {
    pub mode: GraphicsMode,
    pub reason: Reason,
    /// False when the user's own environment must be left untouched.
    pub apply: bool,
    /// Auto reason to store in the settings (only when the student has not chosen).
    pub auto: Option<SafeGraphicsAuto>,
}

/// Pick the WebKitGTK environment from the facts. Pure.
pub fn decide(facts: &Facts) -> Decision {
    if facts.user_env_set {
        return Decision { mode: GraphicsMode::Default, reason: Reason::UserEnv, apply: false, auto: None };
    }
    if facts.safe_graphics_user_set {
        if facts.safe_graphics_mode {
            return Decision {
                mode: GraphicsMode::NoCompositing,
                reason: Reason::SafeGraphicsSetting,
                apply: true,
                auto: None,
            };
        }
        // The student chose off, but a start that never painted still gets the
        // next safer step for this one run. The setting and `auto` stay as chosen.
        if let Some(last) = facts.last_start {
            let (mode, reason) = match last {
                GraphicsMode::Default => (GraphicsMode::DmabufOff, Reason::NeverPainted),
                GraphicsMode::DmabufOff | GraphicsMode::NoCompositing => {
                    (GraphicsMode::NoCompositing, Reason::StillNeverPainted)
                }
            };
            return Decision { mode, reason, apply: true, auto: None };
        }
        // Otherwise the student's choice wins over automatic detection from then on.
        return Decision { mode: GraphicsMode::Default, reason: Reason::UserOff, apply: true, auto: None };
    }
    // A legacy `safe_graphics_mode = true` without a source is treated as chosen.
    if facts.safe_graphics_mode && facts.safe_graphics_auto.is_none() {
        return Decision {
            mode: GraphicsMode::NoCompositing,
            reason: Reason::SafeGraphicsSetting,
            apply: true,
            auto: None,
        };
    }
    if let Some(last) = facts.last_start {
        let (mode, reason, auto) = match last {
            GraphicsMode::Default => (GraphicsMode::DmabufOff, Reason::NeverPainted, SafeGraphicsAuto::BlankDmabuf),
            GraphicsMode::DmabufOff | GraphicsMode::NoCompositing => {
                (GraphicsMode::NoCompositing, Reason::StillNeverPainted, SafeGraphicsAuto::BlankCompositing)
            }
        };
        return Decision { mode, reason, apply: true, auto: Some(auto) };
    }
    if facts.safe_graphics_mode
        && let Some(auto) = facts.safe_graphics_auto
    {
        let (mode, reason) = match auto {
            SafeGraphicsAuto::Known | SafeGraphicsAuto::BlankDmabuf => (GraphicsMode::DmabufOff, Reason::AutoKnownCase),
            SafeGraphicsAuto::BlankCompositing => (GraphicsMode::NoCompositing, Reason::AutoBlankWindow),
        };
        return Decision { mode, reason, apply: true, auto: Some(auto) };
    }
    if facts.nvidia {
        return Decision {
            mode: GraphicsMode::DmabufOff,
            reason: Reason::Nvidia,
            apply: true,
            auto: Some(SafeGraphicsAuto::Known),
        };
    }
    if facts.vm_without_gpu {
        return Decision {
            mode: GraphicsMode::DmabufOff,
            reason: Reason::VmNoGpu,
            apply: true,
            auto: Some(SafeGraphicsAuto::Known),
        };
    }
    Decision { mode: GraphicsMode::Default, reason: Reason::Normal, apply: true, auto: None }
}

/// What the settings pane needs to show the running state (board 17C).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct GraphicsStatus {
    /// WebKit environment was set outside Paper Writer; the switch is read-only.
    pub env_set: bool,
    /// Safe graphics is active in this run (until the next restart).
    pub running_safe: bool,
}

static RUNTIME: OnceLock<GraphicsStatus> = OnceLock::new();

/// Running graphics state captured at startup.
pub fn status() -> GraphicsStatus {
    RUNTIME.get().copied().unwrap_or_default()
}

/// Demo, smoke and snapshot runs must never leave a marker that changes the
/// next real start (or the next screenshot).
#[cfg(any(target_os = "linux", test))]
pub fn tracks_marker(cli: &Cli) -> bool {
    !cli.demo && !cli.smoke && cli.snapshot.is_none()
}

fn marker_path(paths: &Paths) -> PathBuf {
    paths.data.join(MARKER_FILE)
}

/// Marker of a previous start that did not reach its first paint (or clean
/// exit). `Some(Default)` for a corrupt file, so a broken marker still helps.
#[cfg(any(target_os = "linux", test))]
pub fn read_last_start(paths: &Paths) -> Option<GraphicsMode> {
    let text = std::fs::read_to_string(marker_path(paths)).ok()?;
    Some(GraphicsMode::from_marker(&text).unwrap_or(GraphicsMode::Default))
}

#[cfg(any(target_os = "linux", test))]
fn write_last_start(paths: &Paths, mode: GraphicsMode) {
    let _ = tw_core::fsutil::write_atomic(&marker_path(paths), mode.marker().as_bytes());
}

/// First paint reached: the next start is not a retry.
pub fn clear_pending(paths: &Paths) {
    let _ = std::fs::remove_file(marker_path(paths));
}

/// Without a first paint after this time the window counts as blank.
pub const BLANK_AFTER: std::time::Duration = std::time::Duration::from_secs(8);

/// Clean exit after `running`. A quick close before the first paint is no graphics failure; a
/// student who closes a window that stayed blank gets the safer mode at the next start.
pub fn clean_exit(paths: &Paths, running: std::time::Duration) {
    if running < BLANK_AFTER {
        clear_pending(paths);
    }
}

/// Real GPU vendor ids (PCI): NVIDIA, AMD/ATI, Intel, ARM, Qualcomm.
#[cfg(any(target_os = "linux", test))]
const REAL_GPU_VENDORS: [&str; 5] = ["0x10de", "0x1002", "0x8086", "0x13b5", "0x5143"];

/// DMI strings that mark a virtual machine / cloud guest.
#[cfg(any(target_os = "linux", test))]
fn is_vm_text(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    [
        "qemu",
        "kvm",
        "virtualbox",
        "innotek",
        "vmware",
        "xen",
        "microsoft corporation",
        "hyper-v",
        "virtual machine",
        "parallels",
        "bochs",
        "bhyve",
        "openstack",
        "amazon ec2",
        "google compute",
        "digitalocean",
        "oracle cloud",
        "standard pc (",
        "q35",
        "i440fx",
        "apple virtualization",
        "virtualized",
    ]
    .iter()
    .any(|needle| t.contains(needle))
}

/// Read the Linux probes under `root` (`/` in production, a temp dir in tests).
/// Only a handful of small files: no subprocess, no scanning.
#[cfg(any(target_os = "linux", test))]
fn probe(root: &Path, with_gpu: bool) -> (bool, bool) {
    let nvidia = root.join("proc/driver/nvidia/version").exists()
        || root.join("sys/module/nvidia").exists()
        || dir_has_entries(&root.join("sys/bus/pci/drivers/nvidia"));

    let dmi = root.join("sys/class/dmi/id");
    let text = |name: &str| std::fs::read_to_string(dmi.join(name)).unwrap_or_default();
    let vm = [text("product_name"), text("sys_vendor"), text("bios_vendor"), text("board_vendor")]
        .iter()
        .any(|s| is_vm_text(s))
        || std::fs::read_to_string(root.join("sys/hypervisor/type")).is_ok_and(|s| is_vm_text(s.as_str()));

    let mut has_gpu = false;
    if with_gpu {
        let drm = root.join("sys/class/drm");
        let mut render_node = false;
        if let Ok(entries) = std::fs::read_dir(root.join("dev/dri")) {
            render_node = entries.flatten().any(|e| e.file_name().to_string_lossy().starts_with("renderD"));
        }
        if render_node && let Ok(entries) = std::fs::read_dir(&drm) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                if !name.to_string_lossy().starts_with("card") {
                    continue;
                }
                let vendor = std::fs::read_to_string(entry.path().join("device/vendor")).unwrap_or_default();
                let v = vendor.trim().to_ascii_lowercase();
                if REAL_GPU_VENDORS.contains(&v.as_str()) {
                    has_gpu = true;
                    break;
                }
            }
        }
    }

    (nvidia, vm && !has_gpu)
}

#[cfg(any(target_os = "linux", test))]
fn dir_has_entries(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some())
}

/// The variables an earlier run of the app has set, from its [`OWN_ENV`].
#[cfg(any(target_os = "linux", test))]
fn own_vars(list: Option<&str>) -> Vec<&'static str> {
    let names: Vec<&str> = list.unwrap_or_default().split(',').collect();
    [DMABUF_ENV, COMPOSITING_ENV].into_iter().filter(|name| names.contains(name)).collect()
}

#[cfg(any(target_os = "linux", test))]
fn user_env_set() -> bool {
    [DMABUF_ENV, COMPOSITING_ENV].iter().any(|name| std::env::var_os(name).is_some())
}

/// Read facts from the running machine (Linux probes; other systems report none).
#[cfg(any(target_os = "linux", test))]
pub fn read_facts(settings: &Settings, last_start: Option<GraphicsMode>) -> Facts {
    let general = &settings.general;
    let (nvidia, vm_without_gpu) = if cfg!(target_os = "linux") { probe(Path::new("/"), true) } else { (false, false) };
    Facts {
        user_env_set: user_env_set(),
        safe_graphics_mode: general.safe_graphics_mode,
        safe_graphics_user_set: general.safe_graphics_user_set,
        safe_graphics_auto: general.safe_graphics_auto,
        nvidia,
        vm_without_gpu,
        last_start,
    }
}

/// Decide, set the WebKit environment, remember an automatic choice and log.
/// Call once before the webview is created (single-threaded startup); other
/// platforms are a no-op.
#[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
pub fn apply_startup(state: &AppState) {
    #[cfg(target_os = "linux")]
    {
        let paths = &state.paths;
        let cli = &state.cli;
        for name in own_vars(std::env::var(OWN_ENV).ok().as_deref()) {
            // SAFETY: called from `main` before the Tauri runtime or any worker thread exists.
            unsafe { std::env::remove_var(name) };
        }
        let track = tracks_marker(cli);
        let last_start = if track { read_last_start(paths) } else { None };
        let settings = state.settings();
        let before = (
            settings.general.safe_graphics_mode,
            settings.general.safe_graphics_user_set,
            settings.general.safe_graphics_auto,
        );
        let facts = read_facts(&settings, last_start);
        let decision = decide(&facts);
        if decision.apply {
            // SAFETY: called from `main` before the Tauri runtime or any worker
            // thread exists, so no other thread reads the environment.
            let vars = decision.mode.env_vars();
            for (name, value) in vars {
                unsafe { std::env::set_var(name, value) };
            }
            let names: Vec<_> = vars.iter().map(|(name, _)| *name).collect();
            unsafe { std::env::set_var(OWN_ENV, names.join(",")) };
        }
        let env_set = facts.user_env_set;
        let _ = RUNTIME.set(GraphicsStatus { env_set, running_safe: decision.mode != GraphicsMode::Default });
        if track && !settings.general.safe_graphics_user_set {
            if let Some(auto) = decision.auto {
                let after = (true, settings.general.safe_graphics_user_set, Some(auto));
                if after != before
                    && let Err(e) = state.update_settings(|settings| {
                        settings.general.safe_graphics_mode = true;
                        settings.general.safe_graphics_auto = Some(auto);
                        Ok(())
                    })
                {
                    tracing::warn!(error = %e, "graphics: could not save safe graphics mode");
                }
            }
        }
        tracing::info!(
            mode = decision.mode.label(),
            reason = decision.reason.label(),
            applied = decision.apply,
            marker = last_start.is_some(),
            auto = ?decision.auto,
            "graphics: WebKitGTK choice"
        );
        if track {
            write_last_start(paths, decision.mode);
        }
    }
}

/// WebKitGTK 2.52's Skia font backend rounds glyph advances to whole pixels
/// under GTK's default "hintmedium" hint style (uneven gaps, wider text than
/// the Mac). Slight hinting keeps subpixel advances. Process-local GtkSettings;
/// the student's DPI (font scale), the theme/contrast and a desktop that already
/// uses slight or no hinting stay untouched.
#[cfg(target_os = "linux")]
pub fn tune_text_rendering() {
    use gtk::prelude::*;
    if gtk::init().is_err() {
        tracing::warn!("text: GTK init failed; keeping the default hint style");
        return;
    }
    let Some(settings) = gtk::Settings::default() else { return };
    let before = settings.gtk_xft_hintstyle().map(|s| s.to_string());
    if matches!(before.as_deref(), Some("hintslight" | "hintnone")) {
        return;
    }
    settings.set_gtk_xft_hintstyle(Some("hintslight"));
    tracing::info!(?before, dpi = settings.gtk_xft_dpi(), "graphics: slight text hinting");
}

#[cfg(not(target_os = "linux"))]
pub fn tune_text_rendering() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts::default()
    }

    #[test]
    fn a_restart_knows_the_apps_own_variables() {
        assert!(own_vars(None).is_empty(), "set by the user, not by the app");
        assert!(own_vars(Some("")).is_empty());
        assert_eq!(own_vars(Some(DMABUF_ENV)), [DMABUF_ENV]);
        assert_eq!(own_vars(Some(&format!("{DMABUF_ENV},{COMPOSITING_ENV},HOME"))), [DMABUF_ENV, COMPOSITING_ENV]);
    }

    #[test]
    fn normal_machine_keeps_webkit_defaults() {
        let d = decide(&facts());
        assert_eq!(d, Decision { mode: GraphicsMode::Default, reason: Reason::Normal, apply: true, auto: None });
        assert!(d.mode.env_vars().is_empty());
    }

    #[test]
    fn nvidia_driver_turns_safe_graphics_on_as_known_case() {
        let d = decide(&Facts { nvidia: true, ..facts() });
        assert_eq!(
            d,
            Decision {
                mode: GraphicsMode::DmabufOff,
                reason: Reason::Nvidia,
                apply: true,
                auto: Some(SafeGraphicsAuto::Known),
            }
        );
        assert_eq!(d.mode.env_vars(), &[(DMABUF_ENV, "1")]);
    }

    #[test]
    fn vm_without_usable_gpu_turns_safe_graphics_on_as_known_case() {
        let d = decide(&Facts { vm_without_gpu: true, ..facts() });
        assert_eq!(
            d,
            Decision {
                mode: GraphicsMode::DmabufOff,
                reason: Reason::VmNoGpu,
                apply: true,
                auto: Some(SafeGraphicsAuto::Known),
            }
        );
        assert_eq!(d.mode.env_vars(), &[(DMABUF_ENV, "1")]);
    }

    #[test]
    fn user_environment_is_never_overridden() {
        for f in [
            Facts { user_env_set: true, ..facts() },
            Facts { user_env_set: true, nvidia: true, ..facts() },
            Facts { user_env_set: true, safe_graphics_mode: true, safe_graphics_user_set: true, ..facts() },
            Facts { user_env_set: true, last_start: Some(GraphicsMode::DmabufOff), ..facts() },
        ] {
            let d = decide(&f);
            assert_eq!(d, Decision { mode: GraphicsMode::Default, reason: Reason::UserEnv, apply: false, auto: None });
        }
    }

    #[test]
    fn safe_graphics_switch_on_disables_dmabuf_and_compositing() {
        let f = Facts { safe_graphics_mode: true, safe_graphics_user_set: true, ..facts() };
        let d = decide(&f);
        assert_eq!(
            d,
            Decision {
                mode: GraphicsMode::NoCompositing,
                reason: Reason::SafeGraphicsSetting,
                apply: true,
                auto: None,
            }
        );
        assert_eq!(d.mode.env_vars(), &[(DMABUF_ENV, "1"), (COMPOSITING_ENV, "1")]);
        // The user's switch also wins over an already normal-driver detection.
        let d = decide(&Facts { nvidia: true, ..f });
        assert_eq!(d.mode, GraphicsMode::NoCompositing);
    }

    #[test]
    fn user_off_wins_over_detection() {
        let f = Facts {
            safe_graphics_mode: false,
            safe_graphics_user_set: true,
            nvidia: true,
            vm_without_gpu: true,
            ..facts()
        };
        let d = decide(&f);
        assert_eq!(d, Decision { mode: GraphicsMode::Default, reason: Reason::UserOff, apply: true, auto: None });
    }

    #[test]
    fn user_off_with_a_start_that_never_painted_still_disables_dmabuf_once() {
        let f = Facts {
            safe_graphics_mode: false,
            safe_graphics_user_set: true,
            last_start: Some(GraphicsMode::Default),
            ..facts()
        };
        let d = decide(&f);
        assert_eq!(
            d,
            Decision { mode: GraphicsMode::DmabufOff, reason: Reason::NeverPainted, apply: true, auto: None }
        );
    }

    #[test]
    fn user_off_still_never_painted_after_dmabuf_gets_compositing_off_once() {
        for last in [GraphicsMode::DmabufOff, GraphicsMode::NoCompositing] {
            let f =
                Facts { safe_graphics_mode: false, safe_graphics_user_set: true, last_start: Some(last), ..facts() };
            let d = decide(&f);
            assert_eq!(
                d,
                Decision {
                    mode: GraphicsMode::NoCompositing,
                    reason: Reason::StillNeverPainted,
                    apply: true,
                    auto: None,
                }
            );
        }
    }

    #[test]
    fn a_start_that_never_painted_turns_safe_graphics_on_with_dmabuf_off() {
        let d = decide(&Facts { last_start: Some(GraphicsMode::Default), ..facts() });
        assert_eq!(
            d,
            Decision {
                mode: GraphicsMode::DmabufOff,
                reason: Reason::NeverPainted,
                apply: true,
                auto: Some(SafeGraphicsAuto::BlankDmabuf),
            }
        );
    }

    #[test]
    fn still_not_painted_after_dmabuf_off_disables_compositing() {
        for last in [GraphicsMode::DmabufOff, GraphicsMode::NoCompositing] {
            let d = decide(&Facts { last_start: Some(last), ..facts() });
            assert_eq!(
                d,
                Decision {
                    mode: GraphicsMode::NoCompositing,
                    reason: Reason::StillNeverPainted,
                    apply: true,
                    auto: Some(SafeGraphicsAuto::BlankCompositing),
                }
            );
        }
    }

    #[test]
    fn never_painted_marker_wins_over_driver_detection() {
        let d = decide(&Facts { nvidia: true, last_start: Some(GraphicsMode::DmabufOff), ..facts() });
        assert_eq!(d.mode, GraphicsMode::NoCompositing);
        let d = decide(&Facts { vm_without_gpu: true, last_start: Some(GraphicsMode::Default), ..facts() });
        assert_eq!(d.mode, GraphicsMode::DmabufOff);
        assert_eq!(d.reason, Reason::NeverPainted);
    }

    #[test]
    fn stored_auto_choice_keeps_the_mode_that_worked() {
        let known = Facts { safe_graphics_mode: true, safe_graphics_auto: Some(SafeGraphicsAuto::Known), ..facts() };
        assert_eq!(decide(&known).mode, GraphicsMode::DmabufOff);
        assert_eq!(decide(&known).auto, Some(SafeGraphicsAuto::Known));

        let blank_dmabuf =
            Facts { safe_graphics_mode: true, safe_graphics_auto: Some(SafeGraphicsAuto::BlankDmabuf), ..facts() };
        assert_eq!(decide(&blank_dmabuf).mode, GraphicsMode::DmabufOff);
        assert_eq!(decide(&blank_dmabuf).reason, Reason::AutoKnownCase);

        let blank_comp =
            Facts { safe_graphics_mode: true, safe_graphics_auto: Some(SafeGraphicsAuto::BlankCompositing), ..facts() };
        assert_eq!(decide(&blank_comp).mode, GraphicsMode::NoCompositing);
        assert_eq!(decide(&blank_comp).reason, Reason::AutoBlankWindow);
    }

    #[test]
    fn legacy_switch_on_without_source_stays_safe() {
        let d = decide(&Facts { safe_graphics_mode: true, ..facts() });
        assert_eq!(d.mode, GraphicsMode::NoCompositing);
        assert_eq!(d.reason, Reason::SafeGraphicsSetting);
    }

    #[test]
    fn snapshot_smoke_and_demo_runs_do_not_track_the_marker() {
        assert!(tracks_marker(&Cli::from_args(Vec::<String>::new())));
        assert!(!tracks_marker(&Cli::from_args(["--demo".to_string()])));
        assert!(!tracks_marker(&Cli::from_args(["--smoke".to_string()])));
        assert!(!tracks_marker(&Cli::from_args(["--snapshot".to_string(), "/tmp/a.png".to_string()])));
        assert!(!tracks_marker(&Cli::from_args(["--screen".to_string(), "00B".to_string()])));
    }

    #[test]
    fn marker_round_trips_and_clean_exit_clears_it() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        assert_eq!(read_last_start(&paths), None);
        for mode in [GraphicsMode::Default, GraphicsMode::DmabufOff, GraphicsMode::NoCompositing] {
            write_last_start(&paths, mode);
            assert_eq!(read_last_start(&paths), Some(mode));
        }
        clear_pending(&paths);
        assert_eq!(read_last_start(&paths), None);
        clear_pending(&paths); // idempotent

        // Closed quickly before the first paint: no retry. Closed while blank: retry safer.
        write_last_start(&paths, GraphicsMode::Default);
        clean_exit(&paths, BLANK_AFTER / 2);
        assert_eq!(read_last_start(&paths), None);
        write_last_start(&paths, GraphicsMode::Default);
        clean_exit(&paths, BLANK_AFTER);
        assert_eq!(read_last_start(&paths), Some(GraphicsMode::Default));
    }

    #[test]
    fn corrupt_marker_still_counts_as_never_painted() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        std::fs::create_dir_all(&paths.data).unwrap();
        std::fs::write(marker_path(&paths), b"garbage").unwrap();
        assert_eq!(read_last_start(&paths), Some(GraphicsMode::Default));
    }

    #[test]
    fn detection_reads_nvidia_and_vm_from_proc_and_sys() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        assert_eq!(probe(root, true), (false, false));

        std::fs::create_dir_all(root.join("proc/driver/nvidia")).unwrap();
        std::fs::write(root.join("proc/driver/nvidia/version"), b"NVRM 550").unwrap();
        assert_eq!(probe(root, true), (true, false));

        let tmp2 = tempfile::tempdir().unwrap();
        let root = tmp2.path();
        std::fs::create_dir_all(root.join("sys/module/nvidia")).unwrap();
        assert!(probe(root, true).0);

        let tmp3 = tempfile::tempdir().unwrap();
        let root = tmp3.path();
        let dmi = root.join("sys/class/dmi/id");
        std::fs::create_dir_all(&dmi).unwrap();
        std::fs::write(dmi.join("product_name"), b"Standard PC (Q35 + ICH9, 2009)").unwrap();
        std::fs::write(dmi.join("sys_vendor"), b"QEMU").unwrap();
        // VM without any DRM card/render node → bad.
        assert!(probe(root, true).1);
        // Virtual GPU vendor still counts as unusable.
        std::fs::create_dir_all(root.join("dev/dri")).unwrap();
        std::fs::write(root.join("dev/dri/renderD128"), b"").unwrap();
        let card = root.join("sys/class/drm/card0/device");
        std::fs::create_dir_all(&card).unwrap();
        std::fs::write(card.join("vendor"), b"0x1af4\n").unwrap();
        assert!(probe(root, true).1);
        // Passed-through real GPU with a render node is usable.
        std::fs::write(card.join("vendor"), b"0x10de\n").unwrap();
        assert!(!probe(root, true).1);
    }

    #[test]
    fn physical_machine_is_not_a_vm_even_without_a_gpu() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let dmi = root.join("sys/class/dmi/id");
        std::fs::create_dir_all(&dmi).unwrap();
        std::fs::write(dmi.join("product_name"), b"ThinkPad X1").unwrap();
        std::fs::write(dmi.join("sys_vendor"), b"LENOVO").unwrap();
        assert!(!probe(root, true).1);
    }

    #[test]
    fn vm_text_matches_hypervisors_and_not_brands() {
        for s in ["QEMU", "VMware, Inc.", "VirtualBox", "Microsoft Corporation", "Xen", "Apple Virtualization"] {
            assert!(is_vm_text(s), "{s}");
        }
        for s in ["ThinkPad X1 Carbon", "Dell Inc.", "ASUS", "LENOVO"] {
            assert!(!is_vm_text(s), "{s}");
        }
    }
}
