//! Contract between the templates crate (owner: templates/engine work) and
//! project creation (owner: store/projects work). Keep this signature stable.
//!
//! A scaffolded project gets (Issue 1 §6.1):
//! - `template.typ`: `#import "@tw/<id>:<x.y.z>": thesis` + ONE `#let config = (…)`
//!   dictionary (form ⇄ code editing in Issue 2 is an AST edit of that literal)
//! - `main.typ`: `#show: thesis.with(..config)`, the chapter includes, the bibliography
//! - the template's `scaffold/` files (chapters, abstract, refs.bib, figures/)
//!
//! The import uses the plain Typst package version (`0.1.0`); the full
//! component version (`0.1.0+tw.1`) is pinned in `thesis.toml` and mapped by
//! the engine host (Typst package versions cannot carry `+build` metadata).

use std::path::{Path, PathBuf};

use chrono::{Datelike, NaiveDate};
use latex_tools::escape_text;
use tw_core::profile::{Degree, Profile};
use tw_core::project::{
    BibTool, CreateProjectParams, EngineKind, Language, LatexCompiler, LatexSpec, ProjectKind, code,
};
use tw_core::{AppError, AppResult};

use crate::package::{Field, LatexTemplate, TemplateManifest, tw_package_spec};
use crate::registry::{latest_installed, template_dir, version_key};
use crate::{MUENSTER_ID, embedded};

/// Typst version pinned when no engine is installed yet (the latest stable we ship).
pub const DEFAULT_TYPST_VERSION: &str = "0.15.1";
/// TeX Live year pinned for new LaTeX projects.
pub const DEFAULT_TEX_VERSION: &str = "tex-2026";
/// Body text sizes: 6 to 24 pt in steps of 0.5 (Issue 11 §8 fonts).
pub const MIN_BODY_SIZE: f64 = 6.0;
pub const MAX_BODY_SIZE: f64 = 24.0;
pub const BODY_SIZE_STEP: f64 = 0.5;

/// Every body size the app accepts (in ascending order).
pub fn body_sizes() -> Vec<f64> {
    let mut out = Vec::new();
    let mut n = (MIN_BODY_SIZE / BODY_SIZE_STEP) as u32;
    let end = (MAX_BODY_SIZE / BODY_SIZE_STEP) as u32;
    while n <= end {
        out.push(n as f64 * BODY_SIZE_STEP);
        n += 1;
    }
    out
}

/// Refuse sizes outside 6–24 pt or between the half-point steps.
pub fn validate_body_size(size: f64) -> AppResult<()> {
    let half = size * 2.0;
    if !size.is_finite() || !(MIN_BODY_SIZE..=MAX_BODY_SIZE).contains(&size) || (half - half.round()).abs() > 0.0001 {
        return Err(AppError::invalid("Body size must be between 6 and 24 pt, in steps of 0.5"));
    }
    Ok(())
}

/// A validated own `.csl` style file (app checks size, UTF-8, CSL and name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnStyle {
    /// Project-relative destination (`styles/<stem>.csl`).
    pub path: String,
    pub bytes: Vec<u8>,
}

/// Everything needed to materialize a new project's files from a template.
#[derive(Debug, Clone)]
pub struct ScaffoldRequest {
    pub params: CreateProjectParams,
    pub profile: Profile,
    /// `<components>/` root (templates are installed under `templates/<id>/<version>/`).
    pub components_dir: PathBuf,
    /// Preferred citation style from Settings (Issue 11 G2); `None` = template default.
    pub citation_style: Option<String>,
    /// Own `.csl` file picked in New Project (already validated by the app).
    pub own_style: Option<OwnStyle>,
}

/// The requested style, only when the template has a citation-style slot and
/// the engine can print that style.
fn requested_style<'a>(req: &'a ScaffoldRequest, manifest: &TemplateManifest, engine: EngineKind) -> Option<&'a str> {
    let id = req.citation_style.as_deref()?.trim();
    if id.is_empty() {
        return None;
    }
    let style = tw_core::citation::style_by_id(id)?;
    let ty = manifest.typography.as_ref()?;
    if manifest.fixed_citation_style().is_some() || ty.citation_styles.is_empty() {
        return None;
    }
    match engine {
        EngineKind::Typst => style.typst_name.is_some().then_some(id),
        // Any biblatex style works in LaTeX; its TeX package installs on first use.
        EngineKind::Latex => style.biblatex.is_some().then_some(id),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScaffoldFile {
    /// Relative to the project root, e.g. `main.typ`, `chapters/01-introduction.typ`.
    pub path: PathBuf,
    pub contents: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scaffold {
    pub files: Vec<ScaffoldFile>,
    /// Outline chapters for `thesis.toml` `[outline]` (file, title).
    pub chapters: Vec<(String, String)>,
    /// Exact template version written to `thesis.toml` `[template]`.
    pub template_version: String,
    /// Engine version to pin in `thesis.toml` `[engine]`.
    pub engine_version: String,
    /// Main file (`main.typ`, `main.tex`).
    pub main: String,
    /// `[engine.latex]` for a LaTeX project (`None` for Typst).
    pub latex: Option<LatexSpec>,
}

/// Produce the files for a new project. Does not touch the disk (reads the
/// installed template package if present, else the copy embedded in the app).
pub fn scaffold_project(req: &ScaffoldRequest) -> AppResult<Scaffold> {
    let p = &req.params;
    let source = Source::resolve(&req.components_dir, &p.template_id)?;
    let manifest = source.manifest()?;
    let variant = match &p.template_variant {
        Some(v) if manifest.variants.iter().any(|x| &x.id == v) => Some(v.clone()),
        Some(v) if !manifest.variants.is_empty() => {
            return Err(
                AppError::invalid(format!("Template {} has no variant {v}", manifest.id)).with_detail(code::VARIANT)
            );
        }
        _ => manifest.variant_for(p.kind).map(|v| v.id.clone()),
    };
    let lang = lang_code(p.language);
    if manifest.is_latex() != (p.engine == EngineKind::Latex) {
        return Err(
            AppError::invalid(format!(
                "{} is a {} template",
                manifest.name,
                if manifest.is_latex() { "LaTeX" } else { "Typst" }
            ))
            .with_detail(code::TEMPLATE),
        );
    }
    let opts = resolve_options(req, &manifest, lang)?;
    if manifest.is_latex() {
        return scaffold_latex(req, &source, &manifest, variant.as_deref(), lang, &opts);
    }

    let mut files = Vec::new();
    let mut chapters = Vec::new();
    for ch in manifest.scaffold.chapters.iter().filter(|c| c.applies_to(variant.as_deref())) {
        let title = ch.title_for(lang);
        let contents = source.scaffold_file(lang, &ch.file).unwrap_or_else(|| format!("= {title}\n").into_bytes());
        files.push(ScaffoldFile { path: ch.file.clone().into(), contents });
        chapters.push((ch.file.clone(), title));
    }
    for rel in &manifest.scaffold.files {
        if let Some(contents) = source.scaffold_file(lang, rel) {
            files.push(ScaffoldFile { path: rel.into(), contents });
        }
    }
    let has = |name: &str| files.iter().any(|f| f.path == Path::new(name));
    let has_refs = has("refs.bib");
    let has_abstract = has("abstract.typ");
    let has_acknowledgements = has("acknowledgements.typ");
    let mut config = if manifest.id == MUENSTER_ID {
        muenster_config(req, &manifest, variant.as_deref().unwrap_or("master"), lang, has_acknowledgements)
    } else {
        generic_config(req, &manifest, lang, has_abstract)
    };
    apply_typst_options(&mut config, &manifest, &opts, lang, &mut files, &source);
    use_project_style_file(&mut config, &mut files);
    if let Some(own) = &req.own_style {
        set(&mut config, "citation-style", Value::Code(format!("path({})", typst_string(&own.path))));
        files.push(ScaffoldFile { path: own.path.clone().into(), contents: own.bytes.clone() });
    }
    if manifest.has_part_sides() {
        // Document parts in the template's default reading order, right after `front-matter`.
        let layout = crate::parts::normalize(&manifest, &[], &[]);
        let array = |keys: &[String]| {
            let items = keys.iter().map(|k| typst_string(k)).collect::<Vec<_>>().join(", ");
            Value::Code(if keys.len() == 1 { format!("({items},)") } else { format!("({items})") })
        };
        let at = config.iter().position(|(k, _)| k == "front-matter").map_or(config.len(), |i| i + 1);
        config.insert(at, (crate::parts::AFTER_KEY.into(), array(&layout.after)));
        config.insert(at, (crate::parts::BEFORE_KEY.into(), array(&layout.before)));
    }
    let template_typ = render_template_typ(&manifest, &config);
    let main_typ = render_main_typ(&chapters, has_refs);
    files.insert(0, ScaffoldFile { path: "template.typ".into(), contents: template_typ.into_bytes() });
    files.insert(0, ScaffoldFile { path: "main.typ".into(), contents: main_typ.into_bytes() });

    Ok(Scaffold {
        files,
        chapters,
        template_version: manifest.version.clone(),
        engine_version: installed_engine_version(&req.components_dir).unwrap_or_else(|| DEFAULT_TYPST_VERSION.into()),
        main: "main.typ".into(),
        latex: None,
    })
}

// ── Create options ───────────────────────────────────────────────────────────

/// Optional values from New Project, validated against the template and mapped
/// to what the template's config actually stores (Typst key / biblatex style).
#[derive(Debug, Clone, Default)]
struct Options {
    citation_style: Option<String>,
    body_font: Option<String>,
    body_size: Option<f64>,
    parts: Option<Vec<String>>,
    abstract_languages: Option<Vec<String>>,
}

fn resolve_options(req: &ScaffoldRequest, manifest: &TemplateManifest, lang: &str) -> AppResult<Options> {
    let p = &req.params;
    if p.page_limit == Some(0) {
        return Err(AppError::invalid("Page limit must be at least 1").with_detail(code::PAGE_LIMIT));
    }
    let ty = manifest.typography.clone().unwrap_or_default();
    let has_style = !ty.citation_styles.is_empty();

    if req.own_style.is_some() {
        if manifest.is_latex() {
            return Err(AppError::invalid("Own CSL style files work in Typst projects only")
                .with_detail(code::STYLE_ENGINE));
        }
        if manifest.fixed_citation_style().is_some() || !has_style {
            return Err(
                AppError::invalid(format!("{} sets its citation style; it can't be changed", manifest.name))
                    .with_detail(code::TEMPLATE_FIXED_STYLE),
            );
        }
        if p.citation_style.is_some() {
            return Err(AppError::invalid("Choose one citation style").with_detail(code::STYLE));
        }
    }

    let citation_style = match p.citation_style.as_deref() {
        Some(raw) => {
            let id = raw.trim();
            if id.is_empty() {
                return Err(AppError::invalid("Citation style can't be empty").with_detail(code::STYLE));
            }
            if manifest.fixed_citation_style().is_some() || !has_style {
                return Err(
                    AppError::invalid(format!("{} sets its citation style; it can't be changed", manifest.name))
                        .with_detail(code::TEMPLATE_FIXED_STYLE),
                );
            }
            let style = tw_core::citation::style_by_id(id)
                .ok_or_else(|| AppError::invalid(format!("Unknown citation style: {id}")).with_detail(code::STYLE_UNKNOWN))?;
            if manifest.is_latex() {
                let Some(biblatex) = style.biblatex else {
                    return Err(
                        AppError::invalid(format!("{} can't use {} with LaTeX", manifest.name, style.name))
                            .with_detail(code::STYLE_ENGINE),
                    );
                };
                Some(biblatex.style)
            } else {
                let Some(typst) = style.typst_name else {
                    return Err(
                        AppError::invalid(format!("{} can't use {} with Typst", manifest.name, style.name))
                            .with_detail(code::STYLE_ENGINE),
                    );
                };
                Some(typst)
            }
        }
        None => None,
    };

    let body_font = match &p.body_font {
        Some(raw) => {
            let font = raw.trim();
            if font.is_empty() {
                return Err(AppError::invalid("Body font can't be empty").with_detail(code::FONT));
            }
            if ty.body_font.is_empty() {
                return Err(
                    AppError::invalid(format!("{} doesn't support choosing a body font", manifest.name))
                        .with_detail(code::FONT_UNSUPPORTED),
                );
            }
            Some(font.to_string())
        }
        None => None,
    };

    let body_size = match p.body_size {
        Some(size) => {
            validate_body_size(size).map_err(|e| e.with_detail(code::SIZE))?;
            if ty.body_size.is_empty() {
                return Err(
                    AppError::invalid(format!("{} doesn't support choosing a body size", manifest.name))
                        .with_detail(code::SIZE_UNSUPPORTED),
                );
            }
            Some(size)
        }
        None => None,
    };

    let parts = match &p.parts {
        Some(requested) => {
            let mut keys = Vec::new();
            let has_requested = requested.iter().any(|p| !p.trim().is_empty());
            if has_requested && manifest.front_matter.is_empty() {
                return Err(
                    AppError::invalid(format!("{} has no document parts", manifest.name)).with_detail(code::PARTS)
                );
            }
            for raw in requested {
                let key = raw.trim();
                if key.is_empty() {
                    continue;
                }
                let item = manifest
                    .front_matter
                    .iter()
                    .find(|i| i.key == key)
                    .ok_or_else(|| {
                        AppError::invalid(format!("{} has no document part {key}", manifest.name))
                            .with_detail(code::PART_UNKNOWN)
                    })?;
                if !keys.iter().any(|k| k == &item.key) {
                    keys.push(item.key.clone());
                }
            }
            Some(keys)
        }
        None => None,
    };

    let supported_languages: Vec<String> = manifest
        .front_matter
        .iter()
        .find(|i| i.key == "abstract")
        .and_then(|i| i.options.as_ref())
        .and_then(|o| o.get("languages"))
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default();

    let abstract_languages = if let Some(requested) = &p.abstract_languages {
        let mut unique: Vec<String> = Vec::new();
        for raw in requested {
            let l = raw.trim();
            if !l.is_empty() && !unique.iter().any(|u| u == l) {
                unique.push(l.to_string());
            }
        }
        if unique.is_empty() {
            return Err(AppError::invalid("Pick at least one abstract language").with_detail(code::ABSTRACT_LANGUAGES));
        }
        if supported_languages.is_empty() {
            if unique.len() == 1 && unique[0] == lang {
                None
            } else {
                return Err(
                    AppError::invalid(format!("{} doesn't support abstract languages", manifest.name))
                        .with_detail(code::ABSTRACT_LANGUAGES),
                );
            }
        } else {
            for l in &unique {
                if !supported_languages.contains(l) {
                    return Err(
                        AppError::invalid(format!("{} doesn't support abstract language {l}", manifest.name))
                            .with_detail(code::ABSTRACT_LANGUAGE_UNSUPPORTED),
                    );
                }
            }
            if unique.len() == 1 && unique[0] == lang { None } else { Some(unique) }
        }
    } else if p.language == Language::EnDe
        && supported_languages.iter().any(|l| l == "en")
        && supported_languages.iter().any(|l| l == "de")
    {
        Some(vec!["en".into(), "de".into()])
    } else {
        None
    };

    Ok(Options { citation_style, body_font, body_size, parts, abstract_languages })
}

fn number_value(size: f64) -> Value {
    if size.fract() == 0.0 { Value::Int(size as i64) } else { Value::Code(size.to_string()) }
}

fn typst_array(items: &[String]) -> String {
    let quoted: Vec<String> = items.iter().map(|s| typst_string(s)).collect();
    if quoted.len() == 1 { format!("({},)", quoted[0]) } else { format!("({})", quoted.join(", ")) }
}

fn set_front_matter(config: &mut [(String, Value)], key: &str, value: Value) {
    if let Some((_, Value::Dict(fm))) = config.iter_mut().find(|(k, _)| k == "front-matter") {
        set(fm, key, value);
    }
}

/// Typst's own MLA style prints a comma before the page: MLA projects carry our corrected file.
fn use_project_style_file(config: &mut [(String, Value)], files: &mut Vec<ScaffoldFile>) {
    if config.iter().any(|(k, v)| k == "citation-style" && matches!(v, Value::Str(id) if id == "mla")) {
        set(config, "citation-style", Value::Code(format!("path({})", typst_string(crate::MLA_PATH))));
        files.push(ScaffoldFile { path: crate::MLA_PATH.into(), contents: crate::MLA_CSL.as_bytes().to_vec() });
    }
}

fn apply_typst_options(
    config: &mut Vec<(String, Value)>,
    manifest: &TemplateManifest,
    opts: &Options,
    lang: &str,
    files: &mut Vec<ScaffoldFile>,
    source: &Source,
) {
    if let Some(style) = &opts.citation_style {
        set(config, "citation-style", s(style.clone()));
    }
    if let Some(font) = &opts.body_font {
        set(config, "body-font", s(font.clone()));
    }
    if let Some(size) = opts.body_size {
        set(config, "body-size", number_value(size));
    }
    if let Some(parts) = &opts.parts {
        for item in &manifest.front_matter {
            let on = parts.iter().any(|k| k == &item.key);
            set_front_matter(config, &item.key, Value::Bool(on));
        }
        if parts.iter().any(|k| k == "appendix") && manifest.front_matter.iter().any(|i| i.key == "appendix") {
            let appendix = Value::Code("include \"appendix.typ\"".into());
            if config.iter().any(|(k, _)| k == "appendix") {
                set(config, "appendix", appendix);
            } else {
                let at = config.iter().position(|(k, _)| k == "front-matter").unwrap_or(config.len());
                config.insert(at, ("appendix".into(), appendix));
            }
            if !files.iter().any(|f| f.path == Path::new("appendix.typ")) {
                let heading = if lang == "de" { "Anhang" } else { "Appendix" };
                let contents =
                    source.scaffold_file(lang, "appendix.typ").unwrap_or_else(|| format!("= {heading}\n").into_bytes());
                files.push(ScaffoldFile { path: "appendix.typ".into(), contents });
            }
        }
    }
    if let Some(langs) = &opts.abstract_languages {
        let mut entries = Vec::new();
        for l in langs {
            let rel = if l == lang { "abstract.typ".to_string() } else { format!("abstract-{l}.typ") };
            if !files.iter().any(|f| f.path == Path::new(&rel)) {
                let heading = if l == "de" { "Zusammenfassung" } else { "Abstract" };
                let contents =
                    source.scaffold_file(l, "abstract.typ").unwrap_or_else(|| format!("== {heading}\n\n").into_bytes());
                files.push(ScaffoldFile { path: rel.clone().into(), contents });
            }
            entries.push((l.clone(), Value::Code(format!("include \"{rel}\""))));
        }
        set(config, "abstract", Value::Dict(entries));
        set_front_matter(config, "abstract-languages", Value::Code(typst_array(langs)));
    }
}

// ── LaTeX ────────────────────────────────────────────────────────────────────

fn scaffold_latex(
    req: &ScaffoldRequest,
    source: &Source,
    manifest: &TemplateManifest,
    variant: Option<&str>,
    lang: &str,
    opts: &Options,
) -> AppResult<Scaffold> {
    let spec = manifest.latex();
    let mut files = Vec::new();
    let mut chapters = Vec::new();
    for ch in manifest.scaffold.chapters.iter().filter(|c| c.applies_to(variant)) {
        let title = ch.title_for(lang);
        let contents =
            source.scaffold_file(lang, &ch.file).unwrap_or_else(|| latex_chapter(&spec, &ch.file, &title).into_bytes());
        files.push(ScaffoldFile { path: ch.file.clone().into(), contents });
        chapters.push((ch.file.clone(), title));
    }
    for rel in &manifest.scaffold.files {
        if rel == &spec.main {
            continue;
        }
        if let Some(contents) = source.scaffold_file(lang, rel) {
            files.push(ScaffoldFile { path: rel.into(), contents });
        }
    }
    let main_src = source
        .scaffold_file(lang, &spec.main)
        .ok_or_else(|| AppError::invalid(format!("{} has no scaffold/{}", manifest.name, spec.main)))?;
    let mut main = String::from_utf8_lossy(&main_src).to_string();
    insert_chapters(&mut main, &chapters, &spec);
    apply_latex_defaults(req, manifest, variant, lang, &spec, opts, &mut files, &mut main);
    files.retain(|f| f.path != std::path::Path::new(&spec.main));
    files.insert(0, ScaffoldFile { path: spec.main.clone().into(), contents: main.into_bytes() });

    let latex = LatexSpec {
        compiler: spec.compiler.unwrap_or(LatexCompiler::Lualatex),
        bibliography: spec.bibliography.unwrap_or(BibTool::Biber),
        shell_escape: false,
    };
    Ok(Scaffold {
        files,
        chapters,
        template_version: manifest.version.clone(),
        engine_version: DEFAULT_TEX_VERSION.into(),
        main: spec.main,
        latex: Some(latex),
    })
}

/// Generated chapter file: heading + label, no placeholder prose.
fn latex_chapter(spec: &LatexTemplate, file: &str, title: &str) -> String {
    let (command, prefix) = if spec.chapter_command == "section" { ("section", "sec") } else { ("chapter", "chap") };
    let stem = std::path::Path::new(file).file_stem().and_then(|s| s.to_str()).unwrap_or("chapter");
    let slug = stem.split_once('-').map(|(_, s)| s).unwrap_or(stem);
    format!("\\{command}{{{}}}\n\\label{{{prefix}:{slug}}}\n\n", escape_text(title))
}

/// Put `\include{…}` / `\input{…}` lines in the main file: after the
/// `% tw-chapters` marker, else before `\end{document}`.
fn insert_chapters(main: &mut String, chapters: &[(String, String)], spec: &LatexTemplate) {
    let command = if spec.include == "input" { "input" } else { "include" };
    let mut block = String::new();
    for (file, _) in chapters {
        let path = file.strip_suffix(".tex").unwrap_or(file);
        block.push_str(&format!("\\{command}{{{path}}}\n"));
    }
    if let Some(pos) = main.find("% tw-chapters") {
        let start = main[..pos].rfind('\n').map_or(0, |i| i + 1);
        let end = main[pos..].find('\n').map_or(main.len(), |i| pos + i);
        main.replace_range(start..end, block.trim_end());
        return;
    }
    if let Some(pos) = main.find("\\end{document}") {
        let start = main[..pos].rfind('\n').map_or(0, |i| i + 1);
        main.insert_str(start, &format!("{block}\n"));
        return;
    }
    if !main.ends_with('\n') {
        main.push('\n');
    }
    main.push_str(&block);
}

fn file_text(files: &[ScaffoldFile], path: &str) -> Option<String> {
    files
        .iter()
        .find(|f| f.path == std::path::Path::new(path))
        .map(|f| String::from_utf8_lossy(&f.contents).to_string())
}

fn set_file_text(files: &mut [ScaffoldFile], path: &str, text: String) {
    if let Some(f) = files.iter_mut().find(|f| f.path == std::path::Path::new(path)) {
        f.contents = text.into_bytes();
    }
}

/// Fill the form macros of a fresh LaTeX project (title page, parts,
/// typography) from the create request and the profile.
#[allow(clippy::too_many_arguments)]
fn apply_latex_defaults(
    req: &ScaffoldRequest,
    manifest: &TemplateManifest,
    variant: Option<&str>,
    lang: &str,
    spec: &LatexTemplate,
    opts: &Options,
    files: &mut [ScaffoldFile],
    main: &mut String,
) {
    let mut settings = file_text(files, &spec.settings).unwrap_or_default();
    let has_settings = !settings.is_empty();
    let mut changed_settings = false;

    for field in &manifest.fields {
        let Some(value) = latex_default_value(req, manifest, field, lang, variant) else { continue };
        let code = field.kind == "image";
        if let Some(command) = manifest.field_command(field) {
            patch_latex_main(main, crate::latex_config::LatexTarget::Command(command), &value, code);
        } else {
            let key = manifest.field_key(field);
            changed_settings |=
                patch_latex_settings(&mut settings, crate::latex_config::LatexTarget::Key(&key), &value, code);
        }
    }
    changed_settings |= patch_latex_settings(
        &mut settings,
        crate::latex_config::LatexTarget::Key("lang"),
        if lang == "de" { "ngerman" } else { "english" },
        false,
    );
    changed_settings |= patch_latex_settings(
        &mut settings,
        crate::latex_config::LatexTarget::Key("kind"),
        &kind_label(req.params.kind, lang),
        false,
    );

    let layout = crate::parts::normalize(manifest, &[], &[]);
    changed_settings |= patch_latex_settings(
        &mut settings,
        crate::latex_config::LatexTarget::Key("parts-before"),
        &layout.before.join(","),
        true,
    );
    changed_settings |= patch_latex_settings(
        &mut settings,
        crate::latex_config::LatexTarget::Key("parts-after"),
        &layout.after.join(","),
        true,
    );
    for item in &manifest.front_matter {
        let key = manifest.part_key(item);
        changed_settings |= patch_latex_settings(
            &mut settings,
            crate::latex_config::LatexTarget::Key(&key),
            &item.default.to_string(),
            true,
        );
    }
    if let Some(ty) = &manifest.typography {
        if let Some(font) = ty.body_font.first() {
            changed_settings |=
                patch_latex_settings(&mut settings, crate::latex_config::LatexTarget::Key("body-font"), font, false);
        }
        let size = if ty.body_size.contains(&11) { Some(11) } else { ty.body_size.first().copied() };
        if let Some(size) = size {
            changed_settings |= patch_latex_settings(
                &mut settings,
                crate::latex_config::LatexTarget::Key("body-size"),
                &size.to_string(),
                true,
            );
        }
        if let Some(style) =
            requested_style(req, manifest, EngineKind::Latex).or_else(|| ty.citation_styles.first().map(String::as_str))
        {
            // Config stores the biblatex style name (`chicago-authordate`), not the picker id.
            let stored = tw_core::citation::style_by_id(style)
                .and_then(|s| s.biblatex.map(|b| b.style))
                .unwrap_or_else(|| style.to_string());
            changed_settings |= patch_latex_settings(
                &mut settings,
                crate::latex_config::LatexTarget::Key("citation-style"),
                &stored,
                false,
            );
        }
    }
    if let Some(style) = &opts.citation_style {
        changed_settings |=
            patch_latex_settings(&mut settings, crate::latex_config::LatexTarget::Key("citation-style"), style, false);
    }
    if let Some(font) = &opts.body_font {
        changed_settings |=
            patch_latex_settings(&mut settings, crate::latex_config::LatexTarget::Key("body-font"), font, false);
    }
    if let Some(size) = opts.body_size {
        let value = if size.fract() == 0.0 { format!("{}", size as i64) } else { size.to_string() };
        changed_settings |=
            patch_latex_settings(&mut settings, crate::latex_config::LatexTarget::Key("body-size"), &value, true);
    }
    if let Some(parts) = &opts.parts {
        for item in &manifest.front_matter {
            let on = parts.iter().any(|k| k == &item.key);
            changed_settings |= patch_latex_settings(
                &mut settings,
                crate::latex_config::LatexTarget::Key(&manifest.part_key(item)),
                if on { "true" } else { "false" },
                true,
            );
        }
    }
    if has_settings && changed_settings {
        set_file_text(files, &spec.settings, settings);
    }
}

/// Patch a `\twset` value; returns whether the text changed.
fn patch_latex_settings(
    text: &mut String,
    target: crate::latex_config::LatexTarget<'_>,
    value: &str,
    code: bool,
) -> bool {
    let edits = if code {
        crate::latex_config::set_code(text, target, value)
    } else {
        crate::latex_config::set_text(text, target, value)
    };
    if edits.is_empty() {
        return false;
    }
    *text = latex_tools::apply_edits(text, &edits);
    true
}

fn patch_latex_main(text: &mut String, target: crate::latex_config::LatexTarget<'_>, value: &str, code: bool) {
    let edits = if code {
        crate::latex_config::set_code(text, target, value)
    } else {
        crate::latex_config::set_text(text, target, value)
    };
    if !edits.is_empty() {
        *text = latex_tools::apply_edits(text, &edits);
    }
}

pub(crate) fn kind_label(kind: ProjectKind, lang: &str) -> String {
    match (kind, lang) {
        (ProjectKind::MastersThesis, "de") => "Masterarbeit".into(),
        (ProjectKind::BachelorsThesis, "de") => "Bachelorarbeit".into(),
        (ProjectKind::PhdDissertation, "de") => "Dissertation".into(),
        (ProjectKind::Paper, "de") => "Artikel".into(),
        (ProjectKind::SeminarReport, "de") => "Seminararbeit".into(),
        (ProjectKind::Expose, "de") => "Exposé".into(),
        (ProjectKind::MastersThesis, _) => "Master's Thesis".into(),
        (ProjectKind::BachelorsThesis, _) => "Bachelor's Thesis".into(),
        (ProjectKind::PhdDissertation, _) => "PhD Dissertation".into(),
        (ProjectKind::Paper, _) => "Paper".into(),
        (ProjectKind::SeminarReport, _) => "Seminar Paper".into(),
        (ProjectKind::Expose, _) => "Exposé".into(),
    }
}

fn latex_default_value(
    req: &ScaffoldRequest,
    manifest: &TemplateManifest,
    field: &Field,
    lang: &str,
    variant: Option<&str>,
) -> Option<String> {
    let p = &req.params;
    let profile = &req.profile;
    let value = match field.key.as_str() {
        "title" => Some(p.title.trim().to_string()),
        "author" => profile.name.clone(),
        "email" => profile.email.clone(),
        "university" => profile.university.clone().or_else(|| manifest.university.clone()),
        "date" | "submission" => p.due.map(|d| d.format("%Y-%m-%d").to_string()),
        "kind" => Some(kind_label(p.kind, lang)),
        "degree" => Some(
            match (variant, profile.degree) {
                (Some("bachelor"), _) | (_, Some(Degree::Bachelor)) => "Bachelor of Science",
                _ => "Master of Science",
            }
            .to_string(),
        ),
        "logo" => None,
        _ => field.default.as_ref().and_then(|v| v.as_str()).map(str::to_string),
    };
    value.filter(|v| !v.trim().is_empty())
}

/// Where the rendered first-page thumbnail of a project lives (00B cards/hero).
/// Written by the engine-host thumbnail job, served via `twthumb://project/<id>`.
pub fn thumbnail_path(project_root: &std::path::Path) -> PathBuf {
    project_root.join(".thesis").join("thumb.png")
}

/// Newest installed engine (`<components>/typst-engine/<ver>/tw-typst-engine`).
pub fn installed_engine_version(components_dir: &Path) -> Option<String> {
    std::fs::read_dir(components_dir.join("typst-engine"))
        .ok()?
        .flatten()
        .filter(|e| e.path().join(tw_core::product::ENGINE_FILE).is_file())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .max_by_key(|v| version_key(v))
}

fn lang_code(l: Language) -> &'static str {
    match l {
        Language::De => "de",
        Language::En | Language::EnDe => "en",
    }
}

enum Source {
    Dir(PathBuf),
    Embedded(String),
}

impl Source {
    fn resolve(components_dir: &Path, id: &str) -> AppResult<Self> {
        if let Some(ver) = latest_installed(components_dir, id) {
            return Ok(Self::Dir(template_dir(components_dir, id, &ver)));
        }
        if embedded::get(&format!("{id}/template.toml")).is_some() {
            return Ok(Self::Embedded(id.to_string()));
        }
        Err(AppError::not_found(format!("Template {id} is not installed")).with_detail(code::TEMPLATE_MISSING))
    }

    fn read(&self, rel: &str) -> Option<Vec<u8>> {
        match self {
            Self::Dir(dir) => std::fs::read(dir.join(rel)).ok(),
            Self::Embedded(id) => embedded::get(&format!("{id}/{rel}")).map(<[u8]>::to_vec),
        }
    }

    fn manifest(&self) -> AppResult<TemplateManifest> {
        let bytes = self.read("template.toml").ok_or_else(|| AppError::not_found("template.toml missing"))?;
        TemplateManifest::parse(&String::from_utf8_lossy(&bytes))
    }

    /// `scaffold/<lang>/<rel>`, then `scaffold/en/<rel>`, then `scaffold/<rel>`.
    fn scaffold_file(&self, lang: &str, rel: &str) -> Option<Vec<u8>> {
        [format!("scaffold/{lang}/{rel}"), format!("scaffold/en/{rel}"), format!("scaffold/{rel}")]
            .iter()
            .find_map(|p| self.read(p))
    }
}

/// A Typst value in the generated `config` dictionary.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Int(i64),
    Bool(bool),
    None,
    Auto,
    /// Verbatim Typst code (`include "abstract.typ"`, `datetime(…)`).
    Code(String),
    Dict(Vec<(String, Value)>),
}

fn s(v: impl Into<String>) -> Value {
    Value::Str(v.into())
}

fn opt(v: Option<&str>) -> Value {
    match v.map(str::trim).filter(|v| !v.is_empty()) {
        Some(v) => s(v),
        None => Value::None,
    }
}

fn date(d: Option<NaiveDate>) -> Value {
    match d {
        Some(d) => Value::Code(format!("datetime(year: {}, month: {}, day: {})", d.year(), d.month(), d.day())),
        None => Value::None,
    }
}

/// Typst string literal.
pub fn typst_string(v: &str) -> String {
    let mut out = String::with_capacity(v.len() + 2);
    out.push('"');
    for ch in v.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

impl Value {
    fn render(&self, indent: usize) -> String {
        match self {
            Value::Str(v) => typst_string(v),
            Value::Int(i) => i.to_string(),
            Value::Bool(b) => b.to_string(),
            Value::None => "none".into(),
            Value::Auto => "auto".into(),
            Value::Code(c) => c.clone(),
            Value::Dict(entries) if entries.is_empty() => "(:)".into(),
            Value::Dict(entries) => {
                let pad = "  ".repeat(indent + 1);
                let mut out = String::from("(\n");
                for (k, v) in entries {
                    out.push_str(&format!("{pad}{k}: {},\n", v.render(indent + 1)));
                }
                out.push_str(&"  ".repeat(indent));
                out.push(')');
                out
            }
        }
    }
}

/// `front-matter` flags in schema order (dictionary order = page order of the
/// movable pages), plus `<key>-languages` / `<key>-depth` options.
fn front_matter_defaults(manifest: &TemplateManifest, lang: &str) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for item in &manifest.front_matter {
        out.push((item.key.clone(), Value::Bool(item.default)));
        if item.options.as_ref().is_some_and(|o| o.contains_key("languages")) {
            out.push((format!("{}-languages", item.key), Value::Code(format!("({},)", typst_string(lang)))));
        }
        if let Some(depth) = item.options.as_ref().and_then(|o| o.get("default_depth")).and_then(|d| d.as_integer()) {
            out.push((format!("{}-depth", item.key), Value::Int(depth)));
        }
    }
    out
}

fn set(entries: &mut [(String, Value)], key: &str, value: Value) {
    if let Some(e) = entries.iter_mut().find(|(k, _)| k == key) {
        e.1 = value;
    }
}

fn muenster_config(
    req: &ScaffoldRequest,
    manifest: &TemplateManifest,
    variant: &str,
    lang: &str,
    has_acknowledgements: bool,
) -> Vec<(String, Value)> {
    let p = &req.params;
    let degree = match variant {
        "bachelor" => "Bachelor of Science",
        "master" => "Master of Science",
        _ => match req.profile.degree {
            Some(Degree::Bachelor) => "Bachelor of Science",
            _ => "Master of Science",
        },
    };
    let mut fm = front_matter_defaults(manifest, lang);
    if variant == "expose" {
        for key in ["abstract", "toc", "declaration"] {
            set(&mut fm, key, Value::Bool(false));
        }
    }
    vec![
        ("variant".into(), s(variant)),
        ("lang".into(), s(lang)),
        ("title".into(), s(p.title.trim())),
        ("author".into(), opt(req.profile.name.as_deref())),
        ("email".into(), opt(req.profile.email.as_deref())),
        ("matric".into(), Value::None),
        ("degree".into(), s(degree)),
        ("supervisor".into(), Value::None),
        ("first-assessor".into(), Value::None),
        ("second-assessor".into(), Value::None),
        ("university".into(), s(manifest.university.clone().unwrap_or_else(|| "University of Münster".into()))),
        ("location".into(), s("Münster")),
        ("submission".into(), date(p.due)),
        ("logo".into(), Value::Auto),
        ("abstract".into(), Value::Code("include \"abstract.typ\"".into())),
        (
            "acknowledgements".into(),
            if has_acknowledgements { Value::Code("include \"acknowledgements.typ\"".into()) } else { Value::None },
        ),
        ("front-matter".into(), Value::Dict(fm)),
        ("body-font".into(), Value::Auto),
        ("body-size".into(), Value::Int(11)),
        ("citation-style".into(), s(default_citation_style(req, manifest, EngineKind::Typst))),
    ]
}

/// Plain Report and other templates following the same contract.
fn generic_config(
    req: &ScaffoldRequest,
    manifest: &TemplateManifest,
    lang: &str,
    has_abstract: bool,
) -> Vec<(String, Value)> {
    let p = &req.params;
    let mut fm = front_matter_defaults(manifest, lang);
    let long_form =
        matches!(p.kind, ProjectKind::MastersThesis | ProjectKind::BachelorsThesis | ProjectKind::PhdDissertation);
    set(&mut fm, "toc", Value::Bool(long_form));
    let kind = match (p.kind, lang) {
        (ProjectKind::MastersThesis, "de") => "Masterarbeit",
        (ProjectKind::BachelorsThesis, "de") => "Bachelorarbeit",
        (ProjectKind::PhdDissertation, "de") => "Dissertation",
        (ProjectKind::Paper, "de") => "Artikel",
        (ProjectKind::SeminarReport, "de") => "Seminararbeit",
        (ProjectKind::MastersThesis, _) => "Master's Thesis",
        (ProjectKind::BachelorsThesis, _) => "Bachelor's Thesis",
        (ProjectKind::PhdDissertation, _) => "PhD Dissertation",
        (ProjectKind::Paper, _) => "Paper",
        (ProjectKind::SeminarReport, _) => "Seminar Paper",
        (ProjectKind::Expose, _) => "Exposé",
    };
    vec![
        ("kind".into(), s(kind)),
        ("lang".into(), s(lang)),
        ("title".into(), s(p.title.trim())),
        ("subtitle".into(), Value::None),
        ("author".into(), opt(req.profile.name.as_deref())),
        ("email".into(), opt(req.profile.email.as_deref())),
        ("university".into(), opt(req.profile.university.as_deref())),
        ("submission".into(), date(p.due)),
        ("abstract".into(), if has_abstract { Value::Code("include \"abstract.typ\"".into()) } else { Value::None }),
        ("front-matter".into(), Value::Dict(fm)),
        ("body-font".into(), Value::Auto),
        ("body-size".into(), Value::Int(11)),
        ("citation-style".into(), s(default_citation_style(req, manifest, EngineKind::Typst))),
    ]
}

/// Template default style for a new project, overridden by a valid Settings choice.
fn default_citation_style<'a>(req: &'a ScaffoldRequest, manifest: &'a TemplateManifest, engine: EngineKind) -> &'a str {
    requested_style(req, manifest, engine)
        .or_else(|| manifest.typography.as_ref().and_then(|t| t.citation_styles.first().map(String::as_str)))
        .unwrap_or("ieee")
}

fn render_template_typ(manifest: &TemplateManifest, config: &[(String, Value)]) -> String {
    format!(
        "// Template settings for this project: one `config` dictionary.\n\
         // Edited by Document Settings (or by hand); `main.typ` applies it.\n\
         // Template: {name} {version}{unofficial}\n\
         #import {spec}: thesis\n\n\
         #let config = {dict}\n",
        name = manifest.name,
        version = manifest.version,
        unofficial = if manifest.unofficial { " (unofficial)" } else { "" },
        spec = typst_string(&tw_package_spec(&manifest.id, &manifest.version)),
        dict = Value::Dict(config.to_vec()).render(0),
    )
}

fn render_main_typ(chapters: &[(String, String)], bibliography: bool) -> String {
    let mut out = String::from("#import \"template.typ\": config, thesis\n#show: thesis.with(..config)\n\n");
    for (file, _) in chapters {
        out.push_str(&format!("#include {}\n", typst_string(file)));
    }
    if bibliography {
        out.push_str("\n#bibliography(\"refs.bib\")\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tw_core::project::EngineKind;

    fn req(kind: ProjectKind, template: &str, variant: Option<&str>, language: Language) -> ScaffoldRequest {
        ScaffoldRequest {
            params: CreateProjectParams {
                title: "When to Retrieve: \"Adaptive\" Retrieval\\Grounding".into(),
                kind,
                engine: EngineKind::Typst,
                template_id: template.into(),
                template_variant: variant.map(Into::into),
                field: Some("Computer Science".into()),
                due: NaiveDate::from_ymd_opt(2027, 2, 14),
                language,
                location: None,
                github: None,
                citation_style: None,
                body_font: None,
                body_size: None,
                parts: None,
                page_limit: None,
                abstract_languages: None,
            },
            profile: Profile {
                name: Some("Lena Hoffmann".into()),
                university: Some("University of Münster".into()),
                degree: Some(Degree::Master),
                email: Some("lena@uni-muenster.de".into()),
                ..Default::default()
            },
            components_dir: PathBuf::from("/nonexistent-components"),
            citation_style: None,
            own_style: None,
        }
}

    fn file<'a>(s: &'a Scaffold, path: &str) -> &'a str {
        let f = s.files.iter().find(|f| f.path == Path::new(path)).unwrap_or_else(|| panic!("{path} missing"));
        std::str::from_utf8(&f.contents).unwrap()
    }

    #[test]
    fn muenster_master_scaffold() {
        let s =
            scaffold_project(&req(ProjectKind::MastersThesis, "uni-ms-thesis", Some("master"), Language::En)).unwrap();
        assert_eq!(s.template_version, "0.1.0+tw.2");
        assert_eq!(s.engine_version, DEFAULT_TYPST_VERSION);
        assert_eq!(s.chapters.len(), 6);
        assert_eq!(s.chapters[0], ("chapters/01-introduction.typ".into(), "Introduction".into()));
        let t = file(&s, "template.typ");
        assert_eq!(t.matches("#import \"@tw/uni-ms-thesis:0.1.0\": thesis").count(), 1);
        assert_eq!(t.matches("#let config = (").count(), 1);
        assert_eq!(t.matches("#let ").count(), 1, "exactly one binding");
        assert!(t.contains("  variant: \"master\",\n"));
        assert!(t.contains("  title: \"When to Retrieve: \\\"Adaptive\\\" Retrieval\\\\Grounding\",\n"));
        assert!(t.contains("  degree: \"Master of Science\",\n"));
        assert!(t.contains("  submission: datetime(year: 2027, month: 2, day: 14),\n"));
        assert!(t.contains("  author: \"Lena Hoffmann\",\n"));
        assert!(t.contains("    declaration: true,\n"));
        assert!(
            t.contains("    abstract: true,\n    abstract-languages: (\"en\",),\n    toc: true,\n    toc-depth: 2,\n")
        );
        assert!(t.contains(
            "  ),\n  parts-before: (\"abstract\", \"toc\", \"list-of-figures\", \"list-of-tables\", \"acknowledgements\"),\n  parts-after: (\"bibliography\", \"appendix\", \"declaration\"),\n  body-font: auto,\n"
        ));
        let doc = crate::config::parse_config(t).unwrap();
        let m = crate::embedded::manifest("uni-ms-thesis").unwrap();
        assert_eq!(crate::parts::layout(&m, Some(&doc)), crate::parts::normalize(&m, &[], &[]));
        let m = file(&s, "main.typ");
        assert!(m.contains("#bibliography(\"refs.bib\")\n"), "style comes from config.citation-style");
        assert!(m.contains("#show: thesis.with(..config)"));
        assert!(m.contains("#include \"chapters/06-conclusion.typ\""));
        assert!(m.contains("#bibliography(\"refs.bib\")"));
        for f in ["abstract.typ", "acknowledgements.typ", "refs.bib", "figures/.gitkeep"] {
            file(&s, f);
        }
        assert!(file(&s, "chapters/01-introduction.typ").starts_with("= Introduction"));
    }

    #[test]
    fn muenster_bachelor_scaffold_german() {
        let s = scaffold_project(&req(ProjectKind::BachelorsThesis, "uni-ms-thesis", None, Language::De)).unwrap();
        let t = file(&s, "template.typ");
        assert!(t.contains("  variant: \"bachelor\",\n"));
        assert!(t.contains("  lang: \"de\",\n"));
        assert!(t.contains("  degree: \"Bachelor of Science\",\n"));
        assert_eq!(s.chapters[0].1, "Einleitung");
        assert!(file(&s, "chapters/01-introduction.typ").starts_with("= Einleitung"));
        assert!(file(&s, "abstract.typ").contains("Zusammenfassung"));
    }

    #[test]
    fn muenster_expose_scaffold() {
        let s = scaffold_project(&req(ProjectKind::Expose, "uni-ms-thesis", Some("expose"), Language::En)).unwrap();
        let t = file(&s, "template.typ");
        assert!(t.contains("  variant: \"expose\",\n"));
        assert!(t.contains("    toc: false,\n") && t.contains("    declaration: false,\n"));
        let files: Vec<_> = s.chapters.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(
            files,
            [
                "chapters/01-motivation.typ",
                "chapters/02-research-question.typ",
                "chapters/03-related-work.typ",
                "chapters/04-approach.typ",
                "chapters/05-timeline.typ"
            ]
        );
    }

    #[test]
    fn plain_report_scaffold() {
        let s = scaffold_project(&req(ProjectKind::Paper, "plain-report", None, Language::En)).unwrap();
        assert_eq!(s.template_version, "1.0.0");
        let t = file(&s, "template.typ");
        assert!(t.contains("#import \"@tw/plain-report:1.0.0\": thesis"));
        assert!(t.contains("  kind: \"Paper\",\n") && t.contains("    toc: false,\n"));
        assert!(t.contains("  parts-after: (\"bibliography\", \"appendix\"),\n"));
        assert_eq!(s.chapters.len(), 3);
    }

    #[test]
    fn rejects_unknown_template_and_variant() {
        assert!(scaffold_project(&req(ProjectKind::Paper, "nope", None, Language::En)).is_err());
        assert!(scaffold_project(&req(ProjectKind::Paper, "uni-ms-thesis", Some("phd"), Language::En)).is_err());
    }

    #[test]
    fn latex_thesis_scaffold_writes_settings_and_chapters() {
        let mut r = req(ProjectKind::MastersThesis, "latex-thesis", Some("master"), Language::En);
        r.params.engine = EngineKind::Latex;
        let s = scaffold_project(&r).unwrap();
        assert_eq!(s.main, "main.tex");
        assert_eq!(s.engine_version, DEFAULT_TEX_VERSION);
        assert_eq!(
            s.latex,
            Some(LatexSpec { compiler: LatexCompiler::Lualatex, bibliography: BibTool::Biber, shell_escape: false })
        );
        assert_eq!(s.chapters.len(), 3);
        let main = file(&s, "main.tex");
        assert!(main.contains("\\include{chapters/01-introduction}"));
        assert!(main.contains("\\include{chapters/03-conclusion}"));
        assert!(!main.contains("% tw-chapters"));
        let settings = file(&s, "settings.tex");
        assert!(
            settings.contains("\\twset{title}{When to Retrieve: \"Adaptive\" Retrieval\\textbackslash{}Grounding}")
        );
        assert!(settings.contains("\\twset{author}{Lena Hoffmann}"));
        assert!(settings.contains("\\twset{date}{2027-02-14}"));
        assert!(settings.contains("\\twset{lang}{english}"));
        assert!(settings.contains("\\twset{kind}{Master's Thesis}"));
        assert!(
            settings.contains("\\twset{parts-before}{abstract,toc,list-of-figures,list-of-tables,acknowledgements}")
        );
        assert!(settings.contains("\\twset{parts-after}{bibliography,appendix,declaration}"));
        assert!(settings.contains("\\twset{part-abstract}{true}"));
        assert!(settings.contains("\\twset{body-font}{Libertinus Serif}"));
        assert!(settings.contains("\\twset{citation-style}{authoryear}"));
        assert!(file(&s, "chapters/01-introduction.tex").starts_with("\\chapter{Introduction}"));
        assert!(file(&s, "refs.bib").contains("@"));
        file(&s, "figures/.gitkeep");
        // Typst files were not generated.
        assert!(!s.files.iter().any(|f| f.path == Path::new("template.typ")));
    }

    #[test]
    fn latex_thesis_scaffold_is_german_and_letter_macros() {
        let mut r = req(ProjectKind::BachelorsThesis, "latex-thesis", None, Language::De);
        r.params.engine = EngineKind::Latex;
        let s = scaffold_project(&r).unwrap();
        assert!(file(&s, "settings.tex").contains("\\twset{lang}{ngerman}"));
        assert!(file(&s, "settings.tex").contains("\\twset{kind}{Bachelorarbeit}"));
        assert!(file(&s, "chapters/01-introduction.tex").starts_with("\\chapter{Einleitung}"));
    }

    #[test]
    fn latex_paper_templates_patch_command_macros() {
        for id in ["acl-paper", "ieee-conference", "latex-blank"] {
            let mut r = req(ProjectKind::Paper, id, None, Language::En);
            r.params.engine = EngineKind::Latex;
            let s = scaffold_project(&r).unwrap();
            let main = file(&s, "main.tex");
            assert!(main.contains("\\title{When to Retrieve"), "{id}: {main}");
            assert!(main.contains("\\author{Lena Hoffmann}"), "{id}");
            assert!(!s.latex.as_ref().unwrap().shell_escape);
            assert!(!s.files.iter().any(|f| f.path == Path::new("settings.tex")) || id == "acl-paper");
        }
    }

    fn scaffold_hash(s: &Scaffold) -> u64 {
        let mut h = 1469598103934665603u64;
        for f in &s.files {
            for b in f.path.to_string_lossy().as_bytes().iter().chain(&[0]).chain(f.contents.iter()) {
                h ^= u64::from(*b);
                h = h.wrapping_mul(1099511628211);
            }
        }
        h
    }

    #[test]
    fn default_project_is_byte_identical_to_0_9_0() {
        // Hashes captured before Issue 11 changed scaffold.rs.
        let a =
            scaffold_project(&req(ProjectKind::MastersThesis, "uni-ms-thesis", Some("master"), Language::En)).unwrap();
        let b = scaffold_project(&req(ProjectKind::Paper, "plain-report", None, Language::En)).unwrap();
        let mut r = req(ProjectKind::MastersThesis, "latex-thesis", Some("master"), Language::En);
        r.params.engine = EngineKind::Latex;
        let c = scaffold_project(&r).unwrap();
        assert_eq!(scaffold_hash(&a), 12069280384884877403);
        assert_eq!(scaffold_hash(&b), 1365352378629888595);
        // `c` differs only in `twthesis.sty` (new LaTeX styles; rendered default documents match 0.9.0).
        assert_eq!(scaffold_hash(&c), 6739156748922677191);
    }

    #[test]
    fn settings_style_changes_new_projects_when_the_engine_can_do_it() {
        let mut r = req(ProjectKind::Paper, "plain-report", None, Language::En);
        r.citation_style = Some("apa".into());
        let s = scaffold_project(&r).unwrap();
        assert!(file(&s, "template.typ").contains("  citation-style: \"apa\",\n"));
        r.citation_style = Some("authoryear".into());
        let s = scaffold_project(&r).unwrap();
        assert!(file(&s, "template.typ").contains("  citation-style: \"ieee\",\n"), "Typst cannot do authoryear");
        r.citation_style = Some("mla".into());
        let s = scaffold_project(&r).unwrap();
        assert!(file(&s, "template.typ").contains("  citation-style: path(\"styles/mla.csl\"),\n"));
        assert_eq!(file(&s, "styles/mla.csl"), crate::MLA_CSL);
        r.citation_style = Some("nope".into());
        let s = scaffold_project(&r).unwrap();
        assert!(file(&s, "template.typ").contains("  citation-style: \"ieee\",\n"));

        let mut l = req(ProjectKind::MastersThesis, "latex-thesis", Some("master"), Language::En);
        l.params.engine = EngineKind::Latex;
        l.citation_style = Some("numeric".into());
        let s = scaffold_project(&l).unwrap();
        assert!(file(&s, "settings.tex").contains("\\twset{citation-style}{numeric}"));
        l.citation_style = Some("authoryear".into());
        let s = scaffold_project(&l).unwrap();
        assert!(file(&s, "settings.tex").contains("\\twset{citation-style}{authoryear}"));
        // Any biblatex style works in LaTeX; its package is installed on first use.
        l.citation_style = Some("apa".into());
        let s = scaffold_project(&l).unwrap();
        assert!(file(&s, "settings.tex").contains("\\twset{citation-style}{apa}"));
        l.citation_style = Some("ieee".into());
        let s = scaffold_project(&l).unwrap();
        assert!(file(&s, "settings.tex").contains("\\twset{citation-style}{ieee}"));
        l.citation_style = Some("mla".into());
        let s = scaffold_project(&l).unwrap();
        assert!(file(&s, "settings.tex").contains("\\twset{citation-style}{mla}"));
        l.citation_style = Some("chicago-author-date".into());
        let s = scaffold_project(&l).unwrap();
        assert!(file(&s, "settings.tex").contains("\\twset{citation-style}{chicago-authordate}"));
        l.citation_style = Some("harvard-cite-them-right".into());
        let s = scaffold_project(&l).unwrap();
        assert!(file(&s, "settings.tex").contains("\\twset{citation-style}{authoryear}"), "LaTeX cannot do Harvard");
    }

    #[test]
    fn string_escaping() {
        assert_eq!(typst_string("a\"b\\c\nd\u{1}"), "\"a\\\"b\\\\c\\nd\\u{1}\"");
    }

    #[test]
    fn engine_version_from_components() {
        let t = tempfile::tempdir().unwrap();
        for v in ["0.15.1", "0.16.0"] {
            let d = t.path().join("typst-engine").join(v);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(tw_core::product::ENGINE_FILE), b"").unwrap();
        }
        std::fs::create_dir_all(t.path().join("typst-engine/0.99.0")).unwrap();
        assert_eq!(installed_engine_version(t.path()).as_deref(), Some("0.16.0"));
    }

    #[test]
    fn typst_create_options_write_style_font_parts_and_languages() {
        let mut r = req(ProjectKind::MastersThesis, "uni-ms-thesis", Some("master"), Language::En);
        r.params.citation_style = Some("apa".into());
        r.params.body_font = Some("Libertinus Serif".into());
        r.params.body_size = Some(12.0);
        r.params.parts =
            Some(["abstract", "toc", "list-of-figures", "bibliography", "appendix"].map(String::from).to_vec());
        r.params.abstract_languages = Some(vec!["en".into(), "de".into()]);
        r.params.page_limit = Some(80);
        let s = scaffold_project(&r).unwrap();
        let t = file(&s, "template.typ");
        assert!(t.contains("  citation-style: \"apa\",\n"));
        assert!(t.contains("  body-font: \"Libertinus Serif\",\n"));
        assert!(t.contains("  body-size: 12,\n"));
        assert!(t.contains(
            "  abstract: (\n    en: include \"abstract.typ\",\n    de: include \"abstract-de.typ\",\n  ),\n"
        ));
        assert!(t.contains("    abstract-languages: (\"en\", \"de\"),\n"));
        assert!(t.contains("    list-of-figures: true,\n"));
        assert!(t.contains("    list-of-tables: false,\n"));
        assert!(t.contains("    declaration: false,\n"));
        assert!(t.contains("    appendix: true,\n"));
        assert!(t.contains("  appendix: include \"appendix.typ\",\n"));
        assert!(file(&s, "abstract-de.typ").contains("Zusammenfassung"));
        file(&s, "appendix.typ");
        // Code is valid Typst and the part order still includes every part.
        let doc = crate::config::parse_config(t).unwrap();
        let m = crate::embedded::manifest("uni-ms-thesis").unwrap();
        assert_eq!(crate::parts::layout(&m, Some(&doc)), crate::parts::normalize(&m, &[], &[]));
    }

    #[test]
    fn english_and_german_is_main_english_plus_german_abstract() {
        let r = req(ProjectKind::MastersThesis, "uni-ms-thesis", Some("master"), Language::EnDe);
        let s = scaffold_project(&r).unwrap();
        let t = file(&s, "template.typ");
        assert!(t.contains("  lang: \"en\",\n"));
        assert!(t.contains("    abstract-languages: (\"en\", \"de\"),\n"));
        assert!(t.contains(
            "  abstract: (\n    en: include \"abstract.typ\",\n    de: include \"abstract-de.typ\",\n  ),\n"
        ));
        assert!(file(&s, "abstract.typ").contains("Abstract"));
        assert!(file(&s, "abstract-de.typ").contains("Zusammenfassung"));

        // Templates without the option keep the old EnDe = English behavior.
        let plain_en = scaffold_project(&req(ProjectKind::Paper, "plain-report", None, Language::En)).unwrap();
        let plain_ende = scaffold_project(&req(ProjectKind::Paper, "plain-report", None, Language::EnDe)).unwrap();
        assert_eq!(plain_en.files, plain_ende.files);
    }

    #[test]
    fn latex_create_options_write_style_font_size_and_parts() {
        let mut r = req(ProjectKind::MastersThesis, "latex-thesis", Some("master"), Language::En);
        r.params.engine = EngineKind::Latex;
        r.params.citation_style = Some("numeric".into());
        r.params.body_font = Some("Latin Modern Roman".into());
        r.params.body_size = Some(12.0);
        r.params.parts = Some(vec!["abstract".into(), "bibliography".into(), "declaration".into()]);
        let s = scaffold_project(&r).unwrap();
        let settings = file(&s, "settings.tex");
        assert!(settings.contains("\\twset{body-font}{Latin Modern Roman}"));
        assert!(settings.contains("\\twset{body-size}{12}"));
        assert!(settings.contains("\\twset{citation-style}{numeric}"));
        assert!(settings.contains("\\twset{part-abstract}{true}"));
        assert!(settings.contains("\\twset{part-toc}{false}"));
        assert!(settings.contains("\\twset{part-declaration}{true}"));
        assert!(settings.contains("\\twset{part-appendix}{false}"));
        // LaTeX keeps the single abstract in the main language for "English & German".
        let ende = {
            let mut r2 = r.clone();
            r2.params.language = Language::EnDe;
            scaffold_project(&r2).unwrap()
        };
        assert!(file(&ende, "settings.tex").contains("\\twset{lang}{english}"));
    }

    #[test]
    fn create_options_refuse_what_the_template_cannot_do() {
        let mut r = req(ProjectKind::MastersThesis, "uni-ms-thesis", Some("master"), Language::En);
        r.params.citation_style = Some("nope".into());
        assert!(scaffold_project(&r).unwrap_err().message.contains("Unknown citation style"));

        let mut r = req(ProjectKind::MastersThesis, "uni-ms-thesis", Some("master"), Language::En);
        r.params.citation_style = Some("numeric".into());
        assert!(scaffold_project(&r).unwrap_err().message.contains("can't use Numbers with Typst"));

        let mut r = req(ProjectKind::MastersThesis, "uni-ms-thesis", Some("master"), Language::En);
        r.params.parts = Some(vec!["no-such-part".into()]);
        assert!(scaffold_project(&r).unwrap_err().message.contains("has no document part"));

        let mut r = req(ProjectKind::MastersThesis, "uni-ms-thesis", Some("master"), Language::En);
        r.params.body_size = Some(99.0);
        assert!(scaffold_project(&r).unwrap_err().message.contains("between 6 and 24"));

        let mut r = req(ProjectKind::Paper, "acl-paper", None, Language::En);
        r.params.engine = EngineKind::Latex;
        r.params.body_font = Some("Libertinus Serif".into());
        assert!(scaffold_project(&r).unwrap_err().message.contains("doesn't support choosing a body font"));

        let mut r = req(ProjectKind::Paper, "acl-paper", None, Language::En);
        r.params.engine = EngineKind::Latex;
        r.params.citation_style = Some("apa".into());
        assert!(scaffold_project(&r).unwrap_err().message.contains("can't be changed"));

        let mut r = req(ProjectKind::Paper, "acl-paper", None, Language::En);
        r.params.engine = EngineKind::Latex;
        r.params.parts = Some(vec!["abstract".into()]);
        assert!(scaffold_project(&r).unwrap_err().message.contains("has no document parts"));

        let mut r = req(ProjectKind::Paper, "plain-report", None, Language::En);
        r.params.abstract_languages = Some(vec!["de".into()]);
        assert!(scaffold_project(&r).unwrap_err().message.contains("doesn't support abstract languages"));

        let mut r = req(ProjectKind::MastersThesis, "latex-thesis", Some("master"), Language::En);
        r.params.engine = EngineKind::Latex;
        r.params.abstract_languages = Some(vec!["en".into(), "de".into()]);
        assert!(scaffold_project(&r).unwrap_err().message.contains("doesn't support abstract languages"));

        let mut r = req(ProjectKind::Paper, "plain-report", None, Language::En);
        r.params.page_limit = Some(0);
        assert!(scaffold_project(&r).unwrap_err().message.contains("Page limit"));
    }
}
