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

/// `(action id, title, icon, keywords)`. The shortcut hint is filled in by the UI from
/// its one keyboard map, so it follows the user's own keys and the platform.
pub type ActionRow = (&'static str, String, &'static str, &'static str);

/// Palette actions. Action ids match `menu.rs` so the palette, the native menu and
/// keyboard shortcuts dispatch the same UI action.
pub static ACTIONS: LazyLock<Vec<ActionRow>> = LazyLock::new(|| {
    vec![
        ("project.new", "New Project…".into(), "plus", "create thesis paper report"),
        ("go.all-projects", "All Projects".into(), "grid", "home projects list"),
        ("project.open", "Open Project…".into(), "folder", "import folder"),
        ("project.import-overleaf", "Import from Overleaf…".into(), "import", "overleaf latex zip git"),
        ("settings.open", "Settings".into(), "gear", "preferences options"),
        (
            "project.settings",
            "Project Settings…".into(),
            "gear",
            "project settings thesis kind field due date backup writing overrides",
        ),
        ("go.templates", "Templates".into(), "template", "gallery university münster"),
        ("go.library", "Go to Library…".into(), "library", "papers references"),
        ("go.reading", "Go to Reading…".into(), "reading", "queue read"),
        ("go.notes", "Go to Notes…".into(), "notes", "notes ideas"),
        ("go.manuscript", "Go to Manuscript…".into(), "pen", "write editor typst"),
        // Issue 2b: "Document Settings" (the id stays `go.frontmatter`).
        (
            "go.frontmatter",
            "Go to Document Settings…".into(),
            "title",
            "title page abstract document parts front matter",
        ),
        ("go.citations", "Go to Citations…".into(), "quote", "bibliography bibtex"),
        ("go.history", "Go to History…".into(), "clock", "versions restore"),
        ("go.export", "Go to Export…".into(), "export", "pdf"),
        ("version.save", "Save Milestone".into(), "clock", "commit snapshot milestone"),
        // Issue 4 (ids match crates/app/src/menu.rs and the UI actions).
        ("history.compare-last", "Compare with last milestone".into(), "compare-arrow", "diff changes version history"),
        ("history.restore", "Restore…".into(), "feature-history", "undo revert older version draft"),
        // Issue 12: reusable blocks (no default shortcut).
        ("block.insert", "Insert Block…".into(), "plus", "block reusable insert saved text"),
        ("block.save", "Save as Block…".into(), "doc", "block reusable save selection paragraph"),
        ("backup.now", "Back up now".into(), "sync", "github backup save copy"),
        // Issue 3 (ids match crates/app/src/menu.rs).
        ("library.add-paper", "Add Paper…".into(), "plus", "import doi arxiv pdf reference"),
        ("note.new", "New Note".into(), "notes", "create idea write"),
        ("library.import-zotero", "Import from Zotero…".into(), "download", "zotero bibtex migrate library"),
        ("export.pdf", "Export PDF…".into(), "export", "print submit"),
        ("view.toggle-sidebar", "Toggle Sidebar".into(), "sidebar", "hide show"),
        ("view.toggle-inspector", "Toggle Inspector".into(), "sidebar-right", "hide show"),
        ("view.preview-window", "Open Preview in New Window".into(), "preview-doc", "pop out second screen monitor"),
        ("go.quick-open", "Open Quickly…".into(), "search", "file switcher chapter quick open"),
        ("app.about", format!("About {}", product::NAME), "info", "version credits license"),
        ("help.open", format!("{} Help", product::NAME), "info", "docs support"),
        ("help.typst-basics", "Typst Basics".into(), "info", "typst syntax quick reference help"),
        ("help.latex-basics", "LaTeX Basics".into(), "info", "latex syntax quick reference help"),
        ("help.shortcuts", "Keyboard Shortcuts".into(), "info", "shortcut keys keyboard help sheet"),
        ("help.report-bug", "Report a Bug…".into(), "info", "github issue problem report"),
        ("help.discussions", "Discussions".into(), "info", "github community questions forum"),
    ]
});

pub fn actions_provider() -> StaticProvider {
    let items = ACTIONS
        .iter()
        .enumerate()
        .map(|(i, (id, title, icon, keywords))| {
            Candidate::new(format!("{ACTION_PREFIX}{id}"), PaletteSection::Actions, title.as_str())
                .icon(*icon)
                .keywords(*keywords)
                .boost((ACTIONS.len() - i) as u32)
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
