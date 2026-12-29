//! Native menu bar (Issue 1 §3). Every item emits `menu://action { id }`; the UI
//! dispatches the same action as the keyboard shortcut. Ids are the UI action ids.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Runtime};
use tauri_specta::Event;
use tw_core::product;

use crate::events::MenuAction;

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let item = |id: &str, label: &str, accel: Option<&str>| MenuItem::with_id(app, id, label, true, accel);

    let app_menu = Submenu::with_items(
        app,
        product::NAME,
        true,
        &[
            // Issue 7: our own About window (slice about-help) and the updater (slice updater).
            &item("app.about", &format!("About {}", product::NAME), None)?,
            &item("app.check-updates", "Check for Updates…", None)?,
            &PredefinedMenuItem::separator(app)?,
            &item("settings.open", "Settings…", Some("CmdOrCtrl+,"))?,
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
            &item("project.new", "New Project…", Some("CmdOrCtrl+Shift+N"))?,
            &item("project.open", "Open…", Some("CmdOrCtrl+O"))?,
            &item("project.import-overleaf", "Import from Overleaf…", None)?,
            &PredefinedMenuItem::separator(app)?,
            // Issue 3.
            &item("library.add-paper", "Add Paper…", Some("CmdOrCtrl+Shift+A"))?,
            &item("note.new", "New Note", Some("CmdOrCtrl+Alt+N"))?,
            &item("library.import-zotero", "Import from Zotero…", None)?,
            &PredefinedMenuItem::separator(app)?,
            &item("version.save", "Save Milestone…", Some("CmdOrCtrl+S"))?,
            // Issue 4.
            &item("history.compare-last", "Compare with Last Milestone", None)?,
            &item("history.restore", "Restore…", None)?,
            &item("backup.now", "Back up now", None)?,
            &item("export.pdf", "Export PDF…", Some("CmdOrCtrl+Shift+E"))?,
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
            &item("search.palette", "Search Everything…", Some("CmdOrCtrl+K"))?,
            &item("search.contextual", "Find", Some("CmdOrCtrl+F"))?,
            // Issue 12: reusable blocks (no default shortcut).
            &PredefinedMenuItem::separator(app)?,
            &item("block.insert", "Insert Block…", None)?,
            &item("block.save", "Save as Block…", None)?,
            // Issue 3b: no "Cite in Manuscript" (⇧⌘C): citing happens in the editor (`@`), Library Select mode and "Quote in Ch N".
        ],
    )?;
    let view = Submenu::with_items(
        app,
        "View",
        true,
        &[
            &item("view.toggle-sidebar", "Toggle Sidebar", Some("CmdOrCtrl+Alt+S"))?,
            &item("view.toggle-inspector", "Toggle Inspector", Some("CmdOrCtrl+Alt+I"))?,
            &PredefinedMenuItem::separator(app)?,
            // ⇧⌘P (Issue 2b's wish) is already Go › All Projects, so the preview window uses ⌥⌘P.
            &item("view.preview-window", "Open Preview in New Window", Some("CmdOrCtrl+Alt+P"))?,
            &PredefinedMenuItem::separator(app)?,
            // UI zoom (Issue 5 §4): 90–130 %, persisted by the UI, root font scale.
            &item("view.zoom-in", "Zoom In", Some("CmdOrCtrl+="))?,
            &item("view.zoom-out", "Zoom Out", Some("CmdOrCtrl+-"))?,
            &item("view.zoom-reset", "Actual Size", Some("CmdOrCtrl+0"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::fullscreen(app, None)?,
        ],
    )?;
    let go = Submenu::with_items(
        app,
        "Go",
        true,
        &[
            &item("nav.back", "Back", Some("CmdOrCtrl+["))?,
            &item("nav.forward", "Forward", Some("CmdOrCtrl+]"))?,
            &PredefinedMenuItem::separator(app)?,
            // ⌃⌘←/→ work everywhere (also inside the text editor, where ⌘←/→ keep their
            // macOS meaning); plain ⌘←/→ outside text fields are handled by the UI.
            &item("go.file-back", "Back to Previous File", Some("Ctrl+Cmd+Left"))?,
            &item("go.file-forward", "Forward to Next File", Some("Ctrl+Cmd+Right"))?,
            &item("go.quick-open", "Open Quickly…", Some("CmdOrCtrl+P"))?,
            &PredefinedMenuItem::separator(app)?,
            &item("go.library", "Library", Some("CmdOrCtrl+1"))?,
            &item("go.reading", "Reading", Some("CmdOrCtrl+2"))?,
            &item("go.notes", "Notes", Some("CmdOrCtrl+3"))?,
            &item("go.manuscript", "Manuscript", Some("CmdOrCtrl+4"))?,
            &item("go.frontmatter", "Document Settings", Some("CmdOrCtrl+5"))?,
            &item("go.citations", "Citations", Some("CmdOrCtrl+6"))?,
            &item("go.history", "History", Some("CmdOrCtrl+7"))?,
            &item("go.export", "Export", Some("CmdOrCtrl+8"))?,
            &PredefinedMenuItem::separator(app)?,
            &item("go.all-projects", "All Projects", Some("CmdOrCtrl+Shift+P"))?,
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
            &item("help.open", &format!("{} Help", product::NAME), None)?,
            &PredefinedMenuItem::separator(app)?,
            // Issue 7: quick references (slice about-help).
            &item("help.typst-basics", "Typst Basics", None)?,
            &item("help.latex-basics", "LaTeX Basics", None)?,
            // Issue 5 §4: one searchable list, generated from the UI keyboard map.
            // ⌥⌘K (not ⇧⌘/): "/" is ⇧7 on ABC-QWERTZ and ⇧⌘? is the Help search.
            &item("help.shortcuts", "Keyboard Shortcuts", Some("CmdOrCtrl+Alt+K"))?,
            &PredefinedMenuItem::separator(app)?,
            &item("help.report-bug", "Report a Bug…", None)?,
            &item("help.discussions", "Discussions", None)?,
        ],
    )?;
    Menu::with_items(app, &[&app_menu, &file, &edit, &view, &go, &window, &help])
}

pub fn on_event<R: Runtime>(app: &AppHandle<R>, id: &str) {
    let _ = MenuAction { id: id.to_string() }.emit(app);
}
