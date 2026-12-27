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

/// One real key press (macOS `NSEvent`) posted to the main window through
/// `NSApplication::sendEvent`, so the menu behaves like a user's keyboard. The text is
/// either a key chord (`mod+e`, `mod+shift+e`, `alt+left`) or plain typed characters.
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

/// macOS virtual key code for ASCII characters (US layout).
#[cfg(target_os = "macos")]
fn key_code(text: &str) -> Option<u16> {
    let code = match text.chars().next()?.to_ascii_lowercase() {
        ' ' => 49,
        '.' => 47,
        ',' => 43,
        '\'' => 39,
        '-' => 27,
        '=' => 24,
        '[' => 33,
        ']' => 30,
        '\\' => 42,
        ';' => 41,
        '/' => 44,
        '`' => 50,
        '1' => 18,
        '2' => 19,
        '3' => 20,
        '4' => 21,
        '5' => 23,
        '6' => 22,
        '7' => 26,
        '8' => 28,
        '9' => 25,
        '0' => 29,
        'a' => 0,
        'b' => 11,
        'c' => 8,
        'd' => 2,
        'e' => 14,
        'f' => 3,
        'g' => 5,
        'h' => 4,
        'i' => 34,
        'j' => 38,
        'k' => 40,
        'l' => 37,
        'm' => 46,
        'n' => 45,
        'o' => 31,
        'p' => 35,
        'q' => 12,
        'r' => 15,
        's' => 1,
        't' => 17,
        'u' => 32,
        'v' => 9,
        'w' => 13,
        'x' => 7,
        'y' => 16,
        'z' => 6,
        _ => return None,
    };
    Some(code)
}

#[cfg(target_os = "macos")]
fn named_key_code(code: &str) -> Option<u16> {
    let code = match code {
        "ArrowLeft" => 123,
        "ArrowRight" => 124,
        "ArrowDown" => 125,
        "ArrowUp" => 126,
        "Space" => 49,
        "Enter" => 36,
        "Tab" => 48,
        "Escape" => 53,
        "Backspace" => 51,
        "Delete" => 117,
        "Home" => 115,
        "End" => 119,
        "PageUp" => 116,
        "PageDown" => 121,
        "Insert" => 114,
        "F1" => 122,
        "F2" => 120,
        "F3" => 99,
        "F4" => 118,
        "F5" => 96,
        "F6" => 97,
        "F7" => 98,
        "F8" => 100,
        "F9" => 101,
        "F10" => 109,
        "F11" => 103,
        "F12" => 111,
        "F13" => 105,
        "F14" => 107,
        "F15" => 113,
        "F16" => 106,
        "F17" => 64,
        "F18" => 79,
        "F19" => 80,
        "F20" => 90,
        "Numpad0" => 82,
        "Numpad1" => 83,
        "Numpad2" => 84,
        "Numpad3" => 85,
        "Numpad4" => 86,
        "Numpad5" => 87,
        "Numpad6" => 88,
        "Numpad7" => 89,
        "Numpad8" => 91,
        "Numpad9" => 92,
        "NumpadAdd" => 69,
        "NumpadSubtract" => 78,
        "NumpadMultiply" => 67,
        "NumpadDivide" => 75,
        "NumpadDecimal" => 65,
        "NumpadEnter" => 76,
        "NumpadEqual" => 81,
        _ => return None,
    };
    Some(code)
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
    use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSView, NSWindow};
    use objc2_foundation::{NSPoint, NSProcessInfo, NSString};
    use objc2_web_kit::WKWebView;
    use tw_core::settings::{KeyToken, parse_key_text};

    fn shifted_char(c: char) -> char {
        match c {
            '[' => '{',
            ']' => '}',
            '\\' => '|',
            ';' => ':',
            '\'' => '"',
            ',' => '<',
            '.' => '>',
            '/' => '?',
            '-' => '_',
            '=' => '+',
            '`' => '~',
            '1' => '!',
            '2' => '@',
            '3' => '#',
            '4' => '$',
            '5' => '%',
            '6' => '^',
            '7' => '&',
            '8' => '*',
            '9' => '(',
            '0' => ')',
            other => other,
        }
    }

    fn parse_press(text: &str) -> Result<(String, String, u16, NSEventModifierFlags), String> {
        let chord = match parse_key_text(text) {
            Ok(chord) => chord,
            Err(e) if text.contains('+') => return Err(e),
            Err(_) => {
                let code = key_code(text).ok_or_else(|| format!("no key code for `{text}`"))?;
                return Ok((text.to_string(), text.to_string(), code, NSEventModifierFlags::empty()));
            }
        };
        let mut flags = NSEventModifierFlags::empty();
        if chord.mods.mod_key {
            flags |= NSEventModifierFlags::Command;
        }
        if chord.mods.alt {
            flags |= NSEventModifierFlags::Option;
        }
        if chord.mods.shift {
            flags |= NSEventModifierFlags::Shift;
        }
        if chord.mods.ctrl {
            flags |= NSEventModifierFlags::Control;
        }
        let (chars, code) = match &chord.key {
            KeyToken::Char(c) => {
                let c = if chord.mods.shift { shifted_char(*c) } else { *c };
                let c = if chord.mods.shift && c.is_ascii_lowercase() { c.to_ascii_uppercase() } else { c };
                let code = key_code(&c.to_string()).or_else(|| key_code(&c.to_ascii_lowercase().to_string()));
                (c.to_string(), code)
            }
            KeyToken::Named(name) => {
                let chars = match *name {
                    "Space" => " ".to_string(),
                    "Enter" => "\r".to_string(),
                    "Tab" => "\t".to_string(),
                    "Escape" => "\u{1b}".to_string(),
                    "Backspace" => "\u{8}".to_string(),
                    _ => String::new(),
                };
                (chars, named_key_code(name))
            }
        };
        let code = code.ok_or_else(|| format!("no key code for `{text}`"))?;
        Ok((chars.clone(), chars, code, flags))
    }

    let (chars, ignoring, code, flags) = parse_press(text)?;
    unsafe {
        let wk: &WKWebView = &*(wv.inner() as *const WKWebView);
        let window: &NSWindow = &*(wv.ns_window() as *const NSWindow);
        let view: &NSView = wk;
        let _ = view;
        let mtm = objc2::MainThreadMarker::new().ok_or("not on the main thread")?;
        let nsapp = NSApplication::sharedApplication(mtm);
        if !window.isKeyWindow() {
            #[allow(deprecated)]
            nsapp.activateIgnoringOtherApps(true);
            window.makeKeyAndOrderFront(None);
        }
        let chars = NSString::from_str(&chars);
        let ignoring = NSString::from_str(&ignoring);
        for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
            let ev = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                kind,
                NSPoint::new(0.0, 0.0),
                flags,
                NSProcessInfo::processInfo().systemUptime(),
                window.windowNumber(),
                None,
                &chars,
                &ignoring,
                false,
                code,
            )
            .ok_or("NSEvent creation failed")?;
            nsapp.sendEvent(&ev);
        }
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn post_key(_wv: &tauri::webview::PlatformWebview, _text: &str) -> Result<(), String> {
    Err("native keys are only implemented on macOS".into())
}
