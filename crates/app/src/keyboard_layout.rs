//! The labels and the shape of the user's keyboard, asked from the system (Issue 13 §3). WebKit
//! can't tell the page (`getLayoutMap` was declined).
//!
//! Pure tables live in this module so they are tested on every system; the small system
//! calls are behind `cfg(target_os)` and never run for `--screen` (fixed German ISO).

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::AppResult;

use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum LayoutSource {
    /// Asked from the system.
    System,
    /// The system can't say (some Wayland or remote setups): US labels.
    Fallback,
    /// `--screen`: always the same German keyboard, so pictures are equal on every computer.
    Fixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum KeyboardShape {
    Ansi,
    Iso,
    Jis,
}

/// One key that types a sign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct LayoutKey {
    /// Physical key as `KeyboardEvent.code` names it (`KeyZ`, `BracketLeft`).
    pub code: String,
    /// What it types alone (`y` on a German keyboard for `KeyZ`).
    pub label: String,
    /// What it types with Shift.
    pub shifted: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct KeyboardLayout {
    pub source: LayoutSource,
    pub shape: KeyboardShape,
    /// The printable main-block keys in keyboard reading order (row by row, no number
    /// block). ANSI rows: 13, 13 (Backslash last), 11, 10, then Space. ISO rows: 13, 12,
    /// 12 (Backslash after Quote), 11 (extra key first), then Space. JIS: the keys we
    /// have, in the same reading order as ISO. On a Mac ISO keyboard WebKit names the
    /// top-left key `IntlBackslash` and the key beside Shift `Backquote`; on Windows and
    /// Linux it is the other way round. The fixed German layout uses the PC codes.
    pub keys: Vec<LayoutKey>,
}

// ── Pure mapping tables ─────────────────────────────────────────────────────

const US_KEYS: &[(&str, &str, &str)] = &[
    ("Backquote", "`", "~"),
    ("Digit1", "1", "!"),
    ("Digit2", "2", "@"),
    ("Digit3", "3", "#"),
    ("Digit4", "4", "$"),
    ("Digit5", "5", "%"),
    ("Digit6", "6", "^"),
    ("Digit7", "7", "&"),
    ("Digit8", "8", "*"),
    ("Digit9", "9", "("),
    ("Digit0", "0", ")"),
    ("Minus", "-", "_"),
    ("Equal", "=", "+"),
    ("KeyQ", "q", "Q"),
    ("KeyW", "w", "W"),
    ("KeyE", "e", "E"),
    ("KeyR", "r", "R"),
    ("KeyT", "t", "T"),
    ("KeyY", "y", "Y"),
    ("KeyU", "u", "U"),
    ("KeyI", "i", "I"),
    ("KeyO", "o", "O"),
    ("KeyP", "p", "P"),
    ("BracketLeft", "[", "{"),
    ("BracketRight", "]", "}"),
    ("Backslash", "\\", "|"),
    ("KeyA", "a", "A"),
    ("KeyS", "s", "S"),
    ("KeyD", "d", "D"),
    ("KeyF", "f", "F"),
    ("KeyG", "g", "G"),
    ("KeyH", "h", "H"),
    ("KeyJ", "j", "J"),
    ("KeyK", "k", "K"),
    ("KeyL", "l", "L"),
    ("Semicolon", ";", ":"),
    ("Quote", "'", "\""),
    ("KeyZ", "z", "Z"),
    ("KeyX", "x", "X"),
    ("KeyC", "c", "C"),
    ("KeyV", "v", "V"),
    ("KeyB", "b", "B"),
    ("KeyN", "n", "N"),
    ("KeyM", "m", "M"),
    ("Comma", ",", "<"),
    ("Period", ".", ">"),
    ("Slash", "/", "?"),
    ("Space", " ", " "),
];

/// German QWERTZ (ABC-QWERTZ on the Mac), with PC key codes: the key left of 1 is
/// `Backquote` (`^`/`°`), the key beside Shift is `IntlBackslash` (`<`/`>`). Physical
/// `KeyY` prints z and `KeyZ` prints y.
const DE_KEYS: &[(&str, &str, &str)] = &[
    ("Backquote", "^", "°"),
    ("Digit1", "1", "!"),
    ("Digit2", "2", "\""),
    ("Digit3", "3", "§"),
    ("Digit4", "4", "$"),
    ("Digit5", "5", "%"),
    ("Digit6", "6", "&"),
    ("Digit7", "7", "/"),
    ("Digit8", "8", "("),
    ("Digit9", "9", ")"),
    ("Digit0", "0", "="),
    ("Minus", "ß", "?"),
    ("Equal", "´", "`"),
    ("KeyQ", "q", "Q"),
    ("KeyW", "w", "W"),
    ("KeyE", "e", "E"),
    ("KeyR", "r", "R"),
    ("KeyT", "t", "T"),
    ("KeyY", "z", "Z"),
    ("KeyU", "u", "U"),
    ("KeyI", "i", "I"),
    ("KeyO", "o", "O"),
    ("KeyP", "p", "P"),
    ("BracketLeft", "ü", "Ü"),
    ("BracketRight", "+", "*"),
    ("Backslash", "#", "'"),
    ("KeyA", "a", "A"),
    ("KeyS", "s", "S"),
    ("KeyD", "d", "D"),
    ("KeyF", "f", "F"),
    ("KeyG", "g", "G"),
    ("KeyH", "h", "H"),
    ("KeyJ", "j", "J"),
    ("KeyK", "k", "K"),
    ("KeyL", "l", "L"),
    ("Semicolon", "ö", "Ö"),
    ("Quote", "ä", "Ä"),
    ("IntlBackslash", "<", ">"),
    ("KeyZ", "y", "Y"),
    ("KeyX", "x", "X"),
    ("KeyC", "c", "C"),
    ("KeyV", "v", "V"),
    ("KeyB", "b", "B"),
    ("KeyN", "n", "N"),
    ("KeyM", "m", "M"),
    ("Comma", ",", ";"),
    ("Period", ".", ":"),
    ("Slash", "-", "_"),
    ("Space", " ", " "),
];

/// Printable main-block key codes in reading order with PC key codes (no number block).
pub fn key_codes(shape: KeyboardShape) -> Vec<&'static str> {
    let mut codes = vec![
        "Backquote",
        "Digit1",
        "Digit2",
        "Digit3",
        "Digit4",
        "Digit5",
        "Digit6",
        "Digit7",
        "Digit8",
        "Digit9",
        "Digit0",
        "Minus",
        "Equal",
        "KeyQ",
        "KeyW",
        "KeyE",
        "KeyR",
        "KeyT",
        "KeyY",
        "KeyU",
        "KeyI",
        "KeyO",
        "KeyP",
        "BracketLeft",
        "BracketRight",
    ];
    match shape {
        KeyboardShape::Ansi => {
            codes.push("Backslash");
            codes.extend([
                "KeyA",
                "KeyS",
                "KeyD",
                "KeyF",
                "KeyG",
                "KeyH",
                "KeyJ",
                "KeyK",
                "KeyL",
                "Semicolon",
                "Quote",
            ]);
            codes.extend(["KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM", "Comma", "Period", "Slash"]);
        }
        KeyboardShape::Iso | KeyboardShape::Jis => {
            codes.extend([
                "KeyA",
                "KeyS",
                "KeyD",
                "KeyF",
                "KeyG",
                "KeyH",
                "KeyJ",
                "KeyK",
                "KeyL",
                "Semicolon",
                "Quote",
                "Backslash",
            ]);
            codes.extend([
                "IntlBackslash",
                "KeyZ",
                "KeyX",
                "KeyC",
                "KeyV",
                "KeyB",
                "KeyN",
                "KeyM",
                "Comma",
                "Period",
                "Slash",
            ]);
        }
    }
    codes.push("Space");
    codes
}

/// The list the system call fills: Mac ISO keyboards swap the two WebKit code names
/// (`IntlBackslash` top-left, `Backquote` beside Shift); PC systems keep `key_codes`.
pub fn system_key_codes_for(shape: KeyboardShape, mac: bool) -> Vec<&'static str> {
    let codes = key_codes(shape);
    if mac && shape == KeyboardShape::Iso {
        return codes
            .into_iter()
            .map(|code| match code {
                "Backquote" => "IntlBackslash",
                "IntlBackslash" => "Backquote",
                other => other,
            })
            .collect();
    }
    codes
}

fn system_key_codes(shape: KeyboardShape) -> Vec<&'static str> {
    system_key_codes_for(shape, cfg!(target_os = "macos"))
}

fn us_label(code: &str) -> Option<(&'static str, &'static str)> {
    if code == "IntlBackslash" {
        return Some(("<", ">"));
    }
    US_KEYS.iter().find(|(c, _, _)| *c == code).map(|(_, a, b)| (*a, *b))
}

fn layout_from_table(source: LayoutSource, shape: KeyboardShape, table: &[(&str, &str, &str)]) -> KeyboardLayout {
    let keys = key_codes(shape)
        .into_iter()
        .map(|code| {
            let entry = table.iter().find(|(c, _, _)| *c == code).map(|(_, a, b)| (*a, *b)).or_else(|| us_label(code));
            let (label, shifted) = entry.unwrap_or(("", ""));
            LayoutKey { code: code.into(), label: label.into(), shifted: shifted.into() }
        })
        .collect();
    KeyboardLayout { source, shape, keys }
}

/// One system translation per physical key: `(code, label, shifted)`.
fn assemble_layout(
    source: LayoutSource,
    shape: KeyboardShape,
    translated: &[(String, String, String)],
) -> KeyboardLayout {
    let keys = system_key_codes(shape)
        .into_iter()
        .map(|code| {
            let found =
                translated.iter().find(|(c, _, _)| c == code).filter(|(_, a, b)| !a.is_empty() || !b.is_empty());
            let (label, shifted) = match found {
                Some((_, a, b)) => (a.clone(), b.clone()),
                None => us_label(code).map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or_default(),
            };
            LayoutKey { code: code.into(), label, shifted }
        })
        .collect();
    KeyboardLayout { source, shape, keys }
}

pub fn fallback_layout() -> KeyboardLayout {
    layout_from_table(LayoutSource::Fallback, KeyboardShape::Ansi, US_KEYS)
}

pub fn fixed_layout() -> KeyboardLayout {
    layout_from_table(LayoutSource::Fixed, KeyboardShape::Iso, DE_KEYS)
}

/// Mac `KBGetLayoutType` fourcc (`'ANSI'`, `'ISO '`, `'JIS '`).
pub fn shape_from_mac_type(value: u32) -> KeyboardShape {
    match value {
        0x414E_5349 => KeyboardShape::Ansi,
        0x4953_4F20 => KeyboardShape::Iso,
        0x4A49_5320 => KeyboardShape::Jis,
        _ => KeyboardShape::Ansi,
    }
}

/// Windows HKL low word is the language id (`0x0407` German, `0x0409` US English,
/// `0x0411` Japanese). European layouts are ISO, the US and non-European ones ANSI.
pub fn shape_from_langid(langid: u16) -> KeyboardShape {
    let primary = langid & 0x03FF;
    if primary == 0x11 {
        return KeyboardShape::Jis;
    }
    if primary == 0x09 {
        return if langid == 0x0409 { KeyboardShape::Ansi } else { KeyboardShape::Iso };
    }
    let european = matches!(
        primary,
        0x03 | 0x05
            | 0x06
            | 0x07
            | 0x08
            | 0x0A
            | 0x0B
            | 0x0C
            | 0x0E
            | 0x0F
            | 0x10
            | 0x13
            | 0x14
            | 0x15
            | 0x16
            | 0x18
            | 0x19
            | 0x1A
            | 0x1B
            | 0x1C
            | 0x1D
            | 0x1F
            | 0x22
            | 0x23
            | 0x24
            | 0x25
            | 0x26
            | 0x27
            | 0x2B
            | 0x2C
            | 0x2E
            | 0x2F
            | 0x36
            | 0x3E
    );
    if european { KeyboardShape::Iso } else { KeyboardShape::Ansi }
}

#[cfg(target_os = "linux")]
fn dead_key_sign(name: &str) -> Option<&'static str> {
    let sign = match name {
        "dead_grave" => "`",
        "dead_acute" => "´",
        "dead_circumflex" => "^",
        "dead_tilde" => "~",
        "dead_macron" => "¯",
        "dead_breve" => "˘",
        "dead_abovedot" => "˙",
        "dead_diaeresis" => "¨",
        "dead_abovering" => "˚",
        "dead_doubleacute" => "˝",
        "dead_caron" => "ˇ",
        "dead_cedilla" => "¸",
        "dead_ogonek" => "˛",
        "dead_belowdot" => ".",
        "dead_horn" => "̛",
        "dead_stroke" => "/",
        _ => return None,
    };
    Some(sign)
}

// ── Physical key code tables (pure, tested on every system) ─────────────────

#[cfg(any(target_os = "macos", test))]
fn mac_virtual_code(code: &str) -> Option<u16> {
    let vk = match code {
        "KeyA" => 0,
        "KeyS" => 1,
        "KeyD" => 2,
        "KeyF" => 3,
        "KeyH" => 4,
        "KeyG" => 5,
        "KeyZ" => 6,
        "KeyX" => 7,
        "KeyC" => 8,
        "KeyV" => 9,
        "IntlBackslash" => 10,
        "KeyB" => 11,
        "KeyQ" => 12,
        "KeyW" => 13,
        "KeyE" => 14,
        "KeyR" => 15,
        "KeyY" => 16,
        "KeyT" => 17,
        "Digit1" => 18,
        "Digit2" => 19,
        "Digit3" => 20,
        "Digit4" => 21,
        "Digit6" => 22,
        "Digit5" => 23,
        "Equal" => 24,
        "Digit9" => 25,
        "Digit7" => 26,
        "Minus" => 27,
        "Digit8" => 28,
        "Digit0" => 29,
        "BracketRight" => 30,
        "KeyO" => 31,
        "KeyU" => 32,
        "BracketLeft" => 33,
        "KeyI" => 34,
        "KeyP" => 35,
        "KeyL" => 37,
        "KeyJ" => 38,
        "Quote" => 39,
        "KeyK" => 40,
        "Semicolon" => 41,
        "Backslash" => 42,
        "Comma" => 43,
        "Slash" => 44,
        "KeyN" => 45,
        "KeyM" => 46,
        "Period" => 47,
        "Space" => 49,
        "Backquote" => 50,
        _ => return None,
    };
    Some(vk)
}

/// PC scan code set 1 for a physical key: fixed on every layout (virtual keys move with
/// the layout, scan codes do not).
#[cfg(any(target_os = "windows", test))]
fn windows_scan_code(code: &str) -> Option<u32> {
    let scan = match code {
        "Backquote" => 0x29,
        "Digit1" => 0x02,
        "Digit2" => 0x03,
        "Digit3" => 0x04,
        "Digit4" => 0x05,
        "Digit5" => 0x06,
        "Digit6" => 0x07,
        "Digit7" => 0x08,
        "Digit8" => 0x09,
        "Digit9" => 0x0A,
        "Digit0" => 0x0B,
        "Minus" => 0x0C,
        "Equal" => 0x0D,
        "KeyQ" => 0x10,
        "KeyW" => 0x11,
        "KeyE" => 0x12,
        "KeyR" => 0x13,
        "KeyT" => 0x14,
        "KeyY" => 0x15,
        "KeyU" => 0x16,
        "KeyI" => 0x17,
        "KeyO" => 0x18,
        "KeyP" => 0x19,
        "BracketLeft" => 0x1A,
        "BracketRight" => 0x1B,
        "KeyA" => 0x1E,
        "KeyS" => 0x1F,
        "KeyD" => 0x20,
        "KeyF" => 0x21,
        "KeyG" => 0x22,
        "KeyH" => 0x23,
        "KeyJ" => 0x24,
        "KeyK" => 0x25,
        "KeyL" => 0x26,
        "Semicolon" => 0x27,
        "Quote" => 0x28,
        "Backslash" => 0x2B,
        "IntlBackslash" => 0x56,
        "KeyZ" => 0x2C,
        "KeyX" => 0x2D,
        "KeyC" => 0x2E,
        "KeyV" => 0x2F,
        "KeyB" => 0x30,
        "KeyN" => 0x31,
        "KeyM" => 0x32,
        "Comma" => 0x33,
        "Period" => 0x34,
        "Slash" => 0x35,
        "Space" => 0x39,
        _ => return None,
    };
    Some(scan)
}

/// X11/evdev hardware keycodes (evdev + 8).
#[cfg(any(target_os = "linux", test))]
fn linux_keycode(code: &str) -> Option<u32> {
    let keycode = match code {
        "Backquote" => 49,
        "Digit1" => 10,
        "Digit2" => 11,
        "Digit3" => 12,
        "Digit4" => 13,
        "Digit5" => 14,
        "Digit6" => 15,
        "Digit7" => 16,
        "Digit8" => 17,
        "Digit9" => 18,
        "Digit0" => 19,
        "Minus" => 20,
        "Equal" => 21,
        "KeyQ" => 24,
        "KeyW" => 25,
        "KeyE" => 26,
        "KeyR" => 27,
        "KeyT" => 28,
        "KeyY" => 29,
        "KeyU" => 30,
        "KeyI" => 31,
        "KeyO" => 32,
        "KeyP" => 33,
        "BracketLeft" => 34,
        "BracketRight" => 35,
        "KeyA" => 38,
        "KeyS" => 39,
        "KeyD" => 40,
        "KeyF" => 41,
        "KeyG" => 42,
        "KeyH" => 43,
        "KeyJ" => 44,
        "KeyK" => 45,
        "KeyL" => 46,
        "Semicolon" => 47,
        "Quote" => 48,
        "Backslash" => 51,
        "IntlBackslash" => 94,
        "KeyZ" => 52,
        "KeyX" => 53,
        "KeyC" => 54,
        "KeyV" => 55,
        "KeyB" => 56,
        "KeyN" => 57,
        "KeyM" => 58,
        "Comma" => 59,
        "Period" => 60,
        "Slash" => 61,
        "Space" => 65,
        _ => return None,
    };
    Some(keycode)
}

// ── System calls ────────────────────────────────────────────────────────────

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::ffi::{CString, c_char, c_void};
    use std::ptr;

    type CFTypeRef = *const c_void;

    #[repr(C)]
    struct UCKeyboardLayout {
        _private: [u8; 0],
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFTypeDictionaryKeyCallBacks: u8;
        static kCFTypeDictionaryValueCallBacks: u8;
        fn CFStringCreateWithCString(alloc: CFTypeRef, string: *const c_char, encoding: u32) -> CFTypeRef;
        fn CFDictionaryCreate(
            alloc: CFTypeRef,
            keys: *const CFTypeRef,
            values: *const CFTypeRef,
            num_values: isize,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> CFTypeRef;
        fn CFRelease(value: CFTypeRef);
        fn CFArrayGetCount(array: CFTypeRef) -> isize;
        fn CFArrayGetValueAtIndex(array: CFTypeRef, index: isize) -> CFTypeRef;
        fn CFDataGetBytePtr(data: CFTypeRef) -> *const u8;
        fn CFDataGetLength(data: CFTypeRef) -> isize;
    }

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        static kTISPropertyInputSourceID: CFTypeRef;
        static kTISPropertyUnicodeKeyLayoutData: CFTypeRef;
        fn TISCreateInputSourceList(properties: CFTypeRef, include_all_installed: u8) -> CFTypeRef;
        fn TISGetInputSourceProperty(source: CFTypeRef, key: CFTypeRef) -> CFTypeRef;
        fn TISCopyCurrentKeyboardLayoutInputSource() -> CFTypeRef;
        fn LMGetKbdType() -> u8;
        fn KBGetLayoutType(keyboard_type: i16) -> u32;
    }

    #[link(name = "CoreServices", kind = "framework")]
    unsafe extern "C" {
        #[allow(clippy::too_many_arguments)]
        fn UCKeyTranslate(
            layout: *const UCKeyboardLayout,
            virtual_key_code: u16,
            key_action: u16,
            modifier_key_state: u32,
            keyboard_type: u32,
            key_translate_options: u32,
            dead_key_state: *mut u32,
            max_length: usize,
            actual_length: *mut usize,
            unicode_string: *mut u16,
        ) -> i32;
    }

    struct Cf(CFTypeRef);

    impl Drop for Cf {
        fn drop(&mut self) {
            unsafe {
                if !self.0.is_null() {
                    CFRelease(self.0);
                }
            }
        }
    }

    fn with_source<R>(id: Option<&str>, f: impl FnOnce(CFTypeRef) -> R) -> Option<R> {
        unsafe {
            if let Some(id) = id {
                let id = CString::new(id).ok()?;
                let value = CFStringCreateWithCString(ptr::null(), id.as_ptr(), 0x0800_0100);
                if value.is_null() {
                    return None;
                }
                let _value = Cf(value);
                let keys = [kTISPropertyInputSourceID];
                let values = [value];
                let dict = CFDictionaryCreate(
                    ptr::null(),
                    keys.as_ptr(),
                    values.as_ptr(),
                    1,
                    &kCFTypeDictionaryKeyCallBacks as *const u8 as *const c_void,
                    &kCFTypeDictionaryValueCallBacks as *const u8 as *const c_void,
                );
                if dict.is_null() {
                    return None;
                }
                let _dict = Cf(dict);
                let array = TISCreateInputSourceList(dict, 1);
                if array.is_null() {
                    return None;
                }
                let _array = Cf(array);
                if CFArrayGetCount(array) <= 0 {
                    return None;
                }
                let source = CFArrayGetValueAtIndex(array, 0);
                if source.is_null() {
                    return None;
                }
                Some(f(source))
            } else {
                let source = TISCopyCurrentKeyboardLayoutInputSource();
                if source.is_null() {
                    return None;
                }
                let _source = Cf(source);
                Some(f(source))
            }
        }
    }

    fn translate(layout: *const UCKeyboardLayout, vk: u16, modifiers: u32, kbd_type: u8) -> String {
        let mut dead = 0u32;
        let mut buf = [0u16; 8];
        let mut len = 0usize;
        let status = unsafe {
            UCKeyTranslate(
                layout,
                vk,
                0,
                modifiers,
                kbd_type as u32,
                1, // kUCKeyTranslateNoDeadKeysMask: dead keys return their printed sign
                &mut dead,
                buf.len(),
                &mut len,
                buf.as_mut_ptr(),
            )
        };
        if status != 0 || len == 0 {
            return String::new();
        }
        let n = len.min(buf.len());
        String::from_utf16_lossy(&buf[..n])
    }

    fn layout_from_source(source: CFTypeRef) -> Option<KeyboardLayout> {
        unsafe {
            let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
            if data.is_null() {
                return None;
            }
            let bytes = CFDataGetBytePtr(data);
            if bytes.is_null() || CFDataGetLength(data) <= 0 {
                return None;
            }
            let layout = bytes.cast::<UCKeyboardLayout>();
            let kbd_type = LMGetKbdType();
            let shape = super::shape_from_mac_type(KBGetLayoutType(kbd_type as i16));
            let mut translated = Vec::new();
            for code in key_codes(KeyboardShape::Iso) {
                let Some(vk) = super::mac_virtual_code(code) else { continue };
                let label = translate(layout, vk, 0, kbd_type);
                let shifted = translate(layout, vk, 0x02, kbd_type);
                if !label.is_empty() || !shifted.is_empty() {
                    translated.push((code.to_string(), label, shifted));
                }
            }
            if translated.is_empty() {
                return None;
            }
            Some(super::assemble_layout(LayoutSource::System, shape, &translated))
        }
    }

    pub(super) fn system_layout() -> Option<KeyboardLayout> {
        with_source(None, layout_from_source).flatten()
    }

    /// Physical key (virtual key code), Shift and Option needed to type `ch` on this keyboard.
    pub(super) fn char_key(ch: char) -> Option<(u16, bool, bool)> {
        let target = ch.to_string();
        with_source(None, |source| unsafe {
            let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
            if data.is_null() {
                return None;
            }
            let bytes = CFDataGetBytePtr(data);
            if bytes.is_null() {
                return None;
            }
            let layout = bytes.cast::<UCKeyboardLayout>();
            let kbd_type = LMGetKbdType();
            for code in key_codes(KeyboardShape::Iso) {
                let Some(vk) = super::mac_virtual_code(code) else { continue };
                for (mask, shift, option) in
                    [(0u32, false, false), (0x02, true, false), (0x08, false, true), (0x0A, true, true)]
                {
                    if translate(layout, vk, mask, kbd_type) == target {
                        return Some((vk, shift, option));
                    }
                }
            }
            None
        })
        .flatten()
    }

    #[cfg(test)]
    pub(super) fn layout_by_id(id: &str) -> Option<KeyboardLayout> {
        with_source(Some(id), layout_from_source).flatten()
    }
}

#[cfg(target_os = "windows")]
fn layout_for_hkl(hkl: windows::Win32::UI::Input::KeyboardAndMouse::HKL) -> KeyboardLayout {
    use windows::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VSC_TO_VK_EX, MapVirtualKeyExW};
    unsafe {
        let langid = (hkl.0 as usize & 0xFFFF) as u16;
        let shape = shape_from_langid(langid);
        let mut translated = Vec::new();
        for code in key_codes(shape) {
            let Some(scan) = windows_scan_code(code) else { continue };
            let vk = MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK_EX, Some(hkl));
            if vk == 0 {
                continue;
            }
            let label = translate_windows(vk, scan, false, hkl);
            let shifted = translate_windows(vk, scan, true, hkl);
            if !label.is_empty() || !shifted.is_empty() {
                translated.push((code.to_string(), label, shifted));
            }
        }
        if translated.is_empty() {
            fallback_layout()
        } else {
            assemble_layout(LayoutSource::System, shape, &translated)
        }
    }
}

#[cfg(target_os = "windows")]
fn system_layout() -> KeyboardLayout {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
    unsafe { layout_for_hkl(GetKeyboardLayout(0)) }
}

#[cfg(target_os = "windows")]
fn translate_windows(vk: u32, scan: u32, shift: bool, hkl: windows::Win32::UI::Input::KeyboardAndMouse::HKL) -> String {
    use windows::Win32::UI::Input::KeyboardAndMouse::ToUnicodeEx;
    let mut state = [0u8; 256];
    if shift {
        state[0x10] = 0x80; // VK_SHIFT
    }
    let mut buf = [0u16; 8];
    // 0x4: do not change the dead-key state of the system. A dead key returns -1 and
    // puts its printed sign in the buffer (´ ^): keep it.
    let len = unsafe { ToUnicodeEx(vk, scan, &state, &mut buf, 0x4, Some(hkl)) };
    if len == 0 {
        return String::new();
    }
    let n = len.unsigned_abs() as usize;
    if n == 0 || n > buf.len() {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..n])
}

#[cfg(target_os = "linux")]
fn linux_translate(keymap: &gtk::gdk::Keymap, hw: u32, shift: bool) -> String {
    let state = if shift { gtk::gdk::ModifierType::SHIFT_MASK } else { gtk::gdk::ModifierType::empty() };
    let Some((keyval, _, _, _)) = keymap.translate_keyboard_state(hw, state, 0) else {
        return String::new();
    };
    let key = gtk::gdk::keys::Key::from(keyval);
    if let Some(ch) = key.to_unicode() {
        return ch.to_string();
    }
    if let Some(name) = key.name()
        && let Some(sign) = dead_key_sign(name.as_str())
    {
        return sign.to_string();
    }
    String::new()
}

#[cfg(target_os = "linux")]
fn linux_shape(keymap: &gtk::gdk::Keymap) -> KeyboardShape {
    if let Some(hw) = linux_keycode("IntlBackslash")
        && (!linux_translate(keymap, hw, false).is_empty() || !linux_translate(keymap, hw, true).is_empty())
    {
        return KeyboardShape::Iso;
    }
    let locale = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_CTYPE"))
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default();
    let lang = locale.split(['_', '.', '@']).next().unwrap_or_default();
    if lang == "ja" {
        return KeyboardShape::Jis;
    }
    let european = matches!(
        lang,
        "de" | "fr"
            | "es"
            | "it"
            | "pt"
            | "nl"
            | "sv"
            | "no"
            | "nb"
            | "nn"
            | "da"
            | "fi"
            | "pl"
            | "cs"
            | "sk"
            | "hu"
            | "ro"
            | "bg"
            | "el"
            | "hr"
            | "sr"
            | "sl"
            | "et"
            | "lv"
            | "lt"
            | "is"
            | "ga"
            | "mt"
            | "cy"
            | "eu"
            | "ca"
            | "gl"
            | "sq"
            | "mk"
            | "bs"
            | "uk"
            | "be"
            | "ru"
            | "tr"
    );
    if european { KeyboardShape::Iso } else { KeyboardShape::Ansi }
}

#[cfg(target_os = "linux")]
fn system_layout() -> KeyboardLayout {
    let Some(display) = gtk::gdk::Display::default() else { return fallback_layout() };
    let Some(keymap) = gtk::gdk::Keymap::for_display(&display) else { return fallback_layout() };
    let shape = linux_shape(&keymap);
    let mut translated = Vec::new();
    for code in key_codes(KeyboardShape::Iso) {
        let Some(hw) = linux_keycode(code) else { continue };
        let label = linux_translate(&keymap, hw, false);
        let shifted = linux_translate(&keymap, hw, true);
        if !label.is_empty() || !shifted.is_empty() {
            translated.push((code.to_string(), label, shifted));
        }
    }
    if translated.is_empty() { fallback_layout() } else { assemble_layout(LayoutSource::System, shape, &translated) }
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn system_layout() -> KeyboardLayout {
    fallback_layout()
}

/// Physical key, Shift and Option that type `ch` on this Mac's current layout (test hook).
#[cfg(target_os = "macos")]
pub(crate) fn system_char_key(ch: char) -> Option<(u16, bool, bool)> {
    mac::char_key(ch)
}

/// The real layout of this computer, asked on the main thread. Falls back to US labels.
pub fn current_layout() -> KeyboardLayout {
    #[cfg(target_os = "macos")]
    {
        mac::system_layout().unwrap_or_else(fallback_layout)
    }
    #[cfg(not(target_os = "macos"))]
    {
        system_layout()
    }
}

#[tauri::command]
#[specta::specta]
pub async fn keyboard_layout(app: tauri::AppHandle, state: State<'_, AppState>) -> AppResult<KeyboardLayout> {
    if state.cli.screen.is_some() {
        return Ok(fixed_layout());
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(current_layout());
    })
    .map_err(|e| tw_core::AppError::internal("Could not reach the main thread").with_detail(e.to_string()))?;
    Ok(rx.await.unwrap_or_else(|_| fallback_layout()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label<'a>(layout: &'a KeyboardLayout, code: &str) -> Option<(&'a str, &'a str)> {
        layout.keys.iter().find(|k| k.code == code).map(|k| (k.label.as_str(), k.shifted.as_str()))
    }

    #[test]
    fn every_table_code_is_in_the_key_list_and_nothing_repeats() {
        let ansi = key_codes(KeyboardShape::Ansi);
        let iso = key_codes(KeyboardShape::Iso);
        let jis = key_codes(KeyboardShape::Jis);
        assert_eq!(ansi.len(), 48, "47 printing keys + Space");
        assert_eq!(iso.len(), 49, "48 printing keys + Space");
        for (codes, shape) in [(&ansi, KeyboardShape::Ansi), (&iso, KeyboardShape::Iso), (&jis, KeyboardShape::Jis)] {
            assert_eq!(codes.iter().filter(|c| **c == "Space").count(), 1, "{shape:?}");
            let mut sorted = codes.clone();
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted.len(), codes.len(), "{shape:?} has a repeated code");
        }
        for (code, _, _) in US_KEYS {
            assert!(ansi.contains(code), "US code {code} missing in ANSI");
            assert!(iso.contains(code), "US code {code} missing in ISO");
        }
        for (code, _, _) in DE_KEYS {
            assert!(iso.contains(code), "DE code {code} missing in ISO");
        }
    }

    #[test]
    fn key_rows_have_the_documented_lengths_and_order() {
        let ansi = key_codes(KeyboardShape::Ansi);
        assert_eq!(ansi.len(), 48);
        assert_eq!(
            &ansi[..13],
            [
                "Backquote",
                "Digit1",
                "Digit2",
                "Digit3",
                "Digit4",
                "Digit5",
                "Digit6",
                "Digit7",
                "Digit8",
                "Digit9",
                "Digit0",
                "Minus",
                "Equal"
            ]
        );
        assert_eq!(
            &ansi[13..26],
            [
                "KeyQ",
                "KeyW",
                "KeyE",
                "KeyR",
                "KeyT",
                "KeyY",
                "KeyU",
                "KeyI",
                "KeyO",
                "KeyP",
                "BracketLeft",
                "BracketRight",
                "Backslash"
            ]
        );
        assert_eq!(
            &ansi[26..37],
            ["KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL", "Semicolon", "Quote"]
        );
        assert_eq!(&ansi[37..47], ["KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM", "Comma", "Period", "Slash"]);
        assert_eq!(ansi[47], "Space");

        let iso = key_codes(KeyboardShape::Iso);
        assert_eq!(iso.len(), 49);
        assert_eq!(&iso[..13], &ansi[..13]);
        assert_eq!(&iso[13..25], &ansi[13..25]);
        assert_eq!(
            &iso[25..37],
            ["KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL", "Semicolon", "Quote", "Backslash"]
        );
        assert_eq!(
            &iso[37..48],
            ["IntlBackslash", "KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM", "Comma", "Period", "Slash"]
        );
        assert_eq!(iso[48], "Space");

        let mac_iso = system_key_codes_for(KeyboardShape::Iso, true);
        assert_eq!(mac_iso.len(), 49);
        assert_eq!(mac_iso[0], "IntlBackslash");
        assert_eq!(&mac_iso[1..13], &iso[1..13]);
        assert_eq!(&mac_iso[13..25], &iso[13..25]);
        assert_eq!(&mac_iso[25..37], &iso[25..37]);
        assert_eq!(mac_iso[37], "Backquote");
        assert_eq!(&mac_iso[38..48], &iso[38..48]);
        assert_eq!(mac_iso[48], "Space");
        assert_eq!(system_key_codes_for(KeyboardShape::Iso, false), iso);
        assert_eq!(system_key_codes_for(KeyboardShape::Ansi, true), ansi);

        let jis = key_codes(KeyboardShape::Jis);
        assert_eq!(jis.len(), 49);
        assert_eq!(&jis[..37], &iso[..37]);
        assert_eq!(&jis[37..48], &iso[37..48]);
        assert_eq!(jis[48], "Space");
    }

    #[test]
    fn fixed_german_iso_layout_has_the_right_labels() {
        let layout = fixed_layout();
        assert_eq!(layout.source, LayoutSource::Fixed);
        assert_eq!(layout.shape, KeyboardShape::Iso);
        assert_eq!(label(&layout, "KeyZ"), Some(("y", "Y")));
        assert_eq!(label(&layout, "KeyY"), Some(("z", "Z")));
        assert_eq!(label(&layout, "BracketLeft"), Some(("ü", "Ü")));
        assert_eq!(label(&layout, "BracketRight"), Some(("+", "*")));
        assert_eq!(label(&layout, "IntlBackslash"), Some(("<", ">")));
        assert_eq!(label(&layout, "Digit6"), Some(("6", "&")));
        assert_eq!(label(&layout, "Equal"), Some(("´", "`")));
        assert_eq!(label(&layout, "Backquote"), Some(("^", "°")));
        assert_eq!(label(&layout, "Space"), Some((" ", " ")));
    }

    #[test]
    fn fallback_is_us_ansi_without_the_iso_key() {
        let layout = fallback_layout();
        assert_eq!(layout.source, LayoutSource::Fallback);
        assert_eq!(layout.shape, KeyboardShape::Ansi);
        assert_eq!(label(&layout, "KeyY"), Some(("y", "Y")));
        assert_eq!(label(&layout, "KeyZ"), Some(("z", "Z")));
        assert_eq!(label(&layout, "Digit1"), Some(("1", "!")));
        assert_eq!(label(&layout, "Minus"), Some(("-", "_")));
        assert_eq!(label(&layout, "BracketLeft"), Some(("[", "{")));
        assert_eq!(label(&layout, "Space"), Some((" ", " ")));
        assert_eq!(label(&layout, "IntlBackslash"), None);
    }

    #[test]
    fn shape_tables_cover_every_physical_key() {
        for shape in [KeyboardShape::Ansi, KeyboardShape::Iso, KeyboardShape::Jis] {
            for code in key_codes(shape) {
                assert!(mac_virtual_code(code).is_some(), "mac vk missing for {code}");
                assert!(windows_scan_code(code).is_some(), "windows scan missing for {code}");
                assert!(linux_keycode(code).is_some(), "linux keycode missing for {code}");
            }
        }
        assert!(!key_codes(KeyboardShape::Ansi).contains(&"IntlBackslash"));
        assert!(key_codes(KeyboardShape::Iso).contains(&"IntlBackslash"));
    }

    #[test]
    fn windows_scan_codes_are_fixed_per_physical_key() {
        assert_eq!(windows_scan_code("KeyY"), Some(0x15));
        assert_eq!(windows_scan_code("KeyZ"), Some(0x2C));
        assert_eq!(windows_scan_code("Backquote"), Some(0x29));
        assert_eq!(windows_scan_code("IntlBackslash"), Some(0x56));
        assert_eq!(windows_scan_code("BracketLeft"), Some(0x1A));
        assert_eq!(windows_scan_code("Equal"), Some(0x0D));
        let mut scans: Vec<u32> = key_codes(KeyboardShape::Iso).into_iter().filter_map(windows_scan_code).collect();
        let total = scans.len();
        scans.sort();
        scans.dedup();
        assert_eq!(scans.len(), total, "two physical keys share a scan code");
        assert_eq!(total, 49, "every key of the layout list has a scan code");
    }

    #[test]
    fn shape_from_system_values() {
        assert_eq!(shape_from_mac_type(0x414E_5349), KeyboardShape::Ansi);
        assert_eq!(shape_from_mac_type(0x4953_4F20), KeyboardShape::Iso);
        assert_eq!(shape_from_mac_type(0x4A49_5320), KeyboardShape::Jis);
        assert_eq!(shape_from_langid(0x0407), KeyboardShape::Iso);
        assert_eq!(shape_from_langid(0x040C), KeyboardShape::Iso);
        assert_eq!(shape_from_langid(0x0809), KeyboardShape::Iso);
        assert_eq!(shape_from_langid(0x0409), KeyboardShape::Ansi);
        assert_eq!(shape_from_langid(0x0411), KeyboardShape::Jis);
    }

    #[test]
    fn system_labels_fall_back_per_key_and_shape() {
        let translated = vec![("KeyY".to_string(), "z".to_string(), "Z".to_string())];
        let layout = assemble_layout(LayoutSource::System, KeyboardShape::Iso, &translated);
        assert_eq!(label(&layout, "KeyY"), Some(("z", "Z")));
        assert_eq!(label(&layout, "KeyZ"), Some(("z", "Z")), "missing key uses US label");
        assert_eq!(label(&layout, "IntlBackslash"), Some(("<", ">")), "ISO key uses US fallback");
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_german_layout_gives_the_right_labels() {
        use windows::Win32::UI::Input::KeyboardAndMouse::{KLF_NOTELLSHELL, LoadKeyboardLayoutW};
        use windows::core::w;
        let hkl = unsafe { LoadKeyboardLayoutW(w!("00000407"), KLF_NOTELLSHELL) }.expect("German layout loads");
        let layout = layout_for_hkl(hkl);
        assert_eq!(label(&layout, "KeyY"), Some(("z", "Z")));
        assert_eq!(label(&layout, "KeyZ"), Some(("y", "Y")));
        assert_eq!(label(&layout, "BracketLeft"), Some(("ü", "Ü")));
        assert_eq!(label(&layout, "Equal").map(|(a, _)| a), Some("´"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_char_key_finds_printable_keys_of_the_system_layout() {
        for ch in ['a', 'z', '1', ','] {
            assert!(mac::char_key(ch).is_some(), "no physical key for {ch}");
        }
        // Letters follow the printed sign on a QWERTZ layout too: both y and z exist.
        assert!(mac::char_key('y').is_some() && mac::char_key('z').is_some());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_layouts_by_id_have_the_right_labels_without_switching() {
        let de = mac::layout_by_id("com.apple.keylayout.ABC-QWERTZ").expect("ABC-QWERTZ installed");
        assert_eq!(de.source, LayoutSource::System);
        match de.shape {
            KeyboardShape::Iso => {
                assert_eq!(de.keys[0].code, "IntlBackslash", "Mac ISO top-left key code");
                assert_eq!(de.keys[37].code, "Backquote", "Mac ISO key beside Shift");
                assert_eq!(label(&de, "IntlBackslash"), Some(("^", "°")));
            }
            KeyboardShape::Ansi => {
                assert_eq!(de.keys[0].code, "Backquote", "Mac ANSI top-left key code");
                assert_eq!(label(&de, "IntlBackslash"), None);
            }
            KeyboardShape::Jis => {}
        }
        assert_eq!(label(&de, "Backquote"), Some(("<", ">")));
        assert_eq!(label(&de, "KeyZ"), Some(("y", "Y")));
        assert_eq!(label(&de, "KeyY"), Some(("z", "Z")));
        assert_eq!(label(&de, "BracketLeft"), Some(("ü", "Ü")));
        assert_eq!(label(&de, "Digit6"), Some(("6", "&")));
        assert_eq!(label(&de, "Equal"), Some(("´", "`")));

        let us = mac::layout_by_id("com.apple.keylayout.US").expect("US installed");
        assert_eq!(label(&us, "KeyY"), Some(("y", "Y")));
        assert_eq!(label(&us, "KeyZ"), Some(("z", "Z")));
        assert_eq!(label(&us, "Digit1"), Some(("1", "!")));
        assert_eq!(label(&us, "Minus"), Some(("-", "_")));
        assert_eq!(label(&us, "BracketLeft"), Some(("[", "{")));

        let fr = mac::layout_by_id("com.apple.keylayout.French").expect("French installed");
        assert_eq!(label(&fr, "KeyQ"), Some(("a", "A")));
        assert_eq!(label(&fr, "KeyA"), Some(("q", "Q")));
        assert_eq!(label(&fr, "KeyW"), Some(("z", "Z")));
        assert_eq!(label(&fr, "KeyZ"), Some(("w", "W")));
        assert_eq!(label(&fr, "Digit1"), Some(("&", "1")));
        assert_eq!(label(&fr, "Digit2"), Some(("é", "2")));
    }
}
