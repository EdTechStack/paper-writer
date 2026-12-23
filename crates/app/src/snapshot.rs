//! Deterministic screenshots of the real app (overview §12), without needing the
//! macOS Screen Recording permission: WebKit renders the page into a PNG via
//! `WKWebView.takeSnapshot`. Native chrome (traffic lights) is not included.
//!
//! `paper-writer --screen 00B --snapshot .context/screens/00B.png` boots the demo
//! world at the 00B state, waits for the UI to call `dev_screen_ready`, writes the
//! PNG and quits. The page is laid out at the design's window size (1520×930 CSS px, see `SNAPSHOT_ZOOM`).

use std::path::PathBuf;
#[cfg(target_os = "macos")]
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, State, WebviewWindow};

use crate::state::AppState;

pub const DESIGN_WINDOW: (f64, f64) = (1520.0, 930.0);

/// Page zoom used in snapshot mode. macOS clamps windows to the screen, so we
/// lay out exactly 1520×930 CSS px inside a 1216×744 pt window (zoom 0.8). The
/// PNG is therefore 1.6× the design size on a Retina screen.
pub const SNAPSHOT_ZOOM: f64 = 0.8;

pub fn size_like_design(window: &WebviewWindow) {
    let (w, h) = DESIGN_WINDOW;
    let _ = window.set_min_size(None::<tauri::LogicalSize<f64>>);
    let _ = window.set_size(tauri::LogicalSize::new(w * SNAPSHOT_ZOOM, h * SNAPSHOT_ZOOM));
    let _ = window.set_zoom(SNAPSHOT_ZOOM);
}

/// Take a snapshot of `window`'s webview and write it to `out` as PNG.
pub fn capture(window: &WebviewWindow, out: PathBuf, done: impl FnOnce(Result<PathBuf, String>) + Send + 'static) {
    #[cfg(target_os = "macos")]
    {
        type Done = Arc<Mutex<Option<Box<dyn FnOnce(Result<PathBuf, String>) + Send>>>>;
        fn finish(done: &Done, result: Result<PathBuf, String>) {
            if let Some(cb) = done.lock().ok().and_then(|mut d| d.take()) {
                cb(result);
            }
        }
        let done: Done = Arc::new(Mutex::new(Some(Box::new(done))));
        let pending = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let out_cb = out.clone();
        let done_cb = done.clone();
        let pending_cb = pending.clone();
        let res = window.with_webview(move |wv| unsafe {
            use block2::RcBlock;
            use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
            use objc2_foundation::{MainThreadMarker, NSDictionary, NSError};
            use objc2_web_kit::{WKSnapshotConfiguration, WKWebView};

            let wk: &WKWebView = &*(wv.inner() as *const WKWebView);
            // Do not wait for the next presentation: an occluded/zoomed window can
            // never deliver one, and the capture then hangs (01D).
            let config = WKSnapshotConfiguration::new(MainThreadMarker::new_unchecked());
            config.setAfterScreenUpdates(false);
            let block = RcBlock::new(move |img: *mut NSImage, err: *mut NSError| {
                let result = (|| {
                    if img.is_null() {
                        let msg = if err.is_null() {
                            "no image".to_string()
                        } else {
                            (*err).localizedDescription().to_string()
                        };
                        return Err(format!("snapshot failed: {msg}"));
                    }
                    let tiff = (*img).TIFFRepresentation().ok_or("no TIFF representation")?;
                    let rep = NSBitmapImageRep::imageRepWithData(&tiff).ok_or("no bitmap rep")?;
                    let png = rep
                        .representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
                        .ok_or("PNG encoding failed")?;
                    if let Some(dir) = out_cb.parent() {
                        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                    }
                    std::fs::write(&out_cb, png.to_vec()).map_err(|e| e.to_string())?;
                    Ok(out_cb.clone())
                })();
                pending_cb.store(false, std::sync::atomic::Ordering::SeqCst);
                finish(&done_cb, result.map_err(|e: String| e));
            });
            wk.takeSnapshotWithConfiguration_completionHandler(Some(&config), &block);
        });
        if let Err(e) = res {
            tracing::error!("with_webview failed: {e}");
        }
        // WebKit sometimes never calls back at all (no error, no image). Draw the
        // view's layer instead after a few seconds so a screen cannot hang the run.
        let window = window.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(4));
            if !pending.swap(false, std::sync::atomic::Ordering::SeqCst) {
                return;
            }
            tracing::warn!("snapshot: WebKit did not call back; drawing the view directly");
            let out = out.clone();
            let done_cb = done.clone();
            let r = window.with_webview(move |wv| {
                let result = cache_display(wv.inner(), &out);
                finish(&done_cb, result);
            });
            if let Err(e) = r {
                finish(&done, Err(format!("with_webview failed: {e}")));
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, out);
        done(Err("snapshots are only implemented on macOS".into()));
    }
}

/// Synchronous fallback: draw the webview's layer into a bitmap and encode it.
#[cfg(target_os = "macos")]
fn cache_display(view: *mut std::ffi::c_void, out: &std::path::Path) -> Result<PathBuf, String> {
    unsafe {
        use objc2_app_kit::{NSBitmapImageFileType, NSView};
        use objc2_foundation::NSDictionary;
        let view: &NSView = &*(view as *const NSView);
        let bounds = view.bounds();
        let rep = view.bitmapImageRepForCachingDisplayInRect(bounds).ok_or("no bitmap rep")?;
        view.cacheDisplayInRect_toBitmapImageRep(bounds, &rep);
        let png = rep
            .representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
            .ok_or("PNG encoding failed")?;
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(out, png.to_vec()).map_err(|e| e.to_string())?;
        Ok(out.to_path_buf())
    }
}

/// Called once the UI reports the requested screen is fully rendered.
pub fn capture_and_exit(app: &AppHandle, out: PathBuf) {
    if CAPTURING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let Some(window) = app.get_webview_window("main") else { return };
    let app = app.clone();
    // Let springs settle and images decode.
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1200));
        tracing::info!("snapshot: capturing");
        let app2 = app.clone();
        capture(&window, out, move |r| {
            match r {
                Ok(p) => println!("snapshot: {}", p.display()),
                Err(e) => eprintln!("{e}"),
            }
            app2.exit(0);
        });
    });
}

static CAPTURING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Seconds to wait for `dev_screen_ready` before capturing anyway.
pub const READY_TIMEOUT_SECS: u64 = 45;

/// Safety net: if the UI never reports ready (a bug in a screen's readiness
/// gate), capture what is on screen after `READY_TIMEOUT_SECS` and say so,
/// instead of hanging the snapshot run.
pub fn arm_timeout(app: &AppHandle, out: PathBuf) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(READY_TIMEOUT_SECS));
        if !CAPTURING.load(std::sync::atomic::Ordering::SeqCst) {
            eprintln!("snapshot: screen never called devScreenReady within {READY_TIMEOUT_SECS}s; capturing anyway");
            capture_and_exit(&app, out);
        }
    });
}

// ── Automated accessibility (scripts/screens.sh --a11y) ─────────────────────
//
// The UI runs axe-core and dumps WebKit's computed accessibility tree after the
// screen is ready, then hands the JSON here. `scripts/screens.sh --a11y` sets
// `TW_A11Y_OUT` per screen; without it the UI skips the (slow) check entirely.

fn a11y_out() -> Option<PathBuf> {
    std::env::var_os("TW_A11Y_OUT").map(PathBuf::from).filter(|p| !p.as_os_str().is_empty())
}

/// Where the harness wants the accessibility report, or `None` (no a11y run).
#[tauri::command]
#[specta::specta]
pub async fn dev_a11y_target(state: State<'_, AppState>) -> tw_core::AppResult<Option<String>> {
    if state.cli.screen.is_none() {
        return Ok(None);
    }
    Ok(a11y_out().map(|p| p.display().to_string()))
}

/// Write the axe + accessibility-tree JSON collected by `ui/src/dev/a11y.ts`.
#[tauri::command]
#[specta::specta]
pub async fn dev_a11y_report(json: String) -> tw_core::AppResult<String> {
    let out = a11y_out().ok_or_else(|| tw_core::AppError::invalid("TW_A11Y_OUT is not set"))?;
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Temp file + rename: a half-written report must never look valid.
    let tmp = out.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, &out)?;
    println!("a11y: {}", out.display());
    Ok(out.display().to_string())
}
