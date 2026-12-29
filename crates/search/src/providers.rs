//! Issue 1 providers: Actions (ids = the UI/native-menu action ids from
//! `crates/app/src/menu.rs`, prefixed `action:`) and Projects (`project:<ulid>`).

use std::sync::LazyLock;

use tw_core::product;
use tw_core::project::{EngineKind, ProjectSummary};

use crate::model::PaletteSection;
use crate::palette::{Candidate, StaticProvider};

/// Prefix of action item ids; the rest is the UI action id (`action:project.new` → `project.new`).
pub const ACTION_PREFIX: &str = "action:";
/// Prefix of project item ids (`project:<ulid>`).
pub const PROJECT_PREFIX: &str = "project:";

/// `(action id, title, shortcut, icon, keywords)`.
pub type ActionRow = (&'static str, String, Option<&'static str>, &'static str, &'static str);

/// Palette actions. Action ids match `menu.rs` so the palette, the native menu and
/// keyboard shortcuts dispatch the same UI action.
pub static ACTIONS: LazyLock<Vec<ActionRow>> = LazyLock::new(|| {
    vec![
        ("project.new", "New Project…".into(), Some("⌘⇧N"), "plus", "create thesis paper report"),
        ("go.all-projects", "All Projects".into(), Some("⌘⇧P"), "grid", "home projects list"),
        ("project.open", "Open Project…".into(), Some("⌘O"), "folder", "import folder"),
        ("project.import-overleaf", "Import from Overleaf…".into(), None, "import", "overleaf latex zip git"),
        ("settings.open", "Settings".into(), Some("⌘,"), "gear", "preferences options"),
        ("go.templates", "Templates".into(), None, "template", "gallery university münster"),
        ("go.library", "Go to Library…".into(), Some("⌘1"), "library", "papers references"),
        ("go.reading", "Go to Reading…".into(), Some("⌘2"), "reading", "queue read"),
        ("go.notes", "Go to Notes…".into(), Some("⌘3"), "notes", "notes ideas"),
        ("go.manuscript", "Go to Manuscript…".into(), Some("⌘4"), "pen", "write editor typst"),
        // Issue 2b: "Document Settings" (the id stays `go.frontmatter`).
        (
            "go.frontmatter",
            "Go to Document Settings…".into(),
            Some("⌘5"),
            "title",
            "title page abstract document parts front matter",
        ),
        ("go.citations", "Go to Citations…".into(), Some("⌘6"), "quote", "bibliography bibtex"),
        ("go.history", "Go to History…".into(), Some("⌘7"), "clock", "versions restore"),
        ("go.export", "Go to Export…".into(), Some("⌘8"), "export", "pdf"),
        ("version.save", "Save Milestone".into(), Some("⌘S"), "clock", "commit snapshot milestone"),
        // Issue 4 (ids match crates/app/src/menu.rs and the UI actions).
        (
            "history.compare-last",
            "Compare with last milestone".into(),
            None,
            "compare-arrow",
            "diff changes version history",
        ),
        ("history.restore", "Restore…".into(), None, "feature-history", "undo revert older version draft"),
        // Issue 12: reusable blocks (no default shortcut).
        ("block.insert", "Insert Block…".into(), None, "plus", "block reusable insert saved text"),
        ("block.save", "Save as Block…".into(), None, "doc", "block reusable save selection paragraph"),
        ("backup.now", "Back up now".into(), None, "sync", "github backup save copy"),
        // Issue 3 (ids match crates/app/src/menu.rs).
        ("library.add-paper", "Add Paper…".into(), Some("⇧⌘A"), "plus", "import doi arxiv pdf reference"),
        ("note.new", "New Note".into(), Some("⌥⌘N"), "notes", "create idea write"),
        ("library.import-zotero", "Import from Zotero…".into(), None, "download", "zotero bibtex migrate library"),
        ("export.pdf", "Export PDF…".into(), Some("⌘⇧E"), "export", "print submit"),
        ("view.toggle-sidebar", "Toggle Sidebar".into(), Some("⌥⌘S"), "sidebar", "hide show"),
        ("view.toggle-inspector", "Toggle Inspector".into(), Some("⌥⌘I"), "sidebar-right", "hide show"),
        (
            "view.preview-window",
            "Open Preview in New Window".into(),
            Some("⌥⌘P"),
            "preview-doc",
            "pop out second screen monitor",
        ),
        ("go.quick-open", "Open Quickly…".into(), Some("⌘P"), "search", "file switcher chapter quick open"),
        ("app.about", format!("About {}", product::NAME), None, "info", "version credits license"),
        ("help.open", format!("{} Help", product::NAME), None, "info", "docs support"),
        ("help.typst-basics", "Typst Basics".into(), None, "info", "typst syntax quick reference help"),
        ("help.latex-basics", "LaTeX Basics".into(), None, "info", "latex syntax quick reference help"),
        ("help.shortcuts", "Keyboard Shortcuts".into(), Some("⌥⌘K"), "info", "shortcut keys keyboard help sheet"),
        ("help.report-bug", "Report a Bug…".into(), None, "info", "github issue problem report"),
        ("help.discussions", "Discussions".into(), None, "info", "github community questions forum"),
    ]
});

pub fn actions_provider() -> StaticProvider {
    let items = ACTIONS
        .iter()
        .enumerate()
        .map(|(i, (id, title, shortcut, icon, keywords))| {
            let mut c = Candidate::new(format!("{ACTION_PREFIX}{id}"), PaletteSection::Actions, title.as_str())
                .icon(*icon)
                .keywords(*keywords)
                .boost((ACTIONS.len() - i) as u32);
            if let Some(s) = shortcut {
                c = c.shortcut(*s);
            }
            c
        })
        .collect();
    StaticProvider::new(PaletteSection::Actions, items)
}

/// Projects in registry order (most recent first gets the highest boost).
pub fn projects_provider(projects: &[ProjectSummary]) -> StaticProvider {
    let n = projects.len() as u32;
    let items = projects
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let engine = match p.engine {
                EngineKind::Typst => "Typst",
                EngineKind::Latex => "LaTeX",
            };
            let subtitle = match &p.short_title {
                Some(s) => format!("{s} · {engine}"),
                None => format!("{} · {engine}", p.kind.label()),
            };
            let mut keywords = p.kind.label().to_string();
            if let Some(s) = &p.short_title {
                keywords = format!("{s} {keywords}");
            }
            if p.archived {
                keywords.push_str(" archived");
            }
            Candidate::new(format!("{PROJECT_PREFIX}{}", p.id), PaletteSection::Projects, p.title.clone())
                .subtitle(subtitle)
                .icon("doc")
                .keywords(keywords)
                .boost(n - i as u32 + if p.archived { 0 } else { n })
        })
        .collect();
    StaticProvider::new(PaletteSection::Projects, items)
}
