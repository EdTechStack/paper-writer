//! Document Settings (04A): the form is built from the template's
//! `template.toml` (`[[fields]]`, `[[front_matter]]`, `[typography]`) plus the
//! `config` dictionary parsed from the project's `template.typ`
//! (`templates::config`). Every mutation is a set of AST-precise config edits,
//! folded into ONE minimal text replacement and applied through
//! `WriteSession::apply_edits(.., EditOrigin::FrontMatter)`, so an open editor
//! gets a single undoable `doc://patched` and the preview recompiles.
//!
//! Config conventions (Münster adapter, Plain Report; overview §5.2):
//! - `front-matter.<key>` = document part on/off.
//! - `parts-before` / `parts-after` = part keys in reading order before / after
//!   the main text (`templates::parts`). Issue 2 projects (no arrays) are
//!   migrated on the first `get` with one undoable edit. Templates without
//!   `placement` in `[[front_matter]]` (Issue 2 adapters) keep the old rule:
//!   movable pages follow the key order of the `front-matter` dictionary.
//! - `front-matter.<key>-depth` (`toc-depth`), `front-matter.<key>-languages`
//!   (`abstract-languages`); `abstract` is content or `(en: …, de: …)`;
//!   `appendix` = `include "appendix.typ"` (created when the part is switched on).
//! - `body-font`, `body-size`, `citation-style`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use components::ComponentsManager;
use templates::config::{self, ConfigDoc, ConfigValue};
use templates::latex_config::{self, LatexDoc, LatexEntry, LatexTarget, LatexValue};
use templates::package::Field;
use templates::parts::{self, Layout};
use templates::{Side, TemplateManifest};
use tw_core::project::{CreateProjectParams, EngineKind, MANIFEST_FILE, Manifest};
use tw_core::{AppError, AppResult, ProjectId};

use crate::commands::frontmatter::{
    CitationStyleOption, DepthChoice, FieldKind, FieldValue, FormField, FrontMatterForm, FrontMatterRow,
    FrontMatterUpdate, LanguageChoice, ParseError, PartPlacement, PartSide, SwitchTemplateResult, TemplateBadge,
    TemplateOption, Typography,
};
use crate::commands::outline::{OutlinePartDto, PartFileDto};
use crate::services::write::{ByteEdit, EditOrigin, WriteSession};
use crate::state::AppState;

/// The project file the form edits.
pub const TEMPLATE_FILE: &str = "template.typ";
/// Info hint on the declaration row (04A).
pub const DECLARATION_HINT: &str = "Check the exact wording required by your examination office.";

/// Everything a front-matter operation needs.
struct Ctx {
    session: Arc<WriteSession>,
    project: Manifest,
    template: TemplateManifest,
    /// Installed package dir of the pinned template version (`None` = embedded metadata only).
    template_dir: Option<PathBuf>,
    components_dir: PathBuf,
    components: Arc<ComponentsManager>,
}

impl Ctx {
    fn load(state: &AppState, project_id: ProjectId) -> AppResult<Self> {
        let session = state.write.get(state, project_id)?;
        let project = read_manifest(session.root())?;
        let components_dir = state.components.components_dir().to_path_buf();
        let (template, template_dir) =
            match template_manifest(&components_dir, &project.template.id, &project.template.version) {
                Ok(found) => found,
                // Foreign LaTeX folders carry template `custom`: serve them with the
                // Blank LaTeX template (its fields are the standard macros).
                Err(_) if project.engine.kind == EngineKind::Latex => {
                    template_manifest(&components_dir, "latex-blank", "0").or_else(|_| {
                        templates::registry::manifest(&components_dir, "latex-blank")
                            .ok_or_else(|| AppError::not_found("Template latex-blank is not installed"))
                    })?
                }
                Err(e) => return Err(e),
            };
        Ok(Self { session, project, template, template_dir, components_dir, components: state.components.clone() })
    }

    fn root(&self) -> &Path {
        self.session.root()
    }
}

pub(crate) fn read_manifest(root: &Path) -> AppResult<Manifest> {
    tw_core::project::read_manifest(root)
}

/// `template.toml` of the pinned version, else the newest installed, else the embedded copy.
pub(crate) fn template_manifest(
    components_dir: &Path,
    id: &str,
    version: &str,
) -> AppResult<(TemplateManifest, Option<PathBuf>)> {
    let pinned = templates::template_dir(components_dir, id, version);
    if let Ok(s) = std::fs::read_to_string(pinned.join("template.toml")) {
        return Ok((TemplateManifest::parse(&s)?, Some(pinned)));
    }
    templates::registry::manifest(components_dir, id)
        .ok_or_else(|| AppError::not_found(format!("Template {id} is not installed")))
}

// ── Reading ──────────────────────────────────────────────────────────────────

pub async fn get(state: &AppState, project_id: ProjectId) -> AppResult<FrontMatterForm> {
    let ctx = Ctx::load(state, project_id)?;
    if is_latex(&ctx) {
        return latex_form(&ctx).await;
    }
    migrate_parts(&ctx).await?;
    form(&ctx).await
}

fn is_latex(ctx: &Ctx) -> bool {
    ctx.project.engine.kind == EngineKind::Latex
}

/// Issue 2 → 2b: write the current part order as `parts-before` /
/// `parts-after` (one undoable edit, comments kept). Nothing happens for
/// templates without sides, configs that already have the arrays, or a
/// `template.typ` that doesn't parse (the form shows the error).
async fn migrate_parts(ctx: &Ctx) -> AppResult<()> {
    if !ctx.template.has_part_sides() {
        return Ok(());
    }
    let (text, _) = ctx.session.text(TEMPLATE_FILE).await?;
    let keys = ctx.template.config_keys();
    let schema: Vec<&str> = keys.iter().map(String::as_str).collect();
    let Ok(Some(new)) = parts::migration(&ctx.template, &text, &schema) else {
        return Ok(());
    };
    if let Some(edit) = minimal_edit(&text, &new) {
        ctx.session.apply_edits(TEMPLATE_FILE, vec![edit], EditOrigin::FrontMatter).await?;
    }
    Ok(())
}

async fn form(ctx: &Ctx) -> AppResult<FrontMatterForm> {
    let (text, rev) = ctx.session.text(TEMPLATE_FILE).await?;
    let parsed = config::parse_config(&text);
    let doc = parsed.as_ref().ok();
    let parse_error = parsed.as_ref().err().map(|e| ParseError {
        message: e.message.clone(),
        line: e.range.as_ref().map(|r| text[..r.start.min(text.len())].matches('\n').count() as u32 + 1),
    });
    let fonts = ctx.session.cached_fonts().await;
    let mut typography = typography(&ctx.template, doc, fonts);
    let (components, root, family, engine) =
        (ctx.components.clone(), ctx.root().to_path_buf(), typography.body_font.clone(), ctx.project.engine.kind);
    typography.missing_faces = crate::services::blocking(move || {
        Ok(crate::services::fonts::missing_faces_for(&components, &root, engine, &family))
    })
    .await?;
    Ok(FrontMatterForm {
        template: badge(ctx),
        fields: fields(&ctx.template, doc, &text),
        front_matter: rows(&ctx.template, doc, lang_of(doc, &ctx.project)),
        chapter_count: ctx.project.outline.chapters.len() as u32,
        typography,
        parse_error,
        path: TEMPLATE_FILE.into(),
        rev,
        latex: None,
    })
}

// ── LaTeX (Issue 6 §4) ───────────────────────────────────────────────────────

/// The two files a LaTeX Document Settings form reads and patches.
struct LatexFiles {
    settings_path: String,
    settings: String,
    main: String,
    settings_doc: LatexDoc,
    main_doc: LatexDoc,
    /// File exposed as `FrontMatterForm.path` (settings when it exists).
    path: String,
    rev: u64,
}

async fn latex_files(ctx: &Ctx) -> AppResult<LatexFiles> {
    let spec = ctx.template.latex();
    let settings_path = spec.settings.clone();
    let main_path =
        if ctx.project.engine.main.is_empty() { spec.main.clone() } else { ctx.project.engine.main.clone() };
    let settings = ctx.session.text_opt(&settings_path).await.unwrap_or_default();
    let main = ctx.session.text_opt(&main_path).await.unwrap_or_default();
    if main.is_empty() {
        return Err(AppError::not_found(format!("{} is missing", main_path)).with_detail(main_path.clone()));
    }
    let path = if settings.is_empty() { main_path.clone() } else { settings_path.clone() };
    let rev = ctx.session.text(&path).await?.1;
    Ok(LatexFiles {
        settings_doc: latex_config::parse(&settings),
        main_doc: latex_config::parse(&main),
        settings_path,
        settings,
        main,
        path,
        rev,
    })
}

/// The file a field target lives in, and its parsed document.
fn latex_field_entry<'a>(files: &'a LatexFiles, field: &Field) -> Option<(&'a LatexEntry, &'a str)> {
    if let Some(command) = field.target.as_ref().and_then(|t| t.command.as_deref()) {
        return files.main_doc.command(command).map(|e| (e, files.main.as_str()));
    }
    let key = field.target.as_ref().and_then(|t| t.key.as_deref()).unwrap_or(&field.key);
    files.settings_doc.get(key).map(|e| (e, files.settings.as_str())).or_else(|| {
        // A template without `settings.tex` may keep the macro in the main file.
        files.main_doc.get(key).map(|e| (e, files.main.as_str()))
    })
}

async fn latex_form(ctx: &Ctx) -> AppResult<FrontMatterForm> {
    let files = latex_files(ctx).await?;
    let t = &ctx.template;
    let foreign = files.settings.is_empty();
    let lang = lang_for_project(&ctx.project, &files);
    let primary_text = if files.path == files.settings_path { &files.settings } else { &files.main };

    let fields = t
        .fields
        .iter()
        .map(|f| {
            let kind = field_kind(&f.kind);
            let found = latex_field_entry(&files, f);
            let value = match (found.map(|(e, _)| &e.value), kind) {
                (Some(LatexValue::Text(s)), _) if s.trim().is_empty() && f.optional => FieldValue::None,
                (Some(LatexValue::Text(s)), _) => FieldValue::Text { value: s.clone() },
                (Some(LatexValue::Int(n)), _) => FieldValue::Text { value: n.to_string() },
                (Some(LatexValue::Bool(b)), _) => FieldValue::Text { value: b.to_string() },
                (Some(LatexValue::Code(s)), _) => FieldValue::Raw { source: s.clone() },
                (None, FieldKind::Fixed) => {
                    f.value.clone().map_or(FieldValue::None, |value| FieldValue::Text { value })
                }
                (None, _) => match (kind, f.default.as_ref()) {
                    (FieldKind::Image, Some(_)) => FieldValue::Auto,
                    (_, Some(v)) => v.as_str().map_or(FieldValue::None, |s| FieldValue::Text { value: s.into() }),
                    _ => FieldValue::None,
                },
            };
            let (from, to) = match found {
                Some((e, text)) if text == primary_text => (
                    Some(utf16_len(&primary_text[..e.value_range.start])),
                    Some(utf16_len(&primary_text[..e.value_range.end])),
                ),
                _ => (None, None),
            };
            let two_lines = matches!(&value, FieldValue::Text { value } if value.contains('\n'));
            let multiline = f.multiline || two_lines;
            // A `\date{…}` with a line break is free text, not a calendar date.
            let kind = if two_lines && kind == FieldKind::Date { FieldKind::Text } else { kind };
            FormField {
                key: f.key.clone(),
                label: f.label.clone(),
                kind,
                icon: f.icon.clone().unwrap_or_else(|| "title".into()),
                multiline,
                optional: f.optional,
                options: f.options.clone(),
                value,
                placeholder: f.optional.then(|| "Optional".to_string()),
                from,
                to,
            }
        })
        .collect();

    let front_matter = if foreign {
        foreign_rows(&files.main)
    } else {
        let layout = latex_layout(t, &files.settings_doc);
        let mut front_matter = Vec::new();
        for (key, side) in layout.reading_order() {
            let Some(item) = t.front_matter.iter().find(|i| i.key == key) else { continue };
            let options = item.options.as_ref();
            let languages =
                options.and_then(|o| o.get("languages")).and_then(|l| l.as_array()).map(|opts| LanguageChoice {
                    options: opts.iter().filter_map(|o| o.as_str().map(str::to_string)).collect(),
                    selected: files
                        .settings_doc
                        .list(&format!("{key}-languages"))
                        .unwrap_or_else(|| vec![lang.clone()]),
                });
            let depth = options.and_then(|o| o.get("depth")).and_then(|d| d.as_array()).map(|range| {
                let nums: Vec<u32> = range.iter().filter_map(|n| n.as_integer()).map(|n| n as u32).collect();
                let default = options.and_then(|o| o.get("default_depth")).and_then(|d| d.as_integer()).unwrap_or(2);
                let value = files.settings_doc.int(&format!("{key}-depth")).unwrap_or(default);
                DepthChoice {
                    min: nums.iter().copied().min().unwrap_or(1),
                    max: nums.iter().copied().max().unwrap_or(3),
                    value: value.max(0) as u32,
                }
            });
            front_matter.push(FrontMatterRow {
                enabled: files.settings_doc.bool(&t.part_key(item)).unwrap_or(item.default),
                movable: item.movable,
                side: part_side(side),
                placement: match item.placement() {
                    templates::Placement::Before => PartPlacement::Before,
                    templates::Placement::After => PartPlacement::After,
                    templates::Placement::Either => PartPlacement::Either,
                },
                hint: (key == "declaration").then(|| DECLARATION_HINT.to_string()),
                label: item.label.clone(),
                key: key.to_string(),
                languages,
                depth,
            });
        }
        front_matter
    };

    let mut typography = if foreign {
        let compiler = latex_compiler(ctx);
        let engine_fonts = if compiler == tw_core::project::LatexCompiler::Pdflatex {
            Vec::new()
        } else {
            let fonts = ctx.session.cached_fonts().await;
            if fonts.is_empty() {
                t.typography.as_ref().map(|ty| ty.body_font.clone()).unwrap_or_default()
            } else {
                fonts
            }
        };
        foreign_typography(&files.main, compiler, engine_fonts)
    } else {
        latex_typography(t, &files.settings_doc)
    };
    if let Some(fixed) = t.fixed_citation_style() {
        typography.citation_style = fixed.to_string();
        typography.set_by_template = true;
    }
    let spec = ctx.project.engine.latex.unwrap_or_else(|| {
        let l = t.latex();
        tw_core::project::LatexSpec {
            compiler: l.compiler.unwrap_or(tw_core::project::LatexCompiler::Lualatex),
            bibliography: l.bibliography.unwrap_or(tw_core::project::BibTool::Biber),
            shell_escape: false,
        }
    });
    let version = ctx.project.engine.version.clone();
    let mut versions = vec![version.clone()];
    if latex_host::dist::find(&ctx.components_dir, tw_core::project::TEX_SYSTEM_VERSION).is_some()
        && version != tw_core::project::TEX_SYSTEM_VERSION
    {
        versions.push(tw_core::project::TEX_SYSTEM_VERSION.into());
    }
    let mut template = badge(ctx);
    if foreign {
        let class = latex_tools::preamble::document_class(&files.main).unwrap_or_else(|| "LaTeX".into());
        template.name = format!("Own template · {class}");
        template.update_available = None;
    }
    let (components, root, family, engine) =
        (ctx.components.clone(), ctx.root().to_path_buf(), typography.body_font.clone(), ctx.project.engine.kind);
    typography.missing_faces = crate::services::blocking(move || {
        Ok(crate::services::fonts::missing_faces_for(&components, &root, engine, &family))
    })
    .await?;
    Ok(FrontMatterForm {
        template,
        fields,
        front_matter,
        chapter_count: ctx.project.outline.chapters.len() as u32,
        typography,
        parse_error: None,
        path: files.path.clone(),
        rev: files.rev,
        latex: Some(crate::commands::frontmatter::LatexCompilerForm { spec, version, versions }),
    })
}

fn latex_compiler(ctx: &Ctx) -> tw_core::project::LatexCompiler {
    ctx.project
        .engine
        .latex
        .map(|s| s.compiler)
        .unwrap_or_else(|| ctx.template.latex().compiler.unwrap_or(tw_core::project::LatexCompiler::Lualatex))
}

/// Document parts detected in a foreign main file, in source order.
fn foreign_rows(main: &str) -> Vec<FrontMatterRow> {
    use latex_tools::parts::{DetectedPart, PartKind};
    let first_include = latex_tools::parts::main_text_start(main);
    let mut parts = latex_tools::parts::detect(main);
    // Parts the document doesn't have yet are offered switched off; switching one on inserts it.
    // `offset` only orders them: before-parts at the start, after-parts at the end.
    for kind in [
        PartKind::Abstract,
        PartKind::Contents,
        PartKind::ListOfFigures,
        PartKind::ListOfTables,
        PartKind::Appendix,
        PartKind::Bibliography,
    ] {
        if parts.iter().any(|p| p.kind == kind) {
            continue;
        }
        let after = matches!(kind, PartKind::Appendix | PartKind::Bibliography);
        let offset = if after { main.len() } else { first_include.map_or(0, |at| at.saturating_sub(1)) };
        parts.push(DetectedPart { kind, range: offset..offset, offset, enabled: false });
    }
    parts.sort_by_key(|p| p.offset);
    parts
        .into_iter()
        .map(|part| {
            let side = match part.kind {
                PartKind::Appendix => PartSide::After,
                _ => match first_include {
                    Some(at) if part.offset > at => PartSide::After,
                    _ => PartSide::Before,
                },
            };
            let depth = (part.kind == PartKind::Contents)
                .then(|| latex_tools::parts::toc_depth(main))
                .flatten()
                .map(|value| DepthChoice { min: 1, max: 3, value });
            // Written parts move (their lines in the main file); missing ones are
            // inserted at the usual spot first.
            let written = part.range.start != part.range.end;
            FrontMatterRow {
                key: part.kind.key().into(),
                label: part.kind.label().into(),
                enabled: part.enabled,
                movable: written,
                side,
                // `\appendix` letters every chapter after it: it stays after the main text.
                placement: match part.kind {
                    PartKind::Appendix => PartPlacement::After,
                    _ => PartPlacement::Either,
                },
                hint: None,
                languages: None,
                depth,
            }
        })
        .collect()
}

fn foreign_typography(main: &str, compiler: tw_core::project::LatexCompiler, engine_fonts: Vec<String>) -> Typography {
    use latex_tools::preamble;
    let pdftex = compiler == tw_core::project::LatexCompiler::Pdflatex;
    let body_font = preamble::body_font(main, pdftex).unwrap_or_else(|| "Computer Modern".into());
    let body_size = preamble::body_size(main).unwrap_or(10) as f64;
    let citation_style = crate::services::citation_style::biblatex_id(
        &preamble::citation_style(main).unwrap_or_else(|| "numeric".into()),
    );
    let mut font_options = if pdftex {
        preamble::font_labels()
    } else if engine_fonts.is_empty() {
        vec![body_font.clone()]
    } else {
        engine_fonts
    };
    if !font_options.contains(&body_font) {
        font_options.insert(0, body_font.clone());
    }
    let size_options = vec![10.0, 11.0, 12.0];
    let mut styles: Vec<String> =
        tw_core::citation::styles().into_iter().filter(|s| s.biblatex.is_some()).map(|s| s.id).collect();
    if !styles.contains(&citation_style) {
        styles.push(citation_style.clone());
    }
    Typography {
        body_font,
        body_size,
        citation_style,
        font_options,
        size_options,
        citation_styles: styles
            .iter()
            .map(|id| CitationStyleOption { id: id.clone(), label: latex_style_label(id) })
            .collect(),
        set_by_template: false,
        missing_faces: Vec::new(),
    }
}

fn lang_for_project(project: &Manifest, files: &LatexFiles) -> String {
    files.settings_doc.text("document-language").map(str::to_string).unwrap_or_else(|| match project.language {
        tw_core::project::Language::De => "de".into(),
        _ => "en".into(),
    })
}

/// The part order of a LaTeX settings file, falling back to the template order.
fn latex_layout(t: &TemplateManifest, doc: &LatexDoc) -> Layout {
    let before = doc.list(parts::BEFORE_KEY).unwrap_or_default();
    let after = doc.list(parts::AFTER_KEY).unwrap_or_default();
    if before.is_empty() && after.is_empty() {
        parts::normalize(t, &[], &[])
    } else {
        parts::normalize(t, &before, &after)
    }
}

fn latex_typography(t: &TemplateManifest, doc: &LatexDoc) -> Typography {
    let ty = t.typography.clone().unwrap_or_default();
    let body_font = doc
        .text("body-font-family")
        .map(str::trim)
        .filter(|f| !f.is_empty())
        .map(str::to_string)
        .or_else(|| doc.text("body-font").map(str::trim).filter(|f| !f.is_empty()).map(str::to_string))
        .or_else(|| ty.body_font.first().cloned())
        .unwrap_or_else(|| "Latin Modern Roman".into());
    let body_size = doc
        .get("body-size")
        .and_then(|e| match &e.value {
            LatexValue::Int(n) => Some(*n as f64),
            LatexValue::Text(s) | LatexValue::Code(s) => s.trim().parse::<f64>().ok(),
            _ => None,
        })
        .unwrap_or_else(|| ty.body_size.first().copied().unwrap_or(11) as f64);
    let fixed = t.fixed_citation_style();
    let citation_style = crate::services::citation_style::biblatex_id(
        &fixed
            .map(str::to_string)
            .or_else(|| doc.text("citation-style").map(str::to_string))
            .or_else(|| ty.citation_styles.first().cloned())
            .unwrap_or_else(|| "authoryear".into()),
    );
    let mut font_options = ty.body_font.clone();
    if !font_options.contains(&body_font) {
        font_options.insert(0, body_font.clone());
    }
    let mut size_options: Vec<f64> = ty.body_size.iter().map(|s| *s as f64).collect();
    if size_options.is_empty() {
        size_options = vec![10.0, 11.0, 12.0];
    }
    if !size_options.contains(&body_size) {
        size_options.push(body_size);
        size_options.sort_by(f64::total_cmp);
    }
    let mut styles: Vec<String> =
        tw_core::citation::styles().into_iter().filter(|s| s.biblatex.is_some()).map(|s| s.id).collect();
    if !styles.contains(&citation_style) {
        styles.push(citation_style.clone());
    }
    Typography {
        body_font,
        body_size,
        citation_style,
        font_options,
        size_options,
        citation_styles: styles
            .iter()
            .map(|id| CitationStyleOption { id: id.clone(), label: latex_style_label(id) })
            .collect(),
        set_by_template: fixed.is_some(),
        missing_faces: Vec::new(),
    }
}

fn badge(ctx: &Ctx) -> TemplateBadge {
    let pinned = &ctx.project.template;
    let update_available = templates::registry::latest_installed(&ctx.components_dir, &pinned.id)
        .filter(|latest| templates::registry::version_key(latest) > templates::registry::version_key(&pinned.version));
    TemplateBadge {
        id: pinned.id.clone(),
        name: ctx.template.name.clone(),
        version: pinned.version.clone(),
        variant: pinned.variant.clone(),
        unofficial: ctx.template.unofficial,
        disclaimer: ctx.template.disclaimer.clone().filter(|_| ctx.template.unofficial),
        update_available,
    }
}

fn field_kind(kind: &str) -> FieldKind {
    match kind {
        "email" => FieldKind::Email,
        "select" => FieldKind::Select,
        "date" => FieldKind::Date,
        "fixed" => FieldKind::Fixed,
        "image" => FieldKind::Image,
        _ => FieldKind::Text,
    }
}

fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

/// Form value of a config value (`src` = its source text, for `Raw`).
fn field_value(v: &ConfigValue, src: &str) -> FieldValue {
    match v {
        ConfigValue::Str(s) => FieldValue::Text { value: s.clone() },
        ConfigValue::Date { year, month, day } => FieldValue::Date { value: format!("{year:04}-{month:02}-{day:02}") },
        ConfigValue::Auto => FieldValue::Auto,
        ConfigValue::None => FieldValue::None,
        ConfigValue::Image(p) => FieldValue::Image { path: p.clone() },
        ConfigValue::Path(p) => FieldValue::Text { value: p.clone() },
        _ => FieldValue::Raw { source: src.to_string() },
    }
}

fn fields(t: &TemplateManifest, doc: Option<&ConfigDoc>, text: &str) -> Vec<FormField> {
    t.fields
        .iter()
        .map(|f| {
            let kind = field_kind(&f.kind);
            let entry = doc.and_then(|d| d.get(&f.key));
            let value = match (entry, kind) {
                (Some(e), _) => field_value(&e.value, &text[e.value_range.clone()]),
                (None, FieldKind::Fixed) => {
                    f.value.clone().map_or(FieldValue::None, |value| FieldValue::Text { value })
                }
                (None, _) => match (kind, f.default.as_ref()) {
                    (FieldKind::Image, Some(_)) => FieldValue::Auto,
                    (_, Some(v)) => v.as_str().map_or(FieldValue::None, |s| FieldValue::Text { value: s.into() }),
                    _ => FieldValue::None,
                },
            };
            FormField {
                key: f.key.clone(),
                label: f.label.clone(),
                kind,
                icon: f.icon.clone().unwrap_or_else(|| "title".into()),
                multiline: f.multiline,
                optional: f.optional,
                options: f.options.clone(),
                value,
                placeholder: f.optional.then(|| "Optional".to_string()),
                from: entry.map(|e| utf16_len(&text[..e.value_range.start])),
                to: entry.map(|e| utf16_len(&text[..e.value_range.end])),
            }
        })
        .collect()
}

/// Document language (`config.lang`, else the project language).
fn lang_of(doc: Option<&ConfigDoc>, project: &Manifest) -> String {
    match doc.and_then(|d| d.get("lang")).map(|e| &e.value) {
        Some(ConfigValue::Str(l)) => l.clone(),
        _ => match project.language {
            tw_core::project::Language::De => "de".into(),
            _ => "en".into(),
        },
    }
}

fn fm_key(key: &str) -> String {
    format!("front-matter.{key}")
}

/// Keys of the `front-matter` dictionary in source order.
fn fm_order(doc: Option<&ConfigDoc>) -> Vec<String> {
    doc.map(|d| {
        d.entries
            .iter()
            .filter_map(|e| e.key.strip_prefix("front-matter.").filter(|k| !k.contains('.')).map(str::to_string))
            .collect()
    })
    .unwrap_or_default()
}

/// Row keys in display order: unmovable rows keep their schema slot, movable
/// rows fill the remaining slots in config order (then schema order).
fn row_order(t: &TemplateManifest, config_order: &[String]) -> Vec<String> {
    let movable: Vec<&str> = t.front_matter.iter().filter(|i| i.movable).map(|i| i.key.as_str()).collect();
    let mut queue: Vec<&str> = config_order.iter().map(String::as_str).filter(|k| movable.contains(k)).collect();
    for k in &movable {
        if !queue.contains(k) {
            queue.push(k);
        }
    }
    let mut queue = queue.into_iter();
    t.front_matter
        .iter()
        .map(|i| if i.movable { queue.next().unwrap_or(&i.key).to_string() } else { i.key.clone() })
        .collect()
}

fn str_array(v: Option<&ConfigValue>) -> Option<Vec<String>> {
    match v? {
        ConfigValue::Array(items) => Some(
            items.iter().filter_map(|i| if let ConfigValue::Str(s) = i { Some(s.clone()) } else { None }).collect(),
        ),
        ConfigValue::Str(s) => Some(vec![s.clone()]),
        _ => None,
    }
}

fn part_side(s: Side) -> PartSide {
    match s {
        Side::Before => PartSide::Before,
        Side::After => PartSide::After,
    }
}

fn template_side(s: PartSide) -> Side {
    match s {
        PartSide::Before => Side::Before,
        PartSide::After => Side::After,
    }
}

/// Part keys in reading order with their side.
fn reading_order(t: &TemplateManifest, doc: Option<&ConfigDoc>) -> Vec<(String, Side)> {
    if t.has_part_sides() {
        parts::layout(t, doc).reading_order().map(|(k, s)| (k.to_string(), s)).collect()
    } else {
        row_order(t, &fm_order(doc)).into_iter().map(|k| (k, Side::Before)).collect()
    }
}

fn rows(t: &TemplateManifest, doc: Option<&ConfigDoc>, lang: String) -> Vec<FrontMatterRow> {
    let get = |k: &str| doc.and_then(|d| d.get(&fm_key(k))).map(|e| &e.value);
    reading_order(t, doc)
        .into_iter()
        .filter_map(|(key, side)| {
            let item = t.front_matter.iter().find(|i| i.key == key)?;
            let options = item.options.as_ref();
            let languages =
                options.and_then(|o| o.get("languages")).and_then(|l| l.as_array()).map(|opts| LanguageChoice {
                    options: opts.iter().filter_map(|o| o.as_str().map(str::to_string)).collect(),
                    selected: str_array(get(&format!("{key}-languages"))).unwrap_or_else(|| vec![lang.clone()]),
                });
            let depth = options.and_then(|o| o.get("depth")).and_then(|d| d.as_array()).map(|range| {
                let nums: Vec<u32> = range.iter().filter_map(|n| n.as_integer()).map(|n| n as u32).collect();
                let default = options.and_then(|o| o.get("default_depth")).and_then(|d| d.as_integer()).unwrap_or(2);
                let value = match get(&format!("{key}-depth")) {
                    Some(ConfigValue::Int(n)) => *n,
                    _ => default,
                };
                DepthChoice {
                    min: nums.iter().copied().min().unwrap_or(1),
                    max: nums.iter().copied().max().unwrap_or(3),
                    value: value.max(0) as u32,
                }
            });
            Some(FrontMatterRow {
                enabled: match get(&key) {
                    Some(ConfigValue::Bool(b)) => *b,
                    _ => item.default,
                },
                movable: item.movable,
                side: part_side(side),
                placement: match (t.has_part_sides(), item.placement()) {
                    (false, _) | (true, templates::Placement::Before) => PartPlacement::Before,
                    (true, templates::Placement::After) => PartPlacement::After,
                    (true, templates::Placement::Either) => PartPlacement::Either,
                },
                hint: (key == "declaration").then(|| DECLARATION_HINT.to_string()),
                label: item.label.clone(),
                key,
                languages,
                depth,
            })
        })
        .collect()
}

/// Switched-on document parts the user writes (parts that include a project
/// file: abstract, acknowledgements, appendix, …) for the sidebar OUTLINE,
/// before / after the main text in reading order. Parts the template generates
/// (table of contents, lists, bibliography) are left out. Best effort: no
/// template, no `template.typ` or a config that doesn't parse → no parts.
pub(crate) async fn outline_parts(
    session: &WriteSession,
    components_dir: &Path,
) -> (Vec<OutlinePartDto>, Vec<OutlinePartDto>) {
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let Ok(project) = session.manifest() else { return (before, after) };
    let (template, _) = match template_manifest(components_dir, &project.template.id, &project.template.version) {
        Ok(found) => found,
        Err(_) if project.engine.kind == EngineKind::Latex => {
            let Some(found) = templates::registry::manifest(components_dir, "latex-blank") else {
                return (before, after);
            };
            found
        }
        Err(_) => return (before, after),
    };
    if project.engine.kind == EngineKind::Latex {
        return latex_outline_parts(session, &project, &template).await;
    }
    let Some(text) = session.text_opt(TEMPLATE_FILE).await else { return (before, after) };
    let Ok(doc) = config::parse_config(&text) else { return (before, after) };
    for row in rows(&template, Some(&doc), lang_of(Some(&doc), &project)) {
        if !row.enabled {
            continue;
        }
        let selected = row.languages.as_ref().map(|l| l.selected.clone());
        let files = doc
            .get(&row.key)
            .map(|e| included_files(&text[e.value_range.clone()]))
            .unwrap_or_default()
            .into_iter()
            .filter(|(lang, _)| match (lang, &selected) {
                (Some(l), Some(sel)) => sel.contains(l),
                _ => true,
            })
            .map(|(lang, path)| PartFileDto { label: lang.map(|l| language_name(&l)), path, offset: None })
            .collect::<Vec<_>>();
        // One file needs no language label.
        let files = if files.len() == 1 {
            files.into_iter().map(|f| PartFileDto { label: None, ..f }).collect()
        } else {
            files
        };
        if files.is_empty() {
            continue;
        }
        let part = OutlinePartDto { key: row.key, label: row.label, files };
        match row.side {
            PartSide::Before => before.push(part),
            PartSide::After => after.push(part),
        }
    }
    (before, after)
}

/// LaTeX outline parts: our thesis reads `settings.tex`; a foreign main file
/// lists its detected abstract (offset inside the main file).
async fn latex_outline_parts(
    session: &WriteSession,
    project: &Manifest,
    template: &TemplateManifest,
) -> (Vec<OutlinePartDto>, Vec<OutlinePartDto>) {
    let spec = template.latex();
    let main_path = if project.engine.main.is_empty() { spec.main.clone() } else { project.engine.main.clone() };
    let main = session.text_opt(&main_path).await.unwrap_or_default();
    let settings = session.text_opt(&spec.settings).await.unwrap_or_default();
    let (mut before, mut after) = (Vec::new(), Vec::new());
    if settings.is_empty() {
        let detected = latex_tools::parts::detect(&main);
        if let Some(part) = detected.into_iter().find(|p| p.kind == latex_tools::parts::PartKind::Abstract && p.enabled)
        {
            let row = OutlinePartDto {
                key: "abstract".into(),
                label: "Abstract".into(),
                files: vec![PartFileDto {
                    label: None,
                    path: main_path,
                    offset: Some(utf16_len(&main[..part.offset])),
                }],
            };
            // Listed on the side of the main text it was moved to.
            match latex_tools::parts::main_text_start(&main) {
                Some(start) if part.offset > start => after.push(row),
                _ => before.push(row),
            }
        }
        return (before, after);
    }
    let doc = latex_config::parse(&settings);
    let layout = latex_layout(template, &doc);
    for (key, side) in layout.reading_order() {
        let Some(file) = latex_part_file(key) else { continue };
        let Some(item) = template.front_matter.iter().find(|i| i.key == key) else { continue };
        let enabled = doc.bool(&template.part_key(item)).unwrap_or(item.default);
        if !enabled {
            continue;
        }
        let part = OutlinePartDto {
            key: key.to_string(),
            label: item.label.clone(),
            files: vec![PartFileDto { label: None, path: file.into(), offset: None }],
        };
        match side {
            Side::Before => before.push(part),
            Side::After => after.push(part),
        }
    }
    (before, after)
}

/// Parts of our LaTeX thesis that have their own editable file.
fn latex_part_file(key: &str) -> Option<&'static str> {
    match key {
        "abstract" => Some("abstract.tex"),
        "acknowledgements" => Some("acknowledgements.tex"),
        "appendix" => Some("appendix.tex"),
        "declaration" => Some("declaration.tex"),
        _ => None,
    }
}

/// `include "x.typ"` paths in a config value, with the dictionary key in front of
/// each (`(en: include "abstract.typ", de: include "abstract-de.typ")`).
fn included_files(src: &str) -> Vec<(Option<String>, String)> {
    let mut out = Vec::new();
    let mut rest = src;
    let mut consumed = 0;
    while let Some(i) = rest.find("include") {
        let after = rest[i + "include".len()..].trim_start();
        let Some(path) = after.strip_prefix('"').and_then(|a| a.split('"').next()) else {
            rest = &rest[i + "include".len()..];
            consumed += i + "include".len();
            continue;
        };
        // The key right before (`en:`), if this include is a dictionary value.
        let head = src[..consumed + i].trim_end();
        let key = head.strip_suffix(':').map(|h| {
            h.rsplit(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_')).next().unwrap_or("").to_string()
        });
        out.push((key.filter(|k| !k.is_empty()), path.to_string()));
        rest = &rest[i + "include".len()..];
        consumed += i + "include".len();
    }
    out
}

fn language_name(code: &str) -> String {
    match code {
        "en" => "English".into(),
        "de" => "Deutsch".into(),
        other => other.to_uppercase(),
    }
}

fn latex_style_label(id: &str) -> String {
    if tw_core::citation::style_by_id(id).is_some() {
        return tw_core::citation::style_name(id);
    }
    citation_style_label(id)
}

/// Citation style labels for the select (Issue 3 adds more CSL styles).
pub fn citation_style_label(id: &str) -> String {
    match id {
        "ieee" => "IEEE — numeric [1]".into(),
        "apa" => "APA — author-year".into(),
        "chicago-author-date" => "Chicago — author-date".into(),
        "chicago-notes" => "Chicago — notes".into(),
        "mla" => "MLA — author-page".into(),
        "harvard-cite-them-right" => "Harvard — author-year".into(),
        // biblatex styles (04A-tex): the id alone is not a human label.
        "authoryear" => "Author–year (Hoffmann 2026)".into(),
        "numeric" => "Numeric [1]".into(),
        "alphabetic" => "Alphabetic (Hof26)".into(),
        "authortitle" => "Author–title (Hoffmann, “Title”)".into(),
        "verbose" => "Verbose (Hoffmann 2026)".into(),
        other => other.to_string(),
    }
}

fn typography(t: &TemplateManifest, doc: Option<&ConfigDoc>, engine_fonts: Vec<String>) -> Typography {
    let ty = t.typography.clone().unwrap_or_default();
    let get = |k: &str| doc.and_then(|d| d.get(k)).map(|e| &e.value);
    let body_font = match get("body-font") {
        Some(ConfigValue::Str(f)) => f.clone(),
        Some(ConfigValue::Array(a)) => match a.first() {
            Some(ConfigValue::Str(f)) => f.clone(),
            _ => ty.body_font.first().cloned().unwrap_or_default(),
        },
        _ => ty.body_font.first().cloned().unwrap_or_else(|| "New Computer Modern".into()),
    };
    let body_size = match get("body-size") {
        Some(ConfigValue::Int(n)) => *n as f64,
        Some(ConfigValue::Float(f)) => *f,
        _ => 11.0,
    };
    let citation_style = match get("citation-style") {
        Some(ConfigValue::Str(s)) => s.clone(),
        Some(ConfigValue::Path(p)) => tw_core::citation::style_id_from_path(p),
        _ => ty.citation_styles.first().cloned().unwrap_or_else(|| "ieee".into()),
    };
    let mut font_options = if engine_fonts.is_empty() { ty.body_font.clone() } else { engine_fonts };
    if !font_options.contains(&body_font) {
        font_options.insert(0, body_font.clone());
    }
    let mut size_options: Vec<f64> = ty.body_size.iter().map(|s| *s as f64).collect();
    if size_options.is_empty() {
        size_options = vec![10.0, 11.0, 12.0];
    }
    if !size_options.contains(&body_size) {
        size_options.push(body_size);
        size_options.sort_by(f64::total_cmp);
    }
    // Issue 11 §2: every Typst style is offered in every template (also older
    // pinned ones); the template's first style is only the default. Unknown
    // current ids (an own style file) are shown as they are.
    let mut styles: Vec<String> =
        tw_core::citation::styles().into_iter().filter(|s| s.typst_name.is_some()).map(|s| s.id).collect();
    if !styles.contains(&citation_style) {
        styles.push(citation_style.clone());
    }
    Typography {
        body_font,
        body_size,
        citation_style,
        font_options,
        size_options,
        citation_styles: styles
            .iter()
            .map(|id| CitationStyleOption { id: id.clone(), label: tw_core::citation::style_name(id) })
            .collect(),
        set_by_template: false,
        missing_faces: Vec::new(),
    }
}

// ── Writing ──────────────────────────────────────────────────────────────────

fn config_err(e: config::ConfigError) -> AppError {
    AppError::invalid("template.typ can't be updated: fix the Typst code first").with_detail(e.message)
}

/// Local copy of `template.typ` that collects config edits step by step.
struct Draft {
    original: String,
    text: String,
    schema: Vec<String>,
}

impl Draft {
    fn new(text: String, t: &TemplateManifest) -> Self {
        Self { original: text.clone(), text, schema: t.config_keys() }
    }

    /// Write `parts-before` / `parts-after`.
    fn set_parts(&mut self, layout: &Layout) -> AppResult<()> {
        let schema: Vec<&str> = self.schema.iter().map(String::as_str).collect();
        self.text = parts::write(&self.text, layout, &schema).map_err(config_err)?;
        Ok(())
    }

    fn doc(&self) -> AppResult<ConfigDoc> {
        config::parse_config(&self.text).map_err(config_err)
    }

    fn set(&mut self, key: &str, value: &ConfigValue) -> AppResult<()> {
        let schema: Vec<&str> = self.schema.iter().map(String::as_str).collect();
        let edits = config::set_value(&self.text, key, value, &schema).map_err(config_err)?;
        self.apply(edits);
        Ok(())
    }

    fn reorder(&mut self, key: &str, order: &[&str]) -> AppResult<()> {
        let edits = config::reorder_dict(&self.text, key, order).map_err(config_err)?;
        self.apply(edits);
        Ok(())
    }

    fn apply(&mut self, edits: Vec<config::ConfigEdit>) {
        if edits.is_empty() {
            return;
        }
        let edits: Vec<ByteEdit> = edits.into_iter().map(|e| ByteEdit { range: e.range, text: e.text }).collect();
        self.text = doc_tools::apply_edits(&self.text, &edits);
    }

    /// The whole change as one minimal replacement (`None` = unchanged).
    fn edit(&self) -> Option<ByteEdit> {
        minimal_edit(&self.original, &self.text)
    }
}

/// Smallest single replacement turning `old` into `new` (char-boundary safe).
pub fn minimal_edit(old: &str, new: &str) -> Option<ByteEdit> {
    if old == new {
        return None;
    }
    let mut start = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
    while !old.is_char_boundary(start) || !new.is_char_boundary(start) {
        start -= 1;
    }
    let max_suffix = old.len().min(new.len()) - start;
    let mut suffix = old.bytes().rev().zip(new.bytes().rev()).take(max_suffix).take_while(|(a, b)| a == b).count();
    while !old.is_char_boundary(old.len() - suffix) || !new.is_char_boundary(new.len() - suffix) {
        suffix -= 1;
    }
    Some(ByteEdit { range: start..old.len() - suffix, text: new[start..new.len() - suffix].to_string() })
}

/// Load the draft, let `f` edit it, apply the result through the session.
async fn mutate(ctx: &Ctx, f: impl FnOnce(&mut Draft) -> AppResult<()>) -> AppResult<FrontMatterForm> {
    let (text, _) = ctx.session.text(TEMPLATE_FILE).await?;
    let mut draft = Draft::new(text, &ctx.template);
    draft.doc()?;
    f(&mut draft)?;
    if let Some(edit) = draft.edit() {
        ctx.session.apply_edits(TEMPLATE_FILE, vec![edit], EditOrigin::FrontMatter).await?;
    }
    form(ctx).await
}

fn parse_date(s: &str) -> AppResult<ConfigValue> {
    let d = chrono::NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::invalid("Dates look like 2027-02-14").with_detail(s.to_string()))?;
    use chrono::Datelike;
    Ok(ConfigValue::Date { year: d.year(), month: d.month() as u8, day: d.day() as u8 })
}

fn config_value(v: FieldValue) -> AppResult<ConfigValue> {
    Ok(match v {
        FieldValue::Text { value } => ConfigValue::Str(value),
        FieldValue::Date { value } => parse_date(&value)?,
        FieldValue::Auto => ConfigValue::Auto,
        FieldValue::None => ConfigValue::None,
        FieldValue::Image { path } => ConfigValue::Image(path),
        FieldValue::Raw { source } => ConfigValue::Raw(source),
    })
}

pub async fn set_field(
    state: &AppState,
    project_id: ProjectId,
    key: &str,
    value: FieldValue,
) -> AppResult<FrontMatterForm> {
    let ctx = Ctx::load(state, project_id)?;
    set_field_in(&ctx, key, value).await
}

async fn set_field_in(ctx: &Ctx, key: &str, value: FieldValue) -> AppResult<FrontMatterForm> {
    let field = ctx
        .template
        .fields
        .iter()
        .find(|f| f.key == key)
        .ok_or_else(|| AppError::invalid(format!("{} has no field {key}", ctx.template.name)))?;
    if field_kind(&field.kind) == FieldKind::Fixed {
        return Err(AppError::invalid(format!("{} is set by the template", field.label)));
    }
    if is_latex(ctx) {
        return latex_set_field(ctx, field, value).await;
    }
    let value = config_value(value)?;
    mutate(ctx, |d| d.set(key, &value)).await
}

async fn latex_set_field(ctx: &Ctx, field: &Field, value: FieldValue) -> AppResult<FrontMatterForm> {
    use crate::services::write::ByteEdit;
    let spec = ctx.template.latex();
    let main_path =
        if ctx.project.engine.main.is_empty() { spec.main.clone() } else { ctx.project.engine.main.clone() };
    let (target, path) = if let Some(command) = field.target.as_ref().and_then(|t| t.command.as_deref()) {
        (LatexTarget::Command(command), main_path)
    } else {
        let key = field.target.as_ref().and_then(|t| t.key.as_deref()).unwrap_or(&field.key);
        (LatexTarget::Key(key), spec.settings)
    };
    let (text, _) = ctx.session.text(&path).await?;
    let edits = match value {
        FieldValue::Text { value } | FieldValue::Date { value } => latex_config::set_text(&text, target, &value),
        FieldValue::Raw { source } => latex_config::set_code(&text, target, &source),
        FieldValue::Image { path } => latex_config::set_code(&text, target, &path),
        FieldValue::Auto | FieldValue::None => latex_config::set_code(&text, target, ""),
    };
    if !edits.is_empty() {
        let edits = edits.into_iter().map(|e| ByteEdit { range: e.range, text: e.text }).collect();
        ctx.session.apply_edits(&path, edits, EditOrigin::FrontMatter).await?;
    }
    latex_form(ctx).await
}

pub async fn set_front_matter(
    state: &AppState,
    project_id: ProjectId,
    rows: Vec<FrontMatterUpdate>,
) -> AppResult<FrontMatterForm> {
    let ctx = Ctx::load(state, project_id)?;
    set_front_matter_in(&ctx, rows).await
}

async fn set_front_matter_in(ctx: &Ctx, rows: Vec<FrontMatterUpdate>) -> AppResult<FrontMatterForm> {
    if is_latex(ctx) {
        return latex_set_front_matter(ctx, rows).await;
    }
    let t = &ctx.template;
    let sides = t.has_part_sides();
    for r in &rows {
        let item = t
            .front_matter
            .iter()
            .find(|i| i.key == r.key)
            .ok_or_else(|| AppError::invalid(format!("{} has no document part {}", t.name, r.key)))?;
        if sides && !item.allows(template_side(r.side)) {
            let side = match r.side {
                PartSide::Before => "before",
                PartSide::After => "after",
            };
            return Err(AppError::invalid(format!("{} can't go {side} the main text in {}", item.label, t.name)));
        }
    }
    mutate(ctx, |d| {
        let doc = d.doc()?;
        let lang = lang_of(Some(&doc), &ctx.project);
        let mut files = Vec::new();
        for r in &rows {
            let current = match doc.get(&fm_key(&r.key)).map(|e| &e.value) {
                Some(ConfigValue::Bool(b)) => Some(*b),
                _ => None,
            };
            if current != Some(r.enabled) {
                d.set(&fm_key(&r.key), &ConfigValue::Bool(r.enabled))?;
            }
            if let Some(depth) = r.depth {
                d.set(&fm_key(&format!("{}-depth", r.key)), &ConfigValue::Int(depth as i64))?;
            }
            if let Some(langs) = &r.languages {
                if langs.is_empty() {
                    return Err(AppError::invalid("Pick at least one language"));
                }
                let array = ConfigValue::Array(langs.iter().cloned().map(ConfigValue::Str).collect());
                d.set(&fm_key(&format!("{}-languages", r.key)), &array)?;
                if r.key == "abstract" {
                    files.extend(ensure_abstracts(ctx, d, langs, &lang)?);
                }
            }
            if r.key == "appendix" && r.enabled {
                files.extend(ensure_appendix(ctx, d, &lang)?);
            }
        }
        if sides {
            // Reading order per side; parts not in `rows` keep their place.
            let current = parts::layout(t, Some(&d.doc()?));
            let on = |side: PartSide, kept: &[String]| -> Vec<String> {
                let mut keys: Vec<String> = rows.iter().filter(|r| r.side == side).map(|r| r.key.clone()).collect();
                keys.extend(kept.iter().filter(|k| !rows.iter().any(|r| &r.key == *k)).cloned());
                keys
            };
            let layout =
                parts::normalize(t, &on(PartSide::Before, &current.before), &on(PartSide::After, &current.after));
            d.set_parts(&layout)?;
        } else {
            reorder_front_matter(t, d, &rows)?;
        }
        // New files exist before the edit that includes them reaches the compiler.
        for (rel, bytes) in files {
            let path = ctx.root().join(&rel);
            if !path.exists() {
                tw_core::fsutil::write_atomic(&path, &bytes)?;
            }
        }
        Ok(())
    })
    .await
}

async fn latex_set_front_matter(ctx: &Ctx, rows: Vec<FrontMatterUpdate>) -> AppResult<FrontMatterForm> {
    let files = latex_files(ctx).await?;
    if files.settings.is_empty() {
        return foreign_set_front_matter(ctx, files, rows).await;
    }
    let t = &ctx.template;
    for r in &rows {
        let item = t
            .front_matter
            .iter()
            .find(|i| i.key == r.key)
            .ok_or_else(|| AppError::invalid(format!("{} has no document part {}", t.name, r.key)))?;
        if !item.allows(template_side(r.side)) {
            let side = match r.side {
                PartSide::Before => "before",
                PartSide::After => "after",
            };
            return Err(AppError::invalid(format!("{} can't go {side} the main text in {}", item.label, t.name)));
        }
    }
    if rows.is_empty() {
        return latex_form(ctx).await;
    }
    let mut text = files.settings;
    let current = latex_layout(t, &files.settings_doc);
    let on = |side: PartSide, kept: &[String]| -> Vec<String> {
        let mut keys: Vec<String> = rows.iter().filter(|r| r.side == side).map(|r| r.key.clone()).collect();
        keys.extend(kept.iter().filter(|k| !rows.iter().any(|r| &r.key == *k)).cloned());
        keys
    };
    let layout = parts::normalize(t, &on(PartSide::Before, &current.before), &on(PartSide::After, &current.after));
    for r in &rows {
        let item = t.front_matter.iter().find(|i| i.key == r.key).expect("validated");
        let key = t.part_key(item);
        text = apply_latex(
            &text,
            latex_config::set_code(&text, LatexTarget::Key(&key), if r.enabled { "true" } else { "false" }),
        );
        if let Some(depth) = r.depth {
            let key = format!("{}-depth", r.key);
            text = apply_latex(&text, latex_config::set_code(&text, LatexTarget::Key(&key), &depth.to_string()));
        }
        if let Some(langs) = &r.languages {
            if langs.is_empty() {
                return Err(AppError::invalid("Pick at least one language"));
            }
            let key = format!("{}-languages", r.key);
            text = apply_latex(&text, latex_config::set_code(&text, LatexTarget::Key(&key), &langs.join(",")));
        }
    }
    for (key, keys) in [(parts::BEFORE_KEY, &layout.before), (parts::AFTER_KEY, &layout.after)] {
        text = apply_latex(&text, latex_config::set_code(&text, LatexTarget::Key(key), &keys.join(",")));
    }
    let (before, _) = ctx.session.text(&files.settings_path).await?;
    if let Some(edit) = minimal_edit(&before, &text) {
        ctx.session.apply_edits(&files.settings_path, vec![edit], EditOrigin::FrontMatter).await?;
    }
    latex_form(ctx).await
}

fn apply_latex(text: &str, edits: Vec<latex_config::LatexEdit>) -> String {
    if edits.is_empty() { text.to_string() } else { latex_config::apply(text, &edits) }
}

/// Foreign main file: switch detected parts by commenting/inserting them.
async fn foreign_set_front_matter(
    ctx: &Ctx,
    files: LatexFiles,
    rows: Vec<FrontMatterUpdate>,
) -> AppResult<FrontMatterForm> {
    use latex_tools::parts::{PartKind, arrange, set_part_enabled, set_toc_depth};
    let mut text = files.main.clone();
    let mut sides: [Vec<PartKind>; 2] = [Vec::new(), Vec::new()];
    for r in &rows {
        let kind = PartKind::from_key(&r.key)
            .ok_or_else(|| AppError::invalid(format!("The main file has no {} part", r.key)))?;
        text = apply_latex(&text, set_part_enabled(&text, kind, r.enabled));
        if let Some(depth) = r.depth
            && kind == PartKind::Contents
        {
            text = apply_latex(&text, set_toc_depth(&text, depth));
        }
        sides[usize::from(r.side == PartSide::After)].push(kind);
    }
    // Rows arrive in list order: move the written parts to match it.
    if let Some(moved) = arrange(&text, &sides[0], &sides[1]) {
        text = moved;
    }
    let (before, _) = ctx.session.text(&files.path).await?;
    if let Some(edit) = minimal_edit(&before, &text) {
        ctx.session.apply_edits(&files.path, vec![edit], EditOrigin::FrontMatter).await?;
    }
    latex_form(ctx).await
}

/// Issue 2 templates: unmovable rows keep their slot, movable ones follow
/// `rows` in the key order of the `front-matter` dictionary.
fn reorder_front_matter(t: &TemplateManifest, d: &mut Draft, rows: &[FrontMatterUpdate]) -> AppResult<()> {
    let doc = d.doc()?;
    let requested: Vec<String> = rows.iter().map(|r| r.key.clone()).collect();
    let mut config_order = requested.clone();
    config_order.extend(fm_order(Some(&doc)).into_iter().filter(|k| !requested.contains(k)));
    let order = row_order(t, &config_order);
    let existing = fm_order(Some(&doc));
    let mut keys: Vec<String> = Vec::new();
    for k in &order {
        for candidate in [k.clone(), format!("{k}-languages"), format!("{k}-depth")] {
            if existing.contains(&candidate) && !keys.contains(&candidate) {
                keys.push(candidate);
            }
        }
    }
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    d.reorder("front-matter", &keys)
}

/// Make `config.abstract` hold one entry per selected language
/// (`(en: include "abstract.typ", de: include "abstract-de.typ")`). Returns
/// files to create (from the template's scaffold) for new languages.
fn ensure_abstracts(ctx: &Ctx, d: &mut Draft, langs: &[String], lang: &str) -> AppResult<Vec<(String, Vec<u8>)>> {
    let doc = d.doc()?;
    let entry = doc.get("abstract");
    let file_for = |l: &str| if l == lang { "abstract.typ".to_string() } else { format!("abstract-{l}.typ") };
    let mut files = Vec::new();
    let want_file = |l: &str, files: &mut Vec<(String, Vec<u8>)>| {
        let rel = file_for(l);
        if !ctx.root().join(&rel).exists() {
            files.push((rel.clone(), scaffold_file(ctx, l, "abstract.typ")));
        }
        ConfigValue::Include(rel)
    };
    match entry.map(|e| (&e.value, e.value_range.clone())) {
        Some((ConfigValue::Dict(pairs), _)) => {
            for l in langs {
                if !pairs.iter().any(|(k, _)| k == l) {
                    let v = want_file(l, &mut files);
                    d.set(&format!("abstract.{l}"), &v)?;
                }
            }
        }
        Some((ConfigValue::None, _)) | None => {
            let pairs = langs.iter().map(|l| (l.clone(), want_file(l, &mut files))).collect();
            d.set("abstract", &ConfigValue::Dict(pairs))?;
        }
        Some((_, range)) => {
            if langs.len() == 1 && langs[0] == lang {
                return Ok(files);
            }
            // Single abstract (in the document language) → per-language dictionary.
            let existing = d.text[range].to_string();
            let mut pairs = vec![(lang.to_string(), ConfigValue::Raw(existing))];
            for l in langs.iter().filter(|l| *l != lang) {
                pairs.push((l.clone(), want_file(l, &mut files)));
            }
            d.set("abstract", &ConfigValue::Dict(pairs))?;
        }
    }
    Ok(files)
}

/// Switching the appendix on: `config.appendix = include "appendix.typ"`
/// (the template's scaffold file is created when missing). An existing value
/// is kept.
fn ensure_appendix(ctx: &Ctx, d: &mut Draft, lang: &str) -> AppResult<Vec<(String, Vec<u8>)>> {
    let doc = d.doc()?;
    if doc.get("appendix").is_some_and(|e| e.value != ConfigValue::None) {
        return Ok(vec![]);
    }
    const FILE: &str = "appendix.typ";
    d.set("appendix", &ConfigValue::Include(FILE.into()))?;
    if ctx.root().join(FILE).exists() {
        return Ok(vec![]);
    }
    Ok(vec![(FILE.into(), scaffold_file(ctx, lang, FILE))])
}

/// The template's scaffold file `name` for `lang` (installed package, else
/// embedded; English, then a minimal heading as fallbacks).
fn scaffold_file(ctx: &Ctx, lang: &str, name: &str) -> Vec<u8> {
    for rel in [format!("scaffold/{lang}/{name}"), format!("scaffold/en/{name}")] {
        if let Some(dir) = &ctx.template_dir
            && let Ok(b) = std::fs::read(dir.join(&rel))
        {
            return b;
        }
        if let Some(b) = templates::embedded::get(&format!("{}/{rel}", ctx.template.id)) {
            return b.to_vec();
        }
    }
    match (name, lang) {
        ("abstract.typ", "de") => b"== Zusammenfassung\n\n".to_vec(),
        ("abstract.typ", _) => b"== Abstract\n\n".to_vec(),
        (_, "de") => b"= Anhang\n\n".to_vec(),
        _ => b"= Appendix\n\n".to_vec(),
    }
}

pub async fn set_typography(
    state: &AppState,
    project_id: ProjectId,
    body_font: Option<String>,
    body_size: Option<f64>,
    citation_style: Option<String>,
) -> AppResult<FrontMatterForm> {
    let style = citation_style.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let ctx = Ctx::load(state, project_id)?;
    let font_editable = ctx.template.typography.as_ref().is_some_and(|ty| !ty.body_font.is_empty());
    if let Some(size) = body_size {
        templates::validate_body_size(size)?;
    }
    // One path for a chosen font: an installed family or a picked font file is
    // copied into `fonts/`, and the config gets the canonical family name.
    let mut resolved_font = body_font.clone();
    let mut faces = None;
    if let Some(raw) = body_font.as_deref().map(str::trim).filter(|f| !f.is_empty())
        && font_editable
    {
        let engine = ctx.project.engine.kind;
        let (components, root, template, raw) =
            (ctx.components.clone(), ctx.root().to_path_buf(), ctx.template.clone(), raw.to_string());
        let plan = crate::services::blocking(move || {
            let plan = crate::services::fonts::plan_for_project(&components, &root, &template, engine, &raw)?;
            if plan.has_new_files() {
                crate::services::fonts::apply_to_project(&root, &plan)?;
            }
            Ok(plan)
        })
        .await?;
        if plan.has_new_files() {
            // A running engine keeps its old font list; start it again for the new files.
            ctx.session.stop_engine().await;
        }
        resolved_font = Some(plan.family);
        faces = Some(plan.faces);
    }
    // Font and size first (they only touch typography), then the style through
    // the one style-change command (Issue 11 §2): same page rewrite and undo.
    let has_typography = body_font.as_deref().is_some_and(|f| !f.trim().is_empty()) || body_size.is_some();
    if has_typography || style.is_none() {
        set_typography_in(&ctx, resolved_font, body_size, None, faces.as_ref()).await?;
    }
    if let Some(style) = style {
        crate::services::citation_style::set_style(state, project_id, &style).await?;
    }
    let ctx = Ctx::load(state, project_id)?;
    if is_latex(&ctx) { latex_form(&ctx).await } else { form(&ctx).await }
}

async fn set_typography_in(
    ctx: &Ctx,
    body_font: Option<String>,
    body_size: Option<f64>,
    citation_style: Option<String>,
    faces: Option<&crate::commands::fonts::FontFiles>,
) -> AppResult<FrontMatterForm> {
    if is_latex(ctx) {
        return latex_set_typography(ctx, body_font, body_size, citation_style, faces).await;
    }
    if let Some(size) = body_size {
        templates::validate_body_size(size)?;
    }
    mutate(ctx, |d| {
        if let Some(font) = body_font.filter(|f| !f.trim().is_empty()) {
            d.set("body-font", &ConfigValue::Str(font.trim().to_string()))?;
        }
        if let Some(size) = body_size {
            let v = if size.fract() == 0.0 { ConfigValue::Int(size as i64) } else { ConfigValue::Float(size) };
            d.set("body-size", &v)?;
        }
        if let Some(style) = citation_style.filter(|s| !s.trim().is_empty()) {
            d.set("citation-style", &ConfigValue::Str(style.trim().to_string()))?;
        }
        Ok(())
    })
    .await
}

async fn latex_set_typography(
    ctx: &Ctx,
    body_font: Option<String>,
    body_size: Option<f64>,
    citation_style: Option<String>,
    faces: Option<&crate::commands::fonts::FontFiles>,
) -> AppResult<FrontMatterForm> {
    let files = latex_files(ctx).await?;
    if files.settings.is_empty() {
        return foreign_set_typography(ctx, files, body_font, body_size, citation_style).await;
    }
    if let Some(size) = body_size {
        templates::validate_body_size(size)?;
    }
    let mut text = files.settings;
    let font_family = body_font.as_deref().map(str::trim).filter(|f| !f.is_empty()).unwrap_or("").to_string();
    if !font_family.is_empty() {
        text = apply_latex(&text, latex_config::set_text(&text, LatexTarget::Key("body-font"), &font_family));
    }
    if let Some(size) = body_size {
        let value = if size.fract() == 0.0 { format!("{}", size as i64) } else { size.to_string() };
        text = apply_latex(&text, latex_config::set_code(&text, LatexTarget::Key("body-size"), &value));
    }
    if let Some(style) = citation_style.filter(|s| !s.trim().is_empty()) {
        text = apply_latex(&text, latex_config::set_text(&text, LatexTarget::Key("citation-style"), style.trim()));
    }
    if let Some(faces) = faces {
        text = crate::services::fonts::set_latex_font_faces(&text, &font_family, faces);
    }
    let (before, _) = ctx.session.text(&files.settings_path).await?;
    if let Some(edit) = minimal_edit(&before, &text) {
        ctx.session.apply_edits(&files.settings_path, vec![edit], EditOrigin::FrontMatter).await?;
    }
    latex_form(ctx).await
}

/// Foreign preamble: font package or `\setmainfont`, class size, biblatex style.
async fn foreign_set_typography(
    ctx: &Ctx,
    files: LatexFiles,
    body_font: Option<String>,
    body_size: Option<f64>,
    citation_style: Option<String>,
) -> AppResult<FrontMatterForm> {
    use latex_tools::preamble;
    if let Some(size) = body_size
        && size.fract() != 0.0
    {
        return Err(AppError::invalid("Body size is 10, 11 or 12 pt"));
    }
    let compiler = latex_compiler(ctx);
    let pdftex = compiler == tw_core::project::LatexCompiler::Pdflatex;
    let original = files.main.clone();
    let mut text = original.clone();
    if let Some(font) = body_font.filter(|f| !f.trim().is_empty()) {
        let edits = preamble::set_body_font(&text, font.trim(), pdftex).map_err(AppError::invalid)?;
        text = apply_latex(&text, edits);
    }
    if let Some(size) = body_size {
        let size = size as u32;
        if !matches!(size, 10..=12) {
            return Err(AppError::invalid("Body size is 10, 11 or 12 pt"));
        }
        text = apply_latex(&text, preamble::set_body_size(&text, size));
    }
    if let Some(style) = citation_style.filter(|s| !s.trim().is_empty()) {
        let edits = preamble::set_citation_style(&text, style.trim()).map_err(AppError::invalid)?;
        text = apply_latex(&text, edits);
    }
    if let Some(edit) = minimal_edit(&original, &text) {
        ctx.session.apply_edits(&files.path, vec![edit], EditOrigin::FrontMatter).await?;
    }
    latex_form(ctx).await
}

/// Logo formats Typst can place (`image(…)`).
const LOGO_EXTENSIONS: [&str; 5] = ["svg", "png", "pdf", "jpg", "jpeg"];
/// LaTeX (pdfLaTeX/LuaLaTeX `\includegraphics`) formats.
const LATEX_LOGO_EXTENSIONS: [&str; 4] = ["pdf", "png", "jpg", "jpeg"];

pub async fn set_logo(state: &AppState, project_id: ProjectId, source: &str) -> AppResult<FrontMatterForm> {
    let ctx = Ctx::load(state, project_id)?;
    set_logo_in(&ctx, Path::new(source)).await
}

async fn set_logo_in(ctx: &Ctx, source: &Path) -> AppResult<FrontMatterForm> {
    let extensions: &[&str] = if is_latex(ctx) { &LATEX_LOGO_EXTENSIONS } else { &LOGO_EXTENSIONS };
    let rel = copy_into_figures_with(ctx.root(), source, extensions)?;
    let key = ctx
        .template
        .fields
        .iter()
        .find(|f| f.kind == "image")
        .map(|f| f.key.clone())
        .ok_or_else(|| AppError::invalid(format!("{} has no logo", ctx.template.name)))?;
    set_field_in(ctx, &key, FieldValue::Image { path: rel }).await
}

/// Copy an SVG/PNG/PDF into `figures/` (deduplicated name; same content is
/// reused). Returns the project-relative path.
pub fn copy_into_figures(root: &Path, source: &Path) -> AppResult<String> {
    copy_into_figures_with(root, source, &LOGO_EXTENSIONS)
}

fn copy_into_figures_with(root: &Path, source: &Path, extensions: &[&str]) -> AppResult<String> {
    let ext = source.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
    if !extensions.contains(&ext.as_str()) {
        let hint =
            if extensions.len() == 4 { "Choose a PNG, JPG or PDF file" } else { "Choose an SVG, PNG or PDF file" };
        return Err(AppError::invalid(hint).with_detail(source.display().to_string()));
    }
    let bytes = std::fs::read(source).map_err(|e| {
        AppError::not_found("Could not read the logo file").with_detail(format!("{}: {e}", source.display()))
    })?;
    let stem = source.file_stem().and_then(|s| s.to_str()).unwrap_or("logo");
    let stem: String = slug_file(stem);
    let dir = root.join("figures");
    std::fs::create_dir_all(&dir)?;
    for n in 1.. {
        let name = if n == 1 { format!("{stem}.{ext}") } else { format!("{stem}-{n}.{ext}") };
        let target = dir.join(&name);
        match std::fs::read(&target) {
            Ok(existing) if existing == bytes => return Ok(format!("figures/{name}")),
            Ok(_) => continue,
            Err(_) => {
                tw_core::fsutil::write_atomic(&target, &bytes)?;
                return Ok(format!("figures/{name}"));
            }
        }
    }
    unreachable!("unbounded")
}

fn slug_file(stem: &str) -> String {
    let s: String = stem
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string();
    if s.is_empty() { "logo".into() } else { tw_core::names::portable_slug(s) }
}

// ── Templates ────────────────────────────────────────────────────────────────

pub async fn template_options(state: &AppState, project_id: ProjectId) -> AppResult<Vec<TemplateOption>> {
    let ctx = Ctx::load(state, project_id)?;
    let sizes = state.components.download_sizes();
    let pinned = &ctx.project.template;
    let engine = ctx.project.engine.kind;
    // Switching the template of an app-made LaTeX project is not part of Issue 6.
    if engine == EngineKind::Latex {
        return Ok(Vec::new());
    }
    Ok(templates::list(&ctx.components_dir, &sizes)
        .into_iter()
        .filter(|t| !t.coming_soon && t.engine == engine)
        .map(|t| TemplateOption {
            current: t.id == pinned.id && t.variant == pinned.variant,
            id: t.id,
            variant: t.variant,
            name: t.name,
            unofficial: t.unofficial,
        })
        .collect())
}

pub async fn switch_template(
    state: &AppState,
    project_id: ProjectId,
    template_id: &str,
    variant: Option<&str>,
    confirm: bool,
) -> AppResult<SwitchTemplateResult> {
    let ctx = Ctx::load(state, project_id)?;
    let result = switch_template_in(&ctx, &state.profile(), template_id, variant, confirm).await?;
    if result.applied {
        let store = state.store.clone();
        let root = ctx.root().to_path_buf();
        crate::services::blocking(move || store.reindex_and_upsert(&root).map(|_| ())).await?;
        state.projects_changed();
    }
    Ok(result)
}

/// Keys carried over to a new template when it knows them (besides its fields).
const CARRY_OVER: [&str; 7] =
    ["lang", "abstract", "acknowledgements", "appendix", "body-font", "body-size", "citation-style"];

async fn switch_template_in(
    ctx: &Ctx,
    profile: &tw_core::profile::Profile,
    template_id: &str,
    variant: Option<&str>,
    confirm: bool,
) -> AppResult<SwitchTemplateResult> {
    if is_latex(ctx) {
        return Err(AppError::invalid("Switching the template of a LaTeX project is not supported yet"));
    }
    let installed = templates::registry::latest_installed(&ctx.components_dir, template_id);
    let (new_t, _) = match &installed {
        Some(v) => template_manifest(&ctx.components_dir, template_id, v)?,
        None => templates::registry::manifest(&ctx.components_dir, template_id)
            .ok_or_else(|| AppError::not_found(format!("Unknown template {template_id}")))?,
    };
    let variant = match variant {
        Some(v) if new_t.variants.iter().any(|x| x.id == v) => Some(v.to_string()),
        Some(v) => return Err(AppError::invalid(format!("{} has no variant {v}", new_t.name))),
        None => new_t.variant_for(ctx.project.kind).map(|v| v.id.clone()),
    };
    let (text, _) = ctx.session.text(TEMPLATE_FILE).await?;
    let doc = config::parse_config(&text).map_err(config_err)?;
    let has_value = |key: &str| {
        doc.get(key).is_some_and(|e| match &e.value {
            ConfigValue::None | ConfigValue::Auto => false,
            ConfigValue::Str(s) | ConfigValue::Path(s) => !s.trim().is_empty(),
            _ => true,
        })
    };
    let lost_fields: Vec<String> = ctx
        .template
        .fields
        .iter()
        .filter(|f| field_kind(&f.kind) != FieldKind::Fixed)
        .filter(|f| !new_t.fields.iter().any(|n| n.key == f.key) && has_value(&f.key))
        .map(|f| f.label.clone())
        .collect();
    if !confirm {
        return Ok(SwitchTemplateResult { lost_fields, applied: false });
    }
    let Some(version) = installed else {
        return Err(AppError::not_found(format!("Install {} first (Settings › All projects › Account)", new_t.name)));
    };

    // Fresh config for the new template, then the old values by key.
    let m = &ctx.project;
    let params = CreateProjectParams {
        title: m.title.clone(),
        kind: m.kind,
        engine: m.engine.kind,
        template_id: template_id.to_string(),
        template_variant: variant.clone(),
        field: m.field.clone(),
        due: m.due,
        language: m.language,
        location: None,
        github: None,
        citation_style: None,
        body_font: None,
        body_size: None,
        parts: None,
        page_limit: None,
        abstract_languages: None,
    };
    let scaffold = templates::scaffold_project(&templates::ScaffoldRequest {
        params,
        profile: profile.clone(),
        components_dir: ctx.components_dir.clone(),
        citation_style: None,
        own_style: None,
    })?;
    let fresh = scaffold
        .files
        .iter()
        .find(|f| f.path == Path::new(TEMPLATE_FILE))
        .map(|f| String::from_utf8_lossy(&f.contents).to_string())
        .ok_or_else(|| AppError::internal("Template produced no template.typ"))?;
    let mut draft = Draft::new(fresh, &new_t);
    let fresh_doc = draft.doc()?;
    let mut keys: Vec<String> =
        new_t.fields.iter().filter(|f| field_kind(&f.kind) != FieldKind::Fixed).map(|f| f.key.clone()).collect();
    keys.extend(CARRY_OVER.iter().map(|k| k.to_string()));
    for i in &new_t.front_matter {
        for k in [i.key.clone(), format!("{}-languages", i.key), format!("{}-depth", i.key)] {
            keys.push(fm_key(&k));
        }
    }
    for key in keys {
        let Some(old) = doc.get(&key) else { continue };
        if !has_value(&key) && fresh_doc.get(&key).is_some_and(|e| e.value != ConfigValue::None) {
            continue; // keep the new template's default over an empty old value
        }
        draft.set(&key, &ConfigValue::Raw(text[old.value_range.clone()].to_string()))?;
    }
    // Document parts keep their order and sides as far as the new template
    // allows (an Issue 2 config is read in its key order).
    if new_t.has_part_sides() {
        draft.set_parts(&parts::layout(&new_t, Some(&doc)))?;
    }
    if let Some(edit) = minimal_edit(&text, &draft.text) {
        ctx.session.apply_edits(TEMPLATE_FILE, vec![edit], EditOrigin::FrontMatter).await?;
    }
    // Files the new config includes but the project lacks (never overwritten).
    for f in &scaffold.files {
        let rel = f.path.to_string_lossy();
        if (rel.ends_with(".typ") && !rel.starts_with("chapters/") && rel != TEMPLATE_FILE && rel != "main.typ")
            && draft.text.contains(&format!("\"{rel}\""))
            && !ctx.root().join(&f.path).exists()
        {
            tw_core::fsutil::write_atomic(&ctx.root().join(&f.path), &f.contents)?;
        }
    }
    // Re-pin `thesis.toml [template]` (the engine maps `@tw/<id>:<x.y.z>` from it).
    let mut manifest = read_manifest(ctx.root())?;
    manifest.template.id = template_id.to_string();
    manifest.template.version = version;
    manifest.template.variant = variant;
    tw_core::fsutil::write_toml_atomic_backup(&ctx.root().join(MANIFEST_FILE), &manifest)?;
    ctx.session.flush().await?;
    // The engine was opened with the old package mapping: restart it.
    if ctx.session.running_engine().await.is_some() {
        ctx.session.stop_engine().await;
        if let Err(e) = ctx.session.compile_now().await {
            tracing::warn!(error = %e, "recompile after template switch failed");
        }
    }
    Ok(SwitchTemplateResult { lost_fields, applied: true })
}

#[cfg(test)]
#[path = "frontmatter_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "frontmatter_latex_tests.rs"]
mod latex_tests;

#[cfg(test)]
mod outline_parts_tests {
    use super::included_files;

    #[test]
    fn finds_included_files_with_language_keys() {
        assert_eq!(
            included_files(r#"(en: include "abstract.typ", de: include "abstract-de.typ")"#),
            vec![(Some("en".into()), "abstract.typ".into()), (Some("de".into()), "abstract-de.typ".into())]
        );
        assert_eq!(included_files(r#"include "acknowledgements.typ""#), vec![(None, "acknowledgements.typ".into())]);
        assert!(included_files("[Some inline text]").is_empty());
    }
}
