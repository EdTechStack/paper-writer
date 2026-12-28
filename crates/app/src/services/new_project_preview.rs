//! New Project live page preview (Issue 11 §8, N4).
//!
//! Types the current choices (the same `CreateProjectParams` that create the
//! project) to show a page beside each question:
//! - Typst + installed engine + installed template: scaffold with sample text
//!   into a scratch folder, compile with one warm engine, render selected pages
//!   (title, contents, first chapter, switched-on parts). Newest request wins.
//! - LaTeX or not installed: the template's ready-made picture (embedded too).
//!
//! The scratch folder is removed after every request, on close, and at the next
//! start after a crash. The engine stops on `new_project_preview_close`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use base64::Engine as _;
use engine_host::protocol::{LocalPackage, MarkerKind, PackageNamespace};
use engine_host::{EngineConfig, EngineHost, OpenProject, Request, Response};
use templates::{Scaffold, ScaffoldRequest};
use tokio::sync::{Mutex, oneshot};
use tokio::task::JoinHandle;
use tw_core::profile::Profile;
use tw_core::project::{CreateProjectParams, EngineKind};
use tw_core::{AppError, AppResult};

use crate::commands::new_project::{NewProjectPreview, NewProjectPreviewPage, NewProjectPreviewReason};
use crate::state::AppState;

/// PNG width of each preview page (sharp at the design's 300 px slot).
pub const PREVIEW_WIDTH_PX: u32 = 480;
const SCRATCH_DIR: &str = "new-project-preview";

struct WarmEngine {
    bin: PathBuf,
    host: Arc<EngineHost>,
}

#[derive(Default)]
struct Inner {
    task: Option<JoinHandle<()>>,
    engine: Option<WarmEngine>,
}

/// Per-app preview state (one warm engine, one current task).
pub struct PreviewState {
    cache_dir: PathBuf,
    next_id: AtomicU64,
    request_lock: Mutex<()>,
    inner: Mutex<Inner>,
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

    async fn close(&self) {
        let _request = self.request_lock.lock().await;
        let old = self.inner.lock().await.task.take();
        if let Some(old) = old {
            old.abort();
            let _ = old.await;
        }
        let engine = self.inner.lock().await.engine.take();
        if let Some(engine) = engine {
            engine.host.shutdown().await;
        }
        let _ = std::fs::remove_dir_all(scratch_root(&self.cache_dir));
    }
}

/// Runs one preview for the app state (called by the command).
pub async fn preview(state: &AppState, params: CreateProjectParams) -> AppResult<NewProjectPreview> {
    let ctx = Ctx::from_state(state);
    state.new_project_preview.clone().preview(ctx, params).await
}

/// Stops the warm engine and cleans the scratch folder.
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
    profile: Profile,
    default_style: Option<String>,
}

impl Ctx {
    fn from_state(state: &AppState) -> Self {
        Self {
            components_dir: state.paths.components.clone(),
            components: state.components.clone(),
            system_fonts: state.settings().editor.use_system_fonts,
            profile: state.profile(),
            default_style: state.settings().citations.default_style,
        }
    }
}

impl PreviewState {
    async fn preview(self: &Arc<Self>, ctx: Ctx, params: CreateProjectParams) -> AppResult<NewProjectPreview> {
        let _replace = self.request_lock.lock().await;
        let old = self.inner.lock().await.task.take();
        if let Some(old) = old {
            old.abort();
            let _ = old.await;
        }
        let (tx, rx) = oneshot::channel();
        let this = self.clone();
        let handle = tokio::spawn(async move {
            let result = this.render(ctx, params).await;
            let _ = tx.send(result);
        });
        self.inner.lock().await.task = Some(handle);
        drop(_replace);
        rx.await.unwrap_or_else(|_| Err(AppError::cancelled()))
    }

    async fn render(self: &Arc<Self>, ctx: Ctx, params: CreateProjectParams) -> AppResult<NewProjectPreview> {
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
            Ok((params, scaffold, font))
        })
        .await?;
        let missing_faces = font.as_ref().map(|p| p.missing_faces.clone()).unwrap_or_default();
        let variant = selected_variant(&manifest, &params)?;
        let installed = templates::registry::latest_installed(&ctx.components_dir, &params.template_id).is_some();
        let bin = engine_host::engine_binary_path(&ctx.components_dir, &scaffold.engine_version);
        let live =
            params.engine == EngineKind::Typst && manifest.engine == EngineKind::Typst && installed && bin.is_file();
        if !live {
            let reason = if params.engine == EngineKind::Latex || manifest.engine == EngineKind::Latex {
                NewProjectPreviewReason::Latex
            } else if !installed {
                NewProjectPreviewReason::TemplateMissing
            } else {
                NewProjectPreviewReason::EngineMissing
            };
            let mut preview = ready_made(&ctx, &params, &manifest, variant.as_deref(), Some(reason))?;
            preview.missing_faces = missing_faces;
            return Ok(preview);
        }
        let mut preview = match self.render_live(&ctx, &params, scaffold, &manifest, bin).await {
            Ok(preview) => preview,
            Err(e) => {
                tracing::warn!(error = %e, template = %params.template_id, "New Project live preview failed; using the ready-made picture");
                ready_made(&ctx, &params, &manifest, variant.as_deref(), Some(NewProjectPreviewReason::Failed))?
            }
        };
        preview.missing_faces = missing_faces;
        Ok(preview)
    }

    async fn render_live(
        self: &Arc<Self>,
        ctx: &Ctx,
        params: &CreateProjectParams,
        mut scaffold: Scaffold,
        manifest: &templates::TemplateManifest,
        bin: PathBuf,
    ) -> AppResult<NewProjectPreview> {
        let scratch = Scratch::create(&self.cache_dir, self.next_id.fetch_add(1, Ordering::SeqCst))?;
        apply_sample_text(&mut scaffold, params);
        for file in &scaffold.files {
            let path = scratch.path.join(&file.path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(path, &file.contents)?;
        }
        let open = OpenProject {
            root: scratch.path.clone(),
            main: scaffold.main.clone(),
            inputs: engine_host::default_inputs(),
            font_dirs: crate::services::fonts::project_font_dirs(&ctx.components, &scratch.path),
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
        let compiled = match host.call(Request::Compile { rev: 1 }).await? {
            Response::Compiled(c) => c,
            other => {
                return Err(
                    AppError::internal("Unexpected preview compiler response").with_detail(format!("{other:?}"))
                );
            }
        };
        if !compiled.ok {
            let messages: Vec<String> = compiled.diagnostics.iter().map(|d| d.message.clone()).collect();
            return Err(AppError::engine("The preview did not compile").with_detail(messages.join("\n")));
        }
        let info = match host.call(Request::DocumentInfo).await? {
            Response::DocumentInfo(info) => info,
            other => {
                return Err(AppError::internal("Unexpected preview info response").with_detail(format!("{other:?}")));
            }
        };
        let mut chosen: Vec<(String, String, u32)> = Vec::new();
        let mut add = |key: &str, label: &str, page: u32| {
            if page < compiled.page_count && !chosen.iter().any(|(k, _, _)| k == key) {
                chosen.push((key.to_string(), label.to_string(), page));
            }
        };
        add("title", "Title page", 0);
        if let Some(toc) = info.markers.iter().find(|m| m.kind == MarkerKind::Part && m.key == "toc") {
            add("contents", "Contents", toc.page);
        }
        add("chapter", "First chapter", info.front_matter_pages);
        let mut part_markers: Vec<_> =
            info.markers.iter().filter(|m| m.kind == MarkerKind::Part && m.key != "toc").collect();
        part_markers.sort_by_key(|m| m.page);
        for marker in part_markers {
            let label = manifest
                .front_matter
                .iter()
                .find(|i| i.key == marker.key)
                .map(|i| i.label.clone())
                .or_else(|| match marker.key.as_str() {
                    "bibliography" => Some("Bibliography".into()),
                    "appendix" => Some("Appendix".into()),
                    _ => None,
                })
                .unwrap_or_else(|| marker.key.clone());
            add(&marker.key, &label, marker.page);
        }
        let mut pages = Vec::with_capacity(chosen.len());
        for (key, label, page) in chosen {
            let png = match host.call(Request::RenderThumbnail { page, width_px: PREVIEW_WIDTH_PX }).await? {
                Response::Thumbnail { png, .. } => png,
                other => {
                    return Err(
                        AppError::internal("Unexpected preview picture response").with_detail(format!("{other:?}"))
                    );
                }
            };
            pages.push(NewProjectPreviewPage { key, label, image: data_url(png) });
        }
        drop(scratch);
        Ok(NewProjectPreview { live: true, sample: true, pages, reason: None, missing_faces: Vec::new() })
    }

    #[cfg(test)]
    pub(crate) async fn has_warm_engine(&self) -> bool {
        self.inner.lock().await.engine.is_some()
    }
}

fn selected_variant(manifest: &templates::TemplateManifest, params: &CreateProjectParams) -> AppResult<Option<String>> {
    match &params.template_variant {
        Some(v) if manifest.variants.iter().any(|x| &x.id == v) => Ok(Some(v.clone())),
        Some(v) if !manifest.variants.is_empty() => {
            Err(AppError::invalid(format!("Template {} has no variant {v}", manifest.id)))
        }
        _ => Ok(manifest.variant_for(params.kind).map(|v| v.id.clone())),
    }
}

fn ready_made(
    ctx: &Ctx,
    params: &CreateProjectParams,
    manifest: &templates::TemplateManifest,
    variant: Option<&str>,
    reason: Option<NewProjectPreviewReason>,
) -> AppResult<NewProjectPreview> {
    let png = templates::preview_bytes(&ctx.components_dir, &params.template_id, variant)
        .or_else(|| templates::preview_bytes(&ctx.components_dir, &params.template_id, None))
        .ok_or_else(|| AppError::not_found(format!("{} has no preview picture", manifest.name)))?;
    Ok(NewProjectPreview {
        live: false,
        sample: true,
        pages: vec![NewProjectPreviewPage {
            key: "template".into(),
            label: "Template preview".into(),
            image: data_url(png),
        }],
        reason,
        missing_faces: Vec::new(),
    })
}

fn data_url(png: Vec<u8>) -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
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

/// Fills the scaffold with the Rust sample text and the selected citation style's page wording.
fn apply_sample_text(scaffold: &mut Scaffold, params: &CreateProjectParams) {
    let lang = match params.language {
        tw_core::project::Language::De => "de",
        _ => "en",
    };
    let page = match tw_core::citation::page_wording(&scaffold_style(scaffold)) {
        tw_core::citation::PageWording::Bare => "4".to_string(),
        tw_core::citation::PageWording::Labelled if lang == "de" => "S. 4".to_string(),
        tw_core::citation::PageWording::Labelled => "p. 4".to_string(),
    };
    let cite = format!("@harrow2015thesis[{page}]");
    for (i, (file, title)) in scaffold.chapters.iter().enumerate() {
        if let Some(entry) = scaffold.files.iter_mut().find(|f| f.path == Path::new(file)) {
            entry.contents = sample_chapter(title, i, lang, &cite).into_bytes();
        }
    }
    for entry in &mut scaffold.files {
        let Some(name) = entry.path.file_name().and_then(|n| n.to_str()) else { continue };
        let abstract_lang = if name == "abstract.typ" {
            Some(lang)
        } else {
            name.strip_prefix("abstract-").and_then(|s| s.strip_suffix(".typ"))
        };
        if let Some(code) = abstract_lang
            && entry.path.components().count() == 1
        {
            entry.contents = sample_abstract(code).into_bytes();
        }
    }
}

fn sample_abstract(lang: &str) -> String {
    match lang {
        "de" => "== Zusammenfassung\n\nDies ist ein Beispieltext. Er zeigt, wie die Zusammenfassung in Ihrem Projekt aussieht.\n".into(),
        _ => "== Abstract\n\nThis is sample text. It shows how the abstract looks in your project.\n".into(),
    }
}

fn sample_chapter(title: &str, index: usize, lang: &str, cite: &str) -> String {
    if index == 0 {
        // Board 18H: the same sentence as the Typst/LaTeX source boxes.
        match lang {
            "de" => format!("= Bürobriefe\n\nBriefe folgen einem *festen* Muster in vielen Büros {cite}.\n"),
            _ => format!("= Office letters\n\nLetters follow a *fixed* pattern across many offices {cite}.\n"),
        }
    } else {
        match lang {
            "de" => format!("= {title}\n\nDies ist ein Beispieltext.\n"),
            _ => format!("= {title}\n\nThis is sample text.\n"),
        }
    }
}

/// Scratch folder under the cache; always removed on Drop (also after errors).
struct Scratch {
    root: PathBuf,
    path: PathBuf,
}

impl Scratch {
    fn create(cache_dir: &Path, id: u64) -> AppResult<Self> {
        let root = scratch_root(cache_dir);
        let path = root.join(format!("preview-{}-{id}", std::process::id()));
        std::fs::create_dir_all(&path)?;
        Ok(Self { root, path })
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(error = %e, path = %self.path.display(), "could not remove New Project scratch folder");
        }
        let _ = std::fs::remove_dir(&self.root);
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

    fn png_bytes(image: &str) -> Vec<u8> {
        let b64 = image.strip_prefix("data:image/png;base64,").expect("png data URL");
        base64::engine::general_purpose::STANDARD.decode(b64).unwrap()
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
        let first = preview(&state, p.clone()).await.unwrap();
        assert!(first.live && first.sample, "{first:?}");
        let keys: Vec<&str> = first.pages.iter().map(|p| p.key.as_str()).collect();
        for want in ["title", "contents", "chapter", "abstract", "list-of-figures", "bibliography"] {
            assert!(keys.contains(&want), "missing {want}: {keys:?}");
        }
        assert!(!keys.contains(&"list-of-tables"), "disabled part must not show: {keys:?}");
        for page in &first.pages {
            assert!(png_bytes(&page.image).starts_with(b"\x89PNG\r\n\x1a\n"), "{} is not a PNG", page.key);
            assert!(!page.label.is_empty());
        }
        assert!(!scratch_path(&state).exists(), "scratch folder removed after the preview");
        assert!(state.new_project_preview.has_warm_engine().await);

        // The warm engine serves the next choice; the citation style visibly changes the chapter page.
        let mut p2 = p.clone();
        p2.citation_style = Some("ieee".into());
        let second = preview(&state, p2).await.unwrap();
        assert!(second.live);
        let chapter = |v: &NewProjectPreview| v.pages.iter().find(|p| p.key == "chapter").unwrap().image.clone();
        assert_ne!(chapter(&first), chapter(&second), "changing the citation style must change the page");
        assert!(!scratch_path(&state).exists());

        close(&state).await.unwrap();
        assert!(!state.new_project_preview.has_warm_engine().await, "close stops the warm engine");
        assert!(!scratch_path(&state).exists());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn ready_made_pictures_work_for_latex_and_missing_templates_offline() {
        let (_tmp, state) = test_state();
        let latex = params("latex-thesis", Some("master"), ProjectKind::MastersThesis, EngineKind::Latex);
        let picture = preview(&state, latex).await.unwrap();
        assert!(!picture.live && picture.sample);
        assert_eq!(picture.pages.len(), 1);
        assert_eq!(picture.pages[0].key, "template");
        assert_eq!(picture.reason, Some(NewProjectPreviewReason::Latex));
        assert!(png_bytes(&picture.pages[0].image).starts_with(b"\x89PNG\r\n\x1a\n"));

        // Münster is not installed in a fresh state: the embedded ready-made picture works without engine or network.
        let uni = params("uni-ms-thesis", Some("master"), ProjectKind::MastersThesis, EngineKind::Typst);
        let picture = preview(&state, uni).await.unwrap();
        assert!(!picture.live);
        assert_eq!(picture.reason, Some(NewProjectPreviewReason::TemplateMissing));
        assert!(png_bytes(&picture.pages[0].image).starts_with(b"\x89PNG\r\n\x1a\n"));

        // Plain Report ready-made picture is embedded too.
        let bytes = templates::preview_bytes(&state.paths.components, "plain-report", None).unwrap();
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(!scratch_path(&state).exists());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn invalid_choices_return_clear_errors_without_scratch() {
        let (_tmp, state) = test_state();
        let mut p = params("plain-report", None, ProjectKind::Paper, EngineKind::Typst);
        p.parts = Some(vec!["no-such-part".into()]);
        let err = preview(&state, p).await.unwrap_err();
        assert!(err.message.contains("no document part"), "{err:?}");
        assert!(!scratch_path(&state).exists());

        let mut p = params("plain-report", None, ProjectKind::Paper, EngineKind::Typst);
        p.citation_style = Some("unknown-style".into());
        let err = preview(&state, p).await.unwrap_err();
        assert!(err.message.contains("Unknown citation style"), "{err:?}");
        assert!(!scratch_path(&state).exists());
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
        let preview = preview(&state, p).await.unwrap();
        assert!(preview.live && preview.sample, "{preview:?}");
        let keys: Vec<&str> = preview.pages.iter().map(|p| p.key.as_str()).collect();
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
        let older = tokio::spawn(async move { preview(&s1, first).await });
        tokio::time::sleep(Duration::from_millis(5)).await;
        let newer = preview(&state, second).await.unwrap();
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
        let preview = preview(&state, p).await.unwrap();
        assert!(preview.live && preview.sample, "{preview:?}");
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
        let first = preview(&state, typical.clone()).await.unwrap();
        assert!(first.live, "{first:?}");
        let t = std::time::Instant::now();
        let warm = preview(&state, typical).await.unwrap();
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
        let first = preview(&state, installed_params.clone()).await.unwrap();
        assert!(first.live, "installed {family}: {first:?}");
        let t = std::time::Instant::now();
        let warm = preview(&state, installed_params).await.unwrap();
        let installed_ms = t.elapsed().as_secs_f64() * 1000.0;
        assert!(warm.live);
        eprintln!(
            "warm preview: {typical_ms:.1} ms typical (Libertinus Serif), {installed_ms:.1} ms installed ({family})"
        );
        close(&state).await.unwrap();
    }
}
