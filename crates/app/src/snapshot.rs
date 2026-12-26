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

/// Zoom that lays the design out inside `width`×`height` logical pixels without
/// exceeding `max` (never below 0.2: tiny screens still get a readable picture).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn fit_zoom(width: f64, height: f64, max: f64) -> f64 {
    if width <= 0.0 || height <= 0.0 {
        return max;
    }
    ((width / DESIGN_WINDOW.0).min(height / DESIGN_WINDOW.1)).clamp(0.2, max)
}

/// Page zoom used in snapshot mode. macOS clamps windows to the screen, so we
/// lay out exactly 1520×930 CSS px inside a 1216×744 pt window (zoom 0.8). The
/// PNG is therefore 1.6× the design size on a Retina screen.
pub const SNAPSHOT_ZOOM: f64 = 0.8;

pub fn size_like_design(window: &WebviewWindow) {
    let (w, h) = DESIGN_WINDOW;
    let _ = window.set_min_size(None::<tauri::LogicalSize<f64>>);
    let _ = window.set_size(tauri::LogicalSize::new(w * SNAPSHOT_ZOOM, h * SNAPSHOT_ZOOM));
    let _ = window.set_zoom(SNAPSHOT_ZOOM);
    #[cfg(windows)]
    webview2::size_like_design(window);
    #[cfg(target_os = "linux")]
    webkitgtk::size_like_design(window);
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
    #[cfg(windows)]
    webview2::capture(window, out, done);
    #[cfg(target_os = "linux")]
    webkitgtk::capture(window, out, done);
    #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
    {
        let _ = (window, out);
        done(Err("snapshots are only implemented on macOS, Windows and Linux".into()));
    }
}

/// WebView2: the DevTools protocol lays the page out at the design size and renders it,
/// whatever the size of the screen (CI runners have 1024×768, and Windows clamps windows to it).
#[cfg(windows)]
mod webview2 {
    use std::path::{Path, PathBuf};
    use std::sync::mpsc;
    use std::time::Duration;

    use base64::Engine as _;
    use tauri::WebviewWindow;
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows::core::HSTRING;

    use super::DESIGN_WINDOW;

    /// PNG pixels per CSS pixel, the same as the macOS snapshot on a Retina screen.
    const SCALE: f64 = 1.6;

    /// Call a DevTools method; `reply` gets the JSON result (or the error) once.
    fn call(
        window: &WebviewWindow,
        method: &'static str,
        params: String,
        reply: impl FnOnce(Result<String, String>) + Send + 'static,
    ) -> Result<(), String> {
        window
            .with_webview(move |wv| {
                let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, json| {
                    reply(status.map(|()| json).map_err(|e| format!("{method}: {e}")));
                    Ok(())
                }));
                // A failed call never reaches the handler; the caller's timeout reports it.
                let sent = unsafe {
                    wv.controller().CoreWebView2().and_then(|w| {
                        w.CallDevToolsProtocolMethod(&HSTRING::from(method), &HSTRING::from(params), &handler)
                    })
                };
                if let Err(e) = sent {
                    tracing::error!("{method} failed: {e}");
                }
            })
            .map_err(|e| format!("with_webview failed: {e}"))
    }

    pub fn size_like_design(window: &WebviewWindow) {
        // The page zoom belongs to the macOS window trick; here the viewport itself is overridden.
        let _ = window.set_zoom(1.0);
        let (w, h) = DESIGN_WINDOW;
        let metrics = format!(r#"{{"width":{w},"height":{h},"deviceScaleFactor":{SCALE},"mobile":false}}"#);
        let sent = call(window, "Emulation.setDeviceMetricsOverride", metrics, |r| {
            if let Err(e) = r {
                tracing::error!("snapshot size: {e}");
            }
        });
        if let Err(e) = sent {
            tracing::error!("snapshot size: {e}");
        }
    }

    pub fn capture(window: &WebviewWindow, out: PathBuf, done: impl FnOnce(Result<PathBuf, String>) + Send + 'static) {
        let window = window.clone();
        // Wait off the main thread: the reply arrives on it.
        std::thread::spawn(move || {
            let (tx, rx) = mpsc::channel();
            let result = call(&window, "Page.captureScreenshot", r#"{"format":"png"}"#.into(), move |r| {
                let _ = tx.send(r);
            })
            .and_then(|()| {
                rx.recv_timeout(Duration::from_secs(20))
                    .map_err(|_| "snapshot failed: WebView2 did not answer".to_string())?
            })
            .and_then(|json| write_png(&json, &out));
            done(result.map(|()| out));
        });
    }

    fn write_png(json: &str, out: &Path) -> Result<(), String> {
        let reply: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let data = reply["data"].as_str().ok_or("snapshot failed: no image data")?;
        let png = base64::engine::general_purpose::STANDARD.decode(data).map_err(|e| e.to_string())?;
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(out, png).map_err(|e| e.to_string())
    }
}

/// WebKitGTK (WebKit2GTK 4.1): `webkit_web_view_get_snapshot` renders the page offscreen,
/// independent of the X server, and returns a cairo image surface. The window is sized to
/// fit the Xvfb screen (1520×930 CSS px at 1x when it fits, smaller zoom when not); the
/// webview zoom is recomputed from the window's real allocation so the page always lays
/// out at exactly 1520×930 CSS px, and the surface is cropped to that rectangle.
#[cfg(target_os = "linux")]
mod webkitgtk {
    use std::path::{Path, PathBuf};
    use std::sync::mpsc;
    use std::time::Duration;

    use cairo::{Context, Format, ImageSurface};
    use tauri::WebviewWindow;
    use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};

    use super::DESIGN_WINDOW;

    /// Preferred Linux zoom: 1 CSS px = 1 physical px on a 1x Xvfb screen.
    const PREFERRED_ZOOM: f64 = 1.0;

    /// Pictures only: WebKitGTK paints overlay scrollbars into a snapshot even
    /// when live they are faded out, and a scroll list's bar runs over an open
    /// sheet. Hide every scrollbar by clipping scroll containers (keeping their
    /// scroll offsets) while the picture is taken; live windows keep their
    /// overlay bars (shown while scrolling).
    pub(super) const HIDE_SCROLLBARS_JS: &str = r#"(() => {
      if (window.__twSnapScroll) return;
      window.__twSnapScroll = true;
      const saved = [];
      for (const el of document.querySelectorAll('*')) {
        const cs = getComputedStyle(el);
        if (!/auto|scroll/.test(cs.overflowY) && !/auto|scroll/.test(cs.overflowX)) continue;
        saved.push([el, el.scrollTop, el.scrollLeft]);
        el.style.setProperty('overflow', 'hidden', 'important');
      }
      for (const [el, top, left] of saved) {
        el.scrollTop = top;
        el.scrollLeft = left;
      }
    })()"#;

    pub fn size_like_design(window: &WebviewWindow) {
        let (w, h) = DESIGN_WINDOW;
        let mut zoom = PREFERRED_ZOOM;
        if let Some(m) = window.current_monitor().ok().flatten() {
            let size = m.size().to_logical::<f64>(m.scale_factor());
            // Leave a pixel for the window manager's frame check.
            zoom = super::fit_zoom((size.width - 1.0).max(1.0), (size.height - 1.0).max(1.0), PREFERRED_ZOOM);
        }
        let _ = window.set_size(tauri::LogicalSize::new((w * zoom).floor().max(1.0), (h * zoom).floor().max(1.0)));
        let _ = window.set_zoom(zoom);
    }

    pub fn capture(window: &WebviewWindow, out: PathBuf, done: impl FnOnce(Result<PathBuf, String>) + Send + 'static) {
        let window = window.clone();
        let scale = window.scale_factor().unwrap_or(1.0);
        // Wait off the main thread: WebKit answers on the GLib main context.
        std::thread::spawn(move || {
            let (tx, rx) = mpsc::channel();
            let (tx_cb, out_cb) = (tx.clone(), out.clone());
            let (w, h) = DESIGN_WINDOW;
            let (vw, vh) = match window.inner_size() {
                Ok(s) => {
                    let l = s.to_logical::<f64>(scale);
                    (l.width, l.height)
                }
                Err(_) => (w, h),
            };
            let sent = window.with_webview(move |wv| {
                let view = wv.inner();
                // Fit the CSS viewport to the window the WM actually gave us. If it was
                // clamped to a smaller screen, a smaller zoom still lays out 1520×930 CSS px.
                let zoom = super::fit_zoom(vw, vh, PREFERRED_ZOOM);
                view.set_zoom_level(zoom);
                webkit2gtk::glib::timeout_add_local_once(Duration::from_millis(250), move || {
                    view.snapshot(
                        SnapshotRegion::FullDocument,
                        SnapshotOptions::NONE,
                        None::<&webkit2gtk::gio::Cancellable>,
                        move |res| {
                            let result = match res {
                                Ok(surface) => write_png(&surface, zoom, scale, &out_cb),
                                Err(e) => Err(format!("snapshot failed: {e}")),
                            };
                            let _ = tx_cb.send(result);
                        },
                    );
                });
            });
            if let Err(e) = sent {
                let _ = tx.send(Err(format!("with_webview failed: {e}")));
            }
            let result = rx
                .recv_timeout(Duration::from_secs(25))
                .map_err(|_| "snapshot failed: WebKitGTK did not answer".to_string())
                .and_then(|r| r);
            done(result);
        });
    }

    fn surface_size(surface: &cairo::Surface) -> (i32, i32) {
        // SAFETY: WebKit returns a cairo image surface; the getters only read its fields.
        unsafe {
            (
                cairo::ffi::cairo_image_surface_get_width(surface.to_raw_none()),
                cairo::ffi::cairo_image_surface_get_height(surface.to_raw_none()),
            )
        }
    }

    fn write_png(surface: &cairo::Surface, zoom: f64, scale: f64, out: &Path) -> Result<PathBuf, String> {
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let (w, h) = DESIGN_WINDOW;
        let (sw, sh) = surface_size(surface);
        let want_w = ((w * zoom * scale).round() as i32).clamp(1, sw.max(1));
        let want_h = ((h * zoom * scale).round() as i32).clamp(1, sh.max(1));
        let mut file = std::fs::File::create(out).map_err(|e| e.to_string())?;
        if sw > 0 && sh > 0 && (want_w < sw || want_h < sh) {
            // The viewport was larger than the design in one direction: keep the top-left
            // 1520×930 CSS px rectangle like the Mac/Windows pictures.
            let dst = ImageSurface::create(Format::Rgb24, want_w, want_h).map_err(|e| e.to_string())?;
            let ctx = Context::new(&dst).map_err(|e| e.to_string())?;
            ctx.set_source_surface(surface, 0.0, 0.0).map_err(|e| e.to_string())?;
            ctx.paint().map_err(|e| e.to_string())?;
            drop(ctx);
            dst.write_to_png(&mut file).map_err(|e| e.to_string())?;
        } else {
            surface.write_to_png(&mut file).map_err(|e| e.to_string())?;
        }
        Ok(out.to_path_buf())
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
    // Linux pictures: hide overlay scrollbars 1.2 s before the capture.
    #[cfg(target_os = "linux")]
    if let Err(e) = window.eval(webkitgtk::HIDE_SCROLLBARS_JS) {
        tracing::warn!("snapshot: hiding scrollbars failed: {e}");
    }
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
    tw_core::fsutil::rename(&tmp, &out)?;
    println!("a11y: {}", out.display());
    Ok(out.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::fit_zoom;

    #[test]
    fn fit_zoom_scales_to_smaller_screens_and_never_exceeds_the_cap() {
        assert_eq!(fit_zoom(1919.0, 1199.0, 1.0), 1.0);
        assert!((fit_zoom(1023.0, 767.0, 1.0) - 1023.0 / 1520.0).abs() < 1e-9);
        assert!((fit_zoom(1279.0, 1023.0, 1.0) - 1279.0 / 1520.0).abs() < 1e-9);
        assert_eq!(fit_zoom(0.0, 0.0, 1.0), 1.0);
        assert_eq!(fit_zoom(10.0, 10.0, 1.0), 0.2);
    }
}
