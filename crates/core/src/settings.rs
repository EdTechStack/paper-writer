use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The raw `[shortcuts]` table (`settings.toml`): command id → value. Unreadable entries are
/// kept as they are in the file.
pub type ShortcutTable = toml::Table;

use crate::project::EngineKind;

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
    /// `[shortcuts]`: the user's own keys, only what differs from the standard (Issue 13 §2).
    /// Raw TOML, so an entry this version can't read stays in the file. The UI never gets or
    /// sends it with the settings: `shortcuts_get` / `shortcuts_set` own it.
    #[specta(skip)]
    pub shortcuts: toml::Table,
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
            shortcuts: toml::Table::new(),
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
    /// Settings › New projects › Writing engine. `None` = not chosen there: the last
    /// project's engine, else the onboarding answer.
    pub new_project_engine: Option<EngineKind>,
    /// Settings › New projects › Back up to GitHub by default.
    pub new_project_backup: bool,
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
            new_project_engine: None,
            new_project_backup: true,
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

// ── Shortcut key text (Issue 13 §2) ─────────────────────────────────────────

/// Modifiers of a key text (`mod+shift+e`), in the one canonical order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyMods {
    /// ⌘ on the Mac, Ctrl elsewhere.
    pub mod_key: bool,
    /// Only ⌃ on the Mac.
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// One key of a key text: a printed sign (`e`, `[`, `+`) or a named physical key
/// (`1`, `left`, `f12`, `space`, `numpadadd`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyToken {
    Char(char),
    /// `KeyboardEvent.code`-style name of a named physical key (`ArrowLeft`, `F12`).
    Named(&'static str),
}

/// Parsed key text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyChord {
    pub mods: KeyMods,
    pub key: KeyToken,
}

fn named_key_code(lower: &str) -> Option<&'static str> {
    let key = match lower {
        "left" => "ArrowLeft",
        "right" => "ArrowRight",
        "up" => "ArrowUp",
        "down" => "ArrowDown",
        "space" => "Space",
        "enter" | "return" => "Enter",
        "tab" => "Tab",
        "escape" | "esc" => "Escape",
        "backspace" => "Backspace",
        "delete" => "Delete",
        "home" => "Home",
        "end" => "End",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        "insert" => "Insert",
        "f1" => "F1",
        "f2" => "F2",
        "f3" => "F3",
        "f4" => "F4",
        "f5" => "F5",
        "f6" => "F6",
        "f7" => "F7",
        "f8" => "F8",
        "f9" => "F9",
        "f10" => "F10",
        "f11" => "F11",
        "f12" => "F12",
        "f13" => "F13",
        "f14" => "F14",
        "f15" => "F15",
        "f16" => "F16",
        "f17" => "F17",
        "f18" => "F18",
        "f19" => "F19",
        "f20" => "F20",
        "f21" => "F21",
        "f22" => "F22",
        "f23" => "F23",
        "f24" => "F24",
        "numpad0" => "Numpad0",
        "numpad1" => "Numpad1",
        "numpad2" => "Numpad2",
        "numpad3" => "Numpad3",
        "numpad4" => "Numpad4",
        "numpad5" => "Numpad5",
        "numpad6" => "Numpad6",
        "numpad7" => "Numpad7",
        "numpad8" => "Numpad8",
        "numpad9" => "Numpad9",
        "numpadadd" => "NumpadAdd",
        "numpadsubtract" => "NumpadSubtract",
        "numpadmultiply" => "NumpadMultiply",
        "numpaddivide" => "NumpadDivide",
        "numpaddecimal" => "NumpadDecimal",
        "numpadenter" => "NumpadEnter",
        "numpadequal" => "NumpadEqual",
        _ => return None,
    };
    Some(key)
}

/// Parse a key text (`mod+shift+e`): modifiers in the order `mod`, `ctrl`, `alt`,
/// `shift`, then one printed sign or named physical key.
pub fn parse_key_text(text: &str) -> Result<KeyChord, String> {
    let mut rest = text.trim();
    if rest.is_empty() {
        return Err("empty shortcut".into());
    }
    let mut mods = KeyMods::default();
    let mut order = 0u8;
    while let Some((head, tail)) = rest.split_once('+') {
        let rank = match head {
            "mod" => 1,
            "ctrl" => 2,
            "alt" => 3,
            "shift" => 4,
            _ => break,
        };
        if tail.is_empty() {
            return Err(format!("missing key in `{text}`"));
        }
        if rank <= order {
            return Err(format!("modifier `{head}` out of order or repeated in `{text}`"));
        }
        order = rank;
        match head {
            "mod" => mods.mod_key = true,
            "ctrl" => mods.ctrl = true,
            "alt" => mods.alt = true,
            "shift" => mods.shift = true,
            _ => {}
        }
        rest = tail;
    }
    if rest.is_empty() {
        return Err(format!("missing key in `{text}`"));
    }
    let mut chars = rest.chars();
    let first = chars.next().unwrap();
    let key = if chars.next().is_none() {
        if first.is_whitespace() || first.is_control() {
            return Err(format!("`{rest}` is not a printable key"));
        }
        KeyToken::Char(if first.is_ascii_uppercase() { first.to_ascii_lowercase() } else { first })
    } else {
        let lower = rest.to_ascii_lowercase();
        KeyToken::Named(named_key_code(&lower).ok_or_else(|| format!("unknown key `{rest}`"))?)
    };
    Ok(KeyChord { mods, key })
}

/// One raw `[shortcuts]` entry: a list of readable key texts.
pub fn shortcut_list(value: &toml::Value) -> Result<Vec<String>, String> {
    let arr = value.as_array().ok_or_else(|| "not a list of key texts".to_string())?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let s = item.as_str().ok_or_else(|| "a shortcut is not text".to_string())?;
        parse_key_text(s).map_err(|e| format!("`{s}`: {e}"))?;
        out.push(s.to_string());
    }
    Ok(out)
}

/// Readable entries of `[shortcuts]`; unreadable ones are logged and left in the table.
pub fn readable_shortcuts(table: &toml::Table) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for (id, value) in table {
        match shortcut_list(value) {
            Ok(list) => {
                out.insert(id.clone(), list);
            }
            Err(reason) => tracing::warn!(command = %id, "ignored unreadable shortcut: {reason}"),
        }
    }
    out
}

/// Apply `shortcuts_set` changes to the raw table: `None` removes the entry, `Some(list)`
/// stores the list (possibly empty). Unknown ids are kept; a bad key text is an error.
pub fn apply_shortcut_changes(
    table: &mut toml::Table,
    changes: &BTreeMap<String, Option<Vec<String>>>,
) -> crate::AppResult<()> {
    let mut checked = Vec::with_capacity(changes.len());
    for (id, change) in changes {
        if let Some(list) = change {
            for text in list {
                parse_key_text(text)
                    .map_err(|e| crate::AppError::invalid(format!("Shortcut `{text}` is not valid")).with_detail(e))?;
            }
        }
        checked.push((id.clone(), change.clone()));
    }
    for (id, change) in checked {
        match change {
            None => {
                table.remove(&id);
            }
            Some(list) => {
                table.insert(id, toml::Value::Array(list.into_iter().map(toml::Value::String).collect()));
            }
        }
    }
    Ok(())
}

// ── Tolerant settings reading (Issue 13 F7) ─────────────────────────────────

/// Parse `settings.toml` forgivingly: a bad value costs only that value (at worst its
/// own section); everything else keeps its value. Returns the descriptions of what was
/// dropped so the caller can log them. A broken `[shortcuts]` table changes nothing else.
pub fn parse_tolerant(text: &str) -> (Settings, Vec<String>) {
    let mut dropped = Vec::new();
    let table = match toml::from_str::<toml::Table>(text) {
        Ok(t) => t,
        Err(e) => {
            dropped.push(format!("settings.toml is not valid TOML: {e}"));
            return (Settings::default(), dropped);
        }
    };
    let defaults = Settings::default();
    let mut table = table;
    let general = tolerant_section("general", table.remove("general"), &mut dropped);
    let editor = tolerant_section("editor", table.remove("editor"), &mut dropped);
    let export = tolerant_section("export", table.remove("export"), &mut dropped);
    let citations = tolerant_section("citations", table.remove("citations"), &mut dropped);
    let library = tolerant_section("library", table.remove("library"), &mut dropped);
    let latex = tolerant_section("latex", table.remove("latex"), &mut dropped);
    let onboarding = tolerant_section("onboarding", table.remove("onboarding"), &mut dropped);
    let log_filter = match table.remove("log_filter") {
        None => defaults.log_filter.clone(),
        Some(toml::Value::String(s)) => s,
        Some(other) => {
            dropped.push(format!("log_filter: expected text, got {}", other.type_str()));
            defaults.log_filter.clone()
        }
    };
    let shortcuts = match table.remove("shortcuts") {
        None => toml::Table::new(),
        Some(toml::Value::Table(t)) => t,
        Some(other) => {
            dropped.push(format!("shortcuts: expected a table, got {}", other.type_str()));
            toml::Table::new()
        }
    };
    (Settings { general, editor, export, citations, library, latex, onboarding, shortcuts, log_filter }, dropped)
}

fn tolerant_section<T>(name: &str, value: Option<toml::Value>, dropped: &mut Vec<String>) -> T
where
    T: Serialize + serde::de::DeserializeOwned + Default,
{
    let Some(value) = value else { return T::default() };
    if let Ok(parsed) = value.clone().try_into::<T>() {
        return parsed;
    }
    let Some(raw) = value.as_table() else {
        dropped.push(format!("{name}: expected a table, got {}", value.type_str()));
        return T::default();
    };
    let mut accepted = toml::Table::new();
    for (field, raw_value) in raw {
        let mut candidate = toml::Table::new();
        candidate.insert(field.clone(), raw_value.clone());
        match candidate.try_into::<T>() {
            Ok(_) => {
                accepted.insert(field.clone(), raw_value.clone());
            }
            Err(e) => dropped.push(format!("{name}.{field}: {e}")),
        }
    }
    match accepted.try_into::<T>() {
        Ok(parsed) => parsed,
        Err(e) => {
            dropped.push(format!("{name}: {e}"));
            T::default()
        }
    }
}

/// Read `settings.toml` tolerantly. A missing file returns the defaults silently.
pub fn read_settings(path: &Path) -> (Settings, Vec<String>) {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Settings::default(), Vec::new()),
        Err(e) => return (Settings::default(), vec![format!("settings.toml could not be read: {e}")]),
    };
    match String::from_utf8(bytes) {
        Ok(text) => parse_tolerant(&text),
        Err(e) => (Settings::default(), vec![format!("settings.toml is not valid UTF-8: {e}")]),
    }
}

/// The one write path for `settings.toml`. Before the first write over a lossy file it
/// keeps the broken original beside it (`settings.toml.broken`) so nothing the tolerant
/// reader dropped is lost.
pub fn write_settings(path: &Path, settings: &Settings) -> crate::AppResult<()> {
    preserve_broken_settings(path)?;
    let text = toml::to_string_pretty(settings)?;
    crate::fsutil::write_atomic(path, text.as_bytes())?;
    Ok(())
}

fn preserve_broken_settings(path: &Path) -> crate::AppResult<()> {
    if !path.is_file() {
        return Ok(());
    }
    let (_, dropped) = read_settings(path);
    if dropped.is_empty() {
        return Ok(());
    }
    let broken = path.with_file_name("settings.toml.broken");
    std::fs::copy(path, &broken)?;
    tracing::warn!(file = %broken.display(), dropped = ?dropped, "kept a copy of the broken settings file");
    Ok(())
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

#[cfg(test)]
mod new_project_defaults_tests {
    use super::*;

    #[test]
    fn old_files_keep_todays_new_project_defaults() {
        let old: Settings = toml::from_str("[general]\nshow_launch_quote = false\n").unwrap();
        assert_eq!(old.general.new_project_engine, None);
        assert!(old.general.new_project_backup);
        assert_eq!(Settings::default().general.new_project_engine, None);
        assert!(Settings::default().general.new_project_backup);
    }

    #[test]
    fn new_project_defaults_round_trip() {
        let mut s = Settings::default();
        s.general.new_project_engine = Some(EngineKind::Latex);
        s.general.new_project_backup = false;
        let text = toml::to_string(&s).unwrap();
        assert!(text.contains("new_project_engine = \"latex\""), "{text}");
        assert!(text.contains("new_project_backup = false"), "{text}");
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(back.general.new_project_engine, Some(EngineKind::Latex));
        assert!(!back.general.new_project_backup);
    }
}

#[cfg(test)]
mod tolerant_tests {
    use super::*;

    #[test]
    fn one_bad_value_costs_only_that_value_and_keeps_other_sections() {
        let text = r#"
[general]
show_launch_quote = false
open_last_project_on_launch = "not a switch"

[editor]
font_size = "big"
wrap_lines = false

[export]
open_after_export = true
"#;
        let (s, dropped) = parse_tolerant(text);
        assert!(!s.general.show_launch_quote);
        assert!(s.general.open_last_project_on_launch, "bad field falls back to its default");
        assert_eq!(s.editor.font_size, 13);
        assert!(!s.editor.wrap_lines);
        assert!(s.export.open_after_export);
        assert_eq!(dropped.len(), 2, "{dropped:?}");
        assert!(dropped.iter().any(|d| d.contains("general.open_last_project_on_launch")));
        assert!(dropped.iter().any(|d| d.contains("editor.font_size")));
    }

    #[test]
    fn every_option_field_is_kept_beside_a_bad_value() {
        let mut s = Settings::default();
        s.general.default_project_location = Some(PathBuf::from("/tmp/projects"));
        s.general.last_update_check = Some("2026-12-27T10:00:00+00:00".into());
        s.general.safe_graphics_auto = Some(SafeGraphicsAuto::Known);
        s.export.folder = Some(PathBuf::from("/tmp/exports"));
        s.export.default_preset = Some("review".into());
        s.library.unpaywall_email = Some("a@b.c".into());
        s.latex.use_system = Some(PathBuf::from("/opt/tex"));
        s.onboarding.step = Some("engine".into());
        s.onboarding.engine = Some("typst".into());
        s.onboarding.backup_choice = Some("local".into());
        s.onboarding.pending_repo = Some(PendingRepo {
            owner: "o".into(),
            name: "n".into(),
            private: true,
            clone_url: "https://example.test/o/n".into(),
            auto_backup: true,
        });
        s.onboarding.library_import =
            Some(StagedLibraryImport { source: "zotero".into(), path: PathBuf::from("/tmp/zotero"), items: 42 });
        s.editor.wrap_lines = false;
        let mut table: toml::Table = toml::from_str(&toml::to_string(&s).unwrap()).unwrap();
        table
            .get_mut("editor")
            .unwrap()
            .as_table_mut()
            .unwrap()
            .insert("font_size".into(), toml::Value::String("huge".into()));
        let text = toml::to_string(&table).unwrap();
        let (back, dropped) = parse_tolerant(&text);
        assert_eq!(dropped.len(), 1, "{dropped:?}");
        assert!(dropped[0].contains("editor.font_size"));
        assert_eq!(back.general.default_project_location, s.general.default_project_location);
        assert_eq!(back.general.last_update_check, s.general.last_update_check);
        assert_eq!(back.general.safe_graphics_auto, s.general.safe_graphics_auto);
        assert_eq!(back.export.folder, s.export.folder);
        assert_eq!(back.export.default_preset, s.export.default_preset);
        assert_eq!(back.library.unpaywall_email, s.library.unpaywall_email);
        assert_eq!(back.latex.use_system, s.latex.use_system);
        assert_eq!(back.onboarding.step, s.onboarding.step);
        assert_eq!(back.onboarding.engine, s.onboarding.engine);
        assert_eq!(back.onboarding.backup_choice, s.onboarding.backup_choice);
        assert_eq!(back.onboarding.pending_repo, s.onboarding.pending_repo);
        assert_eq!(back.onboarding.library_import, s.onboarding.library_import);
        assert!(!back.editor.wrap_lines);
        assert_eq!(back.editor.font_size, 13);
    }

    #[test]
    fn broken_shortcuts_table_or_non_table_changes_nothing_else() {
        let text = r#"
[general]
show_launch_quote = false
[shortcuts]
"export.pdf" = ["mod+e"]
"version.save" = "not a list"
"future.command" = ["mod+j"]
"#;
        let (s, dropped) = parse_tolerant(text);
        assert!(!s.general.show_launch_quote);
        assert!(dropped.is_empty(), "shortcut entries are read lazily: {dropped:?}");
        assert_eq!(s.shortcuts.len(), 3);

        let (s, dropped) = parse_tolerant("shortcuts = \"nope\"\n[general]\nshow_launch_quote = false\n");
        assert!(!s.general.show_launch_quote);
        assert!(s.shortcuts.is_empty());
        assert_eq!(dropped.len(), 1, "{dropped:?}");
    }

    #[test]
    fn readable_shortcuts_returns_only_lists_of_valid_key_texts() {
        let table: toml::Table = toml::from_str(
            r#"
"export.pdf" = ["mod+e"]
"version.save" = ["not+a+key"]
"backup.now" = "mod+b"
"future.command" = ["mod+j"]
"go.reading" = []
"#,
        )
        .unwrap();
        let readable = readable_shortcuts(&table);
        assert_eq!(readable.get("export.pdf").unwrap(), &vec!["mod+e".to_string()]);
        assert_eq!(readable.get("future.command").unwrap(), &vec!["mod+j".to_string()]);
        assert_eq!(readable.get("go.reading").unwrap(), &Vec::<String>::new());
        assert!(!readable.contains_key("version.save"));
        assert!(!readable.contains_key("backup.now"));
        // Unreadable entries stay in the raw table.
        assert_eq!(table.len(), 5);
    }

    #[test]
    fn shortcut_changes_remove_clear_set_and_keep_unknown_ids() {
        let mut table: toml::Table = toml::from_str(
            r#"
"export.pdf" = ["mod+e"]
"version.save" = "broken value"
"future.command" = ["mod+j"]
"#,
        )
        .unwrap();
        let changes = BTreeMap::from([
            ("export.pdf".to_string(), None),
            ("go.reading".to_string(), Some(Vec::new())),
            ("backup.now".to_string(), Some(vec!["mod+shift+b".to_string()])),
        ]);
        apply_shortcut_changes(&mut table, &changes).unwrap();
        assert!(!table.contains_key("export.pdf"));
        assert_eq!(table.get("go.reading").unwrap().as_array().unwrap().len(), 0);
        assert_eq!(table.get("backup.now").unwrap().as_array().unwrap().len(), 1);
        assert!(table.contains_key("future.command"));
        assert!(table.contains_key("version.save"), "unreadable entries stay");
        let bad = BTreeMap::from([("export.pdf".to_string(), Some(vec!["mod+nope".to_string()]))]);
        assert!(apply_shortcut_changes(&mut table, &bad).is_err());
        assert!(!table.contains_key("export.pdf"));
    }

    #[test]
    fn broken_settings_file_is_copied_before_the_first_write() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.toml");
        let broken = tmp.path().join("settings.toml.broken");
        let text = "[general]\nshow_launch_quote = false\nopen_last_project_on_launch = \"nope\"\n";
        std::fs::write(&path, text).unwrap();
        let (settings, dropped) = read_settings(&path);
        assert!(!settings.general.show_launch_quote);
        assert_eq!(dropped.len(), 1);
        assert!(!broken.exists(), "no copy until the first write");

        let mut keep = settings.clone();
        keep.general.show_launch_quote = true;
        write_settings(&path, &keep).unwrap();
        assert_eq!(std::fs::read_to_string(&broken).unwrap(), text);
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(!written.contains("nope"), "bad value is gone after the write");

        // A clean file does not replace the broken copy.
        keep.general.show_launch_quote = false;
        write_settings(&path, &keep).unwrap();
        assert_eq!(std::fs::read_to_string(&broken).unwrap(), text);
    }

    #[test]
    fn key_text_parses_contract_order_signs_and_named_keys() {
        let chord = parse_key_text("mod+ctrl+alt+shift+e").unwrap();
        assert!(chord.mods.mod_key && chord.mods.ctrl && chord.mods.alt && chord.mods.shift);
        assert_eq!(chord.key, KeyToken::Char('e'));
        assert_eq!(parse_key_text("mod+[").unwrap().key, KeyToken::Char('['));
        assert_eq!(parse_key_text("mod++").unwrap().key, KeyToken::Char('+'));
        assert_eq!(parse_key_text("mod+left").unwrap().key, KeyToken::Named("ArrowLeft"));
        assert_eq!(parse_key_text("f12").unwrap().key, KeyToken::Named("F12"));
        assert_eq!(parse_key_text("numpadadd").unwrap().key, KeyToken::Named("NumpadAdd"));
        assert_eq!(parse_key_text("space").unwrap().key, KeyToken::Named("Space"));
        assert!(parse_key_text("shift+mod+e").is_err(), "order is fixed");
        assert!(parse_key_text("mod+mod+e").is_err());
        assert!(parse_key_text("mod+").is_err());
        assert!(parse_key_text("mod+bogus").is_err());
        assert!(parse_key_text("").is_err());
    }
}
