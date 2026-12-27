//! Native menu bar (Issue 1 §3). Every item emits `menu://action { id }`; the UI
//! dispatches the same action as the keyboard shortcut. Ids are the UI action ids.

use std::collections::BTreeMap;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Manager, Runtime};
use tauri_specta::Event;
use tw_core::product;
use tw_core::settings::{KeyToken, ShortcutTable, parse_key_text};

use crate::commands::shortcuts::MenuShortcut;
use crate::events::MenuAction;

/// Action ids of the menu items this app builds itself (the system items stay predefined).
pub const MENU_ITEM_IDS: &[&str] = &[
    "app.about",
    "app.check-updates",
    "settings.open",
    "project.new",
    "project.open",
    "project.import-overleaf",
    "library.add-paper",
    "note.new",
    "library.import-zotero",
    "version.save",
    "history.compare-last",
    "history.restore",
    "backup.now",
    "export.pdf",
    "search.palette",
    "search.contextual",
    "view.toggle-sidebar",
    "view.toggle-inspector",
    "view.preview-window",
    "view.zoom-in",
    "view.zoom-out",
    "view.zoom-reset",
    "nav.back",
    "nav.forward",
    "go.file-back",
    "go.file-forward",
    "go.quick-open",
    "go.library",
    "go.reading",
    "go.notes",
    "go.manuscript",
    "go.frontmatter",
    "go.citations",
    "go.history",
    "go.export",
    "go.all-projects",
    "help.open",
    "help.typst-basics",
    "help.latex-basics",
    "help.shortcuts",
    "help.report-bug",
    "help.discussions",
];

/// Today's standard menu keys in key-text form (`mod+shift+e`). Mac menu defaults;
/// the UI map is the source, so a test keeps this table equal to it.
pub const STANDARD_KEYS: &[(&str, &str)] = &[
    ("settings.open", "mod+,"),
    ("project.new", "mod+shift+n"),
    ("project.open", "mod+o"),
    ("library.add-paper", "mod+shift+a"),
    ("note.new", "mod+alt+n"),
    ("version.save", "mod+s"),
    ("export.pdf", "mod+shift+e"),
    ("search.palette", "mod+k"),
    ("search.contextual", "mod+f"),
    ("view.toggle-sidebar", "mod+alt+s"),
    ("view.toggle-inspector", "mod+alt+i"),
    ("view.preview-window", "mod+alt+p"),
    ("view.zoom-in", "mod++"),
    ("view.zoom-out", "mod+-"),
    ("view.zoom-reset", "mod+0"),
    ("nav.back", "mod+["),
    ("nav.forward", "mod+]"),
    ("go.file-back", "mod+ctrl+left"),
    ("go.file-forward", "mod+ctrl+right"),
    ("go.quick-open", "mod+p"),
    ("go.library", "mod+1"),
    ("go.reading", "mod+2"),
    ("go.notes", "mod+3"),
    ("go.manuscript", "mod+4"),
    ("go.frontmatter", "mod+5"),
    ("go.citations", "mod+6"),
    ("go.history", "mod+7"),
    ("go.export", "mod+8"),
    ("go.all-projects", "mod+shift+p"),
    ("help.shortcuts", "mod+alt+k"),
];

/// Key text -> the accelerator string Tauri/muda parses. An unreadable text is an error.
pub fn accelerator(text: &str) -> Result<String, String> {
    let chord = parse_key_text(text)?;
    let mut parts: Vec<String> = Vec::new();
    if chord.mods.mod_key {
        parts.push("Cmd".into());
    }
    if chord.mods.ctrl {
        parts.push("Ctrl".into());
    }
    if chord.mods.alt {
        parts.push("Alt".into());
    }
    if chord.mods.shift {
        parts.push("Shift".into());
    }
    let key = match chord.key {
        KeyToken::Char(c) => char_accelerator(c)?,
        KeyToken::Named(code) => code.to_string(),
    };
    parts.push(key);
    Ok(parts.join("+"))
}

fn char_accelerator(c: char) -> Result<String, String> {
    if c.is_ascii_alphabetic() {
        return Ok(format!("Key{}", c.to_ascii_uppercase()));
    }
    if c.is_ascii_digit() {
        return Ok(format!("Digit{c}"));
    }
    let code = match c {
        '`' => "Backquote",
        '\\' => "Backslash",
        '[' => "BracketLeft",
        ']' => "BracketRight",
        ',' => "Comma",
        '=' => "Equal",
        '-' => "Minus",
        '.' => "Period",
        '\'' => "Quote",
        ';' => "Semicolon",
        '/' => "Slash",
        ' ' => "Space",
        // Muda has no main-row `+` code; its NumpadAdd is the one that prints `+`.
        '+' => "NumpadAdd",
        _ => return Err(format!("key `{c}` has no menu accelerator")),
    };
    Ok(code.into())
}

/// The validated menu map plus the first key text that was not key text at all. A
/// readable text that muda can't show already became `None` (with one log line).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuShortcutUpdate {
    pub keys: BTreeMap<String, Option<String>>,
    pub error: Option<String>,
}

/// Read the UI's menu list. Unknown command ids are ignored before reading; a readable
/// key text muda can't show gives that item no key and one log line; only text that is
/// not key text at all is an error (other items still get their keys).
pub fn parse_menu_shortcuts(items: &[MenuShortcut]) -> MenuShortcutUpdate {
    let mut provided: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut error: Option<String> = None;
    for item in items {
        if !MENU_ITEM_IDS.contains(&item.id.as_str()) {
            continue;
        }
        let accel = match &item.keys {
            None => None,
            Some(text) => {
                if let Err(e) = tw_core::settings::parse_key_text(text) {
                    error.get_or_insert_with(|| format!("shortcut for `{}`: {e}", item.id));
                    None
                } else {
                    match accelerator(text) {
                        Ok(accel) => Some(accel),
                        Err(reason) => {
                            tracing::warn!(command = %item.id, shortcut = %text, "menu cannot show shortcut: {reason}");
                            None
                        }
                    }
                }
            }
        };
        provided.insert(item.id.clone(), accel);
    }
    let mut keys = BTreeMap::new();
    for id in MENU_ITEM_IDS {
        keys.insert((*id).to_string(), provided.get(*id).cloned().flatten());
    }
    MenuShortcutUpdate { keys, error }
}

/// Keys the menu starts with before the UI sends its first list: saved user keys on top
/// of today's standard keys. A user's key takes the same standard key away from the
/// other item, so the first menu never shows one key twice. Only ids this menu has are kept.
pub fn initial_menu_keys(shortcuts: &ShortcutTable) -> BTreeMap<String, Option<String>> {
    let mut keys: BTreeMap<String, Option<String>> = MENU_ITEM_IDS.iter().map(|id| ((*id).to_string(), None)).collect();
    for (id, text) in STANDARD_KEYS {
        keys.insert((*id).to_string(), accelerator(text).ok());
    }
    let mut overridden: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut taken: Vec<String> = Vec::new();
    for (id, value) in shortcuts {
        if !MENU_ITEM_IDS.contains(&id.as_str()) {
            continue;
        }
        let Ok(list) = tw_core::settings::shortcut_list(value) else { continue };
        let accel = match list.first() {
            None => None,
            Some(text) => match accelerator(text) {
                Ok(accel) => Some(accel),
                Err(reason) => {
                    tracing::warn!(command = %id, shortcut = %text, "menu cannot show saved shortcut: {reason}");
                    None
                }
            },
        };
        if let Some(accel) = &accel {
            taken.push(accel.clone());
        }
        overridden.insert(id.clone(), accel);
    }
    for (id, slot) in keys.iter_mut() {
        if overridden.contains_key(id) {
            continue;
        }
        if slot.as_ref().is_some_and(|accel| taken.contains(accel)) {
            *slot = None;
        }
    }
    for (id, accel) in overridden {
        keys.insert(id, accel);
    }
    keys
}

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let keys = app
        .try_state::<crate::state::AppState>()
        .map(|state| state.menu_shortcuts.read().expect("menu shortcuts lock").clone())
        .unwrap_or_else(|| initial_menu_keys(&ShortcutTable::new()));
    build_with_keys(app, &keys)
}

fn build_with_keys<R: Runtime>(app: &AppHandle<R>, keys: &BTreeMap<String, Option<String>>) -> tauri::Result<Menu<R>> {
    let item = |id: &str, label: &str| {
        let accel = keys.get(id).and_then(|k| k.as_deref());
        MenuItem::with_id(app, id, label, true, accel)
    };

    let app_menu = Submenu::with_items(
        app,
        product::NAME,
        true,
        &[
            // Issue 7: our own About window (slice about-help) and the updater (slice updater).
            &item("app.about", &format!("About {}", product::NAME))?,
            &item("app.check-updates", "Check for Updates…")?,
            &PredefinedMenuItem::separator(app)?,
            &item("settings.open", "Settings…")?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::show_all(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;
    let file = Submenu::with_items(
        app,
        "File",
        true,
        &[
            &item("project.new", "New Project…")?,
            &item("project.open", "Open…")?,
            &item("project.import-overleaf", "Import from Overleaf…")?,
            &PredefinedMenuItem::separator(app)?,
            // Issue 3.
            &item("library.add-paper", "Add Paper…")?,
            &item("note.new", "New Note")?,
            &item("library.import-zotero", "Import from Zotero…")?,
            &PredefinedMenuItem::separator(app)?,
            &item("version.save", "Save Milestone…")?,
            // Issue 4.
            &item("history.compare-last", "Compare with Last Milestone")?,
            &item("history.restore", "Restore…")?,
            &item("backup.now", "Back up now")?,
            &item("export.pdf", "Export PDF…")?,
            &PredefinedMenuItem::separator(app)?,
            // Issue 2b: no editor tabs any more, so ⌘W closes the window again.
            &PredefinedMenuItem::close_window(app, None)?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &item("search.palette", "Search Everything…")?,
            &item("search.contextual", "Find")?,
            // Issue 3b: no "Cite in Manuscript" (⇧⌘C): citing happens in the editor (`@`), Library Select mode and "Quote in Ch N".
        ],
    )?;
    let view = Submenu::with_items(
        app,
        "View",
        true,
        &[
            &item("view.toggle-sidebar", "Toggle Sidebar")?,
            &item("view.toggle-inspector", "Toggle Inspector")?,
            &PredefinedMenuItem::separator(app)?,
            // ⇧⌘P (Issue 2b's wish) is already Go › All Projects, so the preview window uses ⌥⌘P.
            &item("view.preview-window", "Open Preview in New Window")?,
            &PredefinedMenuItem::separator(app)?,
            // UI zoom (Issue 5 §4): 90–130 %, persisted by the UI, root font scale.
            &item("view.zoom-in", "Zoom In")?,
            &item("view.zoom-out", "Zoom Out")?,
            &item("view.zoom-reset", "Actual Size")?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::fullscreen(app, None)?,
        ],
    )?;
    let go = Submenu::with_items(
        app,
        "Go",
        true,
        &[
            &item("nav.back", "Back")?,
            &item("nav.forward", "Forward")?,
            &PredefinedMenuItem::separator(app)?,
            // ⌃⌘←/→ work everywhere (also inside the text editor, where ⌘←/→ keep their
            // macOS meaning); plain ⌘←/→ outside text fields are handled by the UI.
            &item("go.file-back", "Back to Previous File")?,
            &item("go.file-forward", "Forward to Next File")?,
            &item("go.quick-open", "Open Quickly…")?,
            &PredefinedMenuItem::separator(app)?,
            &item("go.library", "Library")?,
            &item("go.reading", "Reading")?,
            &item("go.notes", "Notes")?,
            &item("go.manuscript", "Manuscript")?,
            &item("go.frontmatter", "Document Settings")?,
            &item("go.citations", "Citations")?,
            &item("go.history", "History")?,
            &item("go.export", "Export")?,
            &PredefinedMenuItem::separator(app)?,
            &item("go.all-projects", "All Projects")?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        "Window",
        true,
        &[&PredefinedMenuItem::minimize(app, None)?, &PredefinedMenuItem::maximize(app, None)?],
    )?;
    let help = Submenu::with_items(
        app,
        "Help",
        true,
        &[
            &item("help.open", &format!("{} Help", product::NAME))?,
            &PredefinedMenuItem::separator(app)?,
            // Issue 7: quick references (slice about-help).
            &item("help.typst-basics", "Typst Basics")?,
            &item("help.latex-basics", "LaTeX Basics")?,
            // Issue 5 §4: one searchable list, generated from the UI keyboard map.
            // ⌥⌘K (not ⇧⌘/): "/" is ⇧7 on ABC-QWERTZ and ⇧⌘? is the Help search.
            &item("help.shortcuts", "Keyboard Shortcuts")?,
            &PredefinedMenuItem::separator(app)?,
            &item("help.report-bug", "Report a Bug…")?,
            &item("help.discussions", "Discussions")?,
        ],
    )?;
    Menu::with_items(app, &[&app_menu, &file, &edit, &view, &go, &window, &help])
}

pub fn on_event<R: Runtime>(app: &AppHandle<R>, id: &str) {
    let _ = MenuAction { id: id.to_string() }.emit(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accelerator_parses_contract_texts() {
        assert_eq!(accelerator("mod+e").unwrap(), "Cmd+KeyE");
        assert_eq!(accelerator("mod+shift+e").unwrap(), "Cmd+Shift+KeyE");
        assert_eq!(accelerator("mod+ctrl+alt+shift+[").unwrap(), "Cmd+Ctrl+Alt+Shift+BracketLeft");
        assert_eq!(accelerator("mod+,").unwrap(), "Cmd+Comma");
        assert_eq!(accelerator("mod+left").unwrap(), "Cmd+ArrowLeft");
        assert_eq!(accelerator("f12").unwrap(), "F12");
        assert_eq!(accelerator("numpadadd").unwrap(), "NumpadAdd");
        assert!(accelerator("mod+").is_err());
        assert!(accelerator("shift+mod+e").is_err());
        assert!(accelerator("hyper+e").is_err());
    }

    #[test]
    fn every_standard_key_parses_and_names_a_menu_item() {
        for (id, text) in STANDARD_KEYS {
            assert!(MENU_ITEM_IDS.contains(id), "unknown menu id {id}");
            assert!(accelerator(text).is_ok(), "{id} -> {text}");
        }
        for id in MENU_ITEM_IDS {
            assert!(!id.is_empty());
        }
    }

    #[test]
    fn every_built_menu_item_is_in_the_id_list_and_vice_versa() {
        let source = include_str!("menu.rs");
        let start = source.find("fn build_with_keys").unwrap();
        let end = source.find("pub fn on_event").unwrap();
        let body = &source[start..end];
        let mut built: Vec<&str> = Vec::new();
        let mut rest = body;
        while let Some(pos) = rest.find("item(\"") {
            rest = &rest[pos + "item(\"".len()..];
            let Some(quote) = rest.find('"') else { break };
            built.push(&rest[..quote]);
            rest = &rest[quote..];
        }
        built.sort();
        built.dedup();
        let mut known = MENU_ITEM_IDS.to_vec();
        known.sort();
        known.dedup();
        assert_eq!(built, known);
    }

    #[test]
    fn menu_shortcuts_replace_the_list_and_absent_items_have_no_key() {
        let items = vec![
            MenuShortcut { id: "export.pdf".into(), keys: Some("mod+e".into()) },
            MenuShortcut { id: "version.save".into(), keys: None },
            MenuShortcut { id: "not.a.menu.item".into(), keys: Some("mod+j".into()) },
        ];
        let update = parse_menu_shortcuts(&items);
        assert_eq!(update.error, None);
        let keys = update.keys;
        assert_eq!(keys.get("export.pdf").unwrap().as_deref(), Some("Cmd+KeyE"));
        assert_eq!(keys.get("version.save").unwrap(), &None);
        assert_eq!(keys.get("project.open").unwrap(), &None, "not in the list = no key");
        assert!(!keys.contains_key("not.a.menu.item"));
    }

    #[test]
    fn menu_shortcuts_ignore_unknown_ids_and_keep_other_items_on_bad_text() {
        let items = vec![
            MenuShortcut { id: "reader.note".into(), keys: Some("not a key".into()) },
            MenuShortcut { id: "export.pdf".into(), keys: Some("mod+ü".into()) },
            MenuShortcut { id: "project.new".into(), keys: Some("mod+shift+n".into()) },
            MenuShortcut { id: "version.save".into(), keys: Some("nope".into()) },
        ];
        let update = parse_menu_shortcuts(&items);
        assert!(update.error.is_some(), "nope is not key text at all");
        assert_eq!(update.keys.get("export.pdf"), Some(&None), "muda can't show this key");
        assert_eq!(update.keys.get("project.new").unwrap().as_deref(), Some("Cmd+Shift+KeyN"));
        assert_eq!(update.keys.get("version.save"), Some(&None));
        assert!(!update.keys.contains_key("reader.note"), "unknown id ignored before reading");
    }

    #[test]
    fn initial_menu_keys_take_the_standard_key_from_the_other_item() {
        let saved = tw_core::settings::parse_tolerant("[shortcuts]\n\"export.pdf\" = [\"mod+k\"]\n").0.shortcuts;
        let keys = initial_menu_keys(&saved);
        assert_eq!(keys.get("export.pdf").unwrap().as_deref(), Some("Cmd+KeyK"));
        assert_eq!(keys.get("search.palette").unwrap(), &None, "standard ⌘K moved to Export");
        assert_eq!(keys.get("project.new").unwrap().as_deref(), Some("Cmd+Shift+KeyN"));
    }

    #[test]
    fn initial_menu_keys_are_standard_plus_saved_changes() {
        let saved = tw_core::settings::parse_tolerant(
            "[shortcuts]\n\"export.pdf\" = [\"mod+e\"]\n\"version.save\" = []\n\"future.command\" = [\"mod+j\"]\n",
        )
        .0
        .shortcuts;
        let keys = initial_menu_keys(&saved);
        assert_eq!(keys.get("export.pdf").unwrap().as_deref(), Some("Cmd+KeyE"));
        assert_eq!(keys.get("version.save").unwrap(), &None);
        assert_eq!(keys.get("project.new").unwrap().as_deref(), Some("Cmd+Shift+KeyN"));
        assert!(!keys.contains_key("future.command"));
    }

    /// Read the standard keys of the UI map so both sides cannot drift.
    #[test]
    fn standard_keys_match_the_ui_map() {
        let source = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/src/shell/keyboardMap.ts"))
            .expect("UI keyboard map exists");
        let ui = ui_standard_keys(&source);
        for (id, text) in STANDARD_KEYS {
            if let Some(ui_text) = ui.get(*id) {
                assert_eq!(text, ui_text, "{id}: Rust table and UI map differ");
            } else if source.contains("export const COMMANDS") {
                assert!(source.contains(&format!("\"{text}\"")), "{id}: key text {text} missing in COMMANDS");
            } else {
                panic!("{id} missing from UI map");
            }
        }
        if !source.contains("export const COMMANDS") {
            for (id, text) in &ui {
                if MENU_ITEM_IDS.contains(&id.as_str()) {
                    assert_eq!(
                        STANDARD_KEYS.iter().find(|(k, _)| k == id).map(|(_, t)| *t),
                        Some(text.as_str()),
                        "{id}"
                    );
                }
            }
        }
    }

    /// Mac defaults from `keyboardMap.ts` (MAC + COMMON), in key-text form.
    fn ui_standard_keys(source: &str) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        let mut in_array = false;
        let mut depth = 0i32;
        for line in source.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("const MAC:") || trimmed.starts_with("const COMMON:") {
                in_array = true;
                depth = 0;
                continue;
            }
            if !in_array {
                continue;
            }
            depth += trimmed.matches('[').count() as i32 - trimmed.matches(']').count() as i32;
            if depth <= 0 && trimmed.starts_with("];") {
                in_array = false;
                continue;
            }
            let Some(binding) = trimmed.strip_prefix('[') else { continue };
            let Some((combo, rest)) = binding.split_once(", \"") else { continue };
            let Some(id) = rest.split('"').next() else { continue };
            if out.contains_key(id) {
                continue;
            }
            if let Some(text) = combo_key_text(combo) {
                out.insert(id.to_string(), text);
            }
        }
        out
    }

    fn combo_key_text(combo: &str) -> Option<String> {
        let mut mods = Vec::new();
        let bare = combo.contains("bare: true");
        if !bare {
            mods.push("mod");
        }
        if combo.contains("ctrl: true") {
            mods.push("ctrl");
        }
        if combo.contains("alt: true") {
            mods.push("alt");
        }
        if combo.contains("shift: true") {
            mods.push("shift");
        }
        let key = if let Some(pos) = combo.find("letter(\"") {
            let rest = &combo[pos + "letter(\"".len()..];
            rest.chars().next()?.to_string()
        } else if let Some(pos) = combo.find("key: \"") {
            let rest = &combo[pos + "key: \"".len()..];
            rest.chars().next()?.to_string()
        } else {
            let pos = combo.find("code: \"")?;
            let rest = &combo[pos + "code: \"".len()..];
            let code: String = rest.chars().take_while(|c| *c != '"').collect();
            code_key_text(&code)?
        };
        Some(format!("{}+{}", mods.join("+"), key))
    }

    fn code_key_text(code: &str) -> Option<String> {
        if let Some(d) = code.strip_prefix("Digit") {
            return Some(d.to_string());
        }
        if let Some(f) = code.strip_prefix('F').filter(|rest| rest.chars().all(|c| c.is_ascii_digit())) {
            return Some(format!("f{f}"));
        }
        let key = match code {
            "ArrowLeft" => "left",
            "ArrowRight" => "right",
            "ArrowUp" => "up",
            "ArrowDown" => "down",
            "Space" => "space",
            "Enter" => "enter",
            "Tab" => "tab",
            "NumpadAdd" => "numpadadd",
            "NumpadSubtract" => "numpadsubtract",
            _ => return None,
        };
        Some(key.to_string())
    }
}
