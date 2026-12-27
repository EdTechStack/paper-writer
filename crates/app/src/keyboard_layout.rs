//! The labels and the shape of the user's keyboard, asked from the system (Issue 13 §3). WebKit
//! can't tell the page (`getLayoutMap` was declined).

use serde::{Deserialize, Serialize};
use tw_core::AppResult;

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
    pub keys: Vec<LayoutKey>,
}

#[tauri::command]
#[specta::specta]
pub async fn keyboard_layout() -> AppResult<KeyboardLayout> {
    // LATER(issue-13): slice `native`.
    Ok(KeyboardLayout { source: LayoutSource::Fallback, shape: KeyboardShape::Ansi, keys: Vec::new() })
}
