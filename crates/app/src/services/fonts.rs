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

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use components::ComponentsManager;
use fontdb::{Database, Source, Stretch, Style as DbStyle};
use ttf_parser::{Face, Permissions, Style as TtfStyle};
use tw_core::project::{CreateProjectParams, LatexCompiler, Manifest};
use tw_core::{AppError, AppResult, ProjectId};

use crate::commands::fonts::{FontFamilyInfo, FontFiles, FontsList};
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

// ── Font records ─────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
struct FaceRecord {
    family: String,
    style: DbStyle,
    weight: u16,
    stretch: Stretch,
    path: PathBuf,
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
    families: BTreeMap<String, FamilyRecord>,
}

/// System fonts, scanned once per process (fontdb: macOS / Windows / Linux font folders).
fn system_scan() -> &'static SystemScan {
    static SCAN: OnceLock<SystemScan> = OnceLock::new();
    SCAN.get_or_init(|| {
        let mut db = Database::new();
        db.load_system_fonts();
        load_adobe_fonts(&mut db);
        SystemScan { families: families_from_records(scan_db(&db)) }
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

fn scan_db(db: &Database) -> Vec<FaceRecord> {
    let mut out = Vec::new();
    for face in db.faces() {
        let path = match &face.source {
            Source::File(path) | Source::SharedFile(path, _) => path.clone(),
            Source::Binary(_) => continue,
        };
        let Some((family, _)) = face.families.first() else { continue };
        let Some(Some((restricted, text))) = db.with_face_data(face.id, |data, index| {
            let parsed = Face::parse(data, index).ok()?;
            let restricted = parsed.tables().os2.is_some_and(|os2| os2.permissions() == Some(Permissions::Restricted));
            let text = parsed.glyph_index('A').is_some()
                && parsed.glyph_index('a').is_some()
                && parsed.glyph_index('0').is_some();
            Some((restricted, text))
        }) else {
            continue;
        };
        if restricted || !text || excluded_family(family) {
            continue;
        }
        out.push(FaceRecord {
            family: family.clone(),
            style: face.style,
            weight: face.weight.0,
            stretch: face.stretch,
            path,
        });
    }
    out
}

fn families_from_records(records: Vec<FaceRecord>) -> BTreeMap<String, FamilyRecord> {
    let mut grouped: BTreeMap<String, Vec<FaceRecord>> = BTreeMap::new();
    for record in records {
        if excluded_family(&record.family) {
            continue;
        }
        grouped.entry(record.family.clone()).or_default().push(record);
    }
    let mut out = BTreeMap::new();
    for (name, faces) in grouped {
        let Some(regular) = pick_face(&faces, false, 300, 500, 400) else { continue };
        let bold = pick_face(&faces, false, 600, 1000, 700);
        let italic = pick_face(&faces, true, 300, 500, 400);
        let bold_italic = pick_face(&faces, true, 600, 1000, 700);
        out.insert(name, FamilyRecord { regular: Some(regular), bold, italic, bold_italic });
    }
    out
}

fn pick_face(faces: &[FaceRecord], italic: bool, min: u16, max: u16, target: u16) -> Option<FaceRecord> {
    faces
        .iter()
        .filter(|f| (f.style != DbStyle::Normal) == italic && (min..=max).contains(&f.weight))
        .min_by_key(|f| {
            (f.weight.abs_diff(target), u8::from(f.stretch != Stretch::Normal), f.path.to_string_lossy().into_owned())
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
        let manifest = template_id.and_then(|id| {
            if let Some(version) = template_version.as_deref() {
                let path = templates::template_dir(components.components_dir(), &id, version).join("template.toml");
                if let Ok(text) = std::fs::read_to_string(path)
                    && let Ok(manifest) = templates::TemplateManifest::parse(&text)
                {
                    return Some(manifest);
                }
            }
            templates::registry::manifest(components.components_dir(), &id).map(|(m, _)| m)
        });
        let bundled = families_from_records(scan_dirs(&components.font_dirs()));
        let project = root.as_ref().map(|r| families_from_records(scan_dirs(&[r.join("fonts")]))).unwrap_or_default();
        let typical =
            manifest.as_ref().and_then(|m| m.typography.as_ref()).map(|t| t.body_font.clone()).unwrap_or_default();
        let pdflatex = is_pdflatex(manifest.as_ref(), project_manifest.as_ref());
        let fixed = fixed_reason(manifest.as_ref(), project_manifest.as_ref());
        let variable_size = !pdflatex
            && match manifest.as_ref() {
                None => true,
                Some(m) => m.typography.as_ref().is_some_and(|t| !t.body_size.is_empty()),
            };
        let sizes = if variable_size { templates::body_sizes() } else { STANDARD_LATEX_SIZES.to_vec() };
        Ok(build_list(&bundled, &project, &system_scan().families, &typical, fixed, sizes))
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
    let name =
        |role: FontRole| record.face(role).and_then(|f| f.path.file_name()).map(|n| n.to_string_lossy().into_owned());
    FontFiles {
        regular: name(FontRole::Regular),
        bold: name(FontRole::Bold),
        italic: name(FontRole::Italic),
        bold_italic: name(FontRole::BoldItalic),
    }
}

fn build_list(
    bundled: &BTreeMap<String, FamilyRecord>,
    project: &BTreeMap<String, FamilyRecord>,
    installed: &BTreeMap<String, FamilyRecord>,
    typical: &[String],
    fixed: Option<String>,
    sizes: Vec<f64>,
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
            FontFamilyInfo {
                typical: is_typical(&name),
                bundled: bundled.contains_key(&name),
                in_project: project.contains_key(&name),
                installed: installed.contains_key(&name),
                files: hard.map(files_of).unwrap_or_default(),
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
    FontsList { families, typical: typical.to_vec(), fixed, sizes }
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
}

impl FontPlan {
    pub fn new_files(&self) -> &[(String, Vec<u8>)] {
        &self.files
    }

    pub fn has_new_files(&self) -> bool {
        !self.files.is_empty()
    }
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
    let plan = plan_body_font(&components.font_dirs(), None, &ty.body_font, raw, &system_scan().families)?;
    params.body_font = Some(plan.family.clone());
    Ok(Some(plan))
}

/// Resolve a body font for an existing project (Document Settings).
pub fn plan_for_project(
    components: &ComponentsManager,
    project_root: &Path,
    manifest: &templates::TemplateManifest,
    raw: &str,
) -> AppResult<FontPlan> {
    let typical = manifest.typography.as_ref().map(|t| t.body_font.as_slice()).unwrap_or(&[]);
    plan_body_font(&components.font_dirs(), Some(project_root), typical, raw, &system_scan().families)
}

fn plan_body_font(
    bundled_dirs: &[PathBuf],
    project_root: Option<&Path>,
    typical: &[String],
    raw: &str,
    installed: &BTreeMap<String, FamilyRecord>,
) -> AppResult<FontPlan> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(AppError::invalid("Body font can't be empty"));
    }
    let path = Path::new(raw);
    let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase());
    let looks_like_path = raw.contains('/')
        || raw.contains('\\')
        || ext.as_deref().is_some_and(|e| matches!(e, "ttf" | "otf" | "ttc" | "otc"));
    if looks_like_path {
        if !matches!(ext.as_deref(), Some("ttf" | "otf" | "ttc")) {
            return Err(AppError::invalid("Choose a .ttf, .otf or .ttc font file").with_detail(raw));
        }
        if !path.is_file() {
            return Err(AppError::invalid("Font file not found").with_detail(raw));
        }
        return plan_from_file(project_root, path, ext.as_deref().unwrap_or("ttf"));
    }

    let project = project_root.map(|r| families_from_records(scan_dirs(&[r.join("fonts")]))).unwrap_or_default();
    let bundled = families_from_records(scan_dirs(bundled_dirs));
    let find = |map: &BTreeMap<String, FamilyRecord>| -> Option<(String, FamilyRecord)> {
        if let Some((name, rec)) = map.get_key_value(raw) {
            return Some((name.clone(), rec.clone()));
        }
        map.iter().find(|(name, _)| name.eq_ignore_ascii_case(raw)).map(|(name, rec)| (name.clone(), rec.clone()))
    };

    if let Some((name, record)) = find(&project) {
        return Ok(FontPlan { family: name, faces: files_of(&record), files: Vec::new() });
    }
    if let Some((name, _)) = find(&bundled) {
        return Ok(FontPlan { family: name, faces: FontFiles::default(), files: Vec::new() });
    }
    if let Some((name, record)) = find(installed) {
        return plan_from_installed(project_root, &name, &record);
    }
    // A template's usual font is provided by the template's font package even
    // before that package is installed in this components folder.
    if let Some(name) = typical.iter().find(|t| t.eq_ignore_ascii_case(raw)) {
        return Ok(FontPlan { family: name.clone(), faces: FontFiles::default(), files: Vec::new() });
    }
    Err(AppError::invalid(format!("Font {raw} isn't installed. Choose a font from the list or a font file."))
        .with_detail(raw))
}

fn plan_from_installed(project_root: Option<&Path>, family: &str, record: &FamilyRecord) -> AppResult<FontPlan> {
    let dir = project_root.map(|r| r.join("fonts"));
    let mut by_path: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut reserved: HashSet<String> = HashSet::new();
    let mut files = Vec::new();
    let mut faces = FontFiles::default();
    for role in FontRole::ALL {
        let Some(face) = record.face(role) else { continue };
        if let Some(name) = by_path.get(&face.path) {
            set_face(&mut faces, role, name.clone());
            continue;
        }
        let bytes = std::fs::read(&face.path).map_err(|e| {
            AppError::invalid("Could not read the font file").with_detail(format!("{}: {e}", face.path.display()))
        })?;
        check_size_and_embed(&bytes)?;
        let ext = face
            .path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_else(|| "ttf".into());
        if !matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc") {
            return Err(AppError::invalid("Choose a .ttf, .otf or .ttc font file"));
        }
        let stem = format!("{}-{}", safe_stem(family), role.suffix());
        let target = allocate_name(dir.as_deref(), &stem, &ext, &bytes, &mut reserved);
        by_path.insert(face.path.clone(), target.clone());
        files.push((target.clone(), bytes));
        set_face(&mut faces, role, target);
    }
    if faces.regular.is_none() {
        return Err(AppError::invalid(format!("{family} has no regular font face")));
    }
    Ok(FontPlan { family: family.to_string(), faces, files })
}

fn plan_from_file(project_root: Option<&Path>, path: &Path, ext: &str) -> AppResult<FontPlan> {
    let meta = std::fs::metadata(path).map_err(|e| {
        AppError::invalid("Could not read the font file").with_detail(format!("{}: {e}", path.display()))
    })?;
    if meta.len() > MAX_FONT_BYTES {
        return Err(AppError::invalid("Font files must be under 20 MB"));
    }
    let bytes = std::fs::read(path).map_err(|e| {
        AppError::invalid("Could not read the font file").with_detail(format!("{}: {e}", path.display()))
    })?;
    let parsed = parse_font_bytes(&bytes);
    if parsed.is_empty() {
        return Err(AppError::invalid("This file is not a font"));
    }
    if parsed.iter().any(|f| f.restricted) {
        return Err(AppError::invalid("This font's licence doesn't allow embedding it in a PDF"));
    }
    let valid: Vec<&ParsedFace> = parsed.iter().filter(|f| f.family.is_some() && !f.restricted && f.text).collect();
    if valid.is_empty() {
        if parsed.iter().any(|f| f.family.is_none()) {
            return Err(AppError::invalid("This font has no readable family name"));
        }
        return Err(AppError::invalid("This font is an icon or symbol font. Choose a text font."));
    }
    let chosen = valid
        .iter()
        .filter(|f| f.style == DbStyle::Normal && (300..=500).contains(&f.weight))
        .min_by_key(|f| f.weight.abs_diff(400))
        .or_else(|| valid.first())
        .copied()
        .expect("valid not empty");
    let family = chosen.family.clone().expect("valid has family");
    let mut faces = FontFiles::default();
    let mut primary: Option<FontRole> = None;
    for role in FontRole::ALL {
        let style_ok = |f: &&ParsedFace| match role {
            FontRole::Regular => f.style == DbStyle::Normal && (300..=500).contains(&f.weight),
            FontRole::Bold => f.style == DbStyle::Normal && (600..=1000).contains(&f.weight),
            FontRole::Italic => f.style != DbStyle::Normal && (300..=500).contains(&f.weight),
            FontRole::BoldItalic => f.style != DbStyle::Normal && (600..=1000).contains(&f.weight),
        };
        if primary.is_none()
            && valid.iter().copied().filter(|f| f.family.as_deref() == Some(family.as_str())).any(|f| style_ok(&f))
        {
            primary = Some(role);
        }
    }
    let primary = primary.unwrap_or(FontRole::Regular);
    let dir = project_root.map(|r| r.join("fonts"));
    let mut reserved = HashSet::new();
    let stem = format!("{}-{}", safe_stem(&family), primary.suffix());
    let target = allocate_name(dir.as_deref(), &stem, ext, &bytes, &mut reserved);
    // One file holds every face of the family (a `.ttc` stays one file).
    for role in FontRole::ALL {
        let style_ok = |f: &&ParsedFace| match role {
            FontRole::Regular => f.style == DbStyle::Normal && (300..=500).contains(&f.weight),
            FontRole::Bold => f.style == DbStyle::Normal && (600..=1000).contains(&f.weight),
            FontRole::Italic => f.style != DbStyle::Normal && (300..=500).contains(&f.weight),
            FontRole::BoldItalic => f.style != DbStyle::Normal && (600..=1000).contains(&f.weight),
        };
        if valid.iter().copied().filter(|f| f.family.as_deref() == Some(family.as_str())).any(|f| style_ok(&f)) {
            set_face(&mut faces, role, target.clone());
        }
    }
    // A picked file is the body face even when it is a single italic/bold face.
    if faces.regular.is_none() {
        faces.regular = Some(target.clone());
    }
    Ok(FontPlan { family, faces, files: vec![(target, bytes)] })
}

fn check_size_and_embed(bytes: &[u8]) -> AppResult<()> {
    if bytes.len() as u64 > MAX_FONT_BYTES {
        return Err(AppError::invalid("Font files must be under 20 MB"));
    }
    let parsed = parse_font_bytes(bytes);
    if parsed.is_empty() {
        return Err(AppError::invalid("This file is not a font"));
    }
    if parsed.iter().any(|f| f.restricted) {
        return Err(AppError::invalid("This font's licence doesn't allow embedding it in a PDF"));
    }
    Ok(())
}

fn set_face(faces: &mut FontFiles, role: FontRole, name: String) {
    match role {
        FontRole::Regular => faces.regular = Some(name),
        FontRole::Bold => faces.bold = Some(name),
        FontRole::Italic => faces.italic = Some(name),
        FontRole::BoldItalic => faces.bold_italic = Some(name),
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
        let mut opts = "Path=./fonts/".to_string();
        for (role, value) in [
            (FontRole::Bold, faces.bold.as_deref()),
            (FontRole::Italic, faces.italic.as_deref()),
            (FontRole::BoldItalic, faces.bold_italic.as_deref()),
        ] {
            if let Some(value) = value {
                let key = match role {
                    FontRole::Bold => "BoldFont",
                    FontRole::Italic => "ItalicFont",
                    FontRole::BoldItalic => "BoldItalicFont",
                    FontRole::Regular => continue,
                };
                opts.push_str(&format!(", {key}={value}"));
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
    style: DbStyle,
    weight: u16,
    restricted: bool,
    text: bool,
}

fn parse_font_bytes(bytes: &[u8]) -> Vec<ParsedFace> {
    let count = ttf_parser::fonts_in_collection(bytes).unwrap_or(1);
    let mut out = Vec::new();
    for index in 0..count {
        let Ok(face) = Face::parse(bytes, index) else { continue };
        let restricted = face.tables().os2.is_some_and(|os2| os2.permissions() == Some(Permissions::Restricted));
        let text =
            face.glyph_index('A').is_some() && face.glyph_index('a').is_some() && face.glyph_index('0').is_some();
        let style = match face.style() {
            TtfStyle::Normal => DbStyle::Normal,
            TtfStyle::Italic => DbStyle::Italic,
            TtfStyle::Oblique => DbStyle::Oblique,
        };
        out.push(ParsedFace { family: family_name(&face), style, weight: face.weight().to_number(), restricted, text });
    }
    out
}

fn family_name(face: &Face) -> Option<String> {
    let mut typographic: Option<String> = None;
    let mut legacy: Option<String> = None;
    for name in face.names() {
        if !name.is_unicode() {
            continue;
        }
        let english = name.language() == ttf_parser::Language::English_UnitedStates;
        let Some(value) = name.to_string().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) else {
            continue;
        };
        match name.name_id {
            16 if english => return Some(value),
            16 => typographic.get_or_insert(value),
            1 if english => legacy.get_or_insert(value),
            1 => legacy.get_or_insert(value),
            _ => continue,
        };
    }
    typographic.or(legacy)
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;
    use tw_core::ErrorKind;

    fn fixture_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fonts")
    }

    fn fixture(name: &str) -> PathBuf {
        fixture_dir().join(name)
    }

    fn empty() -> BTreeMap<String, FamilyRecord> {
        BTreeMap::new()
    }

    #[test]
    fn list_without_usual_font_folders_keeps_bare_regular_and_flags() {
        let bundled = families_from_records(scan_dirs(&[fixture_dir()]));
        let list = build_list(
            &bundled,
            &empty(),
            &empty(),
            &["TW Test Serif".into(), "Not Installed Typical".into()],
            None,
            templates::body_sizes(),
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
        let typical = list.families.iter().find(|f| f.name == "Not Installed Typical").unwrap();
        assert!(typical.typical && !typical.bundled && !typical.installed && typical.files.regular.is_none());
        assert_eq!(list.sizes.first(), Some(&6.0));
        assert_eq!(list.sizes.last(), Some(&24.0));
        assert_eq!(list.sizes.len(), 37);

        // No font folders at all: the list still answers with the template's usual families.
        assert!(families_from_records(scan_dirs(&[PathBuf::from("/no/such/font-folder")])).is_empty());
        let bare =
            build_list(&empty(), &empty(), &empty(), &["Libertinus Serif".into()], None, templates::body_sizes());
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
        let project = families_from_records(scan_dirs(&[fixture_dir()]));
        let list = build_list(&empty(), &project, &project, &[], None, templates::body_sizes());
        let f = list.families.iter().find(|f| f.name == "TW Test Serif").unwrap();
        assert!(f.in_project && f.installed && !f.bundled && !f.typical);
    }

    #[test]
    fn installed_family_copies_four_faces_once_and_never_overwrites() {
        let records = families_from_records(scan_dirs(&[fixture_dir()]));
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let plan = plan_body_font(&[], Some(root), &[], "TW Test Serif", &records).unwrap();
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
        let again = plan_body_font(&[], Some(root), &[], "tw test serif", &records).unwrap();
        assert_eq!(again.family, "TW Test Serif");
        assert!(!again.has_new_files());
        assert_eq!(again.faces.regular.as_deref(), Some("TW-Test-Serif-Regular.ttf"));
    }

    #[test]
    fn installed_ttc_stays_one_file() {
        let records = families_from_records(scan_dirs(&[fixture_dir()]));
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let plan = plan_body_font(&[], Some(root), &[], "TW Test Collection", &records).unwrap();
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
        let plan = plan_body_font(&[], Some(root), &[], fixture("TWTestSerif-Italic.ttf").to_str().unwrap(), &empty())
            .unwrap();
        assert_eq!(plan.family, "TW Test Serif");
        assert_eq!(plan.files.len(), 1);
        assert!(plan.files[0].0.starts_with("TW-Test-Serif-"));
        apply_to_project(root, &plan).unwrap();
        assert!(root.join("fonts").join(&plan.files[0].0).is_file());
    }

    #[test]
    fn picked_ttc_copies_one_file() {
        let tmp = tempfile::tempdir().unwrap();
        let plan =
            plan_body_font(&[], Some(tmp.path()), &[], fixture("TWTestCollection.ttc").to_str().unwrap(), &empty())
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

        let bad =
            plan_body_font(&[], Some(root), &[], fixture("not-a-font.ttf").to_str().unwrap(), &empty()).unwrap_err();
        assert_eq!(bad.kind, ErrorKind::Invalid);
        assert!(bad.message.contains("not a font"), "{}", bad.message);
        assert!(!root.join("fonts").exists());

        let restricted =
            plan_body_font(&[], Some(root), &[], fixture("TWRestricted-Regular.ttf").to_str().unwrap(), &empty())
                .unwrap_err();
        assert!(restricted.message.contains("licence doesn't allow embedding"), "{}", restricted.message);
        assert!(!root.join("fonts").exists());

        let icon = plan_body_font(&[], Some(root), &[], fixture("TWTestIcons-Regular.ttf").to_str().unwrap(), &empty());
        assert!(icon.is_ok(), "name filter is for lists; a real text face is still usable");

        let big = root.join("huge.ttf");
        let file = std::fs::File::create(&big).unwrap();
        file.set_len(MAX_FONT_BYTES + 1).unwrap();
        let err = plan_body_font(&[], Some(root), &[], big.to_str().unwrap(), &empty()).unwrap_err();
        assert!(err.message.contains("under 20 MB"), "{}", err.message);
        std::fs::remove_file(&big).unwrap();
        assert_eq!(std::fs::read_dir(root).unwrap().count(), before);
    }

    #[test]
    fn existing_different_file_gets_a_new_name() {
        let records = families_from_records(scan_dirs(&[fixture_dir()]));
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("fonts")).unwrap();
        std::fs::write(root.join("fonts/TW-Test-Serif-Regular.ttf"), b"someone else's regular").unwrap();
        let plan = plan_body_font(&[], Some(root), &[], "TW Test Serif", &records).unwrap();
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
        let plan = plan_body_font(&[], None, &["Libertinus Serif".into()], "Libertinus Serif", &empty()).unwrap();
        assert_eq!(plan.family, "Libertinus Serif");
        assert!(!plan.has_new_files());
        let err = plan_body_font(&[], None, &[], "No Such Font", &empty()).unwrap_err();
        assert!(err.message.contains("isn't installed"), "{}", err.message);
    }

    #[test]
    fn latex_font_keys_round_trip_empty_faces_clear_stale_keys() {
        let text = "\\twset{body-font}{Old}\n";
        let faces = FontFiles {
            regular: Some("TW-Test-Serif-Regular.ttf".into()),
            bold: Some("TW-Test-Serif-Bold.ttf".into()),
            italic: None,
            bold_italic: None,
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
    fn size_steps_accept_half_points_only() {
        assert!(valid_body_size(6.0) && valid_body_size(11.5) && valid_body_size(24.0));
        assert!(!valid_body_size(5.5) && !valid_body_size(24.5) && !valid_body_size(11.25));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn fonts_list_is_cached_and_answers_typical_and_fixed() {
        let d = crate::services::frontmatter::tests::demo();
        let first_at = Instant::now();
        let first = list(&d.state, None, Some("plain-report".into())).await.unwrap();
        let first_ms = first_at.elapsed().as_secs_f64() * 1000.0;
        let second_at = Instant::now();
        let second = list(&d.state, None, Some("plain-report".into())).await.unwrap();
        let second_ms = second_at.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(first, second);
        assert_eq!(first.typical, ["Libertinus Serif", "New Computer Modern"]);
        assert_eq!(first.fixed, None);
        assert_eq!((first.sizes.first(), first.sizes.last()), (Some(&6.0), Some(&24.0)));
        let typical = first.families.iter().find(|f| f.name == "Libertinus Serif").unwrap();
        assert!(typical.typical);
        let acl = list(&d.state, None, Some("acl-paper".into())).await.unwrap();
        assert!(acl.fixed.as_deref().unwrap().contains("pdfLaTeX"));
        assert_eq!(acl.sizes, [10.0, 11.0, 12.0]);
        eprintln!("fonts_list: {first_ms:.1} ms cold, {second_ms:.1} ms warm ({} families)", first.families.len());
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
        eprintln!(
            "system font scan: {first_ms:.1} ms first ({} families), {again_ms:.3} ms cached",
            scan.families.len()
        );
    }
}
