//! One citation style per document (Issue 11 §2): `citations_set_style` changes
//! the style and rewrites the recognised page texts of every chapter through the
//! writing session, with an undo token that never overwrites text typed later.
//!
//! Typst stores the style in `template.typ` (`citation-style`); an own style or
//! our corrected MLA file is a `path("styles/<name>.csl")` and the file lives in
//! the project (`styles/<name>.csl`). LaTeX stores the biblatex style in
//! `settings.tex` (our templates) or the preamble (foreign projects); biblatex
//! pages are always bare, so only the style changes. A LaTeX style's TeX
//! package is installed before any edit; offline or a failed install leaves the
//! document unchanged.

/// Stable `AppError.detail` codes for the picker. The UI chooses its words by
/// these codes, never by the English message.
pub mod code {
    pub const NOT_STYLE: &str = "csl:not-style";
    pub const DEPENDENT: &str = "csl:dependent";
    pub const NO_LAYOUT: &str = "csl:no-layout";
    pub const TOO_BIG: &str = "csl:too-big";
    pub const BAD_NAME: &str = "csl:bad-name";
    pub const EXISTS: &str = "csl:exists";
    pub const UNREADABLE: &str = "csl:unreadable";
    pub const NOT_CSL_FILE: &str = "csl:not-csl-file";
    pub const TYPST_ONLY: &str = "csl:typst-only";
    pub const OFFLINE: &str = "csl:offline";
    pub const OWN_TEX: &str = "csl:own-tex";
    pub const INSTALL_FAILED: &str = "csl:install-failed";
}

use std::collections::{HashMap, HashSet};

use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::{Arc, Mutex};

use templates::config::{ConfigDoc, ConfigValue};
use templates::latex_config::{self, LatexTarget};
use templates::package::TemplateManifest;
use templates::{MLA_CSL, MLA_PATH};
use tw_core::citation::{self, StyleChange, StyleFile, StylePlace, StyleUndo};

const TWTHESIS_FILE: &str = "twthesis.sty";
/// `twthesis.sty` files we shipped before Issue 11 (0.9.0/0.10.0 and the early
/// LaTeX style slice). A project with exactly one of these gets the current copy
/// on its next style change, with Undo.
const SHIPPED_TWTHESIS_HASHES: [&str; 4] = [
    "56f87982f9537309620da9c0d4c615c21043e1a30ee6233bfcd192d51c361ead",
    "80c1ece0ff82be98dbc3d9276250b37615c2e446a2b9072e5c2660891c2543c4",
    "fbf31c5462025ac5fa9b52ac93b237cf513ef4df8e696d9b20cc1f9a12254752",
    "d6b6dfe0acea4928733dd4de8f47b534250a00d7acd1ecc1d44f2b8971cbdcdb",
];
use tw_core::project::{EngineKind, Manifest};
use tw_core::{AppError, AppResult, ProjectId};

use crate::events::LibraryChangeKind;
use crate::services::frontmatter::{read_manifest, template_manifest};
use crate::services::write::{ByteEdit, EditOrigin, WriteSession};
use crate::state::AppState;

/// Largest own CSL file accepted (1 MiB).
pub const MAX_CSL_BYTES: usize = 1024 * 1024;

#[derive(Default)]
pub struct StyleState {
    undo: Mutex<HashMap<String, UndoRecord>>,
    gates: Mutex<HashMap<ProjectId, Arc<StyleGate>>>,
}

#[derive(Default)]
struct StyleGate {
    lock: tokio::sync::Mutex<()>,
    current: Mutex<u64>,
}

impl StyleGate {
    fn begin(&self) -> u64 {
        let mut current = self.current.lock().unwrap_or_else(|e| e.into_inner());
        *current += 1;
        *current
    }

    fn is_current(&self, request: u64) -> bool {
        *self.current.lock().unwrap_or_else(|e| e.into_inner()) == request
    }
}

impl StyleState {
    fn gate(&self, project_id: ProjectId) -> Arc<StyleGate> {
        let mut gates = self.gates.lock().unwrap_or_else(|e| e.into_inner());
        gates.entry(project_id).or_default().clone()
    }
}

struct UndoSpot {
    file: String,
    old_text: String,
    new_text: String,
    /// Citation key that carried the page text.
    key: String,
    /// Byte offset of `new_text` in the text right after the style change.
    start_after: usize,
    place: StylePlace,
}

struct RawEdit {
    range: std::ops::Range<usize>,
    text: String,
    key: String,
    place: StylePlace,
}

enum ConfigUndo {
    Typst { file: String, old: ConfigValue, new: ConfigValue, schema: Vec<String> },
    LatexSettings { file: String, old: String, new: String },
    LatexPreamble { file: String, old: Option<String>, new: String },
}

#[derive(Clone)]
struct FileUndo {
    file: String,
    old: String,
    new: String,
}

#[derive(Clone)]
struct RawFileUndo {
    file: String,
    old: Option<Vec<u8>>,
    new: Vec<u8>,
}

struct UndoRecord {
    project: ProjectId,
    config: ConfigUndo,
    spots: Vec<UndoSpot>,
    style_file: Option<FileUndo>,
    raw_file: Option<RawFileUndo>,
}

/// Outcome of setting the document style plus the config undo record.
struct Applied {
    change: StyleChange,
    record: UndoRecord,
}

/// One file's pending change: the revision the edits were computed from and
/// the edits themselves. Applying checks that revision, never a newer text.
#[derive(Clone)]
struct PlannedConfig {
    file: String,
    rev: u64,
    edits: Vec<ByteEdit>,
}

// ── Public API ───────────────────────────────────────────────────────────────

/// Change the document style and rewrite recognised page texts in all chapters.
pub async fn set_style(state: &AppState, project_id: ProjectId, style: &str) -> AppResult<StyleChange> {
    let gate = state.style.gate(project_id);
    let request = gate.begin();
    // Installing a package can take minutes: do it before the lock, so a newer choice applies at once.
    prepare(state, project_id, style).await?;
    let slot = gate.lock.lock().await;
    if !gate.is_current(request) {
        return Err(AppError::cancelled());
    }
    let applied = apply(state, project_id, style, &gate, request).await?;
    let token = applied.change.undo_token.clone();
    state.style.undo.lock().expect("style undo lock").insert(token, applied.record);
    drop(slot);
    Ok(applied.change)
}

/// Undo a style change on the current text: restores style and every page text
/// that still matches; never overwrites text typed after the change.
pub async fn undo_style(state: &AppState, project_id: ProjectId, token: &str) -> AppResult<StyleUndo> {
    type UndoSnapshot = (ConfigUndo, Vec<UndoSpot>, Option<FileUndo>, Option<RawFileUndo>);
    let record: Option<UndoSnapshot> = {
        let guard = state.style.undo.lock().expect("style undo lock");
        guard.get(token).filter(|r| r.project == project_id).map(|r| {
            let spots = r
                .spots
                .iter()
                .map(|s| UndoSpot {
                    file: s.file.clone(),
                    old_text: s.old_text.clone(),
                    new_text: s.new_text.clone(),
                    key: s.key.clone(),
                    start_after: s.start_after,
                    place: s.place.clone(),
                })
                .collect::<Vec<UndoSpot>>();
            (clone_config(&r.config), spots, r.style_file.clone(), r.raw_file.clone())
        })
    };
    let (config, spots, style_file, raw_file) =
        record.ok_or_else(|| AppError::not_found("This change can no longer be undone"))?;
    let gate = state.style.gate(project_id);
    let _slot = gate.lock.lock().await;
    let session = state.write.get(state, project_id)?;
    let root = session.root().to_path_buf();

    // Refuse before touching anything if the document moved to another style.
    if !config_matches(&session, &config).await? {
        return Err(AppError::conflict("The citation style changed after this edit"));
    }

    // Compute the config edit first: if it can't be written, nothing is touched.
    let mut cfg_plan = config_plan(&session, &config, false).await?;
    let style_restore: Option<(PlannedConfig, String)> = match &style_file {
        Some(u) => {
            let Some((current, rev)) = session.text_opt_with_rev(&u.file).await else {
                return Err(AppError::conflict("twthesis.sty was removed after this edit"));
            };
            if current == u.old {
                None
            } else if current == u.new {
                Some((
                    PlannedConfig {
                        file: u.file.clone(),
                        rev,
                        edits: vec![ByteEdit { range: 0..current.len(), text: u.old.clone() }],
                    },
                    current,
                ))
            } else {
                return Err(AppError::conflict("twthesis.sty changed after this edit"));
            }
        }
        None => None,
    };

    let mut failed: Vec<StylePlace> = Vec::new();
    let mut restored = 0u32;
    let mut originals: Vec<(String, String)> = Vec::new();
    let mut files: Vec<String> = Vec::new();
    for spot in &spots {
        if !files.iter().any(|f| f == &spot.file) {
            files.push(spot.file.clone());
        }
    }
    for file in files {
        let file_spots: Vec<&UndoSpot> = spots.iter().filter(|s| s.file == file).collect();
        let mut applied_ok = false;
        let mut last_err: Option<AppError> = None;
        for attempt in 0..5 {
            let Some((text, rev)) = session.text_opt_with_rev(&file).await else {
                failed.extend(file_spots.iter().map(|s| s.place.clone()));
                applied_ok = true;
                break;
            };
            let lang = doc_tools::Lang::of_path(&file).unwrap_or(doc_tools::Lang::Typst);
            let mut candidates: Vec<(String, std::ops::Range<usize>)> = Vec::new();
            let mut seen: HashSet<(usize, usize)> = HashSet::new();
            for c in doc_tools::scan_citations(lang, &text) {
                let Some(range) = c.page_range else { continue };
                if range.end > text.len() || !seen.insert((range.start, range.end)) {
                    continue;
                }
                candidates.push((c.key, range));
            }
            let mut edits: Vec<(std::ops::Range<usize>, String, &UndoSpot)> = Vec::new();
            let mut file_failed: Vec<StylePlace> = Vec::new();
            for spot in &file_spots {
                let found = candidates
                    .iter()
                    .filter(|(key, r)| *key == spot.key && text.get(r.clone()) == Some(spot.new_text.as_str()))
                    .map(|(_, r)| r.clone())
                    .filter(|r| !edits.iter().any(|(t, _, _)| r.start < t.end && r.end > t.start))
                    .min_by_key(|r| r.start.abs_diff(spot.start_after));
                match found {
                    Some(range) => edits.push((range, spot.old_text.clone(), spot)),
                    None => file_failed.push(spot.place.clone()),
                }
            }
            if edits.is_empty() {
                failed.extend(file_failed);
                applied_ok = true;
                break;
            }
            let mut byte_edits: Vec<ByteEdit> =
                edits.iter().map(|(range, text, _)| ByteEdit { range: range.clone(), text: text.clone() }).collect();
            byte_edits.sort_by_key(|e| e.range.start);
            match session.apply_edits_at(&file, rev, byte_edits.clone(), EditOrigin::FrontMatter).await {
                Ok(_) => {
                    originals.push((file.clone(), text));
                    restored += byte_edits.len() as u32;
                    failed.extend(file_failed);
                    applied_ok = true;
                    break;
                }
                Err(e) if e.kind == tw_core::ErrorKind::Conflict && attempt < 4 => {
                    last_err = Some(e);
                }
                Err(e) => {
                    last_err = Some(e);
                    break;
                }
            }
        }
        if !applied_ok {
            rollback_files(&session, &originals, None).await;
            return Err(last_err.unwrap_or_else(|| AppError::conflict("The document kept changing")));
        }
    }

    // Put the shipped template style file back too (same transaction).
    let mut style_restored_from: Option<(String, String)> = None;
    if let Some((plan, original_new)) = style_restore {
        let old = style_file.as_ref().map(|u| u.old.clone()).unwrap_or_default();
        if !plan.edits.is_empty() {
            let mut applied = false;
            let mut last = None;
            for attempt in 0..5 {
                let Some((current, rev)) = session.text_opt_with_rev(&plan.file).await else {
                    rollback_files(&session, &originals, None).await;
                    return Err(AppError::conflict("twthesis.sty was removed during undo"));
                };
                if current == old {
                    applied = true;
                    break;
                }
                if current != original_new {
                    rollback_files(&session, &originals, None).await;
                    return Err(AppError::conflict("twthesis.sty changed during undo"));
                }
                let edit = ByteEdit { range: 0..current.len(), text: old.clone() };
                match session.apply_edits_at(&plan.file, rev, vec![edit], EditOrigin::FrontMatter).await {
                    Ok(_) => {
                        applied = true;
                        style_restored_from = Some((plan.file.clone(), original_new.clone()));
                        break;
                    }
                    Err(e) if e.kind == tw_core::ErrorKind::Conflict => last = Some(e),
                    Err(e) => {
                        rollback_files(&session, &originals, None).await;
                        return Err(e);
                    }
                }
                if attempt == 4 {
                    break;
                }
            }
            if !applied {
                rollback_files(&session, &originals, None).await;
                return Err(last.unwrap_or_else(|| AppError::conflict("twthesis.sty changed during undo")));
            }
            session.save(Some(&plan.file)).await?;
        }
    }

    // Restore the style itself last; retry if the config changed meanwhile.
    let mut config_applied = false;
    let mut last_err: Option<AppError> = None;
    for attempt in 0..5 {
        if cfg_plan.edits.is_empty() {
            config_applied = true;
            break;
        }
        match session
            .apply_edits_at(&cfg_plan.file, cfg_plan.rev, cfg_plan.edits.clone(), EditOrigin::FrontMatter)
            .await
        {
            Ok(_) => {
                config_applied = true;
                break;
            }
            Err(e) if e.kind == tw_core::ErrorKind::Conflict && attempt < 4 => {
                match config_plan(&session, &config, false).await {
                    Ok(next) => cfg_plan = next,
                    Err(fresh) => {
                        last_err = Some(fresh);
                        break;
                    }
                }
            }
            Err(e) => {
                last_err = Some(e);
                break;
            }
        }
    }
    if !config_applied {
        rollback_files(&session, &originals, None).await;
        if let Some((file, current)) = &style_restored_from {
            rollback_files(&session, &[(file.clone(), current.clone())], None).await;
            session.save(Some(file.as_str())).await.ok();
        }
        return Err(last_err.unwrap_or_else(|| AppError::conflict("template.typ can't be updated")));
    }

    if let Some(raw) = &raw_file {
        let path = root.join(&raw.file);
        let current = std::fs::read(&path).ok();
        if current.as_deref() == Some(raw.new.as_slice()) {
            match &raw.old {
                Some(old) => tw_core::fsutil::write_atomic(&path, old)?,
                None => {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        // If the user changed the file after the style change, keep that edit.
    }

    failed.sort_by(|a, b| (&a.file, a.line, &a.text).cmp(&(&b.file, b.line, &b.text)));
    state.style.undo.lock().expect("style undo lock").remove(token);

    notify_citations(state, project_id, &root).await;
    Ok(StyleUndo { restored, failed })
}

/// Add a user's `.csl` file to the project as `styles/<name>.csl`. Validates
/// before writing anything; a bad file changes nothing. Built-in style ids are
/// never taken over: `mla.csl` becomes `mla-own.csl`. File names are made
/// portable; the UI name is the title inside the CSL file.
pub async fn add_style_file(state: &AppState, project_id: ProjectId, path: &str) -> AppResult<StyleFile> {
    let session = state.write.get(state, project_id)?;
    let manifest = read_manifest(session.root())?;
    if manifest.engine.kind != EngineKind::Typst {
        return Err(AppError::invalid("Own CSL style files work in Typst projects only").with_detail(code::TYPST_ONLY));
    }
    let file = read_csl_file(path)?;
    let rel = format!("styles/{}.csl", file.stem);
    let dest = session.root().join(&rel);
    if dest.exists() && std::fs::read(&dest).ok().as_deref() != Some(file.bytes.as_slice()) {
        return Err(AppError::invalid("A style with this name already exists").with_detail(code::EXISTS));
    }
    tw_core::fsutil::write_atomic(&dest, &file.bytes)?;
    Ok(StyleFile { id: rel.clone(), name: file.title, path: rel })
}

/// A checked own `.csl` file, before it is written anywhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CslFile {
    pub bytes: Vec<u8>,
    pub title: String,
    /// Safe file stem (`foo-own` when it would shadow a built-in style).
    pub stem: String,
}

/// One check for an own `.csl` file: size, extension, UTF-8, CSL validity,
/// safe name and built-in stems. Used by Add style file, check and Create.
pub fn read_csl_file(path: &str) -> AppResult<CslFile> {
    let source = Path::new(path);
    let meta = std::fs::metadata(source)
        .map_err(|_| AppError::not_found("The style file was not found").with_detail(code::UNREADABLE))?;
    if !meta.is_file() {
        return Err(AppError::invalid("Choose a CSL style file").with_detail(code::NOT_CSL_FILE));
    }
    if meta.len() as usize > MAX_CSL_BYTES {
        return Err(AppError::invalid("The style file is larger than 1 MB").with_detail(code::TOO_BIG));
    }
    if source.extension().and_then(|e| e.to_str()).is_none_or(|e| !e.eq_ignore_ascii_case("csl")) {
        return Err(AppError::invalid("Choose a .csl style file").with_detail(code::NOT_CSL_FILE));
    }
    let original_stem = source.file_stem().and_then(|s| s.to_str()).unwrap_or("").trim();
    if original_stem.is_empty() {
        return Err(AppError::invalid("Choose a CSL style file").with_detail(code::NOT_CSL_FILE));
    }
    let bytes = std::fs::read(source)
        .map_err(|_| AppError::invalid("The style file could not be read").with_detail(code::UNREADABLE))?;
    let text = String::from_utf8(bytes.clone())
        .map_err(|_| AppError::invalid("This file is not a CSL style").with_detail(code::NOT_STYLE))?;
    validate_csl(&text)?;

    let mut stem = tw_core::names::safe_stem(original_stem);
    if stem.is_empty() {
        return Err(
            AppError::invalid("The file name can only use letters, digits and - or _").with_detail(code::BAD_NAME)
        );
    }
    if is_builtin_style_stem(&stem) {
        stem = format!("{stem}-own");
    }
    let title = csl_title(&text).unwrap_or_else(|| original_stem.to_string());
    Ok(CslFile { bytes, title, stem })
}

/// Check an own `.csl` file for New Project without writing anything.
pub fn check_style_file(path: &str) -> AppResult<StyleFile> {
    let file = read_csl_file(path)?;
    let rel = format!("styles/{}.csl", file.stem);
    Ok(StyleFile { id: rel.clone(), name: file.title, path: rel })
}

/// New Project Create/Preview: an absolute `.csl` path answer becomes a
/// validated scaffold file; only the scratch/project folder gets the file.
pub fn prepare_own_style(params: &mut tw_core::project::CreateProjectParams) -> AppResult<Option<templates::OwnStyle>> {
    let Some(raw) = params.citation_style.clone() else { return Ok(None) };
    let trimmed = raw.trim();
    if !Path::new(trimmed).is_absolute() {
        return Ok(None);
    }
    let file = read_csl_file(trimmed)?;
    params.citation_style = None;
    Ok(Some(templates::OwnStyle { path: format!("styles/{}.csl", file.stem), bytes: file.bytes }))
}

/// Is `stem` the id or path stem of a built-in style?
fn is_builtin_style_stem(stem: &str) -> bool {
    citation::styles().into_iter().any(|s| {
        s.id == stem || s.typst_name.as_deref() == Some(stem) || s.biblatex.as_ref().is_some_and(|b| b.style == stem)
    })
}

/// The CSL title (`<info><title>…`) of a style file, if it has one.
pub fn csl_title(text: &str) -> Option<String> {
    let citationberg::Style::Independent(style) = citationberg::Style::from_xml(text).ok()? else { return None };
    let title = style.info.title.value.trim();
    (!title.is_empty()).then(|| title.to_string())
}

/// Validate CSL text: parseable, an independent style, with a citation layout.
pub fn validate_csl(text: &str) -> AppResult<()> {
    let style = citationberg::Style::from_xml(text)
        .map_err(|_| AppError::invalid("This file is not a CSL style").with_detail(code::NOT_STYLE))?;
    let citationberg::Style::Independent(style) = style else {
        return Err(AppError::invalid("This is a dependent CSL style. Choose an independent style file")
            .with_detail(code::DEPENDENT));
    };
    if style.citation.layout.elements.is_empty() {
        return Err(AppError::invalid("This CSL style has no citation layout").with_detail(code::NO_LAYOUT));
    }
    Ok(())
}

/// The document's current citation style, as the Citations view needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentStyle {
    /// Canonical style id (`apa`, `styles/own.csl`, …).
    pub id: String,
    /// Name shown in the UI.
    pub name: String,
    /// Name/path the Typst engine's `FormatReferences` understands.
    pub engine_style: String,
    /// The template sets the style (ACL, IEEE); it can't be changed.
    pub set_by_template: bool,
}

/// Read the live document style (Typst `template.typ`, LaTeX settings/preamble).
pub async fn document_style(state: &AppState, project_id: ProjectId) -> AppResult<DocumentStyle> {
    let session = state.write.get(state, project_id)?;
    let manifest = read_manifest(session.root())?;
    let template =
        template_manifest(state.components.components_dir(), &manifest.template.id, &manifest.template.version)
            .ok()
            .map(|(m, _)| m);
    if manifest.engine.kind == EngineKind::Typst {
        let text = session.text_opt("template.typ").await.unwrap_or_default();
        let doc = templates::config::parse_config(&text).ok();
        let (id, value) = config_style_value(doc.as_ref(), template.as_ref());
        let engine_style = match &value {
            ConfigValue::Path(p) => p.clone(),
            ConfigValue::Str(s) => citation::style_by_id(s).and_then(|st| st.typst_name).unwrap_or_else(|| s.clone()),
            _ => id.clone(),
        };
        let name = own_or_builtin_name(session.root(), &id);
        let set_by_template = template.as_ref().is_some_and(|t| t.fixed_citation_style().is_some());
        return Ok(DocumentStyle { id, name, engine_style, set_by_template });
    }
    let main_path =
        if manifest.engine.main.ends_with(".tex") { manifest.engine.main.clone() } else { "main.tex".into() };
    let settings_path = template.as_ref().map(|t| t.latex().settings).unwrap_or_else(|| "settings.tex".into());
    let settings_text = session.text_opt(&settings_path).await.unwrap_or_default();
    let raw = if !settings_text.is_empty() && latex_config::parse(&settings_text).text("citation-style").is_some() {
        latex_config::parse(&settings_text).text("citation-style").unwrap_or("").to_string()
    } else {
        let main_text = session.text_opt(&main_path).await.unwrap_or_default();
        latex_tools::preamble::citation_style(&main_text).unwrap_or_else(|| "numeric".into())
    };
    let set_by_template = template.as_ref().is_some_and(|t| t.fixed_citation_style().is_some());
    let id = match template.as_ref().and_then(|t| t.fixed_citation_style()) {
        Some(fixed) => biblatex_id(fixed),
        None => biblatex_id(&raw),
    };
    let engine_style = citation::style_by_id(&id).and_then(|st| st.typst_name).unwrap_or_else(|| id.clone());
    let name = template
        .as_ref()
        .and_then(|t| t.fixed_citation_style_name())
        .map(str::to_string)
        .unwrap_or_else(|| own_or_builtin_name(session.root(), &id));
    Ok(DocumentStyle { id, name, engine_style, set_by_template })
}

/// The style picker for a project: the styles this document can use in
/// display order, with the current one, the template lock and own CSL files.
/// The same shape for Typst and LaTeX.
pub async fn picker(state: &AppState, project_id: ProjectId) -> AppResult<citation::StylePicker> {
    let session = state.write.get(state, project_id)?;
    let manifest = read_manifest(session.root())?;
    let template =
        template_manifest(state.components.components_dir(), &manifest.template.id, &manifest.template.version)
            .ok()
            .map(|(m, _)| m);
    let style = document_style(state, project_id).await?;
    let set_by_template = template.as_ref().is_some_and(|t| t.fixed_citation_style().is_some());
    let fallback_kind = || citation::CitationKind::AuthorDate;
    let mut styles: Vec<citation::PickerStyle> = Vec::new();
    let mut own_files: Vec<StyleFile> = Vec::new();
    if manifest.engine.kind == EngineKind::Typst {
        for s in citation::styles().into_iter().filter(|s| s.typst_name.is_some()) {
            styles.push(citation::PickerStyle {
                id: s.id.clone(),
                name: s.name,
                kind: s.kind,
                current: s.id == style.id,
                set_by_template,
            });
        }
        if let Ok(entries) = std::fs::read_dir(session.root().join("styles")) {
            let mut paths: Vec<std::path::PathBuf> = entries.flatten().map(|e| e.path()).collect();
            paths.sort();
            for path in paths {
                if !path.is_file() {
                    continue;
                }
                let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
                if !name.to_ascii_lowercase().ends_with(".csl") {
                    continue;
                }
                let rel = format!("styles/{name}");
                if rel == MLA_PATH || is_builtin_style_stem(name.trim_end_matches(".csl")) {
                    continue;
                }
                let text = tw_core::fsutil::read_text(&path).unwrap_or_default();
                let stem = name.trim_end_matches(".csl");
                let shown = csl_title(&text).unwrap_or_else(|| stem.to_string());
                let kind = csl_kind(&text);
                styles.push(citation::PickerStyle {
                    id: rel.clone(),
                    name: shown.clone(),
                    kind,
                    current: rel == style.id,
                    set_by_template: false,
                });
                own_files.push(StyleFile { id: rel.clone(), name: shown, path: rel });
            }
        }
    } else {
        for s in citation::styles().into_iter().filter(|s| s.biblatex.is_some()) {
            styles.push(citation::PickerStyle {
                id: s.id.clone(),
                name: s.name,
                kind: s.kind,
                current: s.id == style.id,
                set_by_template,
            });
        }
    }
    if !styles.iter().any(|s| s.current) {
        let row = citation::PickerStyle {
            id: style.id.clone(),
            name: style.name.clone(),
            kind: fallback_kind(),
            current: true,
            set_by_template,
        };
        if set_by_template {
            styles.insert(0, row);
        } else {
            styles.push(row);
        }
    }
    Ok(citation::StylePicker { styles, own_files, current: style.id, set_by_template })
}

fn csl_kind(text: &str) -> citation::CitationKind {
    use citationberg::{CitationFormat, StyleCategory};
    let Ok(citationberg::Style::Independent(s)) = citationberg::Style::from_xml(text) else {
        return citation::CitationKind::AuthorDate;
    };
    for category in &s.info.category {
        if let StyleCategory::CitationFormat { format } = category {
            return match format {
                CitationFormat::AuthorDate => citation::CitationKind::AuthorDate,
                CitationFormat::Author => citation::CitationKind::AuthorPage,
                CitationFormat::Numeric => citation::CitationKind::Numeric,
                CitationFormat::Label => citation::CitationKind::Label,
                CitationFormat::Note => citation::CitationKind::Notes,
            };
        }
    }
    citation::CitationKind::AuthorDate
}

fn own_or_builtin_name(root: &Path, id: &str) -> String {
    if citation::style_by_id(id).is_some() {
        return citation::style_name(id);
    }
    if id.to_ascii_lowercase().ends_with(".csl")
        && let Ok(text) = tw_core::fsutil::read_text(root.join(id))
        && let Some(title) = csl_title(&text)
    {
        return title;
    }
    citation::style_name(id)
}

// ── Applying a style change ──────────────────────────────────────────────────

/// The project's manifest and template; an error when the template sets the style itself.
fn changeable_project(state: &AppState, root: &Path) -> AppResult<(Manifest, Option<TemplateManifest>)> {
    let manifest = read_manifest(root)?;
    let template =
        template_manifest(state.components.components_dir(), &manifest.template.id, &manifest.template.version)
            .ok()
            .map(|(m, _)| m);
    if let Some(t) = &template
        && t.fixed_citation_style().is_some()
    {
        return Err(AppError::invalid(format!("{} sets the citation style; it can't be changed.", t.name)));
    }
    Ok((manifest, template))
}

/// Install what the style needs. Writes nothing to the project.
async fn prepare(state: &AppState, project_id: ProjectId, style: &str) -> AppResult<()> {
    let session = state.write.get(state, project_id)?;
    let (manifest, _) = changeable_project(state, session.root())?;
    match manifest.engine.kind {
        EngineKind::Typst => Ok(()),
        EngineKind::Latex => ensure_latex_style_ready(state, project_id, &latex_style(style)?).await,
    }
}

async fn apply(
    state: &AppState,
    project_id: ProjectId,
    style: &str,
    gate: &StyleGate,
    request: u64,
) -> AppResult<Applied> {
    let session = state.write.get(state, project_id)?;
    let root = session.root().to_path_buf();
    let (manifest, template) = changeable_project(state, &root)?;
    let token = ulid::Ulid::new().to_string();
    match manifest.engine.kind {
        EngineKind::Typst => {
            apply_typst(state, project_id, &session, &root, &manifest, template.as_ref(), style, token, gate, request)
                .await
        }
        EngineKind::Latex => {
            apply_latex(state, project_id, &session, &manifest, template.as_ref(), style, token, gate, request).await
        }
    }
}

fn typst_target(root: &Path, style: &str) -> AppResult<(String, ConfigValue)> {
    let style = style.trim();
    if let Some(known) = citation::style_by_id(style) {
        if known.typst_name.is_none() {
            return Err(AppError::invalid(format!("{} works in LaTeX projects only", known.name)));
        }
        if style == "mla" {
            return Ok((style.to_string(), ConfigValue::Path(MLA_PATH.to_string())));
        }
        return Ok((style.to_string(), ConfigValue::Str(style.to_string())));
    }
    if style.starts_with("styles/") && style.ends_with(".csl") && !style.contains("..") {
        let file = root.join(style);
        if !file.is_file() {
            return Err(AppError::not_found("The style file was not found").with_detail(style.to_string()));
        }
        return Ok((style.to_string(), ConfigValue::Path(style.to_string())));
    }
    Err(AppError::invalid("Unknown citation style").with_detail(style.to_string()))
}

fn config_style_value(doc: Option<&ConfigDoc>, template: Option<&TemplateManifest>) -> (String, ConfigValue) {
    match doc.and_then(|d| d.get("citation-style")).map(|e| &e.value) {
        Some(ConfigValue::Str(s)) if !s.trim().is_empty() => (s.trim().to_string(), ConfigValue::Str(s.clone())),
        Some(ConfigValue::Path(p)) if !p.trim().is_empty() => {
            (citation::style_id_from_path(p.trim()), ConfigValue::Path(p.clone()))
        }
        _ => {
            let id = template
                .and_then(|t| t.typography.as_ref())
                .and_then(|ty| ty.citation_styles.first().cloned())
                .unwrap_or_else(|| "ieee".into());
            (id.clone(), ConfigValue::Str(id))
        }
    }
}

fn plan_file(
    manifest: &Manifest,
    file: &str,
    text: &str,
    labels: &HashSet<String>,
    old_wording: citation::PageWording,
    new_wording: citation::PageWording,
    language: &str,
) -> (Vec<RawEdit>, Vec<StylePlace>) {
    let lang = doc_tools::Lang::of_path(file).unwrap_or(doc_tools::Lang::Typst);
    let chapter = chapter_label(manifest, file);
    let mut seen: HashSet<(usize, usize)> = HashSet::new();
    let mut edits: Vec<RawEdit> = Vec::new();
    let mut unrecognised: Vec<StylePlace> = Vec::new();
    for c in doc_tools::scan_citations(lang, text) {
        if labels.contains(&c.key) {
            continue;
        }
        let Some(range) = c.page_range else { continue };
        if range.end > text.len() || !seen.insert((range.start, range.end)) {
            continue;
        }
        let Some(slice) = text.get(range.clone()) else { continue };
        let line = line_at(text, range.start);
        let place = StylePlace { file: file.to_string(), chapter: chapter.clone(), line, text: slice.to_string() };
        match citation::rewrite_page_text(slice, old_wording, new_wording, language) {
            None => unrecognised.push(place),
            Some(new_text) if new_text != slice => {
                edits.push(RawEdit { range, text: new_text, key: c.key, place });
            }
            Some(_) => {}
        }
    }
    (edits, unrecognised)
}

/// Compute the undo spots of `edits` applied to `before` (in order).
fn spots_for(file: &str, before: &str, edits: &[RawEdit]) -> Vec<UndoSpot> {
    let mut spots = Vec::new();
    let mut delta: isize = 0;
    for edit in edits {
        let start_after = (edit.range.start as isize + delta) as usize;
        let old_text = before.get(edit.range.clone()).unwrap_or("").to_string();
        spots.push(UndoSpot {
            file: file.to_string(),
            old_text,
            new_text: edit.text.clone(),
            key: edit.key.clone(),
            start_after,
            place: edit.place.clone(),
        });
        delta += edit.text.len() as isize - (edit.range.end - edit.range.start) as isize;
    }
    spots
}

#[allow(clippy::too_many_arguments)]
async fn apply_typst(
    state: &AppState,
    project_id: ProjectId,
    session: &WriteSession,
    root: &Path,
    manifest: &Manifest,
    template: Option<&TemplateManifest>,
    style: &str,
    token: String,
    gate: &StyleGate,
    request: u64,
) -> AppResult<Applied> {
    let (new_id, new_value) = typst_target(root, style)?;
    let (template_text, template_rev) = session.text("template.typ").await?;
    let doc = templates::config::parse_config(&template_text).ok();
    let (old_id, old_value) = config_style_value(doc.as_ref(), template);
    let language = doc
        .as_ref()
        .and_then(|d| d.get("lang"))
        .and_then(|e| match &e.value {
            ConfigValue::Str(s) => Some(s.clone()),
            _ => None,
        })
        .unwrap_or_else(|| match manifest.language {
            tw_core::project::Language::De => "de".into(),
            _ => "en".into(),
        });
    let schema: Vec<String> = template.map(|t| t.config_keys()).unwrap_or_default();
    let schema_refs: Vec<&str> = schema.iter().map(String::as_str).collect();

    // Compute every edit first: nothing is written if the style can't be set.
    let cfg_edits = templates::config::set_value(&template_text, "citation-style", &new_value, &schema_refs)
        .map_err(|e| AppError::invalid(format!("template.typ can't be updated: {}", e.message)))?;
    let cfg_byte_edits: Vec<ByteEdit> =
        cfg_edits.into_iter().map(|e| ByteEdit { range: e.range, text: e.text }).collect();

    let old_wording = citation::page_wording(&old_id);
    let new_wording = citation::page_wording(&new_id);
    let files = ordered_doc_files(root, manifest);
    let mut texts: Vec<(String, String, u64)> = Vec::new();
    for file in &files {
        if let Some((text, rev)) = session.text_opt_with_rev(file).await {
            texts.push((file.clone(), text, rev));
        }
    }
    let mut labels: HashSet<String> = HashSet::new();
    for (file, text, _) in &texts {
        let lang = doc_tools::Lang::of_path(file).unwrap_or(doc_tools::Lang::Typst);
        labels.extend(doc_tools::labels(lang, text).into_iter().map(|l| l.name));
    }

    let mut unrecognised: Vec<StylePlace> = Vec::new();
    let mut plans: Vec<(String, u64, Vec<RawEdit>)> = Vec::new();
    for (file, text, rev) in &texts {
        let (edits, bad) = plan_file(manifest, file, text, &labels, old_wording, new_wording, &language);
        unrecognised.extend(bad);
        if !edits.is_empty() {
            plans.push((file.clone(), *rev, edits));
        }
    }

    if !gate.is_current(request) {
        return Err(AppError::cancelled());
    }
    // The corrected MLA file lives in the project; remember its previous state
    // so a later failure puts it back too. Never overwrite an edited copy, and
    // remember a newly created file so Undo can remove it again.
    let mut raw_undo: Option<RawFileUndo> = None;
    let style_file_backup: Option<(std::path::PathBuf, Option<Vec<u8>>)> = if let ConfigValue::Path(p) = &new_value
        && p == MLA_PATH
    {
        let dest = root.join(MLA_PATH);
        let previous = std::fs::read(&dest).ok();
        if previous.is_none() {
            tw_core::fsutil::write_atomic(&dest, MLA_CSL.as_bytes())?;
            raw_undo = Some(RawFileUndo { file: MLA_PATH.to_string(), old: None, new: MLA_CSL.as_bytes().to_vec() });
        }
        Some((dest, previous))
    } else {
        None
    };

    let mut originals: Vec<(String, String)> = Vec::new();
    let mut spots: Vec<UndoSpot> = Vec::new();
    for (file, rev, mut edits) in plans {
        let mut applied = false;
        let mut last_err: Option<AppError> = None;
        let mut current_rev = rev;
        for attempt in 0..5 {
            let (before, current_text) = if attempt == 0 {
                match texts.iter().find(|(f, _, _)| f == &file) {
                    Some((_, t, _)) => (t.clone(), t.clone()),
                    None => continue,
                }
            } else {
                match session.text_opt_with_rev(&file).await {
                    Some((t, r)) => {
                        current_rev = r;
                        let (fresh, _) = plan_file(manifest, &file, &t, &labels, old_wording, new_wording, &language);
                        edits = fresh;
                        (t.clone(), t)
                    }
                    None => {
                        last_err = Some(AppError::not_found("File not found").with_detail(file.clone()));
                        break;
                    }
                }
            };
            if edits.is_empty() {
                applied = true;
                break;
            }
            if !gate.is_current(request) {
                rollback_files(
                    session,
                    &originals,
                    style_file_backup.as_ref().map(|(p, b)| (p.as_path(), b.as_deref())),
                )
                .await;
                return Err(AppError::cancelled());
            }
            let byte_edits: Vec<ByteEdit> =
                edits.iter().map(|e| ByteEdit { range: e.range.clone(), text: e.text.clone() }).collect();
            match session.apply_edits_at(&file, current_rev, byte_edits, EditOrigin::FrontMatter).await {
                Ok(_) => {
                    originals.push((file.clone(), before.clone()));
                    spots.extend(spots_for(&file, &before, &edits));
                    let _ = current_text;
                    applied = true;
                    break;
                }
                Err(e) if e.kind == tw_core::ErrorKind::Conflict && attempt < 4 => {
                    last_err = Some(e);
                }
                Err(e) => {
                    last_err = Some(e);
                    break;
                }
            }
        }
        if !applied {
            rollback_files(session, &originals, style_file_backup.as_ref().map(|(p, b)| (p.as_path(), b.as_deref())))
                .await;
            return Err(last_err.unwrap_or_else(|| AppError::conflict("The document kept changing")));
        }
    }

    if !gate.is_current(request) {
        rollback_files(session, &originals, style_file_backup.as_ref().map(|(p, b)| (p.as_path(), b.as_deref()))).await;
        return Err(AppError::cancelled());
    }
    // Change the style in template.typ last; retry on a concurrent edit.
    let mut template_rev = template_rev;
    let mut cfg_byte_edits = cfg_byte_edits;
    let mut config_applied = false;
    let mut last_err: Option<AppError> = None;
    for attempt in 0..5 {
        if cfg_byte_edits.is_empty() {
            config_applied = true;
            break;
        }
        match session
            .apply_edits_at("template.typ", template_rev, cfg_byte_edits.clone(), EditOrigin::FrontMatter)
            .await
        {
            Ok(_) => {
                config_applied = true;
                break;
            }
            Err(e) if e.kind == tw_core::ErrorKind::Conflict && attempt < 4 => {
                let (text, rev) = session.text("template.typ").await?;
                template_rev = rev;
                match templates::config::set_value(&text, "citation-style", &new_value, &schema_refs) {
                    Ok(edits) => {
                        cfg_byte_edits = edits.into_iter().map(|e| ByteEdit { range: e.range, text: e.text }).collect();
                    }
                    Err(err) => {
                        last_err = Some(AppError::invalid(format!("template.typ can't be updated: {}", err.message)));
                        break;
                    }
                }
            }
            Err(e) => {
                last_err = Some(e);
                break;
            }
        }
    }
    if !config_applied {
        rollback_files(session, &originals, style_file_backup.as_ref().map(|(p, b)| (p.as_path(), b.as_deref()))).await;
        return Err(last_err.unwrap_or_else(|| AppError::conflict("template.typ can't be updated")));
    }

    let adjusted = spots.len() as u32;
    unrecognised.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    notify_citations(state, project_id, root).await;
    Ok(Applied {
        change: StyleChange { old_style: old_id, new_style: new_id, adjusted, unrecognised, undo_token: token },
        record: UndoRecord {
            project: project_id,
            config: ConfigUndo::Typst { file: "template.typ".into(), old: old_value, new: new_value, schema },
            spots,
            style_file: None,
            raw_file: raw_undo,
        },
    })
}

/// Restore files a failed transaction already changed to their exact old text.
async fn rollback_files(
    session: &WriteSession,
    originals: &[(String, String)],
    style_file: Option<(&Path, Option<&[u8]>)>,
) {
    for (file, original) in originals.iter().rev() {
        for _ in 0..3 {
            let Some((current, rev)) = session.text_opt_with_rev(file).await else { break };
            if &current == original {
                break;
            }
            let edit = ByteEdit { range: 0..current.len(), text: original.clone() };
            if session.apply_edits_at(file, rev, vec![edit], EditOrigin::FrontMatter).await.is_ok() {
                break;
            }
        }
    }
    if let Some((path, previous)) = style_file {
        match previous {
            Some(bytes) => {
                let _ = tw_core::fsutil::write_atomic(path, bytes);
            }
            None => {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

async fn notify_citations(state: &AppState, project_id: ProjectId, root: &Path) {
    let ctx = crate::services::library_index::Ctx::from_state(state);
    crate::services::library_index::refresh_cites(&ctx, project_id, root, false).await;
    // Refresh the Citations view even when the citation chips did not change
    // (a LaTeX style change edits no chapters; its formatted entry still changes).
    ctx.emit(project_id, LibraryChangeKind::Citations, Vec::new());
}

fn line_at(text: &str, byte: usize) -> u32 {
    text.as_bytes()[..byte.min(text.len())].iter().filter(|&&b| b == b'\n').count() as u32 + 1
}

fn chapter_label(manifest: &Manifest, file: &str) -> String {
    if let Some(i) = manifest.outline.chapters.iter().position(|c| c.file == file) {
        return format!("Ch {}", i + 1);
    }
    if file == manifest.engine.main {
        return match manifest.language {
            tw_core::project::Language::De => "Dokument".into(),
            _ => "Document".into(),
        };
    }
    Path::new(file).file_stem().and_then(|s| s.to_str()).unwrap_or(file).to_string()
}

fn ordered_doc_files(root: &Path, manifest: &Manifest) -> Vec<String> {
    let mut files = crate::services::library_cites::doc_files(root);
    let main = &manifest.engine.main;
    let chapters: Vec<&str> = manifest.outline.chapters.iter().map(|c| c.file.as_str()).collect();
    files.sort_by_key(|f| {
        let rank = if f == main {
            0
        } else if let Some(i) = chapters.iter().position(|c| *c == f) {
            1 + i
        } else {
            10_000
        };
        (rank, f.clone())
    });
    files
}

// ── LaTeX ────────────────────────────────────────────────────────────────────

/// Install the style's TeX package before any edit, with the existing progress
/// line. Offline or failed → plain error; the document stays unchanged.
fn latex_style(style: &str) -> AppResult<citation::CitationStyle> {
    citation::style_by_id(style.trim())
        .ok_or_else(|| AppError::invalid("Unknown citation style").with_detail(style.to_string()))
}

async fn ensure_latex_style_ready(
    state: &AppState,
    project_id: ProjectId,
    style: &citation::CitationStyle,
) -> AppResult<()> {
    let Some(package) = style.biblatex.as_ref().and_then(|b| b.package.as_deref()) else { return Ok(()) };
    crate::services::latex::ensure_package(state, project_id, package).await
}

fn twthesis_bytes() -> &'static [u8] {
    templates::embedded::get("latex-thesis/scaffold/twthesis.sty").unwrap_or_default()
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn validate_changed_style_file(text: &str, style: &citation::CitationStyle) -> AppResult<()> {
    if style.id.starts_with("chicago") && !text.contains("biblatex-chicago") {
        return Err(AppError::invalid(format!(
            "{} needs a newer twthesis.sty; this project's copy was changed. Restore twthesis.sty from the template first.",
            style.name
        )));
    }
    if matches!(style.id.as_str(), "numeric" | "ieee")
        && !(text.contains("sorting=none") || text.contains("sorting=\\tw@sorting"))
    {
        return Err(AppError::invalid(format!(
            "{} would be sorted wrongly with this project's changed twthesis.sty. Restore twthesis.sty from the template first.",
            style.name
        )));
    }
    if text.contains("\\edef\\tw@curlang{\\languagename}") && !text.contains("\\DeclareRobustCommand{\\twlang}") {
        return Err(AppError::invalid(format!(
            "{} needs a newer twthesis.sty; this project's copy was changed and crashes with a bibliography. Restore twthesis.sty from the template first.",
            style.name
        )));
    }
    Ok(())
}

/// If the project carries a shipped `twthesis.sty` that is not current yet, plan
/// its update. A changed (unknown) file is never touched: styles that need newer
/// loading are refused with a plain reason.
async fn style_file_update(
    session: &WriteSession,
    style: &citation::CitationStyle,
) -> AppResult<Option<(PlannedConfig, FileUndo)>> {
    let Some((text, rev)) = session.text_opt_with_rev(TWTHESIS_FILE).await else { return Ok(None) };
    let current = twthesis_bytes();
    let current_text = std::str::from_utf8(current).unwrap_or_default();
    if text == current_text {
        return Ok(None);
    }
    if SHIPPED_TWTHESIS_HASHES.contains(&sha256_hex(text.as_bytes()).as_str()) {
        let plan = PlannedConfig {
            file: TWTHESIS_FILE.into(),
            rev,
            edits: vec![ByteEdit { range: 0..text.len(), text: current_text.to_string() }],
        };
        let undo = FileUndo { file: TWTHESIS_FILE.into(), old: text, new: current_text.to_string() };
        return Ok(Some((plan, undo)));
    }
    validate_changed_style_file(&text, style)?;
    Ok(None)
}

#[allow(clippy::too_many_arguments)]
async fn apply_latex(
    state: &AppState,
    project_id: ProjectId,
    session: &WriteSession,
    manifest: &Manifest,
    template: Option<&TemplateManifest>,
    style: &str,
    token: String,
    gate: &StyleGate,
    request: u64,
) -> AppResult<Applied> {
    let known = latex_style(style)?;
    let biblatex =
        known.biblatex.clone().ok_or_else(|| AppError::invalid(format!("{} is not available in LaTeX", known.name)))?;
    let main_path =
        if manifest.engine.main.ends_with(".tex") { manifest.engine.main.clone() } else { "main.tex".into() };
    let settings_path = template.as_ref().map(|t| t.latex().settings).unwrap_or_else(|| "settings.tex".into());

    let settings_text = session.text_opt(&settings_path).await.unwrap_or_default();
    let (old_id, config) =
        if !settings_text.is_empty() && latex_config::parse(&settings_text).text("citation-style").is_some() {
            let doc = latex_config::parse(&settings_text);
            let old_raw = doc.text("citation-style").unwrap_or("numeric").trim().to_string();
            let old_id = biblatex_id(&old_raw);
            (old_id, ConfigUndo::LatexSettings { file: settings_path, old: old_raw, new: biblatex.style.clone() })
        } else {
            let main_text = session.text(&main_path).await?.0;
            let old_raw = latex_tools::preamble::citation_style(&main_text);
            let old_id = old_raw.as_deref().map(biblatex_id).unwrap_or_else(|| biblatex_id("numeric"));
            (old_id, ConfigUndo::LatexPreamble { file: main_path, old: old_raw, new: biblatex.style.clone() })
        };
    if !gate.is_current(request) {
        return Err(AppError::cancelled());
    }
    let plan = config_plan(session, &config, true).await?;
    let style_update = style_file_update(session, &known).await?;
    if !gate.is_current(request) {
        return Err(AppError::cancelled());
    }

    let mut style_orig: Vec<(String, String)> = Vec::new();
    let mut style_undo: Option<FileUndo> = None;
    if let Some((mut style_plan, mut undo)) = style_update {
        let mut applied = false;
        let mut last = None;
        for attempt in 0..5 {
            if style_plan.edits.is_empty() {
                applied = true;
                break;
            }
            match session
                .apply_edits_at(&style_plan.file, style_plan.rev, style_plan.edits.clone(), EditOrigin::FrontMatter)
                .await
            {
                Ok(_) => {
                    applied = true;
                    break;
                }
                Err(e) if e.kind == tw_core::ErrorKind::Conflict => last = Some(e),
                Err(e) => return Err(e),
            }
            if attempt < 4 {
                match style_file_update(session, &known).await? {
                    Some((next, next_undo)) => {
                        style_plan = next;
                        undo = next_undo;
                    }
                    None => {
                        applied = true;
                        undo = FileUndo { file: TWTHESIS_FILE.into(), old: undo.old.clone(), new: undo.old.clone() };
                        break;
                    }
                }
            }
        }
        if !applied {
            return Err(last.unwrap_or_else(|| AppError::conflict("twthesis.sty changed during the style change")));
        }
        if undo.old != undo.new {
            style_orig.push((TWTHESIS_FILE.into(), undo.old.clone()));
            style_undo = Some(undo);
            if let Err(e) = session.save(Some(TWTHESIS_FILE)).await {
                rollback_files(session, &style_orig, None).await;
                session.save(Some(TWTHESIS_FILE)).await.ok();
                return Err(e);
            }
        }
    }

    if !gate.is_current(request) {
        rollback_files(session, &style_orig, None).await;
        if !style_orig.is_empty() {
            session.save(Some(TWTHESIS_FILE)).await.ok();
        }
        return Err(AppError::cancelled());
    }
    if !plan.edits.is_empty() {
        let mut applied = false;
        let mut last = None;
        for attempt in 0..5 {
            if !gate.is_current(request) {
                rollback_files(session, &style_orig, None).await;
                if !style_orig.is_empty() {
                    session.save(Some(TWTHESIS_FILE)).await.ok();
                }
                return Err(AppError::cancelled());
            }
            let plan_now = if attempt == 0 { plan.clone() } else { config_plan(session, &config, true).await? };
            if plan_now.edits.is_empty() {
                applied = true;
                break;
            }
            match session
                .apply_edits_at(&plan_now.file, plan_now.rev, plan_now.edits.clone(), EditOrigin::FrontMatter)
                .await
            {
                Ok(_) => {
                    applied = true;
                    break;
                }
                Err(e) if e.kind == tw_core::ErrorKind::Conflict => last = Some(e),
                Err(e) => {
                    rollback_files(session, &style_orig, None).await;
                    if !style_orig.is_empty() {
                        session.save(Some(TWTHESIS_FILE)).await.ok();
                    }
                    return Err(e);
                }
            }
            if attempt == 4 {
                rollback_files(session, &style_orig, None).await;
                session.save(Some(TWTHESIS_FILE)).await.ok();
                return Err(last.unwrap_or_else(|| AppError::conflict("The document kept changing")));
            }
        }
        if !applied {
            rollback_files(session, &style_orig, None).await;
            session.save(Some(TWTHESIS_FILE)).await.ok();
            return Err(last.unwrap_or_else(|| AppError::conflict("The document kept changing")));
        }
    }

    let root = session.root().to_path_buf();
    notify_citations(state, project_id, &root).await;
    Ok(Applied {
        change: StyleChange {
            old_style: old_id,
            new_style: known.id.clone(),
            adjusted: 0,
            unrecognised: Vec::new(),
            undo_token: token,
        },
        record: UndoRecord { project: project_id, config, spots: Vec::new(), style_file: style_undo, raw_file: None },
    })
}

/// Map a biblatex `style=` value back to the canonical style id (`chicago-authordate` → `chicago-author-date`).
pub(crate) fn biblatex_id(raw: &str) -> String {
    if let Some(s) =
        citation::styles().into_iter().find(|s| s.biblatex.as_ref().is_some_and(|b| b.style == raw) || s.id == raw)
    {
        return s.id;
    }
    raw.to_string()
}

// ── Config read/write/undo ───────────────────────────────────────────────────

async fn config_matches(session: &WriteSession, config: &ConfigUndo) -> AppResult<bool> {
    match config {
        ConfigUndo::Typst { file, new, .. } => {
            let text = session.text_opt(file).await.unwrap_or_default();
            let doc = templates::config::parse_config(&text).ok();
            Ok(doc.as_ref().and_then(|d| d.get("citation-style")).map(|e| &e.value) == Some(new))
        }
        ConfigUndo::LatexSettings { file, new, .. } => {
            let text = session.text_opt(file).await.unwrap_or_default();
            Ok(latex_config::parse(&text).text("citation-style") == Some(new.as_str()))
        }
        ConfigUndo::LatexPreamble { file, new, .. } => {
            let text = session.text_opt(file).await.unwrap_or_default();
            Ok(latex_tools::preamble::citation_style(&text).as_deref() == Some(new.as_str()))
        }
    }
}

/// Compute the config file and its edits without writing anything.
async fn config_plan(session: &WriteSession, config: &ConfigUndo, forward: bool) -> AppResult<PlannedConfig> {
    match config {
        ConfigUndo::Typst { file, old, new, schema } => {
            let (text, rev) = session.text(file).await?;
            let value = if forward { new } else { old };
            let refs: Vec<&str> = schema.iter().map(String::as_str).collect();
            let edits = templates::config::set_value(&text, "citation-style", value, &refs)
                .map_err(|e| AppError::invalid(format!("template.typ can't be updated: {}", e.message)))?;
            Ok(PlannedConfig {
                file: file.clone(),
                rev,
                edits: edits.into_iter().map(|e| ByteEdit { range: e.range, text: e.text }).collect(),
            })
        }
        ConfigUndo::LatexSettings { file, old, new } => {
            let (text, rev) = session.text(file).await?;
            let value = if forward { new } else { old };
            let edits = latex_config::set_text(&text, LatexTarget::Key("citation-style"), value);
            Ok(PlannedConfig {
                file: file.clone(),
                rev,
                edits: edits.into_iter().map(|e| ByteEdit { range: e.range, text: e.text }).collect(),
            })
        }
        ConfigUndo::LatexPreamble { file, old, new } => {
            let (text, rev) = session.text(file).await?;
            let edits = if forward {
                latex_tools::preamble::set_citation_style(&text, new).map_err(AppError::invalid)?
            } else {
                match old {
                    Some(value) => {
                        latex_tools::preamble::set_citation_style(&text, value).map_err(AppError::invalid)?
                    }
                    None => latex_tools::preamble::remove_citation_style(&text).map_err(AppError::invalid)?,
                }
            };
            Ok(PlannedConfig {
                file: file.clone(),
                rev,
                edits: edits.into_iter().map(|e| ByteEdit { range: e.range, text: e.text }).collect(),
            })
        }
    }
}

fn clone_config(c: &ConfigUndo) -> ConfigUndo {
    match c {
        ConfigUndo::Typst { file, old, new, schema } => {
            ConfigUndo::Typst { file: file.clone(), old: old.clone(), new: new.clone(), schema: schema.clone() }
        }
        ConfigUndo::LatexSettings { file, old, new } => {
            ConfigUndo::LatexSettings { file: file.clone(), old: old.clone(), new: new.clone() }
        }
        ConfigUndo::LatexPreamble { file, old, new } => {
            ConfigUndo::LatexPreamble { file: file.clone(), old: old.clone(), new: new.clone() }
        }
    }
}

#[cfg(test)]
#[path = "citation_style_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "citation_engine_tests.rs"]
mod engine_tests;
