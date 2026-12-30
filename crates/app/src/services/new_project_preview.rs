//! New Project sample pages (Issue 11 §8, N4).
//!
//! Turns the current choices (the same `CreateProjectParams` that create the
//! project) into a sample document whose pages the UI can scroll and zoom:
//! - Typst with engine and template installed: scaffold with sample text into a
//!   scratch folder, compile with one warm engine, all pages as SVG.
//! - LaTeX with TeX installed: the same with a TeX build. It takes seconds, so
//!   the first answer is the ready-made document and `build` asks for the real one.
//! - Otherwise: the ready-made document shipped with the template (a PDF).
//!
//! Newest request wins. Pages are served by content hash
//! (`twpreview://new-project/…`) from the last few answers, so the old picture
//! stays valid until the new one is on screen. Scratch files go away on close and
//! at the next start after a crash.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};

use engine_host::protocol::{DocumentInfo, LocalPackage, MarkerKind, PackageNamespace, RenderFormat, RenderedFormat};
use engine_host::{EngineConfig, EngineHost, OpenProject, PageMeta, Request, Response};
use latex_host::{LatexConfig, LatexHost};
use templates::{Scaffold, ScaffoldRequest, TemplateManifest};
use tokio::sync::{Mutex, oneshot};
use tokio::task::JoinHandle;
use tw_core::profile::Profile;
use tw_core::project::{CreateProjectParams, EngineKind};
use tw_core::{AppError, AppResult};

use crate::commands::engine::{PageInfo, hash_hex};
use crate::commands::new_project::{NewProjectPreview, NewProjectPreviewMark, NewProjectPreviewReason};
use crate::services::new_project_sample;
use crate::services::write::engine::RenderedPage;
use crate::state::AppState;

const SCRATCH_DIR: &str = "new-project-preview";
/// Answers whose pages stay available: the one on screen, the next one, one in between.
const KEPT_ANSWERS: usize = 3;
/// A sample document has 5 to 15 pages; an imported template may be a whole book.
const MAX_PAGES: usize = 40;

struct WarmEngine {
    bin: PathBuf,
    host: Arc<EngineHost>,
}

#[derive(Default)]
struct Inner {
    task: Option<JoinHandle<()>>,
    engine: Option<WarmEngine>,
    /// The TeX build of the current task, to stop its processes.
    tex: Option<Arc<LatexHost>>,
    /// The choices whose quick TeX pass was already shown: their next build is the full one.
    tex_draft: Option<String>,
}

/// Where one page's picture comes from.
#[derive(Clone)]
enum PageSource {
    Image {
        png: bool,
        bytes: Arc<Vec<u8>>,
    },
    /// Rendered on demand at the requested scale.
    Pdf {
        file: Arc<PdfFile>,
        page: u32,
    },
}

/// A PDF in the scratch folder; removed with its last page.
struct PdfFile(PathBuf);

impl Drop for PdfFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The pages of one sample document.
struct Document {
    pages: Vec<(PageMeta, PageSource)>,
    marks: Vec<NewProjectPreviewMark>,
}

/// Per-app preview state (one warm engine, one current task).
pub struct PreviewState {
    cache_dir: PathBuf,
    next_id: AtomicU64,
    request_lock: Mutex<()>,
    inner: Mutex<Inner>,
    pages: StdMutex<VecDeque<HashMap<u128, PageSource>>>,
}

impl PreviewState {
    /// Removes scratch folders left behind by a crashed previous run.
    pub fn new(cache_dir: PathBuf) -> Self {
        cleanup_scratch(&cache_dir);
        Self {
            cache_dir,
            next_id: AtomicU64::new(1),
            request_lock: Mutex::new(()),
            inner: Mutex::new(Inner::default()),
            pages: StdMutex::default(),
        }
    }

    async fn engine(&self, bin: PathBuf) -> Arc<EngineHost> {
        {
            let inner = self.inner.lock().await;
            if let Some(warm) = &inner.engine
                && warm.bin == bin
            {
                return warm.host.clone();
            }
        }
        let old = self.inner.lock().await.engine.take();
        if let Some(old) = old {
            old.host.shutdown().await;
        }
        let host = Arc::new(EngineHost::new(EngineConfig::new(bin.clone())));
        host.start_idle_monitor();
        let mut inner = self.inner.lock().await;
        if let Some(warm) = &inner.engine
            && warm.bin == bin
        {
            let existing = warm.host.clone();
            drop(inner);
            host.shutdown().await;
            return existing;
        }
        inner.engine = Some(WarmEngine { bin, host: host.clone() });
        host
    }

    /// Stop the current request with its TeX processes.
    async fn stop_task(&self) {
        let (task, tex) = {
            let mut inner = self.inner.lock().await;
            (inner.task.take(), inner.tex.take())
        };
        if let Some(tex) = tex {
            tex.shutdown().await;
        }
        if let Some(task) = task {
            task.abort();
            let _ = task.await;
        }
    }

    async fn close(&self) {
        let _request = self.request_lock.lock().await;
        self.stop_task().await;
        let engine = self.inner.lock().await.engine.take();
        if let Some(engine) = engine {
            engine.host.shutdown().await;
        }
        self.pages.lock().expect("preview pages lock").clear();
        let _ = std::fs::remove_dir_all(scratch_root(&self.cache_dir));
    }

    /// Keep the document's pages for `twpreview://new-project/…` and describe them.
    fn show(&self, document: Document) -> (Vec<PageInfo>, Vec<NewProjectPreviewMark>) {
        let infos = document
            .pages
            .iter()
            .map(|(m, _)| PageInfo { hash: hash_hex(m.hash), width_pt: m.width_pt, height_pt: m.height_pt })
            .collect();
        let sources: HashMap<u128, PageSource> =
            document.pages.into_iter().map(|(m, source)| (m.hash, source)).collect();
        let mut kept = self.pages.lock().expect("preview pages lock");
        // The same document again (ready-made pages before every LaTeX build) must not push out the pages on screen.
        kept.retain(|old| old.len() != sources.len() || !old.keys().all(|hash| sources.contains_key(hash)));
        kept.push_back(sources);
        while kept.len() > KEPT_ANSWERS {
            kept.pop_front();
        }
        (infos, document.marks)
    }

    fn scratch_file(&self, name: &str) -> AppResult<PathBuf> {
        let root = scratch_root(&self.cache_dir);
        std::fs::create_dir_all(&root)?;
        Ok(root.join(format!("{}-{}-{name}", std::process::id(), self.next_id.fetch_add(1, Ordering::SeqCst))))
    }
}

/// Runs one preview for the app state (called by the command).
pub async fn preview(state: &AppState, params: CreateProjectParams, build: bool) -> AppResult<NewProjectPreview> {
    let ctx = Ctx::from_state(state);
    state.new_project_preview.clone().preview(ctx, params, build).await
}

/// One page picture by content hash; `scale` (px per pt) only matters for PDF pages.
pub async fn page(state: &AppState, hash: u128, scale: f32) -> Option<RenderedPage> {
    let source = {
        let kept = state.new_project_preview.pages.lock().expect("preview pages lock");
        kept.iter().rev().find_map(|pages| pages.get(&hash).cloned())?
    };
    match source {
        PageSource::Image { png, bytes } => Some(RenderedPage { png, bytes }),
        PageSource::Pdf { file, page } => {
            let png = crate::services::blocking(move || {
                pdf::PdfEngine::global().render_page(&file.0, page, scale, pdf::Priority::Visible)
            })
            .await
            .inspect_err(|e| tracing::warn!(error = %e, page, "New Project page did not render"))
            .ok()?;
            Some(RenderedPage { png: true, bytes: Arc::new(png) })
        }
    }
}

/// Stops the engines and cleans the scratch folder.
pub async fn close(state: &AppState) -> AppResult<()> {
    state.new_project_preview.close().await;
    Ok(())
}

/// Remove every leftover scratch folder (startup, after a crash).
pub fn cleanup_scratch(cache_dir: &Path) {
    let root = scratch_root(cache_dir);
    if root.exists()
        && let Err(e) = std::fs::remove_dir_all(&root)
    {
        tracing::warn!(error = %e, path = %root.display(), "could not clean New Project scratch folders");
    }
}

fn scratch_root(cache_dir: &Path) -> PathBuf {
    cache_dir.join(SCRATCH_DIR)
}

#[derive(Clone)]
struct Ctx {
    components_dir: PathBuf,
    components: Arc<components::ComponentsManager>,
    system_fonts: bool,
    system_tex: Option<PathBuf>,
    profile: Profile,
    default_style: Option<String>,
}

impl Ctx {
    fn from_state(state: &AppState) -> Self {
        let settings = state.settings();
        Self {
            components_dir: state.paths.components.clone(),
            components: state.components.clone(),
            system_fonts: settings.editor.use_system_fonts,
            system_tex: settings.latex.use_system,
            profile: state.profile(),
            default_style: settings.citations.default_style,
        }
    }
}

impl PreviewState {
    async fn preview(
        self: &Arc<Self>,
        ctx: Ctx,
        params: CreateProjectParams,
        build: bool,
    ) -> AppResult<NewProjectPreview> {
        let _replace = self.request_lock.lock().await;
        self.stop_task().await;
        let (tx, rx) = oneshot::channel();
        let this = self.clone();
        let handle = tokio::spawn(async move {
            let result = this.render(ctx, params, build).await;
            let _ = tx.send(result);
        });
        self.inner.lock().await.task = Some(handle);
        drop(_replace);
        rx.await.unwrap_or_else(|_| Err(AppError::cancelled()))
    }

    async fn render(
        self: &Arc<Self>,
        ctx: Ctx,
        params: CreateProjectParams,
        build: bool,
    ) -> AppResult<NewProjectPreview> {
        let (manifest, _) =
            templates::registry::manifest(&ctx.components_dir, &params.template_id).ok_or_else(|| {
                AppError::not_found(format!("Template {} is not installed", params.template_id))
                    .with_detail(tw_core::project::code::TEMPLATE_MISSING)
            })?;
        // Font planning (folder / system scans) and scaffolding are disk work:
        // keep them off the async thread. A typical font answers without any scan.
        let (components, profile, components_dir, default_style) =
            (ctx.components.clone(), ctx.profile.clone(), ctx.components_dir.clone(), ctx.default_style.clone());
        let manifest_for_font = manifest.clone();
        let (params, scaffold, font) = crate::services::blocking(move || {
            let mut params = params;
            let font = crate::services::fonts::plan_for_create(&components, &manifest_for_font, &mut params)?;
            let own_style = crate::services::citation_style::prepare_own_style(&mut params)?;
            let req = ScaffoldRequest {
                params: params.clone(),
                profile,
                components_dir,
                citation_style: default_style,
                own_style,
            };
            let mut scaffold = templates::scaffold_project(&req)?;
            if let Some(plan) = &font {
                crate::services::fonts::apply_to_scaffold(&mut scaffold, plan, &manifest_for_font);
            }
            let style = scaffold_style(&scaffold);
            new_project_sample::apply(&mut scaffold, manifest_for_font.engine, params.language, &style);
            Ok((params, scaffold, font))
        })
        .await?;
        let missing_faces = font.as_ref().map(|p| p.missing_faces.clone()).unwrap_or_default();
        let variant = selected_variant(&manifest, &params)?;
        let latex = params.engine == EngineKind::Latex || manifest.engine == EngineKind::Latex;

        let mut building = false;
        let built = if latex {
            let dist = crate::services::latex::resolve_distribution(
                &ctx.components_dir,
                crate::services::latex::PINNED_VERSION,
                ctx.system_tex.as_deref(),
            );
            match dist {
                Some(dist) if build => match self.render_latex(&ctx, &params, &scaffold, dist).await {
                    Ok((document, draft)) => {
                        building = draft;
                        Ok(document)
                    }
                    Err(e) => Err(Some(e)),
                },
                dist => {
                    building = dist.is_some();
                    Err(None)
                }
            }
            .map_err(|e| (NewProjectPreviewReason::Latex, e))
        } else {
            let installed = templates::registry::latest_installed(&ctx.components_dir, &params.template_id).is_some();
            let bin = engine_host::engine_binary_path(&ctx.components_dir, &scaffold.engine_version);
            if !installed {
                Err((NewProjectPreviewReason::TemplateMissing, None))
            } else if !bin.is_file() {
                Err((NewProjectPreviewReason::EngineMissing, None))
            } else {
                self.render_typst(&ctx, &params, &scaffold, bin)
                    .await
                    .map_err(|e| (NewProjectPreviewReason::Failed, Some(e)))
            }
        };
        let (document, reason) = match built {
            Ok(document) => (document, None),
            Err((reason, error)) => {
                let reason = match error {
                    Some(e) => {
                        tracing::warn!(error = %e, detail = ?e.detail, template = %params.template_id, "New Project pages did not compile; using the ready-made ones");
                        NewProjectPreviewReason::Failed
                    }
                    None => reason,
                };
                (self.ready_made(&ctx, &params, &manifest, variant.as_deref()).await?, Some(reason))
            }
        };
        let (pages, marks) = self.show(document);
        Ok(NewProjectPreview { live: reason.is_none(), building, pages, marks, reason, missing_faces })
    }

    /// Write the sample project and open it in the warm engine (the folder lives as long as `Scratch`).
    async fn open_typst(
        &self,
        ctx: &Ctx,
        params: &CreateProjectParams,
        scaffold: &Scaffold,
        bin: PathBuf,
    ) -> AppResult<(Scratch, Arc<EngineHost>)> {
        let scratch = Scratch(self.scratch_file("typst")?);
        write_files(&scratch.0, scaffold)?;
        let open = OpenProject {
            root: scratch.0.clone(),
            main: scaffold.main.clone(),
            inputs: engine_host::default_inputs(),
            font_dirs: crate::services::fonts::project_font_dirs(&ctx.components, &scratch.0),
            system_fonts: ctx.system_fonts,
            package_cache: Some(ctx.components_dir.join("packages")),
            allow_package_downloads: false,
            local_packages: vec![LocalPackage {
                spec: templates::tw_package_spec(&params.template_id, &scaffold.template_version),
                path: templates::template_dir(&ctx.components_dir, &params.template_id, &scaffold.template_version),
            }],
            package_namespaces: vec![PackageNamespace {
                namespace: "tw".into(),
                dir: ctx.components_dir.join("templates"),
            }],
        };
        let host = self.engine(bin).await;
        host.call(Request::Open(open)).await?;
        Ok((scratch, host))
    }

    async fn render_typst(
        &self,
        ctx: &Ctx,
        params: &CreateProjectParams,
        scaffold: &Scaffold,
        bin: PathBuf,
    ) -> AppResult<Document> {
        let (_scratch, host) = self.open_typst(ctx, params, scaffold, bin).await?;
        let compiled = match host.call(Request::Compile { rev: 1 }).await? {
            Response::Compiled(c) => c,
            other => return Err(unexpected(&other)),
        };
        if !compiled.ok {
            return Err(compile_error(&compiled.diagnostics));
        }
        let info = match host.call(Request::DocumentInfo).await? {
            Response::DocumentInfo(info) => info,
            other => return Err(unexpected(&other)),
        };
        let shown = compiled.pages.len().min(MAX_PAGES);
        let request = Request::RenderPages {
            pages: (0..shown as u32).collect(),
            format: RenderFormat::Svg { fallback_scale: 2.0 },
        };
        let mut images: HashMap<u32, PageSource> = match host.call(request).await? {
            Response::Rendered(pages) => pages
                .into_iter()
                .map(|p| {
                    let png = matches!(p.format, RenderedFormat::Png);
                    (p.page, PageSource::Image { png, bytes: Arc::new(p.bytes) })
                })
                .collect(),
            other => return Err(unexpected(&other)),
        };
        let pages = compiled.pages[..shown]
            .iter()
            .enumerate()
            .map(|(i, meta)| {
                let source = images.remove(&(i as u32)).ok_or_else(|| AppError::engine("A page was not rendered"))?;
                Ok((*meta, source))
            })
            .collect::<AppResult<Vec<_>>>()?;
        Ok(Document { marks: marks_of(&info, pages.len()), pages })
    }

    async fn render_latex(
        &self,
        ctx: &Ctx,
        params: &CreateProjectParams,
        scaffold: &Scaffold,
        dist: latex_host::dist::Distribution,
    ) -> AppResult<(Document, bool)> {
        let spec = scaffold.latex.ok_or_else(|| AppError::invalid("The template has no LaTeX settings"))?;
        // One folder per template: with the helper files of the last build one quick pass
        // shows the next font; the full build follows on the next request.
        let variant = params.template_variant.as_deref().unwrap_or("default");
        let root = scratch_root(&self.cache_dir).join(format!("tex-{}-{variant}", params.template_id));
        let build_dir = root.join(".thesis/build");
        let reused = build_dir.join(Path::new(&scaffold.main).with_extension("aux")).is_file();
        let draft = {
            let choices = Some(format!("{params:?}"));
            let mut inner = self.inner.lock().await;
            let shown = std::mem::replace(&mut inner.tex_draft, choices.clone());
            reused && shown != choices
        };
        let mut config = LatexConfig::new(Some(dist), spec, ctx.components_dir.clone());
        // A preview never downloads anything by itself.
        config.auto_install = false;
        config.font_dirs = crate::services::fonts::project_font_dirs(&ctx.components, &root);
        let host = Arc::new(LatexHost::new(config));
        self.inner.lock().await.tex = Some(host.clone());
        let open = async || {
            write_files(&root, scaffold)?;
            host.call(Request::Open(OpenProject {
                root: root.clone(),
                main: scaffold.main.clone(),
                inputs: engine_host::default_inputs(),
                ..Default::default()
            }))
            .await?;
            Ok::<(), AppError>(())
        };
        open().await?;
        let result = if draft { host.compile_draft(1).await? } else { host.compile(1).await? };
        let mut compiled = result.ok_or_else(AppError::cancelled)?;
        if !compiled.ok && reused {
            // A build stopped by the next click can leave half-written helper files: start clean once.
            std::fs::remove_dir_all(&root)?;
            open().await?;
            compiled = host.compile(2).await?.ok_or_else(AppError::cancelled)?;
        }
        if !compiled.ok {
            let _ = std::fs::remove_dir_all(&root);
            return Err(compile_error(&compiled.diagnostics));
        }
        let built = build_dir.join(Path::new(&scaffold.main).with_extension("pdf"));
        let file = Arc::new(PdfFile(self.scratch_file("pages.pdf")?));
        std::fs::copy(&built, &file.0)?;
        let first_chapter = scaffold.chapters.first().map(|(_, title)| title.clone()).unwrap_or_default();
        let marks = {
            let file = file.clone();
            crate::services::blocking(move || {
                Ok(marks_by_heading(&pdf::PdfEngine::global().full_text(&file.0)?, &first_chapter))
            })
            .await?
        };
        Ok((Document { pages: pdf_pages(&file, &compiled.pages), marks }, draft))
    }

    /// The document shipped with the template; an imported template only has its picture.
    async fn ready_made(
        &self,
        ctx: &Ctx,
        params: &CreateProjectParams,
        manifest: &TemplateManifest,
        variant: Option<&str>,
    ) -> AppResult<Document> {
        let id = &params.template_id;
        if let Some((bytes, marks)) = templates::preview_document(id, variant) {
            let file = Arc::new(PdfFile(self.scratch_file("ready.pdf")?));
            std::fs::write(&file.0, bytes)?;
            let pages = {
                let file = file.clone();
                crate::services::blocking(move || document_pages(&file.0)).await?
            };
            let marks = marks.into_iter().map(|(key, page)| NewProjectPreviewMark { key, page }).collect();
            return Ok(Document { pages: pdf_pages(&file, &pages), marks });
        }
        let png = templates::preview_bytes(&ctx.components_dir, id, variant)
            .or_else(|| templates::preview_bytes(&ctx.components_dir, id, None))
            .ok_or_else(|| AppError::not_found(format!("{} has no preview picture", manifest.name)))?;
        // PNG header: width and height are big-endian at byte 16 and 20.
        let side =
            |at: usize| png.get(at..at + 4).and_then(|b| b.try_into().ok()).map(u32::from_be_bytes).filter(|v| *v > 0);
        let ratio = f64::from(side(20).unwrap_or(842)) / f64::from(side(16).unwrap_or(595));
        let (sha, _) = pdf::hash_bytes(&png);
        let meta = PageMeta {
            hash: u128::from_str_radix(sha.get(..32).unwrap_or_default(), 16).unwrap_or(1),
            width_pt: 595.28,
            height_pt: 595.28 * ratio,
        };
        let source = PageSource::Image { png: true, bytes: Arc::new(png) };
        Ok(Document { pages: vec![(meta, source)], marks: marks_of(&DocumentInfo::default(), 1) })
    }

    #[cfg(test)]
    pub(crate) async fn has_warm_engine(&self) -> bool {
        self.inner.lock().await.engine.is_some()
    }
}

fn unexpected(response: &Response) -> AppError {
    AppError::internal("Unexpected preview engine response").with_detail(format!("{response:?}"))
}

fn compile_error(diagnostics: &[engine_host::Diagnostic]) -> AppError {
    let messages: Vec<&str> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    AppError::engine("The preview did not compile").with_detail(messages.join("\n"))
}

/// Hash and size of every page of a PDF.
fn document_pages(path: &Path) -> AppResult<Vec<PageMeta>> {
    let engine = pdf::PdfEngine::global();
    let sizes = engine.info(path)?.pages;
    let hashes = engine.page_signatures(path)?;
    Ok(hashes
        .into_iter()
        .zip(sizes)
        .map(|(hash, size)| PageMeta { hash, width_pt: size.w.into(), height_pt: size.h.into() })
        .collect())
}

fn pdf_pages(file: &Arc<PdfFile>, pages: &[PageMeta]) -> Vec<(PageMeta, PageSource)> {
    let source = |page| PageSource::Pdf { file: file.clone(), page: page as u32 };
    pages.iter().take(MAX_PAGES).enumerate().map(|(i, meta)| (*meta, source(i))).collect()
}

/// Title page, contents, first chapter and the switched-on parts, by page.
fn marks_of(info: &DocumentInfo, pages: usize) -> Vec<NewProjectPreviewMark> {
    let mut marks: Vec<NewProjectPreviewMark> = Vec::new();
    let mut add = |key: &str, page: u32| {
        if (page as usize) < pages && !marks.iter().any(|m| m.key == key) {
            marks.push(NewProjectPreviewMark { key: key.into(), page });
        }
    };
    add("title", 0);
    let parts = || info.markers.iter().filter(|m| m.kind == MarkerKind::Part);
    if let Some(toc) = parts().find(|m| m.key == "toc") {
        add("contents", toc.page);
    }
    add("chapter", info.front_matter_pages);
    for part in parts().filter(|m| m.key != "toc") {
        add(&part.key, part.page);
    }
    marks
}

/// Headings our LaTeX templates print for each part (`twthesis.sty`), English and German.
const LATEX_PARTS: [(&str, &[&str]); 7] = [
    ("contents", &["Contents", "Inhaltsverzeichnis"]),
    ("abstract", &["Abstract", "Zusammenfassung"]),
    ("list-of-figures", &["List of Figures", "Abbildungsverzeichnis"]),
    ("list-of-tables", &["List of Tables", "Tabellenverzeichnis"]),
    ("acknowledgements", &["Acknowledgements", "Danksagung"]),
    ("bibliography", &["Bibliography", "References", "Literatur"]),
    ("declaration", &["Declaration of academic integrity", "Erklärung zur akademischen"]),
];

/// The same marks for a LaTeX document, from the heading at the top of each page
/// (TeX writes no page number for the labels of a part).
fn marks_by_heading(pages: &[String], first_chapter: &str) -> Vec<NewProjectPreviewMark> {
    let starts = |text: &str, heading: &str| {
        let text = text.trim_start().trim_start_matches(|c: char| c.is_ascii_digit() || c.is_whitespace());
        !heading.is_empty() && text.starts_with(heading)
    };
    let find = |headings: &[&str]| pages.iter().position(|text| headings.iter().any(|h| starts(text, h)));
    let mut marks = vec![("title", 0), ("chapter", find(&[first_chapter]).unwrap_or(0))];
    marks.extend(LATEX_PARTS.iter().filter_map(|(key, headings)| Some((*key, find(headings)?))));
    marks.into_iter().map(|(key, page)| NewProjectPreviewMark { key: key.into(), page: page as u32 }).collect()
}

fn write_files(root: &Path, scaffold: &Scaffold) -> AppResult<()> {
    for file in &scaffold.files {
        let path = root.join(&file.path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, &file.contents)?;
    }
    Ok(())
}

fn selected_variant(manifest: &TemplateManifest, params: &CreateProjectParams) -> AppResult<Option<String>> {
    match &params.template_variant {
        Some(v) if manifest.variants.iter().any(|x| &x.id == v) => Ok(Some(v.clone())),
        Some(v) if !manifest.variants.is_empty() => {
            Err(AppError::invalid(format!("Template {} has no variant {v}", manifest.id)))
        }
        _ => Ok(manifest.variant_for(params.kind).map(|v| v.id.clone())),
    }
}

/// The citation style the scaffold wrote into `template.typ` (choice, Settings or template default).
fn scaffold_style(scaffold: &Scaffold) -> String {
    use templates::config::{ConfigValue, parse_config};
    let doc = scaffold
        .files
        .iter()
        .find(|f| f.path == Path::new("template.typ"))
        .and_then(|f| parse_config(&String::from_utf8_lossy(&f.contents)).ok());
    match doc.as_ref().and_then(|d| d.get("citation-style")).map(|e| &e.value) {
        Some(ConfigValue::Str(id)) => id.clone(),
        Some(ConfigValue::Path(path)) => tw_core::citation::style_id_from_path(path),
        _ => "ieee".into(),
    }
}

/// Scratch project of one Typst request; always removed on Drop (also after errors).
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.0)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(error = %e, path = %self.0.display(), "could not remove New Project scratch folder");
        }
        if let Some(root) = self.0.parent() {
            let _ = std::fs::remove_dir(root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Cli;
    use std::sync::Arc;
    use std::time::Duration;
    use tw_core::Paths;
    use tw_core::project::{Language, ProjectKind};

    fn params(template: &str, variant: Option<&str>, kind: ProjectKind, engine: EngineKind) -> CreateProjectParams {
        CreateProjectParams {
            title: "When to Retrieve".into(),
            kind,
            engine,
            template_id: template.into(),
            template_variant: variant.map(Into::into),
            field: None,
            due: None,
            language: Language::En,
            location: None,
            github: None,
            citation_style: None,
            body_font: None,
            body_size: None,
            parts: None,
            page_limit: None,
            abstract_languages: None,
        }
    }

    fn test_state() -> (tempfile::TempDir, AppState) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        paths.ensure().unwrap();
        let store = store::Store::open(&paths.db()).unwrap();
        let state = AppState::new(Cli::default(), paths, store).unwrap();
        (tmp, state)
    }

    fn engine_ready() -> bool {
        let bin = std::env::var_os("TW_ENGINE_BIN");
        let manifest = std::env::var_os("TW_COMPONENTS_MANIFEST");
        if bin.is_none_or(|v| !Path::new(&v).is_file()) || manifest.is_none() {
            eprintln!("skipped: set TW_ENGINE_BIN and TW_COMPONENTS_MANIFEST");
            return false;
        }
        true
    }

    async fn install(state: &AppState, ids: &[&str]) -> bool {
        let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
        for (id, r) in state.components.install(&ids, Arc::new(|_| {})).await {
            if let Err(e) = r {
                eprintln!("skipped: could not install {id}: {e}");
                return false;
            }
        }
        true
    }

    /// Bytes of a page as the UI gets them.
    async fn image(state: &AppState, page: &PageInfo) -> Vec<u8> {
        let hash = crate::commands::engine::parse_hash_hex(&page.hash).unwrap();
        super::page(state, hash, 2.0).await.expect("page is served").bytes.as_ref().clone()
    }

    fn marked<'a>(p: &'a NewProjectPreview, key: &str) -> &'a PageInfo {
        &p.pages[p.marks.iter().find(|m| m.key == key).unwrap().page as usize]
    }

    fn scratch_path(state: &AppState) -> PathBuf {
        state.paths.cache.join(SCRATCH_DIR)
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn live_preview_has_sample_pages_parts_and_cleans_scratch() {
        if !engine_ready() {
            return;
        }
        let (_tmp, state) = test_state();
        if !install(&state, &["fonts-thesis"]).await {
            return;
        }
        let mut p = params("plain-report", None, ProjectKind::MastersThesis, EngineKind::Typst);
        p.citation_style = Some("apa".into());
        p.body_font = Some("Libertinus Serif".into());
        p.body_size = Some(12.0);
        p.parts = Some(vec!["abstract".into(), "toc".into(), "list-of-figures".into(), "bibliography".into()]);
        let first = preview(&state, p.clone(), false).await.unwrap();
        assert!(first.live, "{first:?}");
        let keys: Vec<&str> = first.marks.iter().map(|m| m.key.as_str()).collect();
        for want in ["title", "contents", "chapter", "abstract", "list-of-figures", "bibliography"] {
            assert!(keys.contains(&want), "missing {want}: {keys:?}");
        }
        assert!(!keys.contains(&"list-of-tables"), "disabled part must not show: {keys:?}");
        assert!(first.pages.len() >= 6, "every page is there: {}", first.pages.len());
        for page in &first.pages {
            assert!(image(&state, page).await.starts_with(b"<svg"), "a live page is vector");
        }
        assert!(!scratch_path(&state).exists(), "scratch folder removed after the preview");
        assert!(state.new_project_preview.has_warm_engine().await);

        // The warm engine serves the next choice; the citation style visibly changes the chapter page.
        let mut p2 = p.clone();
        p2.citation_style = Some("ieee".into());
        let second = preview(&state, p2, false).await.unwrap();
        assert!(second.live);
        assert_ne!(
            marked(&first, "chapter").hash,
            marked(&second, "chapter").hash,
            "changing the citation style must change the page"
        );
        // The old picture is still on screen while the new one loads.
        assert!(!image(&state, marked(&first, "chapter")).await.is_empty());
        assert!(!scratch_path(&state).exists());

        close(&state).await.unwrap();
        assert!(!state.new_project_preview.has_warm_engine().await, "close stops the warm engine");
        assert!(!scratch_path(&state).exists());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn ready_made_pictures_work_for_latex_and_missing_templates_offline() {
        let (_tmp, state) = test_state();
        let latex = params("latex-thesis", Some("master"), ProjectKind::MastersThesis, EngineKind::Latex);
        let picture = preview(&state, latex, false).await.unwrap();
        assert!(!picture.live);
        assert!(picture.pages.len() >= 6, "the whole ready-made document: {}", picture.pages.len());
        assert_eq!(picture.reason, Some(NewProjectPreviewReason::Latex));
        assert!(picture.marks.iter().any(|m| m.key == "contents") && marked(&picture, "chapter") != &picture.pages[0]);
        let png = image(&state, &picture.pages[0]).await;
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        assert!(width >= 1190, "sharp at the size it is shown: {width} px");

        // Münster is not installed in a fresh state: the embedded ready-made picture works without engine or network.
        let uni = params("uni-ms-thesis", Some("master"), ProjectKind::MastersThesis, EngineKind::Typst);
        let picture = preview(&state, uni, false).await.unwrap();
        assert!(!picture.live);
        assert_eq!(picture.reason, Some(NewProjectPreviewReason::TemplateMissing));
        assert!(picture.pages.len() >= 6 && !image(&state, &picture.pages[0]).await.is_empty());

        // Plain Report ready-made picture is embedded too.
        let bytes = templates::preview_bytes(&state.paths.components, "plain-report", None).unwrap();
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        close(&state).await.unwrap();
        assert!(!scratch_path(&state).exists());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn invalid_choices_return_clear_errors_without_scratch() {
        let (_tmp, state) = test_state();
        let mut p = params("plain-report", None, ProjectKind::Paper, EngineKind::Typst);
        p.parts = Some(vec!["no-such-part".into()]);
        let err = preview(&state, p, false).await.unwrap_err();
        assert!(err.message.contains("no document part"), "{err:?}");
        assert!(!scratch_path(&state).exists());

        let mut p = params("plain-report", None, ProjectKind::Paper, EngineKind::Typst);
        p.citation_style = Some("unknown-style".into());
        let err = preview(&state, p, false).await.unwrap_err();
        assert!(err.message.contains("Unknown citation style"), "{err:?}");
        assert!(!scratch_path(&state).exists());
    }

    #[test]
    fn latex_marks_come_from_the_page_headings() {
        let pages = ["On Office Letters", "Contents\n1 Introduction 3", "1 Introduction\nAn office", "Bibliography\n"];
        let marks = marks_by_heading(&pages.map(String::from), "Introduction");
        let got: Vec<(&str, u32)> = marks.iter().map(|m| (m.key.as_str(), m.page)).collect();
        assert_eq!(got, [("title", 0), ("chapter", 2), ("contents", 1), ("bibliography", 3)]);
        // A paper has no chapter pages: it starts on the first one.
        assert_eq!(marks_by_heading(&["On Office Letters".into()], "Introduction")[1].page, 0);
    }

    #[test]
    fn stale_scratch_folders_are_cleaned_at_start() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("cache");
        let stale = cache.join(SCRATCH_DIR).join("preview-1-1");
        std::fs::create_dir_all(&stale).unwrap();
        std::fs::write(stale.join("main.typ"), "= stale").unwrap();
        let state = PreviewState::new(cache.clone());
        drop(state);
        assert!(!cache.join(SCRATCH_DIR).exists());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn live_munster_preview_runs_with_german_abstract_and_all_parts() {
        if !engine_ready() {
            return;
        }
        let (_tmp, state) = test_state();
        if !install(&state, &["fonts-thesis", "styles-csl", "template:uni-ms-thesis"]).await {
            return;
        }
        let manifest = templates::registry::manifest(&state.paths.components, "uni-ms-thesis").unwrap().0;
        let mut p = params("uni-ms-thesis", Some("master"), ProjectKind::MastersThesis, EngineKind::Typst);
        p.language = Language::EnDe;
        p.citation_style = Some("apa".into());
        p.body_font = Some("New Computer Modern".into());
        p.body_size = Some(12.0);
        p.parts = Some(manifest.front_matter.iter().map(|i| i.key.clone()).collect());
        let preview = preview(&state, p, false).await.unwrap();
        assert!(preview.live, "{preview:?}");
        let keys: Vec<&str> = preview.marks.iter().map(|m| m.key.as_str()).collect();
        for want in [
            "title",
            "contents",
            "chapter",
            "abstract",
            "list-of-figures",
            "list-of-tables",
            "acknowledgements",
            "bibliography",
            "appendix",
            "declaration",
        ] {
            assert!(keys.contains(&want), "missing {want}: {keys:?}");
        }
        assert!(!scratch_path(&state).exists());
        close(&state).await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn newest_preview_cancels_the_older_one() {
        if !engine_ready() {
            return;
        }
        let (_tmp, state) = test_state();
        if !install(&state, &["fonts-thesis"]).await {
            return;
        }
        let state = Arc::new(state);
        let mut first = params("plain-report", None, ProjectKind::MastersThesis, EngineKind::Typst);
        first.citation_style = Some("apa".into());
        let mut second = first.clone();
        second.citation_style = Some("ieee".into());
        let s1 = state.clone();
        let older = tokio::spawn(async move { preview(&s1, first, false).await });
        tokio::time::sleep(Duration::from_millis(5)).await;
        let newer = preview(&state, second, false).await.unwrap();
        assert!(newer.live);
        let older = older.await.unwrap();
        assert!(matches!(&older, Err(e) if e.kind == tw_core::ErrorKind::Cancelled), "{older:?}");
        assert!(!scratch_path(&state).exists(), "aborted request leaves no scratch folder");
        close(&state).await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn preview_shows_a_picked_font_before_the_project_exists() {
        if !engine_ready() {
            return;
        }
        let (_tmp, state) = test_state();
        if !install(&state, &["fonts-thesis"]).await {
            return;
        }
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fonts/TWTestSerif-Regular.ttf");
        let folder = tempfile::tempdir().unwrap();
        let font = folder.path().join("X-Regular.ttf");
        std::fs::copy(fixture, &font).unwrap();
        let mut p = params("plain-report", None, ProjectKind::MastersThesis, EngineKind::Typst);
        p.citation_style = Some("apa".into());
        p.body_font = Some(font.to_string_lossy().into_owned());
        p.body_size = Some(11.5);
        let preview = preview(&state, p, false).await.unwrap();
        assert!(preview.live, "{preview:?}");
        assert!(!preview.pages.is_empty());
        assert_eq!(preview.missing_faces, ["bold", "italic", "bold italic"]);
        assert!(!scratch_path(&state).exists());
        close(&state).await.unwrap();
    }

    /// Warm preview time with a typical font vs an installed font (printed with `--nocapture`).
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn warm_preview_time_typical_and_installed_font() {
        if !engine_ready() {
            return;
        }
        let (_tmp, state) = test_state();
        if !install(&state, &["fonts-thesis"]).await {
            return;
        }
        let mut typical = params("plain-report", None, ProjectKind::MastersThesis, EngineKind::Typst);
        typical.citation_style = Some("apa".into());
        typical.body_font = Some("Libertinus Serif".into());
        typical.body_size = Some(11.5);
        let first = preview(&state, typical.clone(), false).await.unwrap();
        assert!(first.live, "{first:?}");
        let t = std::time::Instant::now();
        let warm = preview(&state, typical, false).await.unwrap();
        let typical_ms = t.elapsed().as_secs_f64() * 1000.0;
        assert!(warm.live);

        let list = crate::services::fonts::list(&state, None, Some("plain-report".into()), None).await.unwrap();
        let installed = list
            .families
            .iter()
            .find(|f| f.installed && !f.bundled && !f.typical && !f.in_project && f.files.regular.is_some())
            .unwrap_or_else(|| panic!("no installed font in {}", list.families.len()));
        let family = installed.name.clone();
        let mut installed_params = params("plain-report", None, ProjectKind::MastersThesis, EngineKind::Typst);
        installed_params.citation_style = Some("apa".into());
        installed_params.body_font = Some(family.clone());
        installed_params.body_size = Some(11.5);
        let first = preview(&state, installed_params.clone(), false).await.unwrap();
        assert!(first.live, "installed {family}: {first:?}");
        let t = std::time::Instant::now();
        let warm = preview(&state, installed_params, false).await.unwrap();
        let installed_ms = t.elapsed().as_secs_f64() * 1000.0;
        assert!(warm.live);
        eprintln!(
            "warm preview: {typical_ms:.1} ms typical (Libertinus Serif), {installed_ms:.1} ms installed ({family})"
        );
        close(&state).await.unwrap();
    }

    /// Another font changes a real LaTeX page; a build that is replaced leaves nothing running.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn latex_pages_are_built_for_the_choices() {
        if std::env::var_os("TW_TEX_ROOT").is_none() {
            eprintln!("skipped: set TW_TEX_ROOT");
            return;
        }
        let (_tmp, state) = test_state();
        let mut p = params("latex-thesis", Some("master"), ProjectKind::MastersThesis, EngineKind::Latex);
        let quick = preview(&state, p.clone(), false).await.unwrap();
        assert!(!quick.live && quick.building, "ready-made pages first");
        let t = std::time::Instant::now();
        let first = preview(&state, p.clone(), true).await.unwrap();
        let cold = t.elapsed();
        assert!(first.live && !first.building, "{first:?}");
        assert!(image(&state, marked(&first, "chapter")).await.starts_with(b"\x89PNG"));
        p.body_size = Some(12.0);
        let t = std::time::Instant::now();
        let second = preview(&state, p.clone(), true).await.unwrap();
        let draft = t.elapsed();
        assert!(second.live && second.building, "one quick pass first: {second:?}");
        assert_ne!(marked(&first, "chapter").hash, marked(&second, "chapter").hash);
        let full = preview(&state, p.clone(), true).await.unwrap();
        eprintln!("LaTeX pages: {cold:?} first, {draft:?} after a new size, {:?} complete", t.elapsed());
        assert!(full.live && !full.building, "then the complete build: {full:?}");
        assert_eq!(marked(&second, "chapter").hash, marked(&full, "chapter").hash);

        // A build killed by the next click leaves half a helper file.
        let aux = scratch_path(&state).join("tex-latex-thesis-master/.thesis/build/main.aux");
        let text = std::fs::read_to_string(&aux).unwrap();
        std::fs::write(&aux, format!("{}\n\\@writefile{{toc}}{{\\contentsline {{chap", &text[..text.len() / 2]))
            .unwrap();
        p.body_size = Some(11.0);
        let after = preview(&state, p, true).await.unwrap();
        assert!(after.live, "a broken helper file must not break the pages: {after:?}");
        close(&state).await.unwrap();
        assert!(!scratch_path(&state).exists());
    }

    /// Write the ready-made documents the app ships (`templates/<id>/previews`) and the engine
    /// step's page, from the same sample text as the live pages:
    /// `TW_WRITE_PREVIEWS=1 cargo test -p app --lib write_ready_made_documents -- --ignored`
    /// (needs `TW_ENGINE_BIN`, `TW_COMPONENTS_MANIFEST` and `TW_TEX_ROOT`).
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "writes templates/*/previews and the engine step's page"]
    async fn write_ready_made_documents() {
        assert!(std::env::var_os("TW_WRITE_PREVIEWS").is_some() && engine_ready(), "set the variables above");
        let (_tmp, state) = test_state();
        assert!(install(&state, &["fonts-thesis", "styles-csl", "template:uni-ms-thesis"]).await);
        let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        // The official logo must not ship with the app: draw the template's own placeholder.
        let version = templates::registry::latest_installed(&state.paths.components, "uni-ms-thesis").unwrap();
        let ms = templates::template_dir(&state.paths.components, "uni-ms-thesis", &version);
        std::fs::copy(ms.join("assets/placeholder-logo.svg"), ms.join("extras/logo.svg")).unwrap();
        let service = state.new_project_preview.clone();
        let mut ctx = Ctx::from_state(&state);
        ctx.profile.name = Some("Lena Hoffmann".into());
        ctx.profile.university = Some("University of Münster".into());
        ctx.profile.field = Some("History".into());
        for (id, variant, kind, engine, dir) in [
            ("uni-ms-thesis", Some("master"), ProjectKind::MastersThesis, EngineKind::Typst, "uni-ms-thesis/adapter"),
            (
                "uni-ms-thesis",
                Some("bachelor"),
                ProjectKind::BachelorsThesis,
                EngineKind::Typst,
                "uni-ms-thesis/adapter",
            ),
            ("uni-ms-thesis", Some("expose"), ProjectKind::Expose, EngineKind::Typst, "uni-ms-thesis/adapter"),
            ("plain-report", None, ProjectKind::SeminarReport, EngineKind::Typst, "plain-report"),
            ("typst-blank", None, ProjectKind::Paper, EngineKind::Typst, "typst-blank"),
            ("latex-thesis", Some("master"), ProjectKind::MastersThesis, EngineKind::Latex, "latex-thesis"),
            ("latex-thesis", Some("bachelor"), ProjectKind::BachelorsThesis, EngineKind::Latex, "latex-thesis"),
            ("latex-thesis", Some("expose"), ProjectKind::Expose, EngineKind::Latex, "latex-thesis"),
            ("acl-paper", None, ProjectKind::Paper, EngineKind::Latex, "acl-paper"),
            ("ieee-conference", None, ProjectKind::Paper, EngineKind::Latex, "ieee-conference"),
            ("latex-blank", None, ProjectKind::Paper, EngineKind::Latex, "latex-blank"),
        ] {
            let mut p = params(id, variant, kind, engine);
            p.title = "On Office Letters".into();
            p.due = chrono::NaiveDate::from_ymd_opt(2027, 2, 14);
            let mut scaffold = templates::scaffold_project(&ScaffoldRequest {
                params: p.clone(),
                profile: ctx.profile.clone(),
                components_dir: ctx.components_dir.clone(),
                citation_style: None,
                own_style: None,
            })
            .unwrap();
            let style = scaffold_style(&scaffold);
            new_project_sample::apply(&mut scaffold, engine, p.language, &style);
            let name = variant.unwrap_or("default");
            let out = repo.join("templates").join(dir).join("previews");
            let pdf = out.join(format!("{name}.pdf"));
            let marks = if engine == EngineKind::Typst {
                let bin = engine_host::engine_binary_path(&ctx.components_dir, &scaffold.engine_version);
                let (_scratch, host) = service.open_typst(&ctx, &p, &scaffold, bin).await.unwrap();
                let Response::Compiled(c) = host.call(Request::Compile { rev: 1 }).await.unwrap() else { panic!() };
                assert!(c.ok, "{id}: {:?}", c.diagnostics);
                let Response::DocumentInfo(info) = host.call(Request::DocumentInfo).await.unwrap() else { panic!() };
                let export = engine_host::protocol::ExportPdf {
                    out: pdf.clone(),
                    standard: None,
                    pages: None,
                    inputs: None,
                    ident: Some(format!("{id}-{name}")),
                };
                host.call(Request::ExportPdf(export)).await.unwrap();
                marks_of(&info, c.pages.len())
            } else {
                let dist = crate::services::latex::resolve_distribution(
                    &ctx.components_dir,
                    crate::services::latex::PINNED_VERSION,
                    None,
                )
                .expect("set TW_TEX_ROOT");
                let (document, _) =
                    service.render_latex(&ctx, &p, &scaffold, dist).await.unwrap_or_else(|e| panic!("{id}: {e:?}"));
                let PageSource::Pdf { file, .. } = &document.pages[0].1 else { panic!() };
                std::fs::copy(&file.0, &pdf).unwrap();
                document.marks
            };
            let marks: Vec<(String, u32)> = marks.into_iter().map(|m| (m.key, m.page)).collect();
            std::fs::write(out.join(format!("{name}.json")), serde_json::to_string(&marks).unwrap() + "\n").unwrap();
            // The gallery card is 140 px wide: three times that.
            let width = pdf::PdfEngine::global().info(&pdf).unwrap().pages[0].w;
            let png = pdf::PdfEngine::global().render_page(&pdf, 0, 420.0 / width, pdf::Priority::Normal).unwrap();
            std::fs::write(out.join(format!("{name}.png")), png).unwrap();
        }
        // 18H: one page for both engines, the sentence of the two source boxes.
        let bin = engine_host::engine_binary_path(&ctx.components_dir, tw_core::project::DEFAULT_TYPST_VERSION);
        for (lang, heading, sentence, references, source) in [
            (
                "en",
                "Office letters",
                "Letters follow a *fixed* pattern across many offices \\[1, p.~4\\].",
                "References",
                "Dhaka: UPL, 2018.",
            ),
            (
                "de",
                "Bürobriefe",
                "Briefe folgen einem *festen* Muster in vielen Büros \\[1, S.~4\\].",
                "Literatur",
                "Dhaka: UPL, 2018.",
            ),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let main = format!(
                "#set page(width: 420pt, height: 594pt, margin: (x: 48pt, top: 56pt, bottom: 48pt))\n\
                 #set text(font: \"New Computer Modern\", size: 13pt, lang: \"{lang}\")\n\
                 #set par(leading: 0.7em)\n#set heading(numbering: \"1\")\n\
                 #show heading: set block(below: 1.1em)\n\
                 = {heading}\n\n{sentence}\n\n#v(1fr)\n\
                 #heading(numbering: none, text(15pt)[{references}])\n\
                 #text(11pt, grid(columns: 2, column-gutter: 10pt, [\\[1\\]], [R. Khan, _On Office Letters_. {source}]))\n"
            );
            std::fs::write(dir.path().join("main.typ"), main).unwrap();
            let host = service.engine(bin.clone()).await;
            let open = OpenProject {
                root: dir.path().to_path_buf(),
                main: "main.typ".into(),
                font_dirs: crate::services::fonts::project_font_dirs(&ctx.components, dir.path()),
                ..Default::default()
            };
            host.call(Request::Open(open)).await.unwrap();
            let Response::Compiled(c) = host.call(Request::Compile { rev: 1 }).await.unwrap() else { panic!() };
            assert!(c.ok && c.pages.len() == 1, "{:?}", c.diagnostics);
            let svg = Request::RenderPages { pages: vec![0], format: RenderFormat::Svg { fallback_scale: 2.0 } };
            let Response::Rendered(pages) = host.call(svg).await.unwrap() else { panic!() };
            let out = repo.join(format!("ui/src/features/projects/newProject/engine-page.{lang}.svg"));
            std::fs::write(out, &pages[0].bytes).unwrap();
        }
        close(&state).await.unwrap();
    }
}
