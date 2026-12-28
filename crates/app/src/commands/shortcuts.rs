//! The user's own keyboard shortcuts (Issue 13). The UI's `keyboardMap.ts` is the one list of
//! commands and standard keys; Rust stores the differences and shows the keys in the Mac menu.
//!
//! Key text: `mod+shift+e`. Modifiers in this order: `mod` (⌘ on the Mac, Ctrl elsewhere),
//! `ctrl` (only ⌃ on the Mac), `alt`, `shift`; then one printed sign (`e`, `[`, `+`) or a named
//! physical key (`1`, `left`, `f12`, `space`, `numpadadd`).

use std::collections::BTreeMap;
#[cfg(target_os = "macos")]
use std::sync::atomic::Ordering;

use serde::{Deserialize, Serialize};
use tauri::State;
use tauri_specta::Event;
use tw_core::settings::{apply_shortcut_changes, readable_shortcuts};
use tw_core::{AppError, AppResult};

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
pub async fn shortcuts_get(state: State<'_, AppState>) -> AppResult<ShortcutChanges> {
    Ok(readable_shortcuts(&state.settings().shortcuts))
}

/// Change some commands: `None` = back to standard, `[]` = no shortcut. Returns all changes and
/// emits [`ShortcutsChanged`].
#[tauri::command]
#[specta::specta]
pub async fn shortcuts_set(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    changes: BTreeMap<String, Option<Vec<String>>>,
) -> AppResult<ShortcutChanges> {
    apply_shortcuts(&app, &state, changes)
}

/// Shared by the command and the real-app proof/test hooks.
pub(crate) fn apply_shortcuts(
    app: &tauri::AppHandle,
    state: &AppState,
    changes: BTreeMap<String, Option<Vec<String>>>,
) -> AppResult<ShortcutChanges> {
    let readable = set_shortcuts_in_state(state, changes)?;
    if let Err(e) = (ShortcutsChanged { shortcuts: readable.clone() }).emit(app) {
        tracing::warn!(error = %e, "could not emit ShortcutsChanged");
    }
    Ok(readable)
}

/// Change shortcuts under the settings lock; no event (callers that have a window emit).
pub(crate) fn set_shortcuts_in_state(
    state: &AppState,
    changes: BTreeMap<String, Option<Vec<String>>>,
) -> AppResult<ShortcutChanges> {
    state.update_settings(|settings| {
        apply_shortcut_changes(&mut settings.shortcuts, &changes)?;
        Ok(readable_shortcuts(&settings.shortcuts))
    })
}

/// The keys the Mac menu bar shows and answers to. A text that can't be read is an error, never
/// dropped. Without a menu bar (Windows, Linux) this does nothing.
#[tauri::command]
#[specta::specta]
pub async fn menu_set_shortcuts(app: tauri::AppHandle, items: Vec<MenuShortcut>) -> AppResult<()> {
    set_menu_shortcuts(&app, items).await
}

/// Build the Mac menu again on the main thread, unless a newer change (`menu_keys_seq`) is waiting to do it.
#[cfg(target_os = "macos")]
async fn rebuild_menu(app: &tauri::AppHandle, seq: u64) -> AppResult<()> {
    use tauri::Manager;
    let main_app = app.clone();
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        let state = main_app.state::<AppState>();
        if state.menu_keys_seq.load(Ordering::SeqCst) != seq {
            let _ = tx.send(Ok(()));
            return;
        }
        let result = match crate::menu::build(&main_app) {
            Ok(menu) => main_app
                .set_menu(menu)
                .map(|_| ())
                .map_err(|e| AppError::internal("Could not rebuild the menu").with_detail(e.to_string())),
            Err(e) => Err(AppError::internal("Could not build the menu").with_detail(e.to_string())),
        };
        let _ = tx.send(result);
    })
    .map_err(|e| AppError::internal("Could not reach the main thread").with_detail(e.to_string()))?;
    rx.await.map_err(|e| AppError::internal("The menu rebuild was dropped").with_detail(e.to_string()))??;
    Ok(())
}

/// File › Project Settings… is enabled only while a project is open. Rebuilds the Mac menu;
/// no-op elsewhere.
#[tauri::command]
#[specta::specta]
pub async fn menu_set_project_open(app: tauri::AppHandle, open: bool) -> AppResult<()> {
    #[cfg(target_os = "macos")]
    {
        use tauri::Manager;
        let state = app.state::<AppState>();
        if state.menu_project_open.swap(open, Ordering::SeqCst) == open {
            return Ok(());
        }
        let seq = state.menu_keys_seq.fetch_add(1, Ordering::SeqCst) + 1;
        rebuild_menu(&app, seq).await?;
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, open);
    }
    Ok(())
}

/// Shared by the command and the real-app proof/test hooks.
pub(crate) async fn set_menu_shortcuts(app: &tauri::AppHandle, items: Vec<MenuShortcut>) -> AppResult<()> {
    let update = crate::menu::parse_menu_shortcuts(&items);

    #[cfg(target_os = "macos")]
    {
        use tauri::Manager;
        let state = app.state::<AppState>();
        let seq = {
            let mut keys = state.menu_shortcuts.write().expect("menu keys lock");
            *keys = update.keys;
            state.menu_keys_seq.fetch_add(1, Ordering::SeqCst) + 1
        };
        rebuild_menu(app, seq).await?;
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, update.keys);
    }
    if let Some(detail) = update.error {
        return Err(AppError::invalid("This shortcut can’t be shown in the menu").with_detail(detail));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn settings_file(text: &str) -> (tempfile::TempDir, tw_core::Paths) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = tw_core::Paths::under(tmp.path());
        paths.ensure().unwrap();
        std::fs::write(paths.settings(), text).unwrap();
        (tmp, paths)
    }

    #[test]
    fn readable_entries_survive_another_settings_write() {
        let (_tmp, paths) = settings_file(
            r#"
[general]
show_launch_quote = false

[shortcuts]
"export.pdf" = ["mod+e"]
"version.save" = ["nope+nope"]
"future.command" = ["mod+j"]
"#,
        );
        let (mut settings, dropped) = tw_core::settings::read_settings(&paths.settings());
        assert!(dropped.is_empty());
        assert!(!settings.general.show_launch_quote);
        let readable = readable_shortcuts(&settings.shortcuts);
        assert_eq!(readable.len(), 2, "only good and unknown-valid entries");
        assert_eq!(readable.get("export.pdf").unwrap(), &vec!["mod+e".to_string()]);
        assert_eq!(readable.get("future.command").unwrap(), &vec!["mod+j".to_string()]);
        assert!(!readable.contains_key("version.save"));

        // Another settings save keeps the raw table byte for byte in meaning.
        let stored = settings.clone();
        settings.general.show_launch_quote = true;
        crate::commands::settings::keep_shortcuts(&mut settings, &stored);
        tw_core::settings::write_settings(&paths.settings(), &settings).unwrap();
        let (back, _) = tw_core::settings::read_settings(&paths.settings());
        assert!(back.general.show_launch_quote);
        let raw = std::fs::read_to_string(paths.settings()).unwrap();
        assert!(raw.contains("version.save"));
        assert!(raw.contains("future.command"));
        assert!(raw.contains("export.pdf"));
        assert_eq!(back.shortcuts, settings.shortcuts);
    }

    #[test]
    fn applying_changes_writes_atomically_and_keeps_other_settings() {
        let (_tmp, paths) =
            settings_file("[general]\nshow_launch_quote = false\n[shortcuts]\n\"export.pdf\" = [\"mod+e\"]\n");
        let mut settings = tw_core::settings::read_settings(&paths.settings()).0;
        tw_core::settings::apply_shortcut_changes(
            &mut settings.shortcuts,
            &BTreeMap::from([("go.reading".to_string(), Some(Vec::new()))]),
        )
        .unwrap();
        tw_core::settings::write_settings(&paths.settings(), &settings).unwrap();
        let (back, _) = tw_core::settings::read_settings(&paths.settings());
        assert!(!back.general.show_launch_quote, "other settings untouched");
        assert_eq!(back.shortcuts.get("export.pdf").unwrap().as_array().unwrap().len(), 1);
        assert_eq!(back.shortcuts.get("go.reading").unwrap().as_array().unwrap().len(), 0);
        assert!(Path::new(&paths.settings()).is_file());
    }

    #[test]
    fn broken_shortcuts_file_starts_app_and_good_entries_survive() {
        let (_tmp, paths) = settings_file(
            r#"
[general]
show_launch_quote = false

[shortcuts]
"export.pdf" = ["mod+e"]
"version.save" = "not a list"
"go.reading" = ["not+a+key"]
"future.command" = ["mod+j"]
"note.new" = ["mod+e"]
"#,
        );
        let store = store::Store::open(&paths.db()).unwrap();
        let state = AppState::new(crate::cli::Cli::default(), paths.clone(), store).unwrap();
        assert!(!state.settings().general.show_launch_quote, "other settings stay");
        let readable = readable_shortcuts(&state.settings().shortcuts);
        assert_eq!(readable.get("export.pdf").unwrap(), &vec!["mod+e".to_string()]);
        assert_eq!(readable.get("note.new").unwrap(), &vec!["mod+e".to_string()]);
        assert_eq!(readable.get("future.command").unwrap(), &vec!["mod+j".to_string()]);
        assert!(!readable.contains_key("version.save"), "wrong type ignored");
        assert!(!readable.contains_key("go.reading"), "bad key ignored");
        let table = &state.settings().shortcuts;
        assert!(table.contains_key("version.save"), "wrong type stays in the file");
        assert!(table.contains_key("go.reading"), "bad key stays in the file");
    }

    #[test]
    fn fifty_parallel_shortcuts_set_and_settings_update_calls_lose_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = tw_core::Paths::under(tmp.path());
        paths.ensure().unwrap();
        let store = store::Store::open(&paths.db()).unwrap();
        let state = std::sync::Arc::new(AppState::new(crate::cli::Cli::default(), paths.clone(), store).unwrap());
        let old_copy = state.settings();
        let mut handles = Vec::new();
        for i in 0..25 {
            let shortcut_state = state.clone();
            handles.push(std::thread::spawn(move || {
                let changes = BTreeMap::from([(format!("future.command.{i}"), Some(vec!["mod+j".to_string()]))]);
                set_shortcuts_in_state(&shortcut_state, changes).unwrap();
            }));
            let settings_state = state.clone();
            let mut incoming = old_copy.clone();
            incoming.general.show_launch_quote = false;
            incoming.editor.font_size = 14;
            handles.push(std::thread::spawn(move || {
                crate::commands::settings::update_settings_in_state(&settings_state, incoming).unwrap();
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }
        let final_settings = state.settings();
        assert!(!final_settings.general.show_launch_quote, "settings update survived");
        assert_eq!(final_settings.editor.font_size, 14, "settings update survived");
        let readable = readable_shortcuts(&final_settings.shortcuts);
        let (disk, dropped) = tw_core::settings::read_settings(&paths.settings());
        assert!(dropped.is_empty(), "{dropped:?}");
        for i in 0..25 {
            let key = format!("future.command.{i}");
            assert_eq!(readable.get(&key).map(Vec::as_slice), Some(&["mod+j".to_string()][..]), "{key} in memory");
            assert!(disk.shortcuts.contains_key(&key), "{key} on disk");
        }
        assert!(!disk.general.show_launch_quote);
        assert_eq!(disk.editor.font_size, 14);
    }
}
