use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PaletteItem {
    /// Stable id: `action:<ui action id>` (same ids as the native menu, e.g. `action:project.new`,
    /// `action:go.all-projects`, `action:settings.open`) or `project:<ulid>`.
    pub id: String,
    pub section: PaletteSection,
    pub title: String,
    pub subtitle: Option<String>,
    /// Icon name from `ui/src/design/icons`.
    pub icon: Option<String>,
    /// Keyboard hint shown at the right, e.g. "⌘⇧N".
    pub shortcut: Option<String>,
    /// Character indices in `title` that matched (for highlighting).
    pub matches: Vec<u32>,
    pub score: u32,
    /// Issue 3: second-line content of the richer rows (00F): serif quote, code line, excerpt.
    pub extra: Option<PaletteExtra>,
}

/// Rich second line of a palette row (00F). `matches` = char indices in `text` to bold/accent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum PaletteExtra {
    /// Highlights: serif quote with a colored bar ("yellow" | "green" | "blue" | "pink").
    /// `page` is 0-based (opens the reader there).
    Quote { text: String, color: String, matches: Vec<u32>, page: u32 },
    /// Manuscript: the code line in mono with the match accent + bold.
    Code { text: String, matches: Vec<u32> },
    /// Notes: excerpt with the match bolded.
    Excerpt { text: String, matches: Vec<u32> },
    /// Papers: `@citekey` (accent mono) + "Abernathy et al. 2020 · granularity in 4 highlights"
    /// with the match bolded.
    Paper { citekey: String, text: String, matches: Vec<u32> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum PaletteSection {
    Actions,
    Projects,
    /// Issue 3 (ids `paper:<project>/<citekey>`).
    Papers,
    /// Ids `highlight:<project>/<citekey>/<highlight id>`.
    Highlights,
    /// Ids `note:<project>/<note id>`.
    Notes,
    /// Ids `manuscript:<project>/<file>:<line>`.
    Manuscript,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PaletteResults {
    pub query: String,
    /// Tab scope filter echoed back (00F chip); `None` = all.
    pub scope: Option<PaletteSection>,
    pub items: Vec<PaletteItem>,
    pub total: u32,
}
