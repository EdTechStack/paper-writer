//! The user's own keyboard shortcuts (Issue 13). The UI's `keyboardMap.ts` is the one list of
//! commands and standard keys; Rust stores the differences and shows the keys in the Mac menu.
//!
//! Key text: `mod+shift+e`. Modifiers in this order: `mod` (⌘ on the Mac, Ctrl elsewhere),
//! `ctrl` (only ⌃ on the Mac), `alt`, `shift`; then one printed sign (`e`, `[`, `+`) or a named
//! physical key (`1`, `left`, `f12`, `space`, `numpadadd`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::AppResult;

use crate::state::AppState;

/// Command id → its keys. An empty list = the user removed the shortcut.
pub type ShortcutChanges = BTreeMap<String, Vec<String>>;

/// The user's shortcuts changed; every window follows at once.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "settings://shortcuts")]
pub struct ShortcutsChanged {
    pub shortcuts: ShortcutChanges,
}

/// One item of the Mac menu bar; `keys: None` = no shortcut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct MenuShortcut {
    pub id: String,
    pub keys: Option<String>,
}

/// What the user changed. Entries that can't be read are left out (they stay in the file).
#[tauri::command]
#[specta::specta]
pub async fn shortcuts_get(_state: State<'_, AppState>) -> AppResult<ShortcutChanges> {
    // LATER(issue-13): slice `native`.
    Ok(ShortcutChanges::new())
}

/// Change some commands: `None` = back to standard, `[]` = no shortcut. Returns all changes and
/// emits [`ShortcutsChanged`].
#[tauri::command]
#[specta::specta]
pub async fn shortcuts_set(
    _state: State<'_, AppState>,
    _changes: BTreeMap<String, Option<Vec<String>>>,
) -> AppResult<ShortcutChanges> {
    // LATER(issue-13): slice `native`.
    Ok(ShortcutChanges::new())
}

/// The keys the Mac menu bar shows and answers to. A text that can't be read is an error, never
/// dropped. Without a menu bar (Windows, Linux) this does nothing.
#[tauri::command]
#[specta::specta]
pub async fn menu_set_shortcuts(_app: tauri::AppHandle, _items: Vec<MenuShortcut>) -> AppResult<()> {
    // LATER(issue-13): slice `native`.
    Ok(())
}
