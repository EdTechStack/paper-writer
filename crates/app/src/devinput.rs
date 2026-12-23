//! Native input for end-to-end UI tests (deep-link screens such as `02A-e2e`).
//!
//! Synthetic DOM events cannot create a native text selection, so a test that
//! only dispatches `pointerdown`/`pointermove` never exercises what the user
//! does. `dev_native_drag` instead builds real `NSEvent`s (left mouse down,
//! dragged, up) and hands them to the window, exactly like AppKit does for a
//! trackpad drag: WebKit hit-tests, honours `user-select`, extends the
//! selection and fires the pointer events. Only available in `--screen` mode.

use tauri::{AppHandle, Manager};

/// A drag through `points` (CSS px in the main webview's viewport), optionally with ⌥ held.
pub fn drag(app: &AppHandle, points: Vec<[f64; 2]>, alt: bool) -> Result<(), String> {
    if points.len() < 2 {
        return Err("a drag needs at least two points".into());
    }
    let window = app.get_webview_window("main").ok_or("no main window")?;
    let n = points.len();
    for (i, p) in points.into_iter().enumerate() {
        let phase = if i == 0 {
            Phase::Down
        } else if i + 1 == n {
            Phase::Up
        } else {
            Phase::Dragged
        };
        let (tx, rx) = std::sync::mpsc::channel();
        window
            .with_webview(move |wv| {
                let _ = tx.send(post(&wv, p, phase, alt));
            })
            .map_err(|e| e.to_string())?;
        rx.recv_timeout(std::time::Duration::from_secs(5)).map_err(|e| e.to_string())??;
        // WebKit coalesces events that arrive in the same frame; space them like a real drag.
        std::thread::sleep(std::time::Duration::from_millis(24));
    }
    Ok(())
}

/// One real key press (macOS `NSEvent`) with the characters `text`, posted to
/// the main window. The probe types through this path so key handling runs like
/// a user's keyboard, not only a programmatic document change.
pub fn key(app: &AppHandle, text: &str) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("no main window")?;
    let (tx, rx) = std::sync::mpsc::channel();
    let text = text.to_string();
    window
        .with_webview(move |wv| {
            let _ = tx.send(post_key(&wv, &text));
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(std::time::Duration::from_secs(5)).map_err(|e| e.to_string())?
}

/// macOS virtual key code for ASCII characters the probe types (US layout).
#[cfg(target_os = "macos")]
fn key_code(text: &str) -> u16 {
    match text.chars().next() {
        Some(' ') => 49,
        Some('.') => 47,
        Some(',') => 43,
        Some('\'') => 39,
        Some('-') => 27,
        Some('a') => 0,
        Some('b') => 11,
        Some('c') => 8,
        Some('d') => 2,
        Some('e') => 14,
        Some('f') => 3,
        Some('g') => 5,
        Some('h') => 4,
        Some('i') => 34,
        Some('j') => 38,
        Some('k') => 40,
        Some('l') => 37,
        Some('m') => 46,
        Some('n') => 45,
        Some('o') => 31,
        Some('p') => 35,
        Some('q') => 12,
        Some('r') => 15,
        Some('s') => 1,
        Some('t') => 17,
        Some('u') => 32,
        Some('v') => 9,
        Some('w') => 13,
        Some('x') => 7,
        Some('y') => 16,
        Some('z') => 6,
        _ => 0,
    }
}

#[derive(Clone, Copy)]
enum Phase {
    Down,
    Dragged,
    Up,
}

#[cfg(target_os = "macos")]
fn post(wv: &tauri::webview::PlatformWebview, p: [f64; 2], phase: Phase, alt: bool) -> Result<(), String> {
    use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSView, NSWindow};
    use objc2_foundation::{NSPoint, NSProcessInfo};
    use objc2_web_kit::WKWebView;

    unsafe {
        let wk: &WKWebView = &*(wv.inner() as *const WKWebView);
        let window: &NSWindow = &*(wv.ns_window() as *const NSWindow);
        let view: &NSView = wk;
        // WebKit drops mouse events for a window that is not key (another app in front): bring it forward first.
        if matches!(phase, Phase::Down) && !window.isKeyWindow() {
            if let Some(mtm) = objc2::MainThreadMarker::new() {
                #[allow(deprecated)]
                objc2_app_kit::NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
            }
            window.makeKeyAndOrderFront(None);
        }
        let z = wk.pageZoom();
        let (x, y) = (p[0] * z, p[1] * z);
        let local = if view.isFlipped() { NSPoint::new(x, y) } else { NSPoint::new(x, view.bounds().size.height - y) };
        let at = view.convertPoint_toView(local, None);
        let kind = match phase {
            Phase::Down => NSEventType::LeftMouseDown,
            Phase::Dragged => NSEventType::LeftMouseDragged,
            Phase::Up => NSEventType::LeftMouseUp,
        };
        let flags = if alt { NSEventModifierFlags::Option } else { NSEventModifierFlags::empty() };
        let ev = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind,
            at,
            flags,
            NSProcessInfo::processInfo().systemUptime(),
            window.windowNumber(),
            None,
            0,
            1,
            if matches!(phase, Phase::Up) { 0.0 } else { 1.0 },
        )
        .ok_or("NSEvent creation failed")?;
        window.sendEvent(&ev);
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn post(_wv: &tauri::webview::PlatformWebview, _p: [f64; 2], _phase: Phase, _alt: bool) -> Result<(), String> {
    Err("native drags are only implemented on macOS".into())
}

#[cfg(target_os = "macos")]
fn post_key(wv: &tauri::webview::PlatformWebview, text: &str) -> Result<(), String> {
    use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSView, NSWindow};
    use objc2_foundation::{NSPoint, NSProcessInfo, NSString};
    use objc2_web_kit::WKWebView;

    unsafe {
        let wk: &WKWebView = &*(wv.inner() as *const WKWebView);
        let window: &NSWindow = &*(wv.ns_window() as *const NSWindow);
        let view: &NSView = wk;
        if !window.isKeyWindow() {
            if let Some(mtm) = objc2::MainThreadMarker::new() {
                #[allow(deprecated)]
                objc2_app_kit::NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
            }
            window.makeKeyAndOrderFront(None);
        }
        let _ = view;
        let chars = NSString::from_str(text);
        let code = key_code(text);
        for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
            let ev = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                kind,
                NSPoint::new(0.0, 0.0),
                NSEventModifierFlags::empty(),
                NSProcessInfo::processInfo().systemUptime(),
                window.windowNumber(),
                None,
                &chars,
                &chars,
                false,
                code,
            )
            .ok_or("NSEvent creation failed")?;
            window.sendEvent(&ev);
        }
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn post_key(_wv: &tauri::webview::PlatformWebview, _text: &str) -> Result<(), String> {
    Err("native keys are only implemented on macOS".into())
}
