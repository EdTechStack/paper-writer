use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// `settings.toml`. Every field has a default so old files keep loading.
/// Issues 2–4 add their own sections (editor, citations, library, export, sync).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct Settings {
    pub general: GeneralSettings,
    pub editor: EditorSettings,
    pub export: ExportSettings,
    /// Settings › Citations (Issue 3 §10).
    pub citations: CitationSettings,
    /// Settings › Library & PDFs (Issue 3 §10).
    pub library: LibrarySettings,
    /// Settings › LaTeX (Issue 6 §3.1).
    pub latex: LatexSettings,
    pub onboarding: OnboardingState,
    /// `RUST_LOG`-style filter (e.g. `info,engine_host=debug`). Debugging aid.
    pub log_filter: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            general: GeneralSettings::default(),
            editor: EditorSettings::default(),
            export: ExportSettings::default(),
            citations: CitationSettings::default(),
            library: LibrarySettings::default(),
            latex: LatexSettings::default(),
            onboarding: OnboardingState::default(),
            log_filter: "info".into(),
        }
    }
}

impl Settings {
    /// Upgrade settings read from an older `settings.toml` (call after loading).
    /// Issue 2b: `live_preview = "pause"` without `live_preview_user_set` was Issue 2's
    /// default, never chosen by the user → the new default `keystroke`.
    pub fn migrate(&mut self) {
        if !self.editor.live_preview_user_set {
            self.editor.live_preview = LivePreview::Keystroke;
        }
        // Issue 11: the old default "ieee" never had an effect. Read it once as
        // "Template default" (`None`); any other stored choice is kept.
        if !self.citations.default_style_user_set {
            if self.citations.default_style.as_deref() == Some("ieee") {
                self.citations.default_style = None;
            }
            if self.citations.default_style.is_some() {
                self.citations.default_style_user_set = true;
            }
        }
    }

    /// Before saving a copy edited by the UI: remember that the user chose Live preview.
    pub fn note_user_change(&mut self, previous: &Settings) {
        if self.editor.live_preview != previous.editor.live_preview {
            self.editor.live_preview_user_set = true;
        }
        if self.citations.default_style != previous.citations.default_style {
            self.citations.default_style_user_set = true;
        }
        // Board 17C: once the student flips safe graphics, their choice wins
        // over automatic detection; the automatic reason is cleared. A state
        // that explicitly names an automatic reason and is not user-set comes
        // from a deep link or the app itself, so it is kept as sent.
        if self.general.safe_graphics_mode != previous.general.safe_graphics_mode {
            let automatic = self.general.safe_graphics_auto.is_some() && !self.general.safe_graphics_user_set;
            if !automatic {
                self.general.safe_graphics_user_set = true;
                self.general.safe_graphics_auto = None;
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct GeneralSettings {
    /// `None` = `~/Thesis`.
    pub default_project_location: Option<PathBuf>,
    pub open_last_project_on_launch: bool,
    pub show_launch_quote: bool,
    /// English only in v1.
    pub ui_language: String,
    /// Settings › General › App icon (Issue 6c).
    pub app_icon: AppIcon,
    /// Settings › General › "Check for updates automatically" (Issue 7). Off = no
    /// launch/daily check; a manual check still works.
    pub check_updates_automatically: bool,
    /// RFC 3339 time of the last finished update check (Issue 7).
    pub last_update_check: Option<String>,
    /// Linux: safe graphics mode on/off (Issue 9 §3, board 17C).
    pub safe_graphics_mode: bool,
    /// The student flipped the safe graphics switch; their choice wins.
    pub safe_graphics_user_set: bool,
    /// Why Paper Writer turned safe graphics on by itself.
    pub safe_graphics_auto: Option<SafeGraphicsAuto>,
}

/// Why the Linux graphics fallback switched safe graphics on by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum SafeGraphicsAuto {
    /// Known graphics case: NVIDIA driver or VM without a usable GPU.
    Known,
    /// Last window stayed blank; DMA-BUF renderer off.
    BlankDmabuf,
    /// Last window stayed blank even with DMA-BUF off; compositing off.
    BlankCompositing,
}

/// The `@_` artwork in the Dock, the app switcher and the app's own marks (Issue 6c, Paper page "Icon").
/// `Automatic` = White in Light Mode, Dark in Dark Mode (Dock, ⌘-Tab, app marks). Finder/Launchpad show the
/// bundle icon, which macOS 26+ picks by its icon style, not by Dark Mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum AppIcon {
    #[default]
    Automatic,
    White,
    Dark,
    Ink,
    Hyperlink,
    Graphite,
    Vellum,
}

impl AppIcon {
    pub const ALL: [AppIcon; 7] = [
        AppIcon::Automatic,
        AppIcon::White,
        AppIcon::Dark,
        AppIcon::Ink,
        AppIcon::Hyperlink,
        AppIcon::Graphite,
        AppIcon::Vellum,
    ];

    /// Artwork id: `crates/app/icons/variants/<id>.png`, `ui/public/brand/app-icon-<id>.svg`.
    pub fn id(self) -> &'static str {
        match self {
            AppIcon::Automatic => "automatic",
            AppIcon::White => "white",
            AppIcon::Dark => "dark",
            AppIcon::Ink => "ink",
            AppIcon::Hyperlink => "hyperlink",
            AppIcon::Graphite => "graphite",
            AppIcon::Vellum => "vellum",
        }
    }
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            default_project_location: None,
            open_last_project_on_launch: true,
            show_launch_quote: true,
            ui_language: "en".into(),
            app_icon: AppIcon::Automatic,
            check_updates_automatically: true,
            last_update_check: None,
            safe_graphics_mode: false,
            safe_graphics_user_set: false,
            safe_graphics_auto: None,
        }
    }
}

/// Unknown values (a newer app's choice) read as `Automatic` instead of failing the whole file.
impl<'de> Deserialize<'de> for AppIcon {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let id = String::deserialize(d)?;
        Ok(AppIcon::ALL.into_iter().find(|a| a.id() == id).unwrap_or_default())
    }
}

/// Settings › Editor (10A). Issue 3 adds the CITATIONS rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct EditorSettings {
    /// Off by default for reproducible builds.
    pub use_system_fonts: bool,
    /// "JetBrains Mono" | "SF Mono" | "Menlo"
    pub font_family: String,
    /// pt (design: 14 in 10A; the editor renders 13/22 at the default 13).
    pub font_size: u32,
    pub line_numbers: bool,
    /// Soft-wrap at the pane edge (the .typ source is never changed).
    pub wrap_lines: bool,
    pub live_preview: LivePreview,
    /// The user picked `live_preview` themselves (10A). Files written before Issue 2b
    /// stored the old default (`pause`) without this flag; [`Settings::migrate`] moves
    /// those to the new default (`keystroke`).
    pub live_preview_user_set: bool,
    /// Spell-check dictionaries (`en_US`, `de_DE`); empty = off.
    pub spell_languages: Vec<String>,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            use_system_fonts: false,
            font_family: "JetBrains Mono".into(),
            font_size: 13,
            line_numbers: true,
            wrap_lines: true,
            live_preview: LivePreview::Keystroke,
            live_preview_user_set: false,
            spell_languages: vec!["en_US".into()],
        }
    }
}

/// Settings › Editor › Live preview.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum LivePreview {
    /// Compile on every edit batch (coalesced per animation frame). Default since Issue 2b.
    #[default]
    Keystroke,
    /// Compile after a 400 ms pause.
    Pause,
}

/// Settings › Export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct ExportSettings {
    /// `None` = `<project>/exports`.
    pub folder: Option<PathBuf>,
    /// Tokens: `{short}` (document kind: "Thesis", "Expose", "Paper", "Report"), `{version}` (Issue 4; without
    /// versions `_v{version}` is dropped), `{-preset}` ("-review", empty for the default preset), `{date}`.
    pub filename_pattern: String,
    /// Preset id used by ⌘⇧E when the project has no default.
    pub default_preset: Option<String>,
    pub open_after_export: bool,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            folder: None,
            filename_pattern: "{short}_v{version}{-preset}".into(),
            default_preset: None,
            open_after_export: false,
        }
    }
}

/// Settings › Citations (Issue 3 §10).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct CitationSettings {
    /// Style for new projects (Issue 11 G2); `None` = Template default.
    pub default_style: Option<String>,
    /// The user picked `default_style` themselves (Issue 11): an old stored `ieee` reads as `None` once.
    pub default_style_user_set: bool,
    /// Cite key pattern; tokens `{author}`, `{year}`, `{shorttitle}` (Issue 3 §1.2).
    pub citekey_pattern: String,
    /// "Citation autocomplete": trigger the library `@` provider while typing.
    pub autocomplete: bool,
    /// "Show cite key under paper titles" (library, notes, reader).
    pub show_cite_keys: bool,
}

impl Default for CitationSettings {
    fn default() -> Self {
        Self {
            default_style: None,
            default_style_user_set: false,
            citekey_pattern: "{author}{year}{shorttitle}".into(),
            autocomplete: true,
            show_cite_keys: true,
        }
    }
}

/// Settings › Library & PDFs (Issue 3 §10).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct LibrarySettings {
    /// Download open-access PDFs for DOI/arXiv/title adds (arXiv → Semantic Scholar → Unpaywall).
    pub fetch_open_access: bool,
    pub sources: MetadataSources,
    /// Unpaywall needs an email; `None` = Unpaywall is not asked (nothing leaves the machine with it).
    pub unpaywall_email: Option<String>,
    /// PDF tile/thumbnail cache limit (LRU).
    pub pdf_cache_limit_mb: u32,
}

impl Default for LibrarySettings {
    fn default() -> Self {
        Self {
            fetch_open_access: true,
            sources: MetadataSources::default(),
            unpaywall_email: None,
            pdf_cache_limit_mb: 1024,
        }
    }
}

/// Metadata resolvers the import pipeline may ask (Issue 3 §2.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct MetadataSources {
    pub crossref: bool,
    pub arxiv: bool,
    pub semantic_scholar: bool,
}

impl Default for MetadataSources {
    fn default() -> Self {
        Self { crossref: true, arxiv: true, semantic_scholar: true }
    }
}

/// Settings › LaTeX (Issue 6 §3.1). The managed TeX Live is the default; an own
/// installation is a directory with TeX programs (or a TeX Live root).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct LatexSettings {
    /// `None` = the managed `tex:<year>` component. A path = the user's own TeX.
    pub use_system: Option<PathBuf>,
    /// Install missing packages automatically (managed TeX only).
    pub auto_install: bool,
}

impl Default for LatexSettings {
    fn default() -> Self {
        Self { use_system: None, auto_install: true }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct OnboardingState {
    pub done: bool,
    /// Id of the step to resume at (see the UI step registry).
    pub step: Option<String>,
    /// Choice on 11C: "typst" | "latex" | "both" (None = Typst).
    pub engine: Option<String>,
    /// Choice on 11E: "github" | "local" | None (decide later)
    pub backup_choice: Option<String>,
    /// Repo prepared on 11F that the first project binds to.
    pub pending_repo: Option<PendingRepo>,
    /// Step 7 "Bring your papers" (Issue 3 §2.5): the import chosen before any project
    /// exists. It runs into the first project created afterwards (then cleared).
    pub library_import: Option<StagedLibraryImport>,
}

/// Onboarding step 7 choice, waiting for the first project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct StagedLibraryImport {
    /// `zotero` | `bibtex` | `folder`.
    pub source: String,
    /// The Zotero data dir / `.bib` file / PDF folder.
    pub path: PathBuf,
    /// Item count shown on 11G ("214 papers imported from Zotero").
    pub items: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PendingRepo {
    pub owner: String,
    pub name: String,
    pub private: bool,
    pub clone_url: String,
    pub auto_backup: bool,
}

#[cfg(test)]
mod live_preview_tests {
    use super::*;

    #[test]
    fn issue2_default_migrates_to_keystroke() {
        let mut s: Settings = toml::from_str("[editor]\nlive_preview = \"pause\"\n").unwrap();
        s.migrate();
        assert_eq!(s.editor.live_preview, LivePreview::Keystroke);
    }

    #[test]
    fn user_choice_is_kept() {
        let prev = Settings::default();
        let mut next = prev.clone();
        next.editor.live_preview = LivePreview::Pause;
        next.note_user_change(&prev);
        let text = toml::to_string(&next).unwrap();
        let mut back: Settings = toml::from_str(&text).unwrap();
        back.migrate();
        assert_eq!(back.editor.live_preview, LivePreview::Pause);
        assert_eq!(Settings::default().editor.live_preview, LivePreview::Keystroke);
    }
}

#[cfg(test)]
mod citation_default_tests {
    use super::*;

    #[test]
    fn old_ieee_default_becomes_template_default_once() {
        let mut old: Settings = toml::from_str("[citations]\ndefault_style = \"ieee\"\n").unwrap();
        old.migrate();
        assert_eq!(old.citations.default_style, None);
        let mut other: Settings = toml::from_str("[citations]\ndefault_style = \"apa\"\n").unwrap();
        other.migrate();
        assert_eq!(other.citations.default_style.as_deref(), Some("apa"));
        // An explicit IEEE choice made after the migration stays.
        let prev = Settings::default();
        let mut next = prev.clone();
        next.citations.default_style = Some("ieee".into());
        next.note_user_change(&prev);
        let text = toml::to_string(&next).unwrap();
        let mut back: Settings = toml::from_str(&text).unwrap();
        back.migrate();
        assert_eq!(back.citations.default_style.as_deref(), Some("ieee"));
        assert_eq!(Settings::default().citations.default_style, None);
    }
}

#[cfg(test)]
mod updater_tests {
    use super::*;

    #[test]
    fn update_check_is_on_by_default_and_old_files_keep_it_on() {
        assert!(Settings::default().general.check_updates_automatically);
        let old: Settings = toml::from_str("[general]\nshow_launch_quote = false\n").unwrap();
        assert!(old.general.check_updates_automatically);
        assert_eq!(old.general.last_update_check, None);
    }

    #[test]
    fn update_preferences_round_trip() {
        let mut s = Settings::default();
        s.general.check_updates_automatically = false;
        s.general.last_update_check = Some("2026-11-05T08:12:00+00:00".into());
        let text = toml::to_string(&s).unwrap();
        let back: Settings = toml::from_str(&text).unwrap();
        assert!(!back.general.check_updates_automatically);
        assert_eq!(back.general.last_update_check.as_deref(), Some("2026-11-05T08:12:00+00:00"));
    }
}

#[cfg(test)]
mod safe_graphics_tests {
    use super::*;

    #[test]
    fn auto_reason_round_trips_and_old_files_default_off() {
        let old: Settings = toml::from_str("[general]\nshow_launch_quote = false\n").unwrap();
        assert!(!old.general.safe_graphics_mode);
        assert!(!old.general.safe_graphics_user_set);
        assert_eq!(old.general.safe_graphics_auto, None);

        let mut s = Settings::default();
        s.general.safe_graphics_mode = true;
        s.general.safe_graphics_auto = Some(SafeGraphicsAuto::BlankDmabuf);
        let text = toml::to_string(&s).unwrap();
        assert!(text.contains("safe_graphics_auto = \"blank-dmabuf\""));
        let back: Settings = toml::from_str(&text).unwrap();
        assert!(back.general.safe_graphics_mode);
        assert!(!back.general.safe_graphics_user_set);
        assert_eq!(back.general.safe_graphics_auto, Some(SafeGraphicsAuto::BlankDmabuf));
    }

    #[test]
    fn student_flip_marks_choice_and_clears_auto_reason() {
        let mut prev = Settings::default();
        prev.general.safe_graphics_mode = true;
        prev.general.safe_graphics_auto = Some(SafeGraphicsAuto::Known);
        let mut next = prev.clone();
        // The switch sends its own choice with no automatic reason.
        next.general.safe_graphics_mode = false;
        next.general.safe_graphics_user_set = true;
        next.general.safe_graphics_auto = None;
        next.note_user_change(&prev);
        assert!(next.general.safe_graphics_user_set);
        assert_eq!(next.general.safe_graphics_auto, None);
        assert!(!next.general.safe_graphics_mode);
        // Other settings do not touch the safe graphics choice.
        let mut other = prev.clone();
        other.general.show_launch_quote = false;
        other.note_user_change(&prev);
        assert!(!other.general.safe_graphics_user_set);
        assert_eq!(other.general.safe_graphics_auto, Some(SafeGraphicsAuto::Known));
    }

    #[test]
    fn deep_link_automatic_state_is_kept_as_sent() {
        let prev = Settings::default();
        let mut next = prev.clone();
        next.general.safe_graphics_mode = true;
        next.general.safe_graphics_user_set = false;
        next.general.safe_graphics_auto = Some(SafeGraphicsAuto::BlankDmabuf);
        next.note_user_change(&prev);
        assert!(next.general.safe_graphics_mode);
        assert!(!next.general.safe_graphics_user_set);
        assert_eq!(next.general.safe_graphics_auto, Some(SafeGraphicsAuto::BlankDmabuf));
    }
}

#[cfg(test)]
mod app_icon_tests {
    use super::*;

    #[test]
    fn old_and_unknown_app_icon_values_read_as_automatic() {
        let old: Settings = toml::from_str("[general]\nshow_launch_quote = false\n").unwrap();
        assert_eq!(old.general.app_icon, AppIcon::Automatic);
        assert!(!old.general.show_launch_quote);
        let future: Settings = toml::from_str("[general]\napp_icon = \"sunset\"\n").unwrap();
        assert_eq!(future.general.app_icon, AppIcon::Automatic);
    }

    #[test]
    fn app_icon_round_trips() {
        let mut s = Settings::default();
        s.general.app_icon = AppIcon::Hyperlink;
        let text = toml::to_string(&s).unwrap();
        assert!(text.contains("app_icon = \"hyperlink\""));
        assert_eq!(toml::from_str::<Settings>(&text).unwrap().general.app_icon, AppIcon::Hyperlink);
    }
}
