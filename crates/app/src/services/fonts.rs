//! Issue 11 §8 fonts: one list of fonts for New Project and Document Settings,
//! and one path that keeps a chosen font with the project.
//!
//! - The list scans the bundled `fonts-thesis` dirs, the project's `fonts/`
//!   (when a project is given) and the computer's font folders (fontdb, the
//!   same scan the Typst engine uses through typst-kit). System fonts are
//!   scanned once per process and cached; the command runs on a blocking thread.
//! - A chosen installed family or picked font file is copied to `fonts/` so
//!   every compile (writing, preview, export, diff, thumbnails, LaTeX) finds it.
//!   Existing files are never overwritten; bad or restricted files change nothing.
//! - [`project_font_dirs`] is the one place that answers "which font folders
//!   does this project compile with" (bundled + project `fonts/`).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::UNIX_EPOCH;

use components::ComponentsManager;
use fontdb::{Database, Source, Stretch, Style as DbStyle};
use skrifa::raw::TableProvider;
use skrifa::raw::tables::os2::SelectionFlags;
use skrifa::string::StringId;
use skrifa::{FontRef, MetadataProvider};
use tw_core::citation::{CitationKind, styles as citation_styles};
use tw_core::project::{CreateProjectParams, EngineKind, LatexCompiler, Manifest, code};
use tw_core::{AppError, AppResult, ProjectId};

use crate::commands::fonts::{FixedStyleFact, FontFamilyInfo, FontFiles, FontsList, TemplateFacts, TemplatePartFact};
use crate::state::AppState;

/// Largest font file that may enter a project (Issue 11 §8 fonts).
pub const MAX_FONT_BYTES: u64 = 20 * 1024 * 1024;
/// Body sizes for a standard LaTeX class (`10pt`, `11pt`, `12pt` only).
const STANDARD_LATEX_SIZES: [f64; 3] = [10.0, 11.0, 12.0];

/// Font folders a project compiles with: the bundled `fonts-thesis` dirs and
/// the project's own `fonts/` folder (when it exists).
pub fn project_font_dirs(components: &ComponentsManager, project_root: &Path) -> Vec<PathBuf> {
    let mut dirs = components.font_dirs();
    let own = project_root.join("fonts");
    if own.is_dir() {
        dirs.push(own);
    }
    dirs
}

/// True when `size` is 6–24 pt on a half-point step.
pub fn valid_body_size(size: f64) -> bool {
    templates::validate_body_size(size).is_ok()
}

/// Missing usual faces (`bold`, `italic`, `bold italic`) of a family that lives
/// in the project (or bundled) fonts. Unknown / typical families report none.
pub fn missing_faces_for(
    components: &ComponentsManager,
    project_root: &Path,
    engine: EngineKind,
    family: &str,
) -> Vec<String> {
    let family = family.trim();
    if family.is_empty() {
        return Vec::new();
    }
    let allow_variable = engine != EngineKind::Latex;
    let lookup = |map: &BTreeMap<String, FamilyRecord>| {
        map.get_key_value(family)
            .or_else(|| map.iter().find(|(name, _)| name.eq_ignore_ascii_case(family)))
            .map(|(_, record)| missing_labels(&files_of(record)))
    };
    if let Some(missing) = lookup(&families_cached(&[project_root.join("fonts")], allow_variable)) {
        return missing;
    }
    if let Some(missing) = lookup(&families_cached(&components.font_dirs(), allow_variable)) {
        return missing;
    }
    Vec::new()
}

// ── Font records ─────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Default)]
struct FontAxes {
    any: bool,
    wght: bool,
    italic: bool,
}

impl FontAxes {
    fn of(font: &FontRef) -> Self {
        let mut axes = FontAxes::default();
        for axis in font.axes().iter() {
            axes.any = true;
            match &axis.tag().to_be_bytes() {
                b"wght" => axes.wght = true,
                b"ital" | b"slnt" => axes.italic = true,
                _ => {}
            }
        }
        axes
    }

    fn variable(&self) -> bool {
        self.any
    }
}

#[derive(Clone, Debug)]
struct FaceRecord {
    family: String,
    style: DbStyle,
    weight: u16,
    stretch: Stretch,
    path: PathBuf,
    index: u32,
    variable: bool,
    axes: FontAxes,
}

#[derive(Clone, Debug, Default)]
struct FamilyRecord {
    regular: Option<FaceRecord>,
    bold: Option<FaceRecord>,
    italic: Option<FaceRecord>,
    bold_italic: Option<FaceRecord>,
}

impl FamilyRecord {
    fn face(&self, role: FontRole) -> Option<&FaceRecord> {
        match role {
            FontRole::Regular => self.regular.as_ref(),
            FontRole::Bold => self.bold.as_ref(),
            FontRole::Italic => self.italic.as_ref(),
            FontRole::BoldItalic => self.bold_italic.as_ref(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FontRole {
    Regular,
    Bold,
    Italic,
    BoldItalic,
}

impl FontRole {
    const ALL: [FontRole; 4] = [FontRole::Regular, FontRole::Bold, FontRole::Italic, FontRole::BoldItalic];

    fn suffix(self) -> &'static str {
        match self {
            FontRole::Regular => "Regular",
            FontRole::Bold => "Bold",
            FontRole::Italic => "Italic",
            FontRole::BoldItalic => "BoldItalic",
        }
    }

    fn key(self) -> &'static str {
        match self {
            FontRole::Regular => "body-font-regular",
            FontRole::Bold => "body-font-bold",
            FontRole::Italic => "body-font-italic",
            FontRole::BoldItalic => "body-font-bold-italic",
        }
    }
}

#[derive(Default)]
struct SystemScan {
    typst: BTreeMap<String, FamilyRecord>,
    latex: BTreeMap<String, FamilyRecord>,
}

impl SystemScan {
    fn families(&self, allow_variable: bool) -> &BTreeMap<String, FamilyRecord> {
        if allow_variable { &self.typst } else { &self.latex }
    }
}

/// System fonts, scanned once per process (fontdb: macOS / Windows / Linux font folders).
fn system_scan() -> &'static SystemScan {
    static SCAN: OnceLock<SystemScan> = OnceLock::new();
    SCAN.get_or_init(|| {
        let mut db = Database::new();
        db.load_system_fonts();
        load_adobe_fonts(&mut db);
        let records = scan_db(&db);
        SystemScan { typst: families_from_records(records.clone(), true), latex: families_from_records(records, false) }
    })
}

/// Adobe fonts in the user's shared font folders, like typst-kit's `system()`.
fn load_adobe_fonts(db: &mut Database) {
    let Some(data) = dirs::data_dir() else { return };
    let base = data.join("Adobe");
    let prefix = if cfg!(target_os = "macos") { "." } else { "" };
    let subdirs = [format!("CoreSync/plugins/livetype/{prefix}r"), format!("{prefix}User Owned Fonts")];
    for subdir in subdirs {
        let Ok(entries) = std::fs::read_dir(base.join(subdir)) else { continue };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_file() {
                let _ = db.load_font_file(entry.path());
            }
        }
    }
}

fn scan_dirs(dirs: &[PathBuf]) -> Vec<FaceRecord> {
    let mut db = Database::new();
    for dir in dirs {
        if dir.is_dir() {
            db.load_fonts_dir(dir);
        }
    }
    scan_db(&db)
}

type FolderState = Vec<(PathBuf, u64, u128)>;
type FolderMap = Arc<BTreeMap<String, FamilyRecord>>;

static FOLDER_CACHE: OnceLock<Mutex<HashMap<(FolderState, bool), FolderMap>>> = OnceLock::new();

/// Font files in `dirs` with their size and modified time: the cache key for
/// "the folder state changed". Reads names only, never parses a font.
fn folder_state(dirs: &[PathBuf]) -> FolderState {
    fn walk(dir: &Path, depth: usize, out: &mut Vec<(PathBuf, u64, u128)>) {
        if depth > 8 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                walk(&path, depth + 1, out);
            } else if kind.is_file() && is_font_file(&path) {
                let Ok(meta) = entry.metadata() else { continue };
                let mtime =
                    meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
                out.push((path, meta.len(), mtime));
            }
        }
    }
    let mut out = Vec::new();
    for dir in dirs {
        walk(dir, 0, &mut out);
    }
    out.sort();
    out
}

fn is_font_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc" | "otc"))
}

/// Families of a folder set, scanned once per folder state (bundled fonts and
/// project fonts stay cached until a file appears, disappears or changes).
fn families_cached(dirs: &[PathBuf], allow_variable: bool) -> FolderMap {
    let key = (folder_state(dirs), allow_variable);
    let cache = FOLDER_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(found) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return found.clone();
    }
    let families = Arc::new(families_from_records(scan_dirs(dirs), allow_variable));
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if guard.len() > 16 {
        guard.clear();
    }
    guard.insert(key, families.clone());
    families
}

fn scan_db(db: &Database) -> Vec<FaceRecord> {
    let mut out = Vec::new();
    for face in db.faces() {
        let path = match &face.source {
            Source::File(path) | Source::SharedFile(path, _) => path.clone(),
            Source::Binary(_) => continue,
        };
        let Some(Some(parsed)) = db.with_face_data(face.id, parse_face) else { continue };
        let Some(family) = parsed.family else { continue };
        if parsed.restricted || !parsed.text || excluded_family(&family) {
            continue;
        }
        out.push(FaceRecord {
            family,
            style: face.style,
            weight: face.weight.0,
            stretch: face.stretch,
            path,
            index: face.index,
            variable: parsed.variable,
            axes: parsed.axes,
        });
    }
    out
}

fn variable_serves(face: &FaceRecord, role: FontRole) -> bool {
    if !face.variable {
        return false;
    }
    let upright = face.style == DbStyle::Normal;
    match role {
        FontRole::Regular => upright && face.weight <= 500,
        FontRole::Bold => upright && (face.axes.wght || face.weight >= 600),
        FontRole::Italic => !upright || face.axes.italic,
        FontRole::BoldItalic => (!upright || face.axes.italic) && (face.axes.wght || face.weight >= 600),
    }
}

fn families_from_records(records: Vec<FaceRecord>, allow_variable: bool) -> BTreeMap<String, FamilyRecord> {
    let mut grouped: BTreeMap<String, Vec<FaceRecord>> = BTreeMap::new();
    for record in records {
        if excluded_family(&record.family) || (record.variable && !allow_variable) {
            continue;
        }
        grouped.entry(record.family.clone()).or_default().push(record);
    }
    let mut out = BTreeMap::new();
    for (name, faces) in grouped {
        let pick = |role: FontRole| -> Option<FaceRecord> {
            let static_face = match role {
                FontRole::Regular => pick_face(&faces, false, 300, 500, 400),
                FontRole::Bold => pick_face(&faces, false, 600, 1000, 700),
                FontRole::Italic => pick_face(&faces, true, 300, 500, 400),
                FontRole::BoldItalic => pick_face(&faces, true, 600, 1000, 700),
            };
            static_face.or_else(|| pick_variable(&faces, role))
        };
        let Some(regular) = pick(FontRole::Regular) else { continue };
        let bold = pick(FontRole::Bold);
        let italic = pick(FontRole::Italic);
        let bold_italic = pick(FontRole::BoldItalic);
        out.insert(name, FamilyRecord { regular: Some(regular), bold, italic, bold_italic });
    }
    out
}

fn pick_face(faces: &[FaceRecord], italic: bool, min: u16, max: u16, target: u16) -> Option<FaceRecord> {
    faces
        .iter()
        .filter(|f| !f.variable && (f.style != DbStyle::Normal) == italic && (min..=max).contains(&f.weight))
        .min_by_key(|f| {
            (f.weight.abs_diff(target), u8::from(f.stretch != Stretch::Normal), f.path.to_string_lossy().into_owned())
        })
        .cloned()
}

fn pick_variable(faces: &[FaceRecord], role: FontRole) -> Option<FaceRecord> {
    faces
        .iter()
        .filter(|f| variable_serves(f, role))
        .min_by_key(|f| {
            let upright = f.style == DbStyle::Normal;
            let style_penalty = match role {
                FontRole::Regular | FontRole::Bold => u8::from(!upright),
                FontRole::Italic | FontRole::BoldItalic => u8::from(upright && !f.axes.italic),
            };
            (style_penalty, u8::from(f.stretch != Stretch::Normal), f.path.to_string_lossy().into_owned())
        })
        .cloned()
}

/// Names that are never offered: icon/symbol fonts and the computer's own
/// interface fonts that cannot be embedded.
fn excluded_family(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    if n.is_empty() {
        return true;
    }
    if n.starts_with('.') || n.starts_with("sf ") || n.starts_with("sf-") || n.starts_with("sfns") {
        return true;
    }
    if n.contains("apple system") || n.contains("system ui") || n.contains("system font") {
        return true;
    }
    const ICON_WORDS: [&str; 27] = [
        "icon",
        "awesome",
        "symbol",
        "emoji",
        "dingbat",
        "wingding",
        "webding",
        "material ",
        "mdl2",
        "fluent icon",
        "lastresort",
        "last resort",
        "braille",
        "keyboard",
        "octicons",
        "ionicons",
        "themify",
        "linearicon",
        "typicon",
        "entypo",
        "fontico",
        "simple line",
        "glyph",
        "noto music",
        "noto sans math",
        "noto sans symbol",
        "segoe ui symbol",
    ];
    ICON_WORDS.iter().any(|w| n.contains(w))
}

// ── Listing ──────────────────────────────────────────────────────────────────

/// `fonts_list` (blocking part runs on a worker thread).
pub async fn list(
    state: &AppState,
    project_id: Option<ProjectId>,
    template_id: Option<String>,
    template_variant: Option<String>,
) -> AppResult<FontsList> {
    let components = state.components.clone();
    let root = match project_id {
        Some(id) => Some(state.store.require_project(id)?.path),
        None => None,
    };
    crate::services::blocking(move || {
        let project_manifest = root.as_ref().and_then(|r| tw_core::project::read_manifest(r).ok());
        let pinned = project_manifest.as_ref().map(|m| (m.template.id.clone(), m.template.version.clone()));
        let (template_id, template_version) = match pinned {
            Some((id, version)) => (Some(id), Some(version)),
            None => (template_id, None),
        };
        let manifest = template_id.as_deref().and_then(|id| {
            if let Some(version) = template_version.as_deref() {
                let path = templates::template_dir(components.components_dir(), id, version).join("template.toml");
                if let Ok(text) = std::fs::read_to_string(path)
                    && let Ok(manifest) = templates::TemplateManifest::parse(&text)
                {
                    return Some(manifest);
                }
            }
            templates::registry::manifest(components.components_dir(), id).map(|(m, _)| m)
        });
        let engine = project_manifest.as_ref().map(|m| m.engine.kind).or_else(|| manifest.as_ref().map(|m| m.engine));
        let allow_variable = engine != Some(EngineKind::Latex);
        let bundled = families_cached(&components.font_dirs(), allow_variable);
        let project = root
            .as_ref()
            .map(|r| families_cached(&[r.join("fonts")], allow_variable))
            .unwrap_or_else(|| Arc::new(BTreeMap::new()));
        let typical =
            manifest.as_ref().and_then(|m| m.typography.as_ref()).map(|t| t.body_font.clone()).unwrap_or_default();
        let pdflatex = is_pdflatex(manifest.as_ref(), project_manifest.as_ref());
        let fixed = fixed_reason(manifest.as_ref(), project_manifest.as_ref());
        let sizes = body_sizes_for(manifest.as_ref(), pdflatex);
        let facts = manifest.as_ref().map(|m| template_facts(m, template_variant.as_deref(), &sizes, fixed.clone()));
        Ok(build_list(&bundled, &project, system_scan().families(allow_variable), &typical, fixed, sizes, facts))
    })
    .await
}

fn is_pdflatex(manifest: Option<&templates::TemplateManifest>, project: Option<&Manifest>) -> bool {
    let Some(m) = manifest else { return false };
    if !m.is_latex() {
        return false;
    }
    let compiler = project
        .and_then(|p| p.engine.latex.map(|l| l.compiler))
        .or_else(|| m.latex().compiler)
        .unwrap_or(LatexCompiler::Lualatex);
    compiler == LatexCompiler::Pdflatex
}

fn fixed_reason(manifest: Option<&templates::TemplateManifest>, project: Option<&Manifest>) -> Option<String> {
    let m = manifest?;
    if is_pdflatex(Some(m), project) {
        return Some(format!("{} uses pdfLaTeX, which can't load your own fonts.", m.name));
    }
    match m.typography.as_ref() {
        Some(ty) if !ty.body_font.is_empty() => None,
        _ => Some(format!("{} uses a fixed font.", m.name)),
    }
}

fn files_of(record: &FamilyRecord) -> FontFiles {
    let face = |role: FontRole| {
        record.face(role).map(|f| (f.path.file_name().map(|n| n.to_string_lossy().into_owned()), f.index))
    };
    let (regular, bold, italic, bold_italic) =
        (face(FontRole::Regular), face(FontRole::Bold), face(FontRole::Italic), face(FontRole::BoldItalic));
    FontFiles {
        regular: regular.as_ref().and_then(|f| f.0.clone()),
        bold: bold.as_ref().and_then(|f| f.0.clone()),
        italic: italic.as_ref().and_then(|f| f.0.clone()),
        bold_italic: bold_italic.as_ref().and_then(|f| f.0.clone()),
        regular_index: regular.map(|f| f.1),
        bold_index: bold.map(|f| f.1),
        italic_index: italic.map(|f| f.1),
        bold_italic_index: bold_italic.map(|f| f.1),
    }
}

/// Body sizes the template allows (6–24 pt half steps, or a standard LaTeX class list).
fn body_sizes_for(manifest: Option<&templates::TemplateManifest>, pdflatex: bool) -> Vec<f64> {
    let variable_size = !pdflatex
        && match manifest {
            None => true,
            Some(m) => m.typography.as_ref().is_some_and(|t| !t.body_size.is_empty()),
        };
    if variable_size { templates::body_sizes() } else { STANDARD_LATEX_SIZES.to_vec() }
}

/// New Project facts read from a template manifest (Issue 11 §8, 18F–18M).
pub fn template_facts(
    manifest: &templates::TemplateManifest,
    variant: Option<&str>,
    sizes: &[f64],
    fixed_font_reason: Option<String>,
) -> TemplateFacts {
    let ty = manifest.typography.clone().unwrap_or_default();
    let toggle = |key: &str| key != "toc" && key != "bibliography";
    let parts = manifest
        .front_matter
        .iter()
        .map(|item| TemplatePartFact {
            key: item.key.clone(),
            label: item.label.clone(),
            default: item.default,
            toggle: toggle(&item.key),
        })
        .collect();
    let always_parts = manifest
        .front_matter
        .iter()
        .filter(|item| !toggle(&item.key) && item.default)
        .map(|item| item.key.clone())
        .collect();
    let abstract_languages = manifest
        .front_matter
        .iter()
        .find(|item| item.key == "abstract")
        .and_then(|item| item.options.as_ref())
        .and_then(|options| options.get("languages"))
        .and_then(|value| value.as_array())
        .map(|rows| rows.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let default_font = ty.body_font.first().cloned();
    // A template without a size list prints its own size; Create refuses another one.
    let sizes = if ty.body_size.is_empty() { &[] } else { sizes };
    let default_size = if ty.body_size.contains(&11) { Some(11.0) } else { ty.body_size.first().map(|n| *n as f64) };
    let fixed_style = manifest.fixed_citation_style().map(|raw| {
        let known = citation_styles().into_iter().find(|s| {
            s.id == raw || s.biblatex.as_ref().is_some_and(|b| b.style == raw) || s.typst_name.as_deref() == Some(raw)
        });
        let id = known.as_ref().map(|s| s.id.clone()).unwrap_or_else(|| raw.to_string());
        let name = manifest
            .fixed_citation_style_name()
            .map(str::to_string)
            .or_else(|| known.as_ref().map(|s| s.name.clone()))
            .unwrap_or_else(|| raw.to_string());
        let kind = known.as_ref().map(|s| s.kind).unwrap_or(CitationKind::AuthorDate);
        FixedStyleFact { id, name, kind }
    });
    let kinds = match variant {
        Some(v) => manifest
            .variants
            .iter()
            .find(|x| x.id == v)
            .map(|x| x.kinds.clone())
            .filter(|k| !k.is_empty())
            .unwrap_or_else(|| manifest.kinds.clone()),
        None if manifest.kinds.is_empty() => {
            let mut out = Vec::new();
            for v in &manifest.variants {
                for kind in &v.kinds {
                    if !out.contains(kind) {
                        out.push(*kind);
                    }
                }
            }
            out
        }
        None => manifest.kinds.clone(),
    };
    TemplateFacts {
        engine: manifest.engine,
        kinds,
        parts,
        always_parts,
        abstract_languages,
        typical_fonts: ty.body_font.clone(),
        default_font,
        default_size,
        fixed_font_reason,
        citation_styles: ty.citation_styles.clone(),
        fixed_style,
        sizes: sizes.to_vec(),
    }
}

fn build_list(
    bundled: &BTreeMap<String, FamilyRecord>,
    project: &BTreeMap<String, FamilyRecord>,
    installed: &BTreeMap<String, FamilyRecord>,
    typical: &[String],
    fixed: Option<String>,
    sizes: Vec<f64>,
    facts: Option<TemplateFacts>,
) -> FontsList {
    let mut names: BTreeSet<String> = BTreeSet::new();
    names.extend(typical.iter().cloned());
    names.extend(bundled.keys().cloned());
    names.extend(project.keys().cloned());
    names.extend(installed.keys().cloned());
    let is_typical = |name: &str| typical.iter().any(|t| t.eq_ignore_ascii_case(name));
    let mut families: Vec<FontFamilyInfo> = names
        .into_iter()
        .map(|name| {
            let hard = project.get(&name).or_else(|| bundled.get(&name)).or_else(|| installed.get(&name));
            let files = hard.map(files_of).unwrap_or_default();
            FontFamilyInfo {
                typical: is_typical(&name),
                bundled: bundled.contains_key(&name),
                in_project: project.contains_key(&name),
                installed: installed.contains_key(&name),
                missing_faces: missing_labels(&files),
                files,
                name,
            }
        })
        .collect();
    families.sort_by(|a, b| {
        let rank = |f: &FontFamilyInfo| {
            if let Some(i) = typical.iter().position(|t| t.eq_ignore_ascii_case(&f.name)) {
                (0usize, i, String::new())
            } else {
                (1, 0, f.name.to_ascii_lowercase())
            }
        };
        rank(a).cmp(&rank(b))
    });
    FontsList { families, typical: typical.to_vec(), fixed, sizes, facts }
}

// ── Planning a font for a project ────────────────────────────────────────────

/// What choosing a body font will copy (and which files the LaTeX template
/// should load from `fonts/`).
#[derive(Clone, Debug, Default)]
pub struct FontPlan {
    /// Canonical family name stored in the template config.
    pub family: String,
    /// Face file names inside `fonts/` (empty when the font is bundled or typical).
    pub faces: FontFiles,
    /// New files to write under `fonts/` (`file name`, bytes).
    files: Vec<(String, Vec<u8>)>,
    /// Faces this family does not have: `bold`, `italic`, `bold italic`.
    pub missing_faces: Vec<String>,
}

impl FontPlan {
    pub fn new_files(&self) -> &[(String, Vec<u8>)] {
        &self.files
    }

    pub fn has_new_files(&self) -> bool {
        !self.files.is_empty()
    }
}

fn missing_labels(faces: &FontFiles) -> Vec<String> {
    if faces.regular.is_none() && faces.bold.is_none() && faces.italic.is_none() && faces.bold_italic.is_none() {
        return Vec::new();
    }
    let mut out = Vec::new();
    if faces.bold.is_none() {
        out.push("bold".into());
    }
    if faces.italic.is_none() {
        out.push("italic".into());
    }
    if faces.bold_italic.is_none() {
        out.push("bold italic".into());
    }
    out
}

fn make_plan(family: String, faces: FontFiles, files: Vec<(String, Vec<u8>)>) -> FontPlan {
    let missing_faces = missing_labels(&faces);
    FontPlan { family, faces, files, missing_faces }
}

/// A template's usual font: no folder, component or system font scan.
fn typical_plan(typical: &[String], raw: &str) -> Option<FontPlan> {
    let raw = raw.trim();
    typical
        .iter()
        .find(|t| t.eq_ignore_ascii_case(raw))
        .map(|name| make_plan(name.clone(), FontFiles::default(), Vec::new()))
}

/// Resolve a body font for a new project (before its folder exists). Mutates
/// `params.body_font` to the canonical family name when a font was chosen.
pub fn plan_for_create(
    components: &ComponentsManager,
    manifest: &templates::TemplateManifest,
    params: &mut CreateProjectParams,
) -> AppResult<Option<FontPlan>> {
    let Some(raw) = params.body_font.as_deref() else { return Ok(None) };
    if raw.trim().is_empty() {
        return Ok(None);
    }
    let Some(ty) = manifest.typography.as_ref().filter(|t| !t.body_font.is_empty()) else { return Ok(None) };
    if let Some(plan) = typical_plan(&ty.body_font, raw) {
        params.body_font = Some(plan.family.clone());
        return Ok(Some(plan));
    }
    let allow_variable = params.engine != EngineKind::Latex;
    let plan = plan_body_font(&components.font_dirs(), None, &ty.body_font, raw, allow_variable, || {
        system_scan().families(allow_variable)
    })?;
    params.body_font = Some(plan.family.clone());
    Ok(Some(plan))
}

/// Resolve a body font for an existing project (Document Settings).
pub fn plan_for_project(
    components: &ComponentsManager,
    project_root: &Path,
    manifest: &templates::TemplateManifest,
    engine: EngineKind,
    raw: &str,
) -> AppResult<FontPlan> {
    let typical = manifest.typography.as_ref().map(|t| t.body_font.as_slice()).unwrap_or(&[]);
    if let Some(plan) = typical_plan(typical, raw) {
        return Ok(plan);
    }
    let allow_variable = engine != EngineKind::Latex;
    plan_body_font(&components.font_dirs(), Some(project_root), typical, raw, allow_variable, || {
        system_scan().families(allow_variable)
    })
}

fn plan_body_font<'a>(
    bundled_dirs: &[PathBuf],
    project_root: Option<&Path>,
    typical: &[String],
    raw: &str,
    allow_variable: bool,
    installed: impl FnOnce() -> &'a BTreeMap<String, FamilyRecord>,
) -> AppResult<FontPlan> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(AppError::invalid("Body font can't be empty").with_detail(code::FONT));
    }
    let path = Path::new(raw);
    let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase());
    let looks_like_path = raw.contains('/')
        || raw.contains('\\')
        || ext.as_deref().is_some_and(|e| matches!(e, "ttf" | "otf" | "ttc" | "otc"));
    if looks_like_path {
        if !matches!(ext.as_deref(), Some("ttf" | "otf" | "ttc")) {
            return Err(AppError::invalid("Choose a .ttf, .otf or .ttc font file").with_detail(code::FONT_BAD_EXT));
        }
        if !path.is_file() {
            return Err(AppError::invalid("Font file not found").with_detail(code::FONT_NOT_FOUND));
        }
        return plan_from_file(project_root, path, ext.as_deref().unwrap_or("ttf"), allow_variable);
    }

    // A template's usual font answers at once: no folder or system scan. It is
    // provided by the template's font package even before that package is installed.
    if let Some(name) = typical.iter().find(|t| t.eq_ignore_ascii_case(raw)) {
        return Ok(make_plan(name.clone(), FontFiles::default(), Vec::new()));
    }

    let find = |map: &BTreeMap<String, FamilyRecord>| -> Option<(String, FamilyRecord)> {
        if let Some((name, rec)) = map.get_key_value(raw) {
            return Some((name.clone(), rec.clone()));
        }
        map.iter().find(|(name, _)| name.eq_ignore_ascii_case(raw)).map(|(name, rec)| (name.clone(), rec.clone()))
    };

    if let Some(root) = project_root {
        let project = families_cached(&[root.join("fonts")], allow_variable);
        if let Some((name, record)) = find(&project) {
            return Ok(make_plan(name, files_of(&record), Vec::new()));
        }
    }
    let bundled = families_cached(bundled_dirs, allow_variable);
    if let Some((name, _)) = find(&bundled) {
        return Ok(make_plan(name, FontFiles::default(), Vec::new()));
    }
    // System fonts are only touched when the name is not typical, bundled or in the project.
    let installed = installed();
    if let Some((name, record)) = find(installed) {
        return plan_from_installed(project_root, &name, &record, allow_variable);
    }
    Err(AppError::invalid(format!("Font {raw} isn't installed. Choose a font from the list or a font file."))
        .with_detail(code::FONT_NOT_FOUND))
}

fn plan_from_installed(
    project_root: Option<&Path>,
    family: &str,
    record: &FamilyRecord,
    allow_variable: bool,
) -> AppResult<FontPlan> {
    let dir = project_root.map(|r| r.join("fonts"));
    let mut by_path: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut reserved: HashSet<String> = HashSet::new();
    let mut files = Vec::new();
    let mut faces = FontFiles::default();
    for role in FontRole::ALL {
        let Some(face) = record.face(role) else { continue };
        if let Some(name) = by_path.get(&face.path) {
            set_face(&mut faces, role, name.clone(), face.index);
            continue;
        }
        let bytes = std::fs::read(&face.path)
            .map_err(|_e| AppError::invalid("Could not read the font file").with_detail(code::FONT_UNREADABLE))?;
        check_size_and_embed(&bytes, allow_variable)?;
        let ext = face
            .path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_else(|| "ttf".into());
        if !matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc") {
            return Err(AppError::invalid("Choose a .ttf, .otf or .ttc font file").with_detail(code::FONT_BAD_EXT));
        }
        let stem = format!("{}-{}", safe_stem(family), role.suffix());
        let target = allocate_name(dir.as_deref(), &stem, &ext, &bytes, &mut reserved);
        by_path.insert(face.path.clone(), target.clone());
        files.push((target.clone(), bytes));
        set_face(&mut faces, role, target, face.index);
    }
    if faces.regular.is_none() {
        return Err(AppError::invalid(format!("{family} has no regular font face")).with_detail(code::FONT_NO_REGULAR));
    }
    Ok(make_plan(family.to_string(), faces, files))
}

fn role_of_parsed(f: &ParsedFace, role: FontRole) -> bool {
    if f.variable {
        let upright = f.style == DbStyle::Normal;
        return match role {
            FontRole::Regular => upright && f.weight <= 500,
            FontRole::Bold => upright && (f.axes.wght || f.weight >= 600),
            FontRole::Italic => !upright || f.axes.italic,
            FontRole::BoldItalic => (!upright || f.axes.italic) && (f.axes.wght || f.weight >= 600),
        };
    }
    match role {
        FontRole::Regular => f.style == DbStyle::Normal && (300..=500).contains(&f.weight),
        FontRole::Bold => f.style == DbStyle::Normal && (600..=1000).contains(&f.weight),
        FontRole::Italic => f.style != DbStyle::Normal && (300..=500).contains(&f.weight),
        FontRole::BoldItalic => f.style != DbStyle::Normal && (600..=1000).contains(&f.weight),
    }
}

/// The start of a font file name before its style suffix: `X-Regular.ttf` →
/// `X`. Only files with this start are read as possible sibling faces.
fn sibling_prefix(path: &Path) -> String {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let lower = stem.to_ascii_lowercase();
    let suffixes = [
        "bolditalic",
        "bold-italic",
        "bold_italic",
        "semibold",
        "extrabold",
        "bold",
        "italic",
        "oblique",
        "regular",
        "medium",
        "light",
        "thin",
        "black",
        "heavy",
        "book",
    ];
    for suffix in suffixes {
        if lower.ends_with(suffix) {
            let cut = stem.len().saturating_sub(suffix.len());
            let before = stem[..cut].trim_end_matches(['-', '_', ' ', '.']);
            if !before.is_empty() {
                return before.to_string();
            }
        }
    }
    stem.to_string()
}

/// Only files directly in the picked file's folder whose name starts like the
/// picked file (at most a few dozen) are parsed as possible sibling faces.
const MAX_SIBLING_FILES: usize = 32;

fn face_record(face: &ParsedFace, family: &str, path: &Path, allow_variable: bool) -> Option<FaceRecord> {
    if face.family.as_deref() != Some(family) || face.restricted || !face.text || (face.variable && !allow_variable) {
        return None;
    }
    Some(FaceRecord {
        family: family.to_string(),
        style: face.style,
        weight: face.weight,
        stretch: Stretch::Normal,
        path: path.to_path_buf(),
        index: face.index,
        variable: face.variable,
        axes: face.axes.clone(),
    })
}

fn direct_sibling_records(
    folder: &Path,
    picked: &Path,
    family: &str,
    picked_faces: &[ParsedFace],
    allow_variable: bool,
) -> Vec<FaceRecord> {
    let mut records = Vec::new();
    for face in picked_faces {
        if let Some(record) = face_record(face, family, picked, allow_variable) {
            records.push(record);
        }
    }
    let prefix = sibling_prefix(picked);
    let lower_prefix = prefix.to_ascii_lowercase();
    let Ok(entries) = std::fs::read_dir(folder) else { return records };
    let mut candidates: Vec<PathBuf> = Vec::new();
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else { continue };
        if !kind.is_file() {
            continue;
        }
        let candidate = entry.path();
        if candidate == picked || !is_font_file(&candidate) {
            continue;
        }
        let Some(stem) = candidate.file_stem().and_then(|s| s.to_str()) else { continue };
        let lower = stem.to_ascii_lowercase();
        if !lower.starts_with(&lower_prefix) {
            continue;
        }
        let rest = &lower[lower_prefix.len()..];
        if !(rest.is_empty() || rest.starts_with(['-', '_', ' ', '.'])) {
            continue;
        }
        candidates.push(candidate);
    }
    candidates.sort();
    candidates.truncate(MAX_SIBLING_FILES);
    for candidate in candidates {
        let Ok(meta) = std::fs::metadata(&candidate) else { continue };
        if meta.len() > MAX_FONT_BYTES {
            continue;
        }
        let Ok(bytes) = std::fs::read(&candidate) else { continue };
        let faces = parse_font_bytes(&bytes);
        if faces.iter().any(|f| f.restricted) || (!allow_variable && faces.iter().any(|f| f.variable)) {
            continue;
        }
        for face in &faces {
            if let Some(record) = face_record(face, family, &candidate, allow_variable) {
                records.push(record);
            }
        }
    }
    records
}

fn plan_from_file(project_root: Option<&Path>, path: &Path, ext: &str, allow_variable: bool) -> AppResult<FontPlan> {
    let meta = std::fs::metadata(path)
        .map_err(|_e| AppError::invalid("Could not read the font file").with_detail(code::FONT_UNREADABLE))?;
    if meta.len() > MAX_FONT_BYTES {
        return Err(AppError::invalid("Font files must be under 20 MB").with_detail(code::FONT_TOO_BIG));
    }
    let bytes = std::fs::read(path)
        .map_err(|_e| AppError::invalid("Could not read the font file").with_detail(code::FONT_UNREADABLE))?;
    let parsed = parse_font_bytes(&bytes);
    if parsed.is_empty() {
        return Err(AppError::invalid("This file is not a font").with_detail(code::FONT_NOT_FONT));
    }
    if !allow_variable && parsed.iter().any(|f| f.variable) {
        return Err(AppError::invalid(
            "This is a variable font. LaTeX can't use its bold and italic; choose a font with separate files.",
        )
        .with_detail(code::FONT_VARIABLE_LATEX));
    }
    if parsed.iter().any(|f| f.restricted) {
        return Err(AppError::invalid("This font's licence doesn't allow embedding it in a PDF")
            .with_detail(code::FONT_LICENCE));
    }
    let valid: Vec<&ParsedFace> = parsed
        .iter()
        .filter(|f| f.family.is_some() && !f.restricted && (allow_variable || !f.variable) && f.text)
        .collect();
    if valid.is_empty() {
        if parsed.iter().any(|f| f.family.is_none()) {
            return Err(AppError::invalid("This font has no readable family name").with_detail(code::FONT_NO_FAMILY));
        }
        return Err(
            AppError::invalid("This font is an icon or symbol font. Choose a text font.").with_detail(code::FONT_ICON)
        );
    }
    let chosen = valid
        .iter()
        .filter(|f| f.style == DbStyle::Normal && (300..=500).contains(&f.weight))
        .min_by_key(|f| f.weight.abs_diff(400))
        .or_else(|| valid.first())
        .copied()
        .expect("valid not empty");
    let family = chosen.family.clone().expect("valid has family");
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let records = direct_sibling_records(folder, path, &family, &parsed, allow_variable);
    let families = families_from_records(records, allow_variable);
    let record = families
        .get(&family)
        .or_else(|| families.iter().find(|(n, _)| n.eq_ignore_ascii_case(&family)).map(|(_, r)| r));
    let dir = project_root.map(|r| r.join("fonts"));
    let mut reserved = HashSet::new();
    let mut by_path: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut faces = FontFiles::default();
    let mut picked_target: Option<String> = None;
    if let Some(record) = record {
        for role in FontRole::ALL {
            let Some(face) = record.face(role) else { continue };
            if let Some(name) = by_path.get(&face.path) {
                set_face(&mut faces, role, name.clone(), face.index);
                continue;
            }
            let face_bytes = if face.path == path {
                bytes.clone()
            } else {
                let Ok(meta) = std::fs::metadata(&face.path) else { continue };
                if meta.len() > MAX_FONT_BYTES {
                    continue;
                }
                let Ok(data) = std::fs::read(&face.path) else { continue };
                if check_size_and_embed(&data, allow_variable).is_err() {
                    continue;
                }
                data
            };
            let sext = face
                .path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_else(|| "ttf".into());
            if !matches!(sext.as_str(), "ttf" | "otf" | "ttc" | "otc") {
                continue;
            }
            let stem = format!("{}-{}", safe_stem(&family), role.suffix());
            let target = allocate_name(dir.as_deref(), &stem, &sext, &face_bytes, &mut reserved);
            by_path.insert(face.path.clone(), target.clone());
            if face.path == path {
                picked_target = Some(target.clone());
            }
            files.push((target.clone(), face_bytes));
            set_face(&mut faces, role, target, face.index);
        }
    }
    if faces.regular.is_none() {
        // A picked single face (e.g. Bold only) or an icon-named family: use the
        // picked file itself as the body face and report the other faces missing.
        let mut picked_roles = [false; 4];
        for (i, role) in FontRole::ALL.into_iter().enumerate() {
            picked_roles[i] = valid
                .iter()
                .copied()
                .filter(|f| f.family.as_deref() == Some(family.as_str()))
                .any(|f| role_of_parsed(f, role));
        }
        let primary = FontRole::ALL
            .into_iter()
            .zip(picked_roles)
            .find_map(|(role, present)| present.then_some(role))
            .unwrap_or(FontRole::Regular);
        let stem = format!("{}-{}", safe_stem(&family), primary.suffix());
        let target = allocate_name(dir.as_deref(), &stem, ext, &bytes, &mut reserved);
        let target = picked_target.unwrap_or(target);
        if !files.iter().any(|(name, _)| name == &target) {
            files.push((target.clone(), bytes));
        }
        for (i, role) in FontRole::ALL.into_iter().enumerate() {
            if picked_roles[i] {
                let index = valid
                    .iter()
                    .find(|f| f.family.as_deref() == Some(family.as_str()) && role_of_parsed(f, role))
                    .map(|f| f.index)
                    .unwrap_or(chosen.index);
                set_face(&mut faces, role, target.clone(), index);
            }
        }
        if faces.regular.is_none() {
            faces.regular = Some(target);
            faces.regular_index = Some(chosen.index);
        }
    }
    Ok(make_plan(family, faces, files))
}

fn check_size_and_embed(bytes: &[u8], allow_variable: bool) -> AppResult<()> {
    if bytes.len() as u64 > MAX_FONT_BYTES {
        return Err(AppError::invalid("Font files must be under 20 MB").with_detail(code::FONT_TOO_BIG));
    }
    let parsed = parse_font_bytes(bytes);
    if parsed.is_empty() {
        return Err(AppError::invalid("This file is not a font").with_detail(code::FONT_NOT_FONT));
    }
    if !allow_variable && parsed.iter().any(|f| f.variable) {
        return Err(AppError::invalid(
            "This is a variable font. LaTeX can't use its bold and italic; choose a font with separate files.",
        )
        .with_detail(code::FONT_VARIABLE_LATEX));
    }
    if parsed.iter().any(|f| f.restricted) {
        return Err(AppError::invalid("This font's licence doesn't allow embedding it in a PDF")
            .with_detail(code::FONT_LICENCE));
    }
    Ok(())
}

fn set_face(faces: &mut FontFiles, role: FontRole, name: String, index: u32) {
    let index = Some(index);
    match role {
        FontRole::Regular => {
            faces.regular = Some(name);
            faces.regular_index = index;
        }
        FontRole::Bold => {
            faces.bold = Some(name);
            faces.bold_index = index;
        }
        FontRole::Italic => {
            faces.italic = Some(name);
            faces.italic_index = index;
        }
        FontRole::BoldItalic => {
            faces.bold_italic = Some(name);
            faces.bold_italic_index = index;
        }
    }
}

/// Safe file stem for a family name (`tw_core::names` decides portability).
fn safe_stem(family: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in family.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' {
            out.push(ch);
            last_dash = ch == '-';
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed: String = out.trim_matches('-').chars().take(64).collect();
    let mut stem = if trimmed.is_empty() { "Font".to_string() } else { trimmed };
    // Windows device names and trailing dots/spaces are not portable.
    for _ in 0..4 {
        if tw_core::names::check_portable(&format!("{stem}.ttf")).is_ok() {
            break;
        }
        stem = format!("{stem}-font");
    }
    tw_core::names::portable_slug(stem)
}

/// Pick a free file name: reuse a file with identical content, never overwrite
/// a different one (`Name-2.ttf`, `Name-3.ttf`, …).
fn allocate_name(dir: Option<&Path>, stem: &str, ext: &str, bytes: &[u8], reserved: &mut HashSet<String>) -> String {
    for n in 1.. {
        let candidate = if n == 1 { format!("{stem}.{ext}") } else { format!("{stem}-{n}.{ext}") };
        if reserved.contains(&candidate) {
            continue;
        }
        if let Some(path) = dir.map(|d| d.join(&candidate))
            && path.exists()
        {
            if std::fs::read(&path).ok().as_deref() == Some(bytes) {
                reserved.insert(candidate.clone());
                return candidate;
            }
            continue;
        }
        reserved.insert(candidate.clone());
        return candidate;
    }
    unreachable!("file names are unbounded")
}

/// Write a plan's new files into `<root>/fonts/` (new files only; never overwrites).
pub fn apply_to_project(root: &Path, plan: &FontPlan) -> AppResult<()> {
    if plan.files.is_empty() {
        return Ok(());
    }
    let dir = root.join("fonts");
    std::fs::create_dir_all(&dir)?;
    for (name, bytes) in &plan.files {
        let target = dir.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&target) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(bytes) {
                    drop(f);
                    let _ = std::fs::remove_file(&target);
                    return Err(e.into());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if std::fs::read(&target).ok().as_deref() != Some(bytes.as_slice()) {
                    return Err(AppError::invalid("A different font file with this name is already in the project")
                        .with_detail(name.clone()));
                }
            }
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

/// Add a plan's files to a scaffold and point the LaTeX template at them.
pub fn apply_to_scaffold(scaffold: &mut templates::Scaffold, plan: &FontPlan, manifest: &templates::TemplateManifest) {
    for (name, bytes) in &plan.files {
        scaffold.files.push(templates::ScaffoldFile { path: Path::new("fonts").join(name), contents: bytes.clone() });
    }
    if manifest.is_latex() && plan.faces.regular.is_some() {
        let settings = manifest.latex().settings;
        if let Some(file) = scaffold.files.iter_mut().find(|f| f.path == Path::new(&settings)) {
            let text = String::from_utf8_lossy(&file.contents).into_owned();
            file.contents = set_latex_font_faces(&text, &plan.family, &plan.faces).into_bytes();
        }
    }
}

const FONT_BLOCK_START: &str = "% tw-project-font-start";
const FONT_BLOCK_END: &str = "% tw-project-font-end";

/// Make `settings.tex` load a project font from `fonts/` with `Path=./fonts/`
/// (so the project compiles outside the app too) or clear that block when the
/// font is bundled/typical again. `twthesis.sty` itself stays untouched, so a
/// project without a chosen font is byte-identical to 0.9.0: `body-font` is set
/// empty for the template while `body-font-family` keeps the shown name.
pub fn set_latex_font_faces(text: &str, family: &str, faces: &FontFiles) -> String {
    let mut text = strip_font_block(text);
    let custom = faces.regular.is_some();
    let present = |text: &str, key: &str| templates::latex_config::parse(text).get(key).is_some();
    let set = |text: &mut String, key: &str, value: &str, code: bool| {
        if value.is_empty() && !present(text, key) {
            return;
        }
        let target = templates::latex_config::LatexTarget::Key(key);
        let edits = if code {
            templates::latex_config::set_code(text, target, value)
        } else {
            templates::latex_config::set_text(text, target, value)
        };
        *text = templates::latex_config::apply(text, &edits);
    };
    if custom {
        set(&mut text, "body-font-family", family, false);
        // Let the unchanged template skip its family-name lookup; the block
        // below loads the project files.
        set(&mut text, "body-font", "", true);
    } else {
        set(&mut text, "body-font-family", "", false);
    }
    for role in FontRole::ALL {
        let key = role.key();
        let value = if custom {
            match role {
                FontRole::Regular => faces.regular.as_deref(),
                FontRole::Bold => faces.bold.as_deref(),
                FontRole::Italic => faces.italic.as_deref(),
                FontRole::BoldItalic => faces.bold_italic.as_deref(),
            }
        } else {
            None
        };
        set(&mut text, key, value.unwrap_or(""), true);
    }
    if let Some(regular) = faces.regular.as_deref() {
        let is_collection = |name: &str| {
            let lower = name.to_ascii_lowercase();
            lower.ends_with(".ttc") || lower.ends_with(".otc")
        };
        let mut opts = "Path=./fonts/".to_string();
        if is_collection(regular) {
            opts.push_str(&format!(", FontIndex={}", faces.regular_index.unwrap_or(0)));
        }
        for (role, value, index) in [
            (FontRole::Bold, faces.bold.as_deref(), faces.bold_index),
            (FontRole::Italic, faces.italic.as_deref(), faces.italic_index),
            (FontRole::BoldItalic, faces.bold_italic.as_deref(), faces.bold_italic_index),
        ] {
            if let Some(value) = value {
                let key = match role {
                    FontRole::Bold => "BoldFont",
                    FontRole::Italic => "ItalicFont",
                    FontRole::BoldItalic => "BoldItalicFont",
                    FontRole::Regular => continue,
                };
                opts.push_str(&format!(", {key}={value}"));
                if is_collection(value) {
                    let feature = match role {
                        FontRole::Bold => "BoldFeatures",
                        FontRole::Italic => "ItalicFeatures",
                        FontRole::BoldItalic => "BoldItalicFeatures",
                        FontRole::Regular => continue,
                    };
                    opts.push_str(&format!(", {feature}={{FontIndex={}}}", index.unwrap_or(0)));
                }
            }
        }
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!(
            "{FONT_BLOCK_START} (Issue 11: the font travels in fonts/)\n\
             \\makeatletter\n\
             \\AtBeginDocument{{%\n  \\setmainfont{{{regular}}}[{opts}]%\n}}\n\
             \\makeatother\n\
             {FONT_BLOCK_END}\n"
        ));
    }
    text
}

fn strip_font_block(text: &str) -> String {
    let Some(start) = text.find(FONT_BLOCK_START) else { return text.to_string() };
    let start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let Some(rel_end) = text[start..].find(FONT_BLOCK_END) else { return text.to_string() };
    let mut end = start + rel_end + FONT_BLOCK_END.len();
    if text[end..].starts_with('\n') {
        end += 1;
    }
    format!("{}{}", &text[..start], &text[end..])
}

// ── Font file parsing (direct pick + checks) ─────────────────────────────────

struct ParsedFace {
    family: Option<String>,
    index: u32,
    style: DbStyle,
    weight: u16,
    restricted: bool,
    text: bool,
    variable: bool,
    axes: FontAxes,
}

fn parse_font_bytes(bytes: &[u8]) -> Vec<ParsedFace> {
    let count = FontRef::fonts(bytes).count() as u32;
    (0..count).filter_map(|index| parse_face(bytes, index)).collect()
}

/// `None` = not a font Typst could load (it needs `head`, `hhea` and `maxp` too).
fn parse_face(bytes: &[u8], index: u32) -> Option<ParsedFace> {
    let font = FontRef::from_index(bytes, index).ok()?;
    font.head().ok()?;
    font.hhea().ok()?;
    font.maxp().ok()?;
    let os2 = font.os2().ok();
    let style = match &os2 {
        Some(os2) if os2.fs_selection().contains(SelectionFlags::ITALIC) => DbStyle::Italic,
        Some(os2) if os2.version() >= 4 && os2.fs_selection().contains(SelectionFlags::OBLIQUE) => DbStyle::Oblique,
        _ => DbStyle::Normal,
    };
    // Symbol fonts also map letters, to pictures.
    let charmap = font.charmap();
    let text = !charmap.is_symbol() && ['A', 'a', '0'].into_iter().all(|c| charmap.map(c).is_some());
    let axes = FontAxes::of(&font);
    Some(ParsedFace {
        family: typst_family_name(&font),
        index,
        style,
        weight: os2.as_ref().map_or(400, |os2| os2.us_weight_class()),
        restricted: os2.as_ref().is_some_and(|os2| embedding_restricted(os2.version(), os2.fs_type())),
        text,
        variable: axes.variable(),
        axes,
    })
}

/// OS/2 `fsType`: may the font not be embedded? Up to version 2 the most permissive
/// flag counts, from version 3 on exactly one flag is set.
fn embedding_restricted(version: u16, fs_type: u16) -> bool {
    match fs_type & 0xF {
        0 => false,
        flags if version <= 2 => flags & (4 | 8) == 0,
        flags => flags == 2,
    }
}

// Typst 0.15.1's own family naming (text/font/info.rs + exceptions.rs): it uses
// name id 1 with style suffixes trimmed, plus a small PostScript-name exception
// list. A config name must be the name Typst knows, or Typst falls back silently.
fn typst_find_name(font: &FontRef, wanted: StringId) -> Option<String> {
    let name = font.name().ok()?;
    let strings = name.string_data();
    name.name_record().iter().filter(|record| record.name_id() == wanted).find_map(|record| {
        let start = record.string_offset().to_u32() as usize;
        let coded = strings.as_bytes().get(start..start + usize::from(record.length()))?;
        match (record.platform_id(), record.encoding_id()) {
            (0, _) | (3, 0 | 1) => {
                let units: Vec<u16> = coded.as_chunks::<2>().0.iter().map(|b| u16::from_be_bytes(*b)).collect();
                String::from_utf16(&units).ok()
            }
            (1, 0) => Some(decode_mac_roman(coded)),
            _ => None,
        }
    })
}

fn decode_mac_roman(coded: &[u8]) -> String {
    #[rustfmt::skip]
    const TABLE: [char; 128] = [
        'Ä', 'Å', 'Ç', 'É', 'Ñ', 'Ö', 'Ü', 'á', 'à', 'â', 'ä', 'ã', 'å', 'ç', 'é', 'è',
        'ê', 'ë', 'í', 'ì', 'î', 'ï', 'ñ', 'ó', 'ò', 'ô', 'ö', 'õ', 'ú', 'ù', 'û', 'ü',
        '†', '°', '¢', '£', '§', '•', '¶', 'ß', '®', '©', '™', '´', '¨', '≠', 'Æ', 'Ø',
        '∞', '±', '≤', '≥', '¥', 'µ', '∂', '∑', '∏', 'π', '∫', 'ª', 'º', 'Ω', 'æ', 'ø',
        '¿', '¡', '¬', '√', 'ƒ', '≈', '∆', '«', '»', '…', '\u{a0}', 'À', 'Ã', 'Õ', 'Œ', 'œ',
        '–', '—', '“', '”', '‘', '’', '÷', '◊', 'ÿ', 'Ÿ', '⁄', '€', '‹', '›', 'ﬁ', 'ﬂ',
        '‡', '·', '‚', '„', '‰', 'Â', 'Ê', 'Á', 'Ë', 'È', 'Í', 'Î', 'Ï', 'Ì', 'Ó', 'Ô',
        '\u{f8ff}', 'Ò', 'Ú', 'Û', 'Ù', 'ı', 'ˆ', '˜', '¯', '˘', '˙', '˚', '¸', '˝', '˛', 'ˇ',
    ];
    coded.iter().map(|&code| if code < 128 { code as char } else { TABLE[(code - 128) as usize] }).collect()
}

/// Typst's family name for a face (also used for picked files).
fn typst_family_name(font: &FontRef) -> Option<String> {
    let postscript = typst_find_name(font, StringId::POSTSCRIPT_NAME);
    if let Some(ps) = postscript.as_deref()
        && let Some((_, family)) = TYPST_FAMILY_OVERRIDES.iter().find(|(key, _)| *key == ps)
    {
        return Some((*family).to_string());
    }
    let family = typst_find_name(font, StringId::FAMILY_NAME)?;
    Some(typographic_family(&family).to_string())
}

/// Trim style naming from a family name and fix bad names (copied from Typst).
fn typographic_family(mut family: &str) -> &str {
    const SEPARATORS: [char; 3] = [' ', '-', '_'];
    const MODIFIERS: &[&str] = &["extra", "ext", "ex", "x", "semi", "sem", "sm", "demi", "dem", "ultra"];
    #[rustfmt::skip]
    const SUFFIXES: &[&str] = &[
        "normal", "italic", "oblique", "slanted",
        "thin", "th", "hairline", "light", "lt", "regular", "medium", "med",
        "md", "bold", "bd", "demi", "extb", "black", "blk", "bk", "heavy",
        "narrow", "condensed", "cond", "cn", "cd", "compressed", "expanded", "exp",
        "vf", "var", "variable",
    ];
    family = family.trim().trim_start_matches('.');
    let lower = family.to_ascii_lowercase();
    let mut len = usize::MAX;
    let mut trimmed = lower.as_str();
    while trimmed.len() < len {
        len = trimmed.len();
        let mut t = trimmed;
        let mut shortened = false;
        while let Some(s) = SUFFIXES.iter().find_map(|s| t.strip_suffix(s)) {
            shortened = true;
            t = s;
        }
        if !shortened {
            break;
        }
        if let Some(s) = t.strip_suffix(SEPARATORS) {
            trimmed = s;
            t = s;
        }
        if let Some(t) = MODIFIERS.iter().find_map(|s| t.strip_suffix(s))
            && let Some(stripped) = t.strip_suffix(SEPARATORS)
        {
            trimmed = stripped;
        }
    }
    family = &family[..len];
    family
}

/// Typst's PostScript-name family overrides (family overrides only).
const TYPST_FAMILY_OVERRIDES: &[(&str, &str)] = &[
    ("ArchivoNarrow-Regular", "Archivo Narrow"),
    ("ArchivoNarrow-Italic", "Archivo Narrow"),
    ("ArchivoNarrow-Bold", "Archivo Narrow"),
    ("ArchivoNarrow-BoldItalic", "Archivo Narrow"),
    ("NotoNaskhArabicUISemi-Bold", "Noto Naskh Arabic UI"),
    ("NotoSansSoraSompengSemi-Bold", "Noto Sans Sora Sompeng"),
    ("NotoSans-DisplayBlackItalic", "Noto Sans Display"),
    ("NotoSans-DisplayCondensedBlackItalic", "Noto Sans Display"),
    ("NotoSans-DisplayCondensedBold", "Noto Sans Display"),
    ("NotoSans-DisplayCondensedBoldItalic", "Noto Sans Display"),
    ("NotoSans-DisplayCondensedExtraBoldItalic", "Noto Sans Display"),
    ("NotoSans-DisplayCondensedExtraLightItalic", "Noto Sans Display"),
    ("NotoSans-DisplayCondensedItalic", "Noto Sans Display"),
    ("NotoSans-DisplayCondensedLightItalic", "Noto Sans Display"),
    ("NotoSans-DisplayCondensedMediumItalic", "Noto Sans Display"),
    ("NotoSans-DisplayCondensedSemiBoldItalic", "Noto Sans Display"),
    ("NotoSans-DisplayCondensedThinItalic", "Noto Sans Display"),
    ("NotoSans-DisplayExtraBoldItalic", "Noto Sans Display"),
    ("NotoSans-DisplayExtraCondensedBlackItalic", "Noto Sans Display"),
    ("NotoSans-DisplayExtraCondensedBold", "Noto Sans Display"),
    ("NotoSans-DisplayExtraCondensedBoldItalic", "Noto Sans Display"),
    ("NotoSans-DisplayExtraCondensedExtraBoldItalic", "Noto Sans Display"),
    ("NotoSans-DisplayExtraCondensedExtraLightItalic", "Noto Sans Display"),
    ("NotoSans-DisplayExtraCondensedItalic", "Noto Sans Display"),
    ("NotoSans-DisplayExtraCondensedLightItalic", "Noto Sans Display"),
    ("NotoSans-DisplayExtraCondensedMediumItalic", "Noto Sans Display"),
    ("NotoSans-DisplayExtraCondensedSemiBoldItalic", "Noto Sans Display"),
    ("NotoSans-DisplayExtraCondensedThinItalic", "Noto Sans Display"),
    ("NotoSans-DisplayExtraLightItalic", "Noto Sans Display"),
    ("NotoSans-DisplayLightItalic", "Noto Sans Display"),
    ("NotoSans-DisplayMediumItalic", "Noto Sans Display"),
    ("NotoSans-DisplaySemiBoldItalic", "Noto Sans Display"),
    ("NotoSans-DisplaySemiCondensedBlackItalic", "Noto Sans Display"),
    ("NotoSans-DisplaySemiCondensedBold", "Noto Sans Display"),
    ("NotoSans-DisplaySemiCondensedBoldItalic", "Noto Sans Display"),
    ("NotoSans-DisplaySemiCondensedExtraBoldItalic", "Noto Sans Display"),
    ("NotoSans-DisplaySemiCondensedExtraLightItalic", "Noto Sans Display"),
    ("NotoSans-DisplaySemiCondensedItalic", "Noto Sans Display"),
    ("NotoSans-DisplaySemiCondensedLightItalic", "Noto Sans Display"),
    ("NotoSans-DisplaySemiCondensedMediumItalic", "Noto Sans Display"),
    ("NotoSans-DisplaySemiCondensedSemiBoldItalic", "Noto Sans Display"),
    ("NotoSans-DisplaySemiCondensedThinItalic", "Noto Sans Display"),
    ("NotoSans-DisplayThinItalic", "Noto Sans Display"),
    ("NotoSerif-DisplayCondensedBold", "Noto Serif Display"),
    ("NotoSerif-DisplayExtraCondensedBold", "Noto Serif Display"),
    ("NotoSerif-DisplaySemiCondensedBold", "Noto Serif Display"),
    ("NewCM08-Book", "New Computer Modern 08"),
    ("NewCM08-BookItalic", "New Computer Modern 08"),
    ("NewCM08-Italic", "New Computer Modern 08"),
    ("NewCM08-Regular", "New Computer Modern 08"),
    ("NewCM10-Bold", "New Computer Modern"),
    ("NewCM10-BoldItalic", "New Computer Modern"),
    ("NewCM10-Book", "New Computer Modern"),
    ("NewCM10-BookItalic", "New Computer Modern"),
    ("NewCM10-Italic", "New Computer Modern"),
    ("NewCM10-Regular", "New Computer Modern"),
    ("NewCMMath-Bold", "New Computer Modern Math"),
    ("NewCMMath-Book", "New Computer Modern Math"),
    ("NewCMMath-Regular", "New Computer Modern Math"),
    ("NewCMMono10-Bold", "New Computer Modern Mono"),
    ("NewCMMono10-BoldOblique", "New Computer Modern Mono"),
    ("NewCMMono10-Book", "New Computer Modern Mono"),
    ("NewCMMono10-BookItalic", "New Computer Modern Mono"),
    ("NewCMMono10-Italic", "New Computer Modern Mono"),
    ("NewCMMono10-Regular", "New Computer Modern Mono"),
    ("NewCMSans08-Book", "New Computer Modern Sans 08"),
    ("NewCMSans08-BookOblique", "New Computer Modern Sans 08"),
    ("NewCMSans08-Oblique", "New Computer Modern Sans 08"),
    ("NewCMSans08-Regular", "New Computer Modern Sans 08"),
    ("NewCMSans10-Bold", "New Computer Modern Sans"),
    ("NewCMSans10-BoldOblique", "New Computer Modern Sans"),
    ("NewCMSans10-Book", "New Computer Modern Sans"),
    ("NewCMSans10-BookOblique", "New Computer Modern Sans"),
    ("NewCMSans10-Oblique", "New Computer Modern Sans"),
    ("NewCMSans10-Regular", "New Computer Modern Sans"),
    ("NewCMSansMath-Regular", "New Computer Modern Sans Math"),
    ("NewCMUncial08-Bold", "New Computer Modern Uncial 08"),
    ("NewCMUncial08-Book", "New Computer Modern Uncial 08"),
    ("NewCMUncial08-Regular", "New Computer Modern Uncial 08"),
    ("NewCMUncial10-Bold", "New Computer Modern Uncial"),
    ("NewCMUncial10-Book", "New Computer Modern Uncial"),
    ("NewCMUncial10-Regular", "New Computer Modern Uncial"),
    ("LMMono8-Regular", "Latin Modern Mono 8"),
    ("LMMono9-Regular", "Latin Modern Mono 9"),
    ("LMMono12-Regular", "Latin Modern Mono 12"),
    ("LMRoman5-Regular", "Latin Modern Roman 5"),
    ("LMRoman6-Regular", "Latin Modern Roman 6"),
    ("LMRoman7-Regular", "Latin Modern Roman 7"),
    ("LMRoman8-Regular", "Latin Modern Roman 8"),
    ("LMRoman9-Regular", "Latin Modern Roman 9"),
    ("LMRoman12-Regular", "Latin Modern Roman 12"),
    ("LMRoman17-Regular", "Latin Modern Roman 17"),
    ("LMRoman7-Italic", "Latin Modern Roman 7"),
    ("LMRoman8-Italic", "Latin Modern Roman 8"),
    ("LMRoman9-Italic", "Latin Modern Roman 9"),
    ("LMRoman12-Italic", "Latin Modern Roman 12"),
    ("LMRoman5-Bold", "Latin Modern Roman 5"),
    ("LMRoman6-Bold", "Latin Modern Roman 6"),
    ("LMRoman7-Bold", "Latin Modern Roman 7"),
    ("LMRoman8-Bold", "Latin Modern Roman 8"),
    ("LMRoman9-Bold", "Latin Modern Roman 9"),
    ("LMRoman12-Bold", "Latin Modern Roman 12"),
    ("LMRomanSlant8-Regular", "Latin Modern Roman 8"),
    ("LMRomanSlant9-Regular", "Latin Modern Roman 9"),
    ("LMRomanSlant12-Regular", "Latin Modern Roman 12"),
    ("LMRomanSlant17-Regular", "Latin Modern Roman 17"),
    ("LMSans8-Regular", "Latin Modern Sans 8"),
    ("LMSans9-Regular", "Latin Modern Sans 9"),
    ("LMSans12-Regular", "Latin Modern Sans 12"),
    ("LMSans17-Regular", "Latin Modern Sans 17"),
    ("LMSans8-Oblique", "Latin Modern Sans 8"),
    ("LMSans9-Oblique", "Latin Modern Sans 9"),
    ("LMSans12-Oblique", "Latin Modern Sans 12"),
    ("LMSans17-Oblique", "Latin Modern Sans 17"),
    ("SimSun-ExtB", "SimSun-ExtB"),
];

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::time::Instant;
    use tw_core::ErrorKind;

    fn fixture_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fonts")
    }

    fn fixture(name: &str) -> PathBuf {
        fixture_dir().join(name)
    }

    fn empty() -> &'static BTreeMap<String, FamilyRecord> {
        static EMPTY: OnceLock<BTreeMap<String, FamilyRecord>> = OnceLock::new();
        EMPTY.get_or_init(BTreeMap::new)
    }

    #[test]
    fn list_without_usual_font_folders_keeps_bare_regular_and_flags() {
        let bundled = families_from_records(scan_dirs(&[fixture_dir()]), true);
        let list = build_list(
            &bundled,
            empty(),
            empty(),
            &["TW Test Serif".into(), "Not Installed Typical".into()],
            None,
            templates::body_sizes(),
            None,
        );
        let serif = list.families.iter().find(|f| f.name == "TW Test Serif").expect("fixture family");
        assert!(serif.typical && serif.bundled && !serif.in_project && !serif.installed);
        assert_eq!(serif.files.regular.as_deref(), Some("TWTestSerif-Regular.ttf"));
        assert_eq!(serif.files.bold.as_deref(), Some("TWTestSerif-Bold.ttf"));
        assert_eq!(serif.files.italic.as_deref(), Some("TWTestSerif-Italic.ttf"));
        assert_eq!(serif.files.bold_italic.as_deref(), Some("TWTestSerif-BoldItalic.ttf"));
        // Bold-only and icon families are left out; typical stays visible.
        assert!(list.families.iter().all(|f| f.name != "TW Bold Only"));
        assert!(list.families.iter().all(|f| f.name != "TW Test Icons"));
        assert!(list.families.iter().all(|f| f.name != "TW Restricted Test"));
        let variable = list.families.iter().find(|f| f.name == "TW Test Movable").expect("variable family");
        assert_eq!(variable.files.regular.as_deref(), Some("TWTestMovable-Regular.ttf"));
        assert_eq!(variable.files.bold.as_deref(), Some("TWTestMovable-Regular.ttf"));
        assert_eq!(variable.missing_faces, ["bold italic"]);
        let typical = list.families.iter().find(|f| f.name == "Not Installed Typical").unwrap();
        assert!(typical.typical && !typical.bundled && !typical.installed && typical.files.regular.is_none());
        assert_eq!(list.sizes.first(), Some(&6.0));
        assert_eq!(list.sizes.last(), Some(&24.0));
        assert_eq!(list.sizes.len(), 37);

        // No font folders at all: the list still answers with the template's usual families.
        assert!(families_from_records(scan_dirs(&[PathBuf::from("/no/such/font-folder")]), true).is_empty());
        let bare =
            build_list(empty(), empty(), empty(), &["Libertinus Serif".into()], None, templates::body_sizes(), None);
        assert_eq!(bare.families.len(), 1);
        assert!(bare.families[0].typical && bare.families[0].files.regular.is_none());
    }

    #[test]
    fn fixed_latex_templates_say_why_and_thesis_allows_fonts() {
        let manifest = |id: &str| templates::registry::manifest(Path::new("/nonexistent"), id).map(|(m, _)| m).unwrap();
        let acl = manifest("acl-paper");
        let why = fixed_reason(Some(&acl), None).expect("pdfLaTeX is fixed");
        assert!(why.contains("pdfLaTeX"), "{why}");
        let blank = manifest("latex-blank");
        assert!(fixed_reason(Some(&blank), None).unwrap().contains("pdfLaTeX"));
        let thesis = manifest("latex-thesis");
        assert_eq!(fixed_reason(Some(&thesis), None), None);
        assert!(is_pdflatex(Some(&acl), None));
        assert!(!is_pdflatex(Some(&thesis), None));
    }

    #[test]
    fn project_fonts_are_marked_and_take_file_priority() {
        let project = families_from_records(scan_dirs(&[fixture_dir()]), true);
        let list = build_list(empty(), &project, &project, &[], None, templates::body_sizes(), None);
        let f = list.families.iter().find(|f| f.name == "TW Test Serif").unwrap();
        assert!(f.in_project && f.installed && !f.bundled && !f.typical);
    }

    #[test]
    fn installed_family_copies_four_faces_once_and_never_overwrites() {
        let records = families_from_records(scan_dirs(&[fixture_dir()]), true);
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let plan = plan_body_font(&[], Some(root), &[], "TW Test Serif", true, || &records).unwrap();
        assert_eq!(plan.family, "TW Test Serif");
        assert_eq!(plan.files.len(), 4);
        assert_eq!(plan.faces.regular.as_deref(), Some("TW-Test-Serif-Regular.ttf"));
        assert_eq!(plan.faces.bold.as_deref(), Some("TW-Test-Serif-Bold.ttf"));
        assert_eq!(plan.faces.italic.as_deref(), Some("TW-Test-Serif-Italic.ttf"));
        assert_eq!(plan.faces.bold_italic.as_deref(), Some("TW-Test-Serif-BoldItalic.ttf"));
        apply_to_project(root, &plan).unwrap();
        for name in [
            "TW-Test-Serif-Regular.ttf",
            "TW-Test-Serif-Bold.ttf",
            "TW-Test-Serif-Italic.ttf",
            "TW-Test-Serif-BoldItalic.ttf",
        ] {
            assert!(root.join("fonts").join(name).is_file(), "{name}");
        }
        // Same family again: already in the project, no new files.
        let again = plan_body_font(&[], Some(root), &[], "tw test serif", true, || &records).unwrap();
        assert_eq!(again.family, "TW Test Serif");
        assert!(!again.has_new_files());
        assert_eq!(again.faces.regular.as_deref(), Some("TW-Test-Serif-Regular.ttf"));
    }

    #[test]
    fn installed_ttc_stays_one_file() {
        let records = families_from_records(scan_dirs(&[fixture_dir()]), true);
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let plan = plan_body_font(&[], Some(root), &[], "TW Test Collection", true, || &records).unwrap();
        assert_eq!(plan.files.len(), 1);
        assert!(plan.files[0].0.ends_with(".ttc"), "{:?}", plan.files[0].0);
        assert_eq!(plan.faces.regular.as_deref(), plan.faces.bold.as_deref());
        apply_to_project(root, &plan).unwrap();
        assert_eq!(std::fs::read_dir(root.join("fonts")).unwrap().count(), 1);
    }

    #[test]
    fn picked_font_file_copies_and_uses_its_family() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let plan =
            plan_body_font(&[], Some(root), &[], fixture("TWTestSerif-Italic.ttf").to_str().unwrap(), true, || empty())
                .unwrap();
        assert_eq!(plan.family, "TW Test Serif");
        // The same folder has the other usual faces: they come along too.
        assert_eq!(plan.files.len(), 4, "{:?}", plan.files);
        assert_eq!(plan.faces.regular.as_deref(), Some("TW-Test-Serif-Regular.ttf"));
        assert_eq!(plan.faces.bold.as_deref(), Some("TW-Test-Serif-Bold.ttf"));
        assert_eq!(plan.faces.italic.as_deref(), Some("TW-Test-Serif-Italic.ttf"));
        assert_eq!(plan.faces.bold_italic.as_deref(), Some("TW-Test-Serif-BoldItalic.ttf"));
        assert!(plan.missing_faces.is_empty(), "{:?}", plan.missing_faces);
        apply_to_project(root, &plan).unwrap();
        assert!(root.join("fonts/TW-Test-Serif-Regular.ttf").is_file());
        assert!(root.join("fonts/TW-Test-Serif-Bold.ttf").is_file());
    }

    #[test]
    fn ttc_latex_font_faces_use_each_face_index() {
        let tmp = tempfile::tempdir().unwrap();
        let plan = plan_body_font(
            &[],
            Some(tmp.path()),
            &[],
            fixture("TWTestCollectionAll.ttc").to_str().unwrap(),
            false,
            || empty(),
        )
        .unwrap();
        assert_eq!(plan.faces.regular_index, Some(0));
        assert_eq!(plan.faces.bold_index, Some(1));
        assert_eq!(plan.faces.italic_index, Some(2));
        assert_eq!(plan.faces.bold_italic_index, Some(3));
        let with = set_latex_font_faces("", "TW Test Collection All", &plan.faces);
        assert!(with.contains("FontIndex=0"), "main face index missing: {with}");
        assert!(with.contains("BoldFeatures={FontIndex=1}"), "bold face index missing: {with}");
        assert!(with.contains("ItalicFeatures={FontIndex=2}"), "italic face index missing: {with}");
        assert!(with.contains("BoldItalicFeatures={FontIndex=3}"), "bold italic face index missing: {with}");
        assert!(with.contains("BoldFont=TW-Test-Collection-All-Regular.ttc"), "{with}");
    }

    #[test]
    fn picked_ttc_copies_one_file() {
        let tmp = tempfile::tempdir().unwrap();
        let plan =
            plan_body_font(&[], Some(tmp.path()), &[], fixture("TWTestCollection.ttc").to_str().unwrap(), true, || {
                empty()
            })
            .unwrap();
        assert_eq!(plan.family, "TW Test Collection");
        assert_eq!(plan.files.len(), 1);
        assert!(plan.files[0].0.ends_with(".ttc"));
        assert_eq!(plan.faces.regular.as_deref(), plan.faces.bold.as_deref());
    }

    #[test]
    fn bad_restricted_large_and_icon_files_change_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let before = std::fs::read_dir(root).unwrap().count();

        let bad = plan_body_font(&[], Some(root), &[], fixture("not-a-font.ttf").to_str().unwrap(), true, || empty())
            .unwrap_err();
        assert_eq!(bad.kind, ErrorKind::Invalid);
        assert!(bad.message.contains("not a font"), "{}", bad.message);
        assert!(!root.join("fonts").exists());

        let restricted =
            plan_body_font(&[], Some(root), &[], fixture("TWRestricted-Regular.ttf").to_str().unwrap(), true, || {
                empty()
            })
            .unwrap_err();
        assert!(restricted.message.contains("licence doesn't allow embedding"), "{}", restricted.message);
        assert!(!root.join("fonts").exists());

        let icon =
            plan_body_font(&[], Some(root), &[], fixture("TWTestIcons-Regular.ttf").to_str().unwrap(), true, || {
                empty()
            });
        assert!(icon.is_ok(), "name filter is for lists; a real text face is still usable");

        let big = root.join("huge.ttf");
        let file = std::fs::File::create(&big).unwrap();
        file.set_len(MAX_FONT_BYTES + 1).unwrap();
        let err = plan_body_font(&[], Some(root), &[], big.to_str().unwrap(), true, || empty()).unwrap_err();
        assert!(err.message.contains("under 20 MB"), "{}", err.message);
        std::fs::remove_file(&big).unwrap();
        assert_eq!(std::fs::read_dir(root).unwrap().count(), before);
    }

    #[test]
    fn existing_different_file_gets_a_new_name() {
        let records = families_from_records(scan_dirs(&[fixture_dir()]), true);
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("fonts")).unwrap();
        std::fs::write(root.join("fonts/TW-Test-Serif-Regular.ttf"), b"someone else's regular").unwrap();
        let plan = plan_body_font(&[], Some(root), &[], "TW Test Serif", true, || &records).unwrap();
        let name = plan.faces.regular.as_deref().unwrap();
        assert_eq!(name, "TW-Test-Serif-Regular-2.ttf");
        apply_to_project(root, &plan).unwrap();
        assert_eq!(std::fs::read(root.join("fonts/TW-Test-Serif-Regular.ttf")).unwrap(), b"someone else's regular");
    }

    #[test]
    fn safe_names_are_portable() {
        for family in ["A/B:C*?", "CON", "   ", "Übung & Serif"] {
            let name = format!("{}-Regular.ttf", safe_stem(family));
            assert!(tw_core::names::check_portable(&name).is_ok(), "{family} → {name}");
        }
    }

    #[test]
    fn typical_family_needs_no_copy_before_packages_install() {
        let plan =
            plan_body_font(&[], None, &["Libertinus Serif".into()], "Libertinus Serif", true, || empty()).unwrap();
        assert_eq!(plan.family, "Libertinus Serif");
        assert!(!plan.has_new_files());
        let err = plan_body_font(&[], None, &[], "No Such Font", true, || empty()).unwrap_err();
        assert!(err.message.contains("isn't installed"), "{}", err.message);
    }

    #[test]
    fn latex_font_keys_round_trip_empty_faces_clear_stale_keys() {
        let text = "\\twset{body-font}{Old}\n";
        let faces = FontFiles {
            regular: Some("TW-Test-Serif-Regular.ttf".into()),
            bold: Some("TW-Test-Serif-Bold.ttf".into()),
            ..Default::default()
        };
        let with = set_latex_font_faces(text, "TW Test Serif", &faces);
        assert!(with.contains("\\twset{body-font-family}{TW Test Serif}"), "{with}");
        assert!(with.contains("\\twset{body-font}{}"), "{with}");
        assert!(with.contains("\\twset{body-font-regular}{TW-Test-Serif-Regular.ttf}"), "{with}");
        assert!(with.contains("\\twset{body-font-bold}{TW-Test-Serif-Bold.ttf}"), "{with}");
        assert!(with.contains("Path=./fonts/, BoldFont=TW-Test-Serif-Bold.ttf"), "{with}");
        assert!(!with.contains("body-font-italic"), "{with}");
        let cleared = set_latex_font_faces(&with, "TW Test Serif", &FontFiles::default());
        assert!(cleared.contains("\\twset{body-font-regular}{}"), "{cleared}");
        assert!(cleared.contains("\\twset{body-font-bold}{}"), "{cleared}");
        assert!(!cleared.contains(FONT_BLOCK_START), "{cleared}");
        assert_eq!(cleared, set_latex_font_faces(&cleared, "", &FontFiles::default()), "idempotent");
    }

    #[test]
    fn embedding_flags_follow_the_os2_version() {
        // Version 2 and older: any more permissive flag wins. Later: exactly "restricted".
        assert!(embedding_restricted(2, 2) && !embedding_restricted(2, 2 | 4) && !embedding_restricted(2, 0));
        assert!(embedding_restricted(4, 2) && !embedding_restricted(4, 4) && !embedding_restricted(4, 8));
        assert!(!embedding_restricted(4, 0x100), "the no-subsetting flag is not a ban");
    }

    #[test]
    fn a_damaged_font_file_is_refused() {
        let bytes = std::fs::read(fixture("TWTestFancy-Regular.ttf")).unwrap();
        assert_eq!(parse_font_bytes(&bytes).len(), 1);
        assert!(parse_font_bytes(&bytes[..40]).is_empty());
        assert!(parse_font_bytes(b"not a font").is_empty());
    }

    #[test]
    fn size_steps_accept_half_points_only() {
        assert!(valid_body_size(6.0) && valid_body_size(11.5) && valid_body_size(24.0));
        assert!(!valid_body_size(5.5) && !valid_body_size(24.5) && !valid_body_size(11.25));
    }

    #[test]
    fn names_are_the_ones_typst_knows_not_fontdb_names() {
        let families = families_from_records(scan_dirs(&[fixture_dir()]), true);
        // Typst trims "ExtraBold" from name id 1; fontdb would have kept it.
        assert!(families.contains_key("TW Test Fancy"), "{:?}", families.keys().collect::<Vec<_>>());
        assert!(!families.contains_key("TW Test Fancy ExtraBold"));
        let tmp = tempfile::tempdir().unwrap();
        let plan = plan_body_font(
            &[],
            Some(tmp.path()),
            &[],
            fixture("TWTestFancy-Regular.ttf").to_str().unwrap(),
            true,
            || empty(),
        )
        .unwrap();
        assert_eq!(plan.family, "TW Test Fancy", "config must get the engine's name");
        let mut p = CreateProjectParams {
            title: "Font name".into(),
            kind: tw_core::project::ProjectKind::Paper,
            engine: tw_core::project::EngineKind::Typst,
            template_id: "plain-report".into(),
            template_variant: None,
            field: None,
            due: None,
            language: tw_core::project::Language::En,
            location: None,
            github: None,
            citation_style: None,
            body_font: Some(fixture("TWTestFancy-Regular.ttf").to_string_lossy().into_owned()),
            body_size: None,
            parts: None,
            page_limit: None,
            abstract_languages: None,
        };
        let manifest = templates::registry::manifest(Path::new("/nonexistent"), "plain-report").unwrap().0;
        let components = ComponentsManager::new(components::ManagerConfig::from_env(tmp.path().to_path_buf()));
        plan_for_create(&components, &manifest, &mut p).unwrap().unwrap();
        assert_eq!(p.body_font.as_deref(), Some("TW Test Fancy"));
    }

    #[test]
    fn variable_fonts_are_typst_only_and_refused_for_latex() {
        let typst = families_from_records(scan_dirs(&[fixture_dir()]), true);
        let variable = typst.get("TW Test Movable").expect("Typst offers variable fonts");
        assert_eq!(variable.regular.as_ref().unwrap().path, variable.bold.as_ref().unwrap().path);
        let files = files_of(variable);
        assert_eq!(files.regular.as_deref(), Some("TWTestMovable-Regular.ttf"));
        assert_eq!(files.bold.as_deref(), Some("TWTestMovable-Regular.ttf"));
        assert_eq!(files.italic.as_deref(), Some("TWTestMovable-Italic.ttf"), "italic sibling file");
        assert!(files.bold_italic.is_none());
        assert_eq!(missing_labels(&files), ["bold italic"]);

        let slant = typst.get("TW Test Slant").expect("variable with slnt axis");
        assert_eq!(slant.regular.as_ref().unwrap().path, slant.italic.as_ref().unwrap().path);
        assert!(slant.bold.is_none() && slant.bold_italic.is_none());
        assert_eq!(missing_labels(&files_of(slant)), ["bold", "bold italic"]);

        let latex = families_from_records(scan_dirs(&[fixture_dir()]), false);
        assert!(!latex.contains_key("TW Test Movable"), "LaTeX leaves variable fonts out");
        assert!(!latex.contains_key("TW Test Slant"));

        // A variable file alone (no italic sibling) reports missing italic faces.
        let alone = tempfile::tempdir().unwrap();
        std::fs::copy(fixture("TWTestMovable-Regular.ttf"), alone.path().join("X-Regular.ttf")).unwrap();
        let plan =
            plan_body_font(&[], None, &[], alone.path().join("X-Regular.ttf").to_str().unwrap(), true, || empty())
                .unwrap();
        assert_eq!(plan.faces.regular.as_deref(), Some("TW-Test-Movable-Regular.ttf"));
        assert_eq!(plan.faces.bold.as_deref(), Some("TW-Test-Movable-Regular.ttf"));
        assert!(plan.faces.italic.is_none());
        assert_eq!(plan.missing_faces, ["italic", "bold italic"]);

        let tmp = tempfile::tempdir().unwrap();
        let err = plan_body_font(
            &[],
            Some(tmp.path()),
            &[],
            fixture("TWTestMovable-Regular.ttf").to_str().unwrap(),
            false,
            || empty(),
        )
        .unwrap_err();
        assert_eq!(err.kind, ErrorKind::Invalid);
        assert_eq!(
            err.message,
            "This is a variable font. LaTeX can't use its bold and italic; choose a font with separate files."
        );
        assert!(!tmp.path().join("fonts").exists(), "a refused file copies nothing");

        let plan = plan_body_font(
            &[],
            Some(tmp.path()),
            &[],
            fixture("TWTestMovable-Regular.ttf").to_str().unwrap(),
            true,
            || empty(),
        )
        .unwrap();
        assert_eq!(plan.family, "TW Test Movable");
        assert_eq!(plan.faces.regular.as_deref(), Some("TW-Test-Movable-Regular.ttf"));
        assert_eq!(plan.faces.bold.as_deref(), Some("TW-Test-Movable-Regular.ttf"));
        assert_eq!(plan.faces.italic.as_deref(), Some("TW-Test-Movable-Italic.ttf"));
        assert_eq!(plan.files.len(), 2);
        assert_eq!(plan.missing_faces, ["bold italic"]);
    }

    #[test]
    fn picked_file_alone_reports_missing_faces() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("pick");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::copy(fixture("TWTestSerif-Regular.ttf"), folder.join("X-Regular.ttf")).unwrap();
        let plan =
            plan_body_font(&[], None, &[], folder.join("X-Regular.ttf").to_str().unwrap(), true, || empty()).unwrap();
        assert_eq!(plan.family, "TW Test Serif");
        assert_eq!(plan.files.len(), 1);
        assert_eq!(plan.faces.regular.as_deref(), Some("TW-Test-Serif-Regular.ttf"));
        assert!(plan.faces.bold.is_none() && plan.faces.italic.is_none() && plan.faces.bold_italic.is_none());
        assert_eq!(plan.missing_faces, ["bold", "italic", "bold italic"]);
    }

    #[test]
    fn picked_file_takes_sibling_faces_from_the_same_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("pick");
        std::fs::create_dir_all(&folder).unwrap();
        for face in ["Regular", "Bold", "Italic", "BoldItalic"] {
            std::fs::copy(fixture(&format!("TWTestSerif-{face}.ttf")), folder.join(format!("X-{face}.ttf"))).unwrap();
        }
        // A bad sibling is ignored and its face reported missing.
        std::fs::write(folder.join("X-Extra.ttf"), b"not a font").unwrap();
        let plan =
            plan_body_font(&[], None, &[], folder.join("X-Regular.ttf").to_str().unwrap(), true, || empty()).unwrap();
        assert_eq!(plan.files.len(), 4);
        assert!(plan.missing_faces.is_empty(), "{:?}", plan.missing_faces);
        assert_eq!(plan.faces.bold.as_deref(), Some("TW-Test-Serif-Bold.ttf"));
        assert_eq!(plan.faces.italic.as_deref(), Some("TW-Test-Serif-Italic.ttf"));
        assert_eq!(plan.faces.bold_italic.as_deref(), Some("TW-Test-Serif-BoldItalic.ttf"));
    }

    #[test]
    fn siblings_only_look_at_direct_same_prefix_files() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("pick");
        std::fs::create_dir_all(folder.join("nested")).unwrap();
        std::fs::copy(fixture("TWTestSerif-Regular.ttf"), folder.join("X-Regular.ttf")).unwrap();
        // Same family in a subfolder: not read (no walk below the picked folder).
        std::fs::copy(fixture("TWTestSerif-Bold.ttf"), folder.join("nested/X-Bold.ttf")).unwrap();
        // Different file-name start: not parsed.
        std::fs::copy(fixture("TWTestSerif-Italic.ttf"), folder.join("Other-Italic.ttf")).unwrap();
        let plan =
            plan_body_font(&[], None, &[], folder.join("X-Regular.ttf").to_str().unwrap(), true, || empty()).unwrap();
        assert_eq!(plan.files.len(), 1);
        assert_eq!(plan.missing_faces, ["bold", "italic", "bold italic"]);
        // Direct sibling with the same name start is taken.
        std::fs::copy(fixture("TWTestSerif-Bold.ttf"), folder.join("X-Bold.ttf")).unwrap();
        let plan =
            plan_body_font(&[], None, &[], folder.join("X-Regular.ttf").to_str().unwrap(), true, || empty()).unwrap();
        assert_eq!(plan.files.len(), 2);
        assert_eq!(plan.faces.bold.as_deref(), Some("TW-Test-Serif-Bold.ttf"));
        assert_eq!(plan.missing_faces, ["italic", "bold italic"]);
    }

    #[test]
    fn typical_bundled_and_project_fonts_never_touch_system_fonts() {
        let records = families_from_records(scan_dirs(&[fixture_dir()]), true);
        let hit = Cell::new(false);
        let plan =
            plan_body_font(&[fixture_dir()], None, &["Libertinus Serif".into()], "Libertinus Serif", true, || {
                hit.set(true);
                &records
            })
            .unwrap();
        assert_eq!(plan.family, "Libertinus Serif");
        assert!(!hit.get(), "typical font must answer without a scan");

        let hit = Cell::new(false);
        let plan = plan_body_font(&[fixture_dir()], None, &[], "TW Test Serif", true, || {
            hit.set(true);
            &records
        })
        .unwrap();
        assert_eq!(plan.family, "TW Test Serif");
        assert!(!hit.get(), "bundled font must not ask the system");

        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("fonts")).unwrap();
        std::fs::copy(fixture("TWTestSerif-Regular.ttf"), tmp.path().join("fonts/X-Regular.ttf")).unwrap();
        let hit = Cell::new(false);
        let plan = plan_body_font(&[fixture_dir()], Some(tmp.path()), &[], "TW Test Serif", true, || {
            hit.set(true);
            &records
        })
        .unwrap();
        assert_eq!(plan.family, "TW Test Serif");
        assert!(!hit.get(), "a project font must not ask the system");

        let hit = Cell::new(false);
        let plan = plan_body_font(&[], None, &[], "TW Test Serif", true, || {
            hit.set(true);
            &records
        })
        .unwrap();
        assert!(hit.get(), "only an installed font asks the system");
        assert_eq!(plan.files.len(), 4);
    }

    #[test]
    fn bundled_scan_is_cached_until_the_folder_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_path_buf();
        let regular = fixture("TWTestSerif-Regular.ttf");
        std::fs::copy(regular, dir.join("TWTestSerif-Regular.ttf")).unwrap();
        let first = families_cached(std::slice::from_ref(&dir), true);
        let second = families_cached(std::slice::from_ref(&dir), true);
        assert!(Arc::ptr_eq(&first, &second), "same folder state: one scan");
        assert!(first.get("TW Test Serif").unwrap().bold.is_none());
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::copy(fixture("TWTestSerif-Bold.ttf"), dir.join("TWTestSerif-Bold.ttf")).unwrap();
        let third = families_cached(&[dir], true);
        assert!(!Arc::ptr_eq(&first, &third), "folder changed: scan again");
        assert!(third.get("TW Test Serif").unwrap().bold.is_some());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn fonts_list_is_cached_and_answers_typical_and_fixed() {
        let d = crate::services::frontmatter::tests::demo();
        let first_at = Instant::now();
        let first = list(&d.state, None, Some("plain-report".into()), None).await.unwrap();
        let first_ms = first_at.elapsed().as_secs_f64() * 1000.0;
        let second_at = Instant::now();
        let second = list(&d.state, None, Some("plain-report".into()), None).await.unwrap();
        let second_ms = second_at.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(first, second);
        assert_eq!(first.typical, ["Libertinus Serif", "New Computer Modern"]);
        assert_eq!(first.fixed, None);
        assert_eq!((first.sizes.first(), first.sizes.last()), (Some(&6.0), Some(&24.0)));
        let typical = first.families.iter().find(|f| f.name == "Libertinus Serif").unwrap();
        assert!(typical.typical);
        let acl = list(&d.state, None, Some("acl-paper".into()), None).await.unwrap();
        assert!(acl.fixed.as_deref().unwrap().contains("pdfLaTeX"));
        assert_eq!(acl.sizes, [10.0, 11.0, 12.0]);
        eprintln!("fonts_list: {first_ms:.1} ms cold, {second_ms:.1} ms warm ({} families)", first.families.len());
    }

    async fn engine_font_names(font_dirs: Vec<PathBuf>, system_fonts: bool) -> Option<Vec<String>> {
        let bin = std::env::var_os("TW_ENGINE_BIN").map(PathBuf::from).filter(|p| p.is_file())?;
        let dir = tempfile::tempdir().ok()?;
        std::fs::write(dir.path().join("main.typ"), "= Test\n").ok()?;
        let host = engine_host::EngineHost::new(engine_host::EngineConfig::new(bin));
        let open = engine_host::OpenProject {
            root: dir.path().to_path_buf(),
            main: "main.typ".into(),
            font_dirs,
            system_fonts,
            ..Default::default()
        };
        host.call(engine_host::Request::Open(open)).await.ok()?;
        let names = match host.call(engine_host::Request::ListFonts).await.ok()? {
            engine_host::Response::Fonts(list) => list.into_iter().map(|f| f.name).collect(),
            _ => {
                host.shutdown().await;
                return None;
            }
        };
        host.shutdown().await;
        Some(names)
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn system_font_names_are_all_known_to_the_engine() {
        let Some(engine) = engine_font_names(Vec::new(), true).await else {
            eprintln!("skipped: TW_ENGINE_BIN not set");
            return;
        };
        let ours = build_list(empty(), empty(), system_scan().families(true), &[], None, vec![], None);
        let missing: Vec<_> = ours
            .families
            .iter()
            .filter(|f| !engine.iter().any(|n| n.as_str() == f.name.as_str()))
            .map(|f| f.name.clone())
            .collect();
        eprintln!(
            "fonts_list names: {} ours, {} engine, {} missing from engine ({} names differed)",
            ours.families.len(),
            engine.len(),
            missing.len(),
            missing.len()
        );
        assert!(missing.is_empty(), "engine does not know: {missing:?}");
    }

    #[test]
    fn template_facts_read_parts_fixed_style_and_abstract_languages() {
        let manifest = templates::TemplateManifest::parse(
            r#"
schema = 1
id = "imported-lab"
version = "1.0.0"
name = "Imported Lab"
engine = "latex"
kinds = ["paper"]
[[variants]]
id = "two-col"
name = "Two columns"
kinds = ["paper"]
[[front_matter]]
key = "abstract"
label = "Abstract"
default = true
options = { languages = ["en", "de"] }
[[front_matter]]
key = "toc"
label = "Contents"
default = true
[[front_matter]]
key = "dedication"
label = "Dedication"
default = false
[[front_matter]]
key = "bibliography"
label = "References"
default = true
[typography]
fixed_citation_style = "plainnat"
fixed_citation_style_name = "Lab Style"
"#,
        )
        .unwrap();
        let facts = template_facts(&manifest, Some("two-col"), &[6.0, 11.0, 24.0], None);
        assert_eq!(facts.kinds, [tw_core::project::ProjectKind::Paper]);
        assert_eq!(facts.fixed_style.as_ref().unwrap().id, "plainnat");
        assert_eq!(facts.fixed_style.as_ref().unwrap().name, "Lab Style");
        assert_eq!(facts.abstract_languages, ["en", "de"]);
        let toggles: Vec<_> = facts.parts.iter().filter(|p| p.toggle).map(|p| p.key.as_str()).collect();
        assert_eq!(toggles, ["abstract", "dedication"]);
        assert_eq!(facts.always_parts, ["toc", "bibliography"]);
        // No size list in the manifest: nothing to choose, no invented default.
        assert!(facts.sizes.is_empty() && facts.default_size.is_none());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn fixture_font_names_are_all_known_to_the_engine() {
        let Some(engine) = engine_font_names(vec![fixture_dir()], false).await else {
            eprintln!("skipped: TW_ENGINE_BIN not set");
            return;
        };
        let ours = families_from_records(scan_dirs(&[fixture_dir()]), true);
        let missing: Vec<_> = ours.keys().filter(|name| !engine.iter().any(|n| n == *name)).cloned().collect();
        assert!(missing.is_empty(), "engine does not know fixture names: {missing:?}");
        assert!(ours.contains_key("TW Test Fancy"), "{:?}", ours.keys().collect::<Vec<_>>());
    }

    /// First system scan vs cached scan on this computer (printed with `--nocapture`).
    #[test]
    fn system_font_scan_is_cached() {
        let first = Instant::now();
        let scan = system_scan();
        let first_ms = first.elapsed().as_secs_f64() * 1000.0;
        let again = Instant::now();
        let scan2 = system_scan();
        let again_ms = again.elapsed().as_secs_f64() * 1000.0;
        assert!(std::ptr::eq(scan, scan2));
        eprintln!("system font scan: {first_ms:.1} ms first ({} families), {again_ms:.3} ms cached", scan.typst.len());
    }
}
