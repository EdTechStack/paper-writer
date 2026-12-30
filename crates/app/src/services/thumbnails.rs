//! Engine processes per Typst version and the background first-page thumbnail
//! job (`<project>/.thesis/thumb.png`, served via `twthumb://project/<id>`).
//! Best-effort: skipped when the pinned engine isn't installed, never blocks.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use components::ComponentsManager;
use engine_host::{EngineConfig, EngineHost, engine_binary_path, render_project_thumbnail};
use store::Store;
use tw_core::project::{EngineKind, ProjectFilter, ProjectSort, read_manifest};
use tw_core::{AppError, AppResult};

use crate::state::{AppState, Notifier};

/// One supervised engine per Typst version (projects pin versions).
pub struct EngineHosts {
    components_dir: PathBuf,
    hosts: Mutex<HashMap<String, Arc<EngineHost>>>,
    /// Projects whose thumbnail is being rendered (no duplicate jobs).
    in_flight: Mutex<HashSet<PathBuf>>,
}

impl EngineHosts {
    pub fn new(components_dir: PathBuf) -> Self {
        Self { components_dir, hosts: Mutex::default(), in_flight: Mutex::default() }
    }

    pub fn is_installed(&self, version: &str) -> bool {
        engine_binary_path(&self.components_dir, version).is_file()
    }

    pub fn get(&self, version: &str) -> Arc<EngineHost> {
        let mut hosts = self.hosts.lock().expect("engine hosts lock");
        hosts
            .entry(version.to_string())
            .or_insert_with(|| {
                let host =
                    Arc::new(EngineHost::new(EngineConfig::new(engine_binary_path(&self.components_dir, version))));
                host.start_idle_monitor();
                host
            })
            .clone()
    }
}

/// Everything a background thumbnail job needs (owned, `'static`).
#[derive(Clone)]
pub struct ThumbJob {
    store: Arc<Store>,
    components: Arc<ComponentsManager>,
    engines: Arc<EngineHosts>,
    notifier: Arc<dyn Notifier>,
}

impl ThumbJob {
    pub fn from_state(state: &AppState) -> Self {
        Self {
            store: state.store.clone(),
            components: state.components.clone(),
            engines: state.engines.clone(),
            notifier: state.notifier(),
        }
    }

    /// Render one project's thumbnail if it is missing or older than its sources.
    /// Returns `true` if a new thumbnail was written.
    pub async fn render(&self, root: &Path, engine: EngineKind, engine_version: &str) -> bool {
        if !needs_thumbnail(root) {
            return false;
        }
        if !self.engines.in_flight.lock().expect("in-flight lock").insert(root.to_path_buf()) {
            return false;
        }
        let result = match engine {
            EngineKind::Typst if self.engines.is_installed(engine_version) => {
                let host = self.engines.get(engine_version);
                render_project_thumbnail(
                    &host,
                    root,
                    self.components.components_dir(),
                    crate::services::fonts::project_font_dirs(&self.components, root),
                )
                .await
            }
            EngineKind::Typst => Err(tw_core::AppError::not_found("Typst is not installed")),
            EngineKind::Latex => self.render_latex(root).await,
        };
        self.engines.in_flight.lock().expect("in-flight lock").remove(root);
        match result {
            Ok(c) if templates::thumbnail_path(root).is_file() => {
                tracing::info!(project = %root.display(), ms = c.duration_ms, pages = c.page_count, "thumbnail rendered");
                let store = self.store.clone();
                let r = root.to_path_buf();
                let _ = tauri::async_runtime::spawn_blocking(move || store.reindex_if_registered(&r)).await;
                true
            }
            Ok(c) => {
                let first = c.diagnostics.first().map(|d| d.message.clone());
                tracing::info!(project = %root.display(), error = ?first, "no thumbnail (document has errors)");
                false
            }
            Err(e) => {
                tracing::warn!(project = %root.display(), error = %e, "thumbnail failed");
                false
            }
        }
    }

    /// LaTeX thumbnail = first page of the last successful build. Rendering it
    /// must not start a second TeX run beside the write session's build.
    async fn render_latex(&self, root: &Path) -> tw_core::AppResult<engine_host::CompileResult> {
        let page_count = thumbnail_from_pdf(root).await?.unwrap_or(0);
        Ok(engine_host::CompileResult {
            rev: 0,
            ok: true,
            duration_ms: 0,
            diagnostics: Vec::new(),
            page_count,
            pages: Vec::new(),
        })
    }

    /// Thumbnails for every registered project that needs one.
    pub async fn render_all(&self) {
        let mut projects = Vec::new();
        for filter in [ProjectFilter::All, ProjectFilter::Archive] {
            if let Ok(list) = self.store.list_projects(filter, ProjectSort::Recent) {
                projects.extend(list);
            }
        }
        let mut changed = false;
        let mut seen = HashSet::new();
        for p in projects {
            if p.missing || !seen.insert(p.id) {
                continue;
            }
            changed |= self.render(&p.path, p.engine, &p.engine_version).await;
        }
        if changed {
            self.notifier.projects_changed();
        }
    }
}

/// Last successful PDF of the project, preferring the crash-safe copy.
fn build_pdf(root: &Path, main: &str) -> Option<PathBuf> {
    let stem = Path::new(main).file_stem().and_then(|s| s.to_str()).unwrap_or("main");
    let build = root.join(".thesis").join("build");
    let good = build.join(format!("{stem}.good.pdf"));
    if good.is_file() {
        return Some(good);
    }
    let pdf = build.join(format!("{stem}.pdf"));
    pdf.is_file().then_some(pdf)
}

/// First page of the last successful build, rendered without compiling.
/// `Ok(None)` when the project has no good PDF yet (the session's first build
/// will call [`refresh_from_pdf`]).
async fn thumbnail_from_pdf(root: &Path) -> AppResult<Option<u32>> {
    let manifest = read_manifest(root)?;
    let Some(pdf_path) = build_pdf(root, &manifest.engine.main) else { return Ok(None) };
    let thumb_root = root.to_path_buf();
    let (png, page_count) = tokio::task::spawn_blocking(move || {
        let engine = pdf::PdfEngine::global();
        let png = engine.thumbnail(&pdf_path)?;
        let page_count = engine.info(&pdf_path).map(|i| i.page_count).unwrap_or(1);
        Ok::<_, AppError>((png, page_count))
    })
    .await
    .map_err(|e| AppError::internal("Thumbnail task failed").with_detail(e.to_string()))??;
    tw_core::fsutil::write_atomic(&templates::thumbnail_path(&thumb_root), &png)?;
    Ok(Some(page_count))
}

/// After a session's first good LaTeX build: write the missing thumbnail from
/// the PDF it just produced (no extra TeX run).
pub async fn refresh_from_pdf(root: &Path) -> AppResult<bool> {
    if templates::thumbnail_path(root).is_file() {
        return Ok(false);
    }
    Ok(thumbnail_from_pdf(root).await?.is_some())
}

/// Background: all projects (startup, after an engine install).
pub fn spawn_all(state: &AppState) {
    let job = ThumbJob::from_state(state);
    tauri::async_runtime::spawn(async move { job.render_all().await });
}

/// Background: one project (after create/open).
pub fn spawn_for(state: &AppState, root: PathBuf, engine: EngineKind, engine_version: String) {
    let job = ThumbJob::from_state(state);
    tauri::async_runtime::spawn(async move {
        if job.render(&root, engine, &engine_version).await {
            job.notifier.projects_changed();
        }
    });
}

/// Missing, or older than any `.typ`/`.bib`/`thesis.toml` in the project.
pub fn needs_thumbnail(root: &Path) -> bool {
    let Some(thumb) = std::fs::metadata(templates::thumbnail_path(root)).ok().and_then(|m| m.modified().ok()) else {
        return true;
    };
    newest_source(root).is_some_and(|t| t > thumb)
}

fn newest_source(root: &Path) -> Option<SystemTime> {
    let mut newest = None;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).ok()?.flatten() {
            let name = e.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || name == "exports" {
                continue;
            }
            let path = e.path();
            if path.is_dir() {
                stack.push(path);
            } else if matches!(
                path.extension().and_then(|x| x.to_str()),
                Some("typ" | "tex" | "sty" | "cls" | "bib" | "toml")
            ) && let Ok(t) = e.metadata().and_then(|m| m.modified())
            {
                newest = Some(newest.map_or(t, |n: SystemTime| n.max(t)));
            }
        }
    }
    newest
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = "schema = 1\nid = \"01JC8ZK6Q3MZ2T5YH0A1B2C3D4\"\ntitle = \"Test\"\nkind = \"paper\"\nstatus = \"writing\"\nlanguage = \"en\"\ncreated = 2026-10-01T09:12:00Z\n\n[engine]\nkind = \"latex\"\nversion = \"tex-2026\"\nmain = \"main.tex\"\n\n[engine.latex]\ncompiler = \"pdflatex\"\nbibliography = \"bibtex\"\nshell_escape = false\n\n[template]\nid = \"latex-blank\"\nversion = \"0\"\n\n[outline]\nchapters = []\n";

    #[test]
    fn latex_thumbnail_uses_the_last_build_without_compiling() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("thesis.toml"), MANIFEST).unwrap();
        assert!(build_pdf(t.path(), "main.tex").is_none(), "no build yet → skip");

        let build = t.path().join(".thesis/build");
        std::fs::create_dir_all(&build).unwrap();
        std::fs::write(build.join("main.pdf"), b"%PDF-1.4").unwrap();
        assert_eq!(build_pdf(t.path(), "main.tex").unwrap(), build.join("main.pdf"));
        std::fs::write(build.join("main.good.pdf"), b"%PDF-1.4").unwrap();
        assert_eq!(build_pdf(t.path(), "main.tex").unwrap(), build.join("main.good.pdf"));
    }

    #[tokio::test]
    async fn latex_thumbnail_without_a_build_returns_none() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("thesis.toml"), MANIFEST).unwrap();
        assert!(thumbnail_from_pdf(t.path()).await.unwrap().is_none());
    }

    #[test]
    fn stale_detection() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("main.typ"), "= Hi").unwrap();
        assert!(needs_thumbnail(t.path()), "missing");
        std::thread::sleep(std::time::Duration::from_millis(20));
        tw_core::fsutil::write_atomic(&templates::thumbnail_path(t.path()), b"png").unwrap();
        assert!(!needs_thumbnail(t.path()));
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::create_dir_all(t.path().join("chapters")).unwrap();
        std::fs::write(t.path().join("chapters/01.typ"), "= Ch").unwrap();
        assert!(needs_thumbnail(t.path()), "source newer than thumbnail");
    }
}
