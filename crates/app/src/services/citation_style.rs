//! One citation style per document (Issue 11 §2): `citations_set_style` changes
//! the style and rewrites the recognised page texts of every chapter through the
//! writing session, with an undo token that never overwrites text typed later.
//!
//! Typst stores the style in `template.typ` (`citation-style`); an own style or
//! our corrected MLA file is a `path("styles/<name>.csl")` and the file lives in
//! the project (`styles/<name>.csl`). LaTeX stores the biblatex style in
//! `settings.tex` (our templates) or the preamble (foreign projects); biblatex
//! pages are always bare, so only the style changes. The seam for slice `latex`
//! is [`ensure_latex_style_ready`] (package install before any edit).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;

use templates::config::{ConfigDoc, ConfigValue};
use templates::latex_config::{self, LatexTarget};
use templates::package::TemplateManifest;
use tw_core::citation::{self, StyleChange, StyleFile, StylePlace, StyleUndo};
use tw_core::project::{EngineKind, Manifest};
use tw_core::{AppError, AppResult, ProjectId};

use crate::services::frontmatter::{read_manifest, template_manifest};
use crate::services::write::{ByteEdit, EditOrigin, WriteSession};
use crate::state::AppState;

/// Our corrected MLA file, copied to `styles/mla.csl` when MLA is chosen.
/// Source: citation-style-language/styles (CC BY-SA 3.0, authors in the file),
/// with the citation layout fixed to print `(Khan 4)`, not `(Khan, 4)`.
pub const MLA_CSL: &str = include_str!("../../resources/mla.csl");
/// Project-relative path of the corrected MLA style.
pub const MLA_PATH: &str = "styles/mla.csl";
/// Largest own CSL file accepted (1 MiB).
pub const MAX_CSL_BYTES: usize = 1024 * 1024;

#[derive(Default)]
pub struct StyleState {
    undo: Mutex<HashMap<String, UndoRecord>>,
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
    LatexPreamble { file: String, old: String, new: String },
}

struct UndoRecord {
    project: ProjectId,
    config: ConfigUndo,
    spots: Vec<UndoSpot>,
}

/// Outcome of setting the document style plus the config undo record.
struct Applied {
    change: StyleChange,
    record: UndoRecord,
}

// ── Public API ───────────────────────────────────────────────────────────────

/// Change the document style and rewrite recognised page texts in all chapters.
pub async fn set_style(state: &AppState, project_id: ProjectId, style: &str) -> AppResult<StyleChange> {
    let applied = apply(state, project_id, style).await?;
    let token = applied.change.undo_token.clone();
    state.style.undo.lock().expect("style undo lock").insert(token, applied.record);
    Ok(applied.change)
}

/// Undo a style change on the current text: restores style and every page text
/// that still matches; never overwrites text typed after the change.
pub async fn undo_style(state: &AppState, project_id: ProjectId, token: &str) -> AppResult<StyleUndo> {
    let record: Option<(ConfigUndo, Vec<UndoSpot>)> = {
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
            (clone_config(&r.config), spots)
        })
    };
    let (config, spots) = record.ok_or_else(|| AppError::not_found("This change can no longer be undone"))?;
    let session = state.write.get(state, project_id)?;
    let root = session.root().to_path_buf();

    // Refuse before touching anything if the document moved to another style.
    if !config_matches(&session, &config).await? {
        return Err(AppError::conflict("The citation style changed after this edit"));
    }

    let mut failed: Vec<StylePlace> = Vec::new();
    let mut restored = 0u32;
    let mut by_file: HashMap<String, Vec<&UndoSpot>> = HashMap::new();
    for spot in &spots {
        by_file.entry(spot.file.clone()).or_default().push(spot);
    }
    for (file, file_spots) in by_file {
        let Some(text) = session.text_opt(&file).await else {
            failed.extend(file_spots.into_iter().map(|s| s.place.clone()));
            continue;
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
        for spot in file_spots {
            let found = candidates
                .iter()
                .filter(|(key, r)| *key == spot.key && text.get(r.clone()) == Some(spot.new_text.as_str()))
                .map(|(_, r)| r.clone())
                .filter(|r| !edits.iter().any(|(t, _, _)| r.start < t.end && r.end > t.start))
                .min_by_key(|r| r.start.abs_diff(spot.start_after));
            match found {
                Some(range) => edits.push((range, spot.old_text.clone(), spot)),
                None => failed.push(spot.place.clone()),
            }
        }
        if edits.is_empty() {
            continue;
        }
        let mut byte_edits: Vec<ByteEdit> =
            edits.iter().map(|(range, text, _)| ByteEdit { range: range.clone(), text: text.clone() }).collect();
        byte_edits.sort_by_key(|e| e.range.start);
        restored += byte_edits.len() as u32;
        session.apply_edits(&file, byte_edits, EditOrigin::FrontMatter).await?;
    }

    // Restore the style itself.
    write_config(&session, &config, false).await?;
    failed.sort_by(|a, b| (&a.file, a.line, &a.text).cmp(&(&b.file, b.line, &b.text)));
    state.style.undo.lock().expect("style undo lock").remove(token);

    let ctx = crate::services::library_index::Ctx::from_state(state);
    crate::services::library_index::refresh_cites(&ctx, project_id, &root, true).await;
    Ok(StyleUndo { restored, failed })
}

/// Add a user's `.csl` file to the project as `styles/<name>.csl`. Validates
/// before writing anything; a bad file changes nothing.
pub async fn add_style_file(state: &AppState, project_id: ProjectId, path: &str) -> AppResult<StyleFile> {
    let session = state.write.get(state, project_id)?;
    let manifest = read_manifest(session.root())?;
    if manifest.engine.kind != EngineKind::Typst {
        return Err(AppError::invalid("Own CSL style files work in Typst projects only"));
    }
    let source = Path::new(path);
    let meta = std::fs::metadata(source).map_err(|_| AppError::not_found("The style file was not found"))?;
    if !meta.is_file() {
        return Err(AppError::invalid("Choose a CSL style file"));
    }
    if meta.len() as usize > MAX_CSL_BYTES {
        return Err(AppError::invalid("The style file is larger than 1 MB"));
    }
    let stem = source.file_stem().and_then(|s| s.to_str()).unwrap_or("").trim();
    if stem.is_empty() || !stem.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) {
        return Err(AppError::invalid("The file name can only use letters, digits and - or _"));
    }
    if source.extension().and_then(|e| e.to_str()).is_none_or(|e| !e.eq_ignore_ascii_case("csl")) {
        return Err(AppError::invalid("Choose a .csl style file"));
    }
    let bytes = std::fs::read(source).map_err(|_| AppError::invalid("The style file could not be read"))?;
    let text = String::from_utf8(bytes.clone()).map_err(|_| AppError::invalid("This file is not a CSL style"))?;
    validate_csl(&text)?;

    let rel = format!("styles/{stem}.csl");
    let dest = session.root().join(&rel);
    if dest.exists() && std::fs::read(&dest).ok().as_deref() != Some(bytes.as_slice()) {
        return Err(AppError::invalid("A style with this name already exists").with_detail(rel));
    }
    tw_core::fsutil::write_atomic(&dest, &bytes)?;
    Ok(StyleFile { id: rel.clone(), name: stem.to_string(), path: rel })
}

/// Validate CSL text: parseable, an independent style, with a citation layout.
pub fn validate_csl(text: &str) -> AppResult<()> {
    let style = citationberg::Style::from_xml(text).map_err(|_| AppError::invalid("This file is not a CSL style"))?;
    let citationberg::Style::Independent(style) = style else {
        return Err(AppError::invalid("This is a dependent CSL style. Choose an independent style file"));
    };
    if style.citation.layout.elements.is_empty() {
        return Err(AppError::invalid("This CSL style has no citation layout"));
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
        let name = citation::style_name(&id);
        return Ok(DocumentStyle { id, name, engine_style });
    }
    let main_path =
        if manifest.engine.main.ends_with(".tex") { manifest.engine.main.clone() } else { "main.tex".into() };
    let settings_path = template.map(|t| t.latex().settings).unwrap_or_else(|| "settings.tex".into());
    let settings_text = session.text_opt(&settings_path).await.unwrap_or_default();
    let raw = if !settings_text.is_empty() && latex_config::parse(&settings_text).text("citation-style").is_some() {
        latex_config::parse(&settings_text).text("citation-style").unwrap_or("").to_string()
    } else {
        let main_text = session.text_opt(&main_path).await.unwrap_or_default();
        latex_tools::preamble::citation_style(&main_text).unwrap_or_else(|| "numeric".into())
    };
    let id = biblatex_id(&raw);
    let engine_style = citation::style_by_id(&id).and_then(|st| st.typst_name).unwrap_or_else(|| id.clone());
    let name = citation::style_name(&id);
    Ok(DocumentStyle { id, name, engine_style })
}

// ── Applying a style change ──────────────────────────────────────────────────

async fn apply(state: &AppState, project_id: ProjectId, style: &str) -> AppResult<Applied> {
    let session = state.write.get(state, project_id)?;
    let root = session.root().to_path_buf();
    let manifest = read_manifest(&root)?;
    let template =
        template_manifest(state.components.components_dir(), &manifest.template.id, &manifest.template.version)
            .ok()
            .map(|(m, _)| m);
    let token = ulid::Ulid::new().to_string();
    match manifest.engine.kind {
        EngineKind::Typst => {
            apply_typst(state, project_id, &session, &root, &manifest, template.as_ref(), style, token).await
        }
        EngineKind::Latex => apply_latex(state, project_id, &session, &manifest, template.as_ref(), style, token).await,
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
) -> AppResult<Applied> {
    let (new_id, new_value) = typst_target(root, style)?;
    let (template_text, _) = session.text("template.typ").await?;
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

    // The corrected MLA file lives in the project.
    if let ConfigValue::Path(p) = &new_value
        && p == MLA_PATH
    {
        let dest = root.join(MLA_PATH);
        tw_core::fsutil::write_atomic(&dest, MLA_CSL.as_bytes())?;
    }

    let old_wording = citation::page_wording(&old_id);
    let new_wording = citation::page_wording(&new_id);
    let files = ordered_doc_files(root, manifest);
    let mut texts: Vec<(String, String)> = Vec::new();
    let mut labels: HashSet<String> = HashSet::new();
    for file in &files {
        let Some(text) = session.text_opt(file).await else { continue };
        let lang = doc_tools::Lang::of_path(file).unwrap_or(doc_tools::Lang::Typst);
        labels.extend(doc_tools::labels(lang, &text).into_iter().map(|l| l.name));
        texts.push((file.clone(), text));
    }

    let mut unrecognised: Vec<StylePlace> = Vec::new();
    let mut by_file: Vec<(String, Vec<RawEdit>)> = Vec::new();
    for (file, text) in &texts {
        let lang = doc_tools::Lang::of_path(file).unwrap_or(doc_tools::Lang::Typst);
        let chapter = chapter_label(manifest, file);
        let mut seen: HashSet<(usize, usize)> = HashSet::new();
        let mut edits: Vec<RawEdit> = Vec::new();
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
            let place = StylePlace { file: file.clone(), chapter: chapter.clone(), line, text: slice.to_string() };
            match citation::rewrite_page_text(slice, old_wording, new_wording, &language) {
                None => unrecognised.push(place),
                Some(new_text) if new_text != slice => {
                    edits.push(RawEdit { range, text: new_text, key: c.key, place });
                }
                Some(_) => {}
            }
        }
        if !edits.is_empty() {
            by_file.push((file.clone(), edits));
        }
    }

    let mut spots: Vec<UndoSpot> = Vec::new();
    for (file, edits) in &by_file {
        let before = texts.iter().find(|(f, _)| f == file).map(|(_, t)| t.as_str()).unwrap_or("");
        let mut delta: isize = 0;
        for edit in edits {
            let start_after = (edit.range.start as isize + delta) as usize;
            let old_text = before.get(edit.range.clone()).unwrap_or("").to_string();
            spots.push(UndoSpot {
                file: file.clone(),
                old_text,
                new_text: edit.text.clone(),
                key: edit.key.clone(),
                start_after,
                place: edit.place.clone(),
            });
            delta += edit.text.len() as isize - (edit.range.end - edit.range.start) as isize;
        }
        let byte_edits: Vec<ByteEdit> =
            edits.iter().map(|e| ByteEdit { range: e.range.clone(), text: e.text.clone() }).collect();
        session.apply_edits(file, byte_edits, EditOrigin::FrontMatter).await?;
    }

    // Change the style in template.typ (one AST-precise config edit).
    let schema: Vec<String> = template.map(|t| t.config_keys()).unwrap_or_default();
    let schema_refs: Vec<&str> = schema.iter().map(String::as_str).collect();
    let cfg_edits = templates::config::set_value(&template_text, "citation-style", &new_value, &schema_refs)
        .map_err(|e| AppError::invalid(format!("template.typ can't be updated: {}", e.message)))?;
    if !cfg_edits.is_empty() {
        session
            .apply_edits(
                "template.typ",
                cfg_edits.into_iter().map(|e| ByteEdit { range: e.range, text: e.text }).collect(),
                EditOrigin::FrontMatter,
            )
            .await?;
    }
    let adjusted = spots.len() as u32;
    unrecognised.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    let ctx = crate::services::library_index::Ctx::from_state(state);
    crate::services::library_index::refresh_cites(&ctx, project_id, root, true).await;
    Ok(Applied {
        change: StyleChange { old_style: old_id, new_style: new_id, adjusted, unrecognised, undo_token: token },
        record: UndoRecord {
            project: project_id,
            config: ConfigUndo::Typst { file: "template.typ".into(), old: old_value, new: new_value, schema },
            spots,
        },
    })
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

/// Seam for slice `latex`: install `style.biblatex.package` here (with the
/// existing progress line) before any edit; offline keeps the document unchanged.
async fn ensure_latex_style_ready(
    _state: &AppState,
    _project: ProjectId,
    _style: &citation::CitationStyle,
) -> AppResult<()> {
    Ok(())
}

async fn apply_latex(
    state: &AppState,
    project_id: ProjectId,
    session: &WriteSession,
    manifest: &Manifest,
    template: Option<&TemplateManifest>,
    style: &str,
    token: String,
) -> AppResult<Applied> {
    let known = citation::style_by_id(style.trim())
        .ok_or_else(|| AppError::invalid("Unknown citation style").with_detail(style.to_string()))?;
    let biblatex =
        known.biblatex.clone().ok_or_else(|| AppError::invalid(format!("{} is not available in LaTeX", known.name)))?;
    ensure_latex_style_ready(state, project_id, &known).await?;
    let main_path =
        if manifest.engine.main.ends_with(".tex") { manifest.engine.main.clone() } else { "main.tex".into() };
    let settings_path = template.map(|t| t.latex().settings).unwrap_or_else(|| "settings.tex".into());
    let settings_text = session.text_opt(&settings_path).await.unwrap_or_default();
    let (old_id, config) =
        if !settings_text.is_empty() && latex_config::parse(&settings_text).text("citation-style").is_some() {
            let doc = latex_config::parse(&settings_text);
            let old_raw = doc.text("citation-style").unwrap_or("authoryear").trim().to_string();
            let old_id = biblatex_id(&old_raw);
            (old_id, ConfigUndo::LatexSettings { file: settings_path, old: old_raw, new: biblatex.style.clone() })
        } else {
            let main_text = session.text(&main_path).await?.0;
            let old_raw = latex_tools::preamble::citation_style(&main_text).unwrap_or_else(|| "authoryear".into());
            let old_id = biblatex_id(&old_raw);
            (old_id, ConfigUndo::LatexPreamble { file: main_path, old: old_raw, new: biblatex.style.clone() })
        };

    write_config(session, &config, true).await?;

    Ok(Applied {
        change: StyleChange {
            old_style: old_id,
            new_style: known.id.clone(),
            adjusted: 0,
            unrecognised: Vec::new(),
            undo_token: token,
        },
        record: UndoRecord { project: project_id, config, spots: Vec::new() },
    })
}

/// Map a biblatex `style=` value back to the canonical style id (`chicago-authordate` → `chicago-author-date`).
fn biblatex_id(raw: &str) -> String {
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

async fn write_config(session: &WriteSession, config: &ConfigUndo, forward: bool) -> AppResult<()> {
    match config {
        ConfigUndo::Typst { file, old, new, schema } => {
            let value = if forward { new } else { old };
            let text = session.text(file).await?.0;
            let refs: Vec<&str> = schema.iter().map(String::as_str).collect();
            let edits = templates::config::set_value(&text, "citation-style", value, &refs)
                .map_err(|e| AppError::invalid(format!("template.typ can't be updated: {}", e.message)))?;
            if !edits.is_empty() {
                session
                    .apply_edits(
                        file,
                        edits.into_iter().map(|e| ByteEdit { range: e.range, text: e.text }).collect(),
                        EditOrigin::FrontMatter,
                    )
                    .await?;
            }
        }
        ConfigUndo::LatexSettings { file, old, new } => {
            let value = if forward { new } else { old };
            let text = session.text(file).await?.0;
            let edits = latex_config::set_text(&text, LatexTarget::Key("citation-style"), value);
            if !edits.is_empty() {
                session
                    .apply_edits(
                        file,
                        edits.into_iter().map(|e| ByteEdit { range: e.range, text: e.text }).collect(),
                        EditOrigin::FrontMatter,
                    )
                    .await?;
            }
        }
        ConfigUndo::LatexPreamble { file, old, new } => {
            let value = if forward { new } else { old };
            let text = session.text(file).await?.0;
            let edits = latex_tools::preamble::set_citation_style(&text, value).map_err(AppError::invalid)?;
            if !edits.is_empty() {
                session
                    .apply_edits(
                        file,
                        edits.into_iter().map(|e| ByteEdit { range: e.range, text: e.text }).collect(),
                        EditOrigin::FrontMatter,
                    )
                    .await?;
            }
        }
    }
    Ok(())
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
