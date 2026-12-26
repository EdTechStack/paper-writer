//! Window chrome: native traffic lights positioned where the design draws them
//! (`trafficLightPosition` in tauri.conf.json → tao's traffic-light inset, which
//! tao re-applies itself on resize and fullscreen changes), plus forced light
//! appearance (v1 has no dark mode).
//!
//! Issue 2b §B5: the project's **preview window** (03C), label
//! `preview-<projectId>`, loading the app with `#preview-window=<projectId>`. It
//! shares the main window's write session (no second engine): the UI there only
//! listens to the project's events. Its frame is saved to `.thesis/ui.json`
//! (`preview_window`) on move/resize (debounced) and restored on open. It closes
//! with the project (`write_close`) and with the main window.
//!
//! Issue 3 (03D): the project's **Notes window**, label `notes-<projectId>`, same
//! lifecycle (frame in `.thesis/ui.json` `notes_window`); see [`open_notes_window`].

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_specta::Event;
use tw_core::{AppError, AppResult, ProjectId, product};

use crate::commands::files::{PreviewWindowEvent, PreviewWindowState};
use crate::services::write::{read_ui_file, update_ui_file};
use crate::state::AppState;

pub fn setup<R: Runtime>(window: &WebviewWindow<R>) {
    let _ = window.set_theme(Some(tauri::Theme::Light));
    #[cfg(target_os = "linux")]
    show_when_blank(window);
    #[cfg(any(windows, target_os = "linux"))]
    crate::app_icon::apply_to(window, window.state::<AppState>().settings().general.app_icon);
    #[cfg(windows)]
    if let Err(e) = window.with_webview(|webview| {
        if let Err(e) = browser_keys_off(&webview) {
            tracing::warn!("turning the browser shortcuts off failed: {e}");
        }
    }) {
        tracing::warn!("turning the browser shortcuts off failed: {e}");
    }
}

/// Ctrl+P, Ctrl+F, Ctrl+R, F5 and so on belong to the app, not to WebView2. Text editing keys
/// (copy, paste, undo) are not part of this setting and keep working.
#[cfg(windows)]
fn browser_keys_off(webview: &tauri::webview::PlatformWebview) -> windows::core::Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
    use windows::core::Interface;
    // SAFETY: `with_webview` runs this on the thread that owns the webview.
    unsafe {
        let settings: ICoreWebView2Settings3 = webview.controller().CoreWebView2()?.Settings()?.cast()?;
        settings.SetAreBrowserAcceleratorKeysEnabled(false)
    }
}

/// Every window but the main one (that one is in `tauri.conf.json`): macOS keeps its native
/// traffic lights at `lights`; elsewhere the page draws the title bar and its buttons (16G).
fn with_chrome<'a, R: Runtime>(
    b: WebviewWindowBuilder<'a, R, AppHandle<R>>,
    lights: (f64, f64),
) -> WebviewWindowBuilder<'a, R, AppHandle<R>> {
    #[cfg(target_os = "macos")]
    return b
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(tauri::LogicalPosition::new(lights.0, lights.1));
    #[cfg(not(target_os = "macos"))]
    {
        let _ = lights;
        let b = b.decorations(false).shadow(true);
        // Fluent overlay scrollbars are a WebView2 (Windows) option.
        #[cfg(windows)]
        let b = b.scroll_bar_style(tauri::webview::ScrollBarStyle::FluentOverlay);
        // Linux: RGBA surface for the rounded corners, shown after its first paint.
        #[cfg(target_os = "linux")]
        let b = b.transparent(true).visible(false);
        b
    }
}

/// Linux starts every window on an opaque white surface and `caption_window_surface`
/// switches it to transparent only after the page has painted (when composited).
fn window_background() -> tauri::webview::Color {
    tauri::webview::Color(255, 255, 255, 255)
}

/// Windows start hidden until their first paint. A page that never paints (graphics driver,
/// a script error) must still give the student a window to close.
#[cfg(target_os = "linux")]
fn show_when_blank<R: Runtime>(window: &WebviewWindow<R>) {
    let window = window.clone();
    std::thread::spawn(move || {
        std::thread::sleep(crate::graphics::BLANK_AFTER);
        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            use gtk::prelude::*;
            if let Ok(gtk_window) = target.gtk_window() {
                gtk_window.set_opacity(1.0);
            }
            if !target.is_visible().unwrap_or(true) {
                tracing::warn!("no first paint yet; showing the window anyway");
                let _ = target.show();
            }
        });
    });
}

/// Main window: closing it (⌘W, red button) also closes every preview window,
/// so the app quits as it did before Issue 2 (no window left).
pub fn setup_main<R: Runtime>(window: &WebviewWindow<R>) {
    setup(window);
    #[cfg(target_os = "linux")]
    {
        // GDK must be asked on the main thread; commands read the cached answer.
        let _ = WAYLAND.set(gtk_wayland());
    }
    let app = window.app_handle().clone();
    crate::caption::install_layout_listener(&app);
    window.on_window_event(move |e| {
        if matches!(e, WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed) {
            close_all_preview_windows(&app);
            close_all_notes_windows(&app);
            close_all_info_windows(&app);
        }
    });
}

/// Which `.thesis/ui.json` frame a secondary window persists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameSlot {
    Preview,
    Notes,
}

impl FrameSlot {
    fn slot(self, f: &mut crate::services::write::files::UiFile) -> &mut Option<PreviewWindowState> {
        match self {
            FrameSlot::Preview => &mut f.preview_window,
            FrameSlot::Notes => &mut f.notes_window,
        }
    }
    fn default_size(self) -> (f64, f64) {
        match self {
            FrameSlot::Preview => PREVIEW_DEFAULT_SIZE,
            FrameSlot::Notes => NOTES_DEFAULT_SIZE,
        }
    }
}

pub const PREVIEW_LABEL_PREFIX: &str = "preview-";
/// Default size (03C artboard: 720×900) and minimum.
pub const PREVIEW_DEFAULT_SIZE: (f64, f64) = (720.0, 900.0);
pub const PREVIEW_MIN_SIZE: (f64, f64) = (420.0, 480.0);
/// 03C: traffic lights 20 px from the left, centred in the 52 px toolbar (top 28 px);
/// tao's inset is offset by (−2, +2) from the drawn position (same as the main window:
/// drawn at 24/24, configured 22/26).
const PREVIEW_TRAFFIC_LIGHTS: (f64, f64) = (18.0, 30.0);
const FRAME_SAVE_DEBOUNCE: Duration = Duration::from_millis(400);
/// Gap between the main window and a fresh preview window.
const GAP: f64 = 12.0;

/// Same as `previewWindowLabel` in `ui/src/features/preview/platform.ts`.
pub fn preview_label(project_id: &str) -> String {
    let safe: String =
        project_id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    format!("{PREVIEW_LABEL_PREFIX}{safe}")
}

pub fn preview_window<R: Runtime>(app: &AppHandle<R>, project_id: ProjectId) -> Option<WebviewWindow<R>> {
    app.get_webview_window(&preview_label(&project_id.to_string()))
}

pub fn is_preview_label(label: &str) -> bool {
    label.starts_with(PREVIEW_LABEL_PREFIX)
}

pub fn close_preview_window<R: Runtime>(app: &AppHandle<R>, project_id: ProjectId) {
    if let Some(w) = preview_window(app, project_id) {
        let _ = w.close();
    }
}

pub fn close_all_preview_windows<R: Runtime>(app: &AppHandle<R>) {
    for (label, w) in app.webview_windows() {
        if is_preview_label(&label) {
            let _ = w.close();
        }
    }
}

fn emit_open<R: Runtime>(app: &AppHandle<R>, project_id: ProjectId, open: bool) {
    if let Err(e) = (PreviewWindowEvent { project_id: project_id.to_string(), open }).emit(app) {
        tracing::warn!("emit window://preview failed: {e}");
    }
}

/// Open (or focus) the project's preview window.
pub fn open_preview_window<R: Runtime>(app: &AppHandle<R>, state: &AppState, project_id: ProjectId) -> AppResult<()> {
    if let Some(w) = preview_window(app, project_id) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    let session = state.write.get(state, project_id)?;
    let root = session.root().to_path_buf();
    let title = state
        .store
        .get_project(project_id)
        .ok()
        .flatten()
        .map(|p| format!("Preview — {}", p.title))
        .unwrap_or_else(|| "Preview".into());
    let saved = read_ui_file(&root).preview_window;
    let wayland = is_wayland();
    let frame = restored_frame(wayland, saved, |s| frame_visible(app, s), || default_frame(app, FrameSlot::Preview));

    let label = preview_label(&project_id.to_string());
    let url = WebviewUrl::App(PathBuf::from(format!("#preview-window={project_id}")));
    let mut b = WebviewWindowBuilder::new(app, &label, url)
        .title(title)
        .inner_size(frame.width.max(PREVIEW_MIN_SIZE.0), frame.height.max(PREVIEW_MIN_SIZE.1))
        .min_inner_size(PREVIEW_MIN_SIZE.0, PREVIEW_MIN_SIZE.1)
        .theme(Some(tauri::Theme::Light))
        .background_color(window_background())
        .focused(true);
    if let (Some(x), Some(y)) = (frame.x, frame.y)
        && !wayland
    {
        b = b.position(x, y);
    }
    let w = with_chrome(b, PREVIEW_TRAFFIC_LIGHTS)
        .build()
        .map_err(|e| AppError::internal("Could not open the preview window").with_detail(e.to_string()))?;
    setup(&w);
    let app2 = app.clone();
    watch_frame(&w, root, FrameSlot::Preview, move || emit_open(&app2, project_id, false));
    emit_open(app, project_id, true);
    Ok(())
}

/// Save the frame on move/resize (debounced) and when closing; `on_destroyed`
/// (`window://preview|notes { open: false }`) once it is gone.
fn watch_frame<R: Runtime>(
    w: &WebviewWindow<R>,
    root: PathBuf,
    slot: FrameSlot,
    on_destroyed: impl Fn() + Send + Sync + 'static,
) {
    let generation = Arc::new(AtomicU64::new(0));
    let win = w.clone();
    w.on_window_event(move |e| match e {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            let g = generation.fetch_add(1, Ordering::SeqCst) + 1;
            let (generation, win, root) = (generation.clone(), win.clone(), root.clone());
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(FRAME_SAVE_DEBOUNCE).await;
                if generation.load(Ordering::SeqCst) == g {
                    save_frame(&win, &root, slot);
                }
            });
        }
        WindowEvent::CloseRequested { .. } => {
            generation.fetch_add(1, Ordering::SeqCst);
            save_frame(&win, &root, slot);
        }
        WindowEvent::Destroyed => on_destroyed(),
        _ => {}
    });
}

#[cfg(target_os = "linux")]
static WAYLAND: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

#[cfg(target_os = "linux")]
fn gtk_wayland() -> bool {
    use gtk::prelude::*;
    gtk::gdk::Display::default().map(|d| d.backend().is_wayland()).unwrap_or(false)
}

/// Wayland has no global window coordinates: frames keep only their size.
fn is_wayland() -> bool {
    #[cfg(target_os = "linux")]
    {
        *WAYLAND.get().unwrap_or(&false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// The frame to save: Wayland stores size only (the compositor owns position).
fn saved_frame(wayland: bool, pos: Option<(f64, f64)>, size: (f64, f64), zoom: Option<f64>) -> PreviewWindowState {
    let pos = if wayland { None } else { pos };
    PreviewWindowState { x: pos.map(|p| p.0), y: pos.map(|p| p.1), width: size.0, height: size.1, zoom }
}

/// The frame to restore: Wayland drops the saved position and keeps the size,
/// without asking whether the old position was on a screen.
fn restored_frame(
    wayland: bool,
    saved: Option<PreviewWindowState>,
    on_screen: impl FnOnce(&PreviewWindowState) -> bool,
    default: impl FnOnce() -> PreviewWindowState,
) -> PreviewWindowState {
    match saved {
        Some(saved) if wayland => PreviewWindowState { x: None, y: None, ..saved },
        Some(saved) if on_screen(&saved) => saved,
        _ => default(),
    }
}

fn save_frame<R: Runtime>(w: &WebviewWindow<R>, root: &Path, slot: FrameSlot) {
    if w.is_minimized().unwrap_or(false) || w.is_fullscreen().unwrap_or(false) {
        return;
    }
    let Ok(scale) = w.scale_factor() else { return };
    let Ok(size) = w.inner_size() else { return };
    let wayland = is_wayland();
    let pos = if wayland {
        None
    } else {
        match w.outer_position() {
            Ok(pos) => {
                let pos = pos.to_logical::<f64>(scale);
                Some((pos.x, pos.y))
            }
            Err(_) => return,
        }
    };
    let size = size.to_logical::<f64>(scale);
    let r = update_ui_file(root, |f| {
        let slot = slot.slot(f);
        let zoom = slot.as_ref().and_then(|s| s.zoom);
        *slot = Some(saved_frame(wayland, pos, (size.width, size.height), zoom));
    });
    if let Err(e) = r {
        tracing::warn!(error = %e, ?slot, "saving the window frame failed");
    }
}

/// Logical rect of a monitor.
fn monitor_rect(m: &tauri::Monitor) -> (f64, f64, f64, f64) {
    let s = m.scale_factor();
    let p = m.position().to_logical::<f64>(s);
    let z = m.size().to_logical::<f64>(s);
    (p.x, p.y, z.width, z.height)
}

/// A saved frame is restored only if ≥ 100×100 of it is on a connected screen.
/// Wayland restores size only (the compositor places the window).
fn frame_visible<R: Runtime>(app: &AppHandle<R>, s: &PreviewWindowState) -> bool {
    if is_wayland() {
        return true;
    }
    let (Some(x), Some(y)) = (s.x, s.y) else { return true };
    app.available_monitors().unwrap_or_default().iter().any(|m| {
        let (mx, my, mw, mh) = monitor_rect(m);
        let w = (x + s.width).min(mx + mw) - x.max(mx);
        let h = (y + s.height).min(my + mh) - y.max(my);
        w >= 100.0 && h >= 100.0
    })
}

/// The slot's default size to the right of the main window (inside its screen), else
/// centred by the OS.
fn default_frame<R: Runtime>(app: &AppHandle<R>, slot: FrameSlot) -> PreviewWindowState {
    let (mut width, mut height) = slot.default_size();
    let mut frame = PreviewWindowState { x: None, y: None, width, height, zoom: None };
    if is_wayland() {
        return frame;
    }
    let Some(main) = app.get_webview_window("main") else { return frame };
    let (Ok(scale), Ok(pos), Ok(size)) = (main.scale_factor(), main.outer_position(), main.outer_size()) else {
        return frame;
    };
    let pos = pos.to_logical::<f64>(scale);
    let size = size.to_logical::<f64>(scale);
    let Some((mx, my, mw, mh)) = main.current_monitor().ok().flatten().map(|m| monitor_rect(&m)) else {
        return frame;
    };
    width = width.min(mw - 2.0 * GAP);
    height = height.min(mh - 2.0 * GAP);
    let x = (pos.x + size.width + GAP).min(mx + mw - width - GAP).max(mx + GAP);
    let y = pos.y.min(my + mh - height - GAP).max(my);
    frame = PreviewWindowState { x: Some(x), y: Some(y), width, height, zoom: None };
    frame
}

// ── Notes window (Issue 3, 03D) ─────────────────────────────────────────────
//
// Same lifecycle as the preview window: label `notes-<projectId>`, the app loaded
// with `#notes-window=<projectId>` (plus `&note=<noteId>` when asked to show a
// note), frame in `.thesis/ui.json` `notes_window`, closed with the project
// (`write_close`) and with the main window. It needs no write session: the UI
// there talks to the notes commands only.

pub const NOTES_LABEL_PREFIX: &str = "notes-";
/// Default size (list 330 + note column; the 03D artboard still shows the old tab
/// inside the 1520×930 main window) and minimum.
pub const NOTES_DEFAULT_SIZE: (f64, f64) = (1040.0, 800.0);
pub const NOTES_MIN_SIZE: (f64, f64) = (640.0, 420.0);

/// `notes-<projectId>` (non-alphanumerics → `_`), like [`preview_label`].
pub fn notes_label(project_id: &str) -> String {
    let safe: String =
        project_id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    format!("{NOTES_LABEL_PREFIX}{safe}")
}

pub fn notes_window<R: Runtime>(app: &AppHandle<R>, project_id: ProjectId) -> Option<WebviewWindow<R>> {
    app.get_webview_window(&notes_label(&project_id.to_string()))
}

pub fn is_notes_label(label: &str) -> bool {
    label.starts_with(NOTES_LABEL_PREFIX)
}

pub fn close_notes_window<R: Runtime>(app: &AppHandle<R>, project_id: ProjectId) {
    if let Some(w) = notes_window(app, project_id) {
        let _ = w.close();
    }
}

pub fn close_all_notes_windows<R: Runtime>(app: &AppHandle<R>) {
    for (label, w) in app.webview_windows() {
        if is_notes_label(&label) {
            let _ = w.close();
        }
    }
}

fn emit_notes_open<R: Runtime>(app: &AppHandle<R>, project_id: ProjectId, open: bool, note_id: Option<String>) {
    let e = crate::commands::notes::NotesWindowEvent { project_id: project_id.to_string(), open, note_id };
    if let Err(e) = e.emit(app) {
        tracing::warn!("emit window://notes failed: {e}");
    }
}

/// `#notes-window=<projectId>[&note=<noteId>]`.
pub fn notes_window_hash(project_id: ProjectId, note_id: Option<&str>) -> String {
    match note_id {
        Some(n) if !n.is_empty() => {
            let safe: String = n.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            format!("#notes-window={project_id}&note={safe}")
        }
        _ => format!("#notes-window={project_id}"),
    }
}

/// Open (or focus) the project's Notes window; `note_id` is shown there
/// (`window://notes { open: true, note_id }` for an already open window).
pub fn open_notes_window<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    project_id: ProjectId,
    note_id: Option<String>,
) -> AppResult<()> {
    if let Some(w) = notes_window(app, project_id) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        emit_notes_open(app, project_id, true, note_id);
        return Ok(());
    }
    let project = state.store.require_project(project_id)?;
    let root = project.path.clone();
    let saved = read_ui_file(&root).notes_window;
    let wayland = is_wayland();
    let frame = restored_frame(wayland, saved, |s| frame_visible(app, s), || default_frame(app, FrameSlot::Notes));

    let label = notes_label(&project_id.to_string());
    let url = WebviewUrl::App(PathBuf::from(notes_window_hash(project_id, note_id.as_deref())));
    let mut b = WebviewWindowBuilder::new(app, &label, url)
        .title(format!("Notes — {}", project.title))
        .inner_size(frame.width.max(NOTES_MIN_SIZE.0), frame.height.max(NOTES_MIN_SIZE.1))
        .min_inner_size(NOTES_MIN_SIZE.0, NOTES_MIN_SIZE.1)
        .theme(Some(tauri::Theme::Light))
        .background_color(window_background())
        .focused(true);
    if let (Some(x), Some(y)) = (frame.x, frame.y)
        && !wayland
    {
        b = b.position(x, y);
    }
    let w = with_chrome(b, PREVIEW_TRAFFIC_LIGHTS)
        .build()
        .map_err(|e| AppError::internal("Could not open the Notes window").with_detail(e.to_string()))?;
    setup(&w);
    let app2 = app.clone();
    watch_frame(&w, root, FrameSlot::Notes, move || emit_notes_open(&app2, project_id, false, None));
    emit_notes_open(app, project_id, true, note_id);
    Ok(())
}

// ── About / Acknowledgements windows (Issue 7, 13A/13B) ─────────────────────
//
// Small, one-instance windows (label `about` / `acknowledgements`) that load the
// app with a hash-only route (`#about-window`, `#acknowledgements-window`); see
// `ui/src/features/about/window.ts` and `main.tsx`. They are separate from the
// main window's session: everything they show is IPC data (versions, notices).

pub const ABOUT_LABEL: &str = "about";
pub const ACKNOWLEDGEMENTS_LABEL: &str = "acknowledgements";
pub const ABOUT_DEFAULT_SIZE: (f64, f64) = (300.0, 294.0);
pub const ACKNOWLEDGEMENTS_DEFAULT_SIZE: (f64, f64) = (780.0, 560.0);
pub const ACKNOWLEDGEMENTS_MIN_SIZE: (f64, f64) = (640.0, 420.0);
pub const ABOUT_HASH: &str = "#about-window";
pub const ACKNOWLEDGEMENTS_HASH: &str = "#acknowledgements-window";
/// tao offsets the configured traffic-light position by (−2, +2) from the drawn
/// one (main window: drawn 24/24, configured 22/26).
const INFO_TRAFFIC_LIGHTS: (f64, f64) = (22.0, 24.0);

pub fn is_info_label(label: &str) -> bool {
    label == ABOUT_LABEL || label == ACKNOWLEDGEMENTS_LABEL
}

pub fn close_all_info_windows<R: Runtime>(app: &AppHandle<R>) {
    for label in [ABOUT_LABEL, ACKNOWLEDGEMENTS_LABEL] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.close();
        }
    }
}

fn focus_or_open<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    hash: &str,
    title: String,
    size: (f64, f64),
) -> AppResult<()> {
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    let mut b = WebviewWindowBuilder::new(app, label, WebviewUrl::App(PathBuf::from(hash)))
        .title(title)
        .inner_size(size.0, size.1)
        .theme(Some(tauri::Theme::Light))
        .background_color(window_background())
        .focused(true);
    if label == ABOUT_LABEL {
        b = b.resizable(false).minimizable(false).maximizable(false);
    } else {
        b = b.resizable(true).min_inner_size(ACKNOWLEDGEMENTS_MIN_SIZE.0, ACKNOWLEDGEMENTS_MIN_SIZE.1);
    }
    let w = with_chrome(b, INFO_TRAFFIC_LIGHTS)
        .build()
        .map_err(|e| AppError::internal("Could not open the information window").with_detail(e.to_string()))?;
    setup(&w);
    Ok(())
}

/// Open (or focus) the About window (13A).
pub fn open_about_window<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    focus_or_open(app, ABOUT_LABEL, ABOUT_HASH, format!("About {}", product::NAME), ABOUT_DEFAULT_SIZE)
}

/// Open (or focus) the Acknowledgements window (13B).
pub fn open_acknowledgements_window<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    focus_or_open(
        app,
        ACKNOWLEDGEMENTS_LABEL,
        ACKNOWLEDGEMENTS_HASH,
        "Acknowledgements".into(),
        ACKNOWLEDGEMENTS_DEFAULT_SIZE,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_match_the_ui() {
        assert_eq!(preview_label("01JC8ZK6Q3MZ2T5YH0A1B2C3D1"), "preview-01JC8ZK6Q3MZ2T5YH0A1B2C3D1");
        assert_eq!(preview_label("a b/c"), "preview-a_b_c");
        assert!(is_preview_label("preview-x") && !is_preview_label("main"));
        assert_eq!(notes_label("01JC8ZK6Q3MZ2T5YH0A1B2C3D1"), "notes-01JC8ZK6Q3MZ2T5YH0A1B2C3D1");
        assert_eq!(notes_label("a b/c"), "notes-a_b_c");
        assert!(is_notes_label("notes-x") && !is_notes_label("preview-x"));
        assert!(is_info_label(ABOUT_LABEL) && is_info_label(ACKNOWLEDGEMENTS_LABEL));
        assert!(!is_info_label("main"));
        assert_eq!(ABOUT_HASH, "#about-window");
        assert_eq!(ACKNOWLEDGEMENTS_HASH, "#acknowledgements-window");
    }

    #[test]
    fn wayland_saves_and_restores_only_the_size() {
        let state = saved_frame(true, Some((100.0, 200.0)), (720.0, 900.0), Some(1.0));
        assert_eq!(state, PreviewWindowState { x: None, y: None, width: 720.0, height: 900.0, zoom: Some(1.0) });
        let restored = restored_frame(
            true,
            Some(PreviewWindowState { x: Some(100.0), y: Some(200.0), width: 800.0, height: 600.0, zoom: None }),
            |_| panic!("Wayland must not check screens"),
            || panic!("Wayland must restore the saved size"),
        );
        assert_eq!(restored, PreviewWindowState { x: None, y: None, width: 800.0, height: 600.0, zoom: None });
    }

    #[test]
    fn x11_keeps_the_window_position() {
        let state = saved_frame(false, Some((100.0, 200.0)), (720.0, 900.0), None);
        assert_eq!(
            state,
            PreviewWindowState { x: Some(100.0), y: Some(200.0), width: 720.0, height: 900.0, zoom: None }
        );
        let off_screen =
            PreviewWindowState { x: Some(-5000.0), y: Some(10.0), width: 720.0, height: 900.0, zoom: None };
        let default = PreviewWindowState { x: None, y: None, width: 720.0, height: 900.0, zoom: None };
        assert_eq!(restored_frame(false, Some(off_screen), |_| false, || default.clone()), default);
    }

    #[test]
    fn notes_window_hash() {
        let id: ProjectId = "01JC8ZK6Q3MZ2T5YH0A1B2C3D1".parse().unwrap();
        assert_eq!(super::notes_window_hash(id, None), "#notes-window=01JC8ZK6Q3MZ2T5YH0A1B2C3D1");
        assert_eq!(
            super::notes_window_hash(id, Some("01JC8ZQ4R7N2B5K9X3M6P1T0AA")),
            "#notes-window=01JC8ZK6Q3MZ2T5YH0A1B2C3D1&note=01JC8ZQ4R7N2B5K9X3M6P1T0AA"
        );
    }
}
