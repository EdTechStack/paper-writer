//! Reader backend (Issue 3 §5.1; owner: slice `pdf`): resolves `library/pdf/<sha>.pdf`
//! of a project, drives `pdf::PdfEngine`, owns the tile caches (memory LRU 256 tiles
//! and disk `<app data>/cache/tiles`, LRU by `settings.library.pdf_cache_limit_mb`),
//! paper thumbnails (`<app data>/cache/thumbs/paper/<sha>.png`) and serves
//! `twpdf://` / `twthumb://paper/…` (see `crate::schemes`).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use library::PaperFile;
use pdf::{DiskCache, MemoryLru, PdfEngine, PdfInfo, Priority, TileKey};
use tw_core::{AppError, AppResult, ProjectId};

use crate::commands::reader::ReaderDoc;
use crate::schemes::{PdfImage, PdfTarget};
use crate::services::blocking;
use crate::state::AppState;

/// Tiles kept in memory (≈ 50–150 KB each).
const MEMORY_TILES: usize = 256;
/// `PdfInfo`s kept per open paper (sections for `section_at`).
const INFOS: usize = 32;
/// First-page thumbnails kept on disk (`<cache>/thumbs/paper`), LRU by mtime.
const THUMBNAIL_CAP: usize = 500;

/// Tile caches and open documents. Slice-owned.
pub struct ReaderState {
    tiles: Mutex<MemoryLru<TileKey, Arc<Vec<u8>>>>,
    disk: OnceLock<DiskCache>,
    infos: Mutex<MemoryLru<PathBuf, Arc<PdfInfo>>>,
}

impl Default for ReaderState {
    fn default() -> Self {
        Self {
            tiles: Mutex::new(MemoryLru::new(MEMORY_TILES)),
            disk: OnceLock::new(),
            infos: Mutex::new(MemoryLru::new(INFOS)),
        }
    }
}

fn engine() -> &'static PdfEngine {
    PdfEngine::global()
}

fn disk(state: &AppState) -> &DiskCache {
    state.reader.disk.get_or_init(|| {
        let mb = state.settings().library.pdf_cache_limit_mb.max(64) as u64;
        DiskCache::new(state.paths.cache.join("tiles"), mb * 1024 * 1024)
    })
}

/// `<project>/library/pdf/<sha>.pdf` of a registered project (sha16 validated: no path tricks).
pub fn pdf_path(state: &AppState, project_id: ProjectId, sha: &str) -> AppResult<PathBuf> {
    if !pdf::is_sha16(sha) {
        return Err(AppError::invalid("Bad PDF id").with_detail(sha.to_string()));
    }
    let project = state.store.get_project(project_id)?.ok_or_else(|| AppError::not_found("Project not found"))?;
    let path = project.path.join(library::model::pdf_rel_path(sha));
    if !path.is_file() {
        return Err(AppError::not_found("PDF not found").with_detail(path.display().to_string()));
    }
    Ok(path)
}

/// Cached `PdfInfo` (page sizes, sections) of a PDF.
pub async fn info(state: &AppState, pdf: PathBuf) -> AppResult<Arc<PdfInfo>> {
    if let Some(i) = lock(&state.reader.infos).get(&pdf) {
        return Ok(i);
    }
    let p = pdf.clone();
    let info = Arc::new(blocking(move || engine().info(&p)).await?);
    lock(&state.reader.infos).put(pdf, Arc::clone(&info));
    Ok(info)
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn read_paper(root: &Path, citekey: &str) -> AppResult<PaperFile> {
    if citekey.is_empty() || citekey.contains(['/', '\\']) || citekey.starts_with('.') {
        return Err(AppError::invalid("Bad cite key").with_detail(citekey.to_string()));
    }
    let path = root.join(PaperFile::rel_path(citekey));
    let text = std::fs::read_to_string(&path)
        .map_err(|_| AppError::not_found("Paper not found").with_detail(citekey.to_string()))?;
    PaperFile::parse(&text).map_err(|e| AppError::invalid("Paper file is not valid TOML").with_detail(e.to_string()))
}

pub async fn open(
    state: &AppState,
    project_id: ProjectId,
    citekey: String,
    sha: Option<String>,
) -> AppResult<ReaderDoc> {
    let project = state.store.get_project(project_id)?.ok_or_else(|| AppError::not_found("Project not found"))?;
    let paper = {
        let root = project.path.clone();
        let key = citekey.clone();
        blocking(move || read_paper(&root, &key)).await?
    };
    let sha = match sha {
        Some(s) => s,
        None => {
            paper.primary_pdf().map(|a| a.sha.clone()).ok_or_else(|| AppError::not_found("This paper has no PDF"))?
        }
    };
    let path = pdf_path(state, project_id, &sha)?;
    let info = info(state, path).await?;
    let last_page = paper.reading.page.min(info.page_count.saturating_sub(1));
    Ok(ReaderDoc {
        project_id,
        citekey,
        sha,
        page_count: info.page_count,
        pages: info.pages.clone(),
        has_text: info.has_text,
        sections: info.outline.clone(),
        last_page,
    })
}

pub async fn text_layer(state: &AppState, project_id: ProjectId, sha: String, page: u32) -> AppResult<pdf::TextLayer> {
    let path = pdf_path(state, project_id, &sha)?;
    blocking(move || engine().text_layer(&path, page)).await
}

pub async fn find(state: &AppState, project_id: ProjectId, sha: String, query: String) -> AppResult<Vec<pdf::FindHit>> {
    let path = pdf_path(state, project_id, &sha)?;
    blocking(move || engine().find(&path, &query)).await
}

pub async fn section_at(
    state: &AppState,
    project_id: ProjectId,
    sha: String,
    page: u32,
    y: f32,
) -> AppResult<Option<String>> {
    let path = pdf_path(state, project_id, &sha)?;
    let info = info(state, path).await?;
    Ok(pdf::layout::section_at(&info.outline, page, y).map(|s| s.title.clone()))
}

/// `twpdf://…` request → PNG bytes (`None` = 404). Called from `schemes::twpdf` off the main thread.
pub fn serve_pdf_uri(state: &AppState, uri: &str) -> Option<Vec<u8>> {
    let t = crate::schemes::parse_pdf(uri)?;
    serve(state, &t).map_err(|e| tracing::debug!(uri, error = %e, "twpdf")).ok()
}

fn serve(state: &AppState, t: &PdfTarget) -> AppResult<Vec<u8>> {
    let key = TileKey {
        sha: t.sha.clone(),
        page: t.page,
        scale: match t.image {
            PdfImage::Low => (pdf::LOW_RES_SCALE * 100.0).round() as u32,
            PdfImage::Tile { scale, .. } => scale,
        },
        tile: match t.image {
            PdfImage::Low => None,
            PdfImage::Tile { x, y, .. } => Some((x, y)),
        },
    };
    if let Some(b) = lock(&state.reader.tiles).get(&key) {
        return Ok(b.as_ref().clone());
    }
    let disk = disk(state);
    if let Some(b) = disk.get(&key) {
        lock(&state.reader.tiles).put(key, Arc::new(b.clone()));
        return Ok(b);
    }
    let path = pdf_path(state, t.project_id, &t.sha)?;
    let bytes = match t.image {
        PdfImage::Low => engine().render_page(&path, t.page, pdf::LOW_RES_SCALE, Priority::Visible)?,
        PdfImage::Tile { x, y, .. } => engine().render_tile(&path, t.page, key.scale(), (x, y), Priority::Visible)?,
    };
    disk.put(&key, &bytes);
    lock(&state.reader.tiles).put(key, Arc::new(bytes.clone()));
    Ok(bytes)
}

/// Where the 240 px first-page thumbnail of a PDF lives (shared by all projects: content-addressed).
pub fn thumbnail_path(state: &AppState, sha: &str) -> PathBuf {
    state.paths.cache.join("thumbs/paper").join(format!("{sha}.png"))
}

/// Render every demo paper thumbnail before the window exists. A screen shows a
/// paper's first page in the reading inspector; rendering it lazily through the
/// thumbnail scheme deadlocks WebKit's snapshot.
pub fn prewarm_demo_thumbnails(state: &AppState) {
    let started = std::time::Instant::now();
    let mut pdfs = Vec::new();
    let root = state.paths.data.parent().unwrap_or(&state.paths.data);
    collect_pdfs(root, &mut pdfs);
    for pdf in &pdfs {
        let Some(sha) = pdf.file_stem().and_then(|s| s.to_str()) else { continue };
        if let Err(e) = ensure_thumbnail(state, pdf, sha) {
            tracing::debug!(path = %pdf.display(), error = %e, "demo thumbnail prewarm failed");
        }
    }
    tracing::info!(
        papers = pdfs.len(),
        ms = started.elapsed().as_millis() as u64,
        "screens: paper thumbnails prewarmed"
    );
}

fn collect_pdfs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_pdfs(&path, out);
        } else if path.extension().is_some_and(|e| e == "pdf")
            && path.parent().and_then(|p| p.file_name()).is_some_and(|n| n == "pdf")
        {
            out.push(path);
        }
    }
}

/// Render and cache the thumbnail if missing (import calls this after storing a PDF).
///
/// The webview asks for one thumbnail from several scheme tasks at once (and
/// retries while the first render runs). Render one at a time and let the others
/// find the finished file: hundreds of concurrent PDFium jobs starve the engine
/// pool and the snapshot then never settles.
pub fn ensure_thumbnail(state: &AppState, pdf: &Path, sha: &str) -> AppResult<PathBuf> {
    ensure_thumbnail_inner(state, pdf, sha).map(|p| p.expect("waited for the thumbnail"))
}

fn ensure_thumbnail_inner(state: &AppState, pdf: &Path, sha: &str) -> AppResult<Option<PathBuf>> {
    static THUMB_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    if !pdf::is_sha16(sha) {
        return Err(AppError::invalid("Bad PDF id"));
    }
    let out = thumbnail_path(state, sha);
    if out.is_file() {
        return Ok(Some(out));
    }
    let _guard = THUMB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if out.is_file() {
        return Ok(Some(out));
    }
    let png = engine().thumbnail(pdf)?;
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = out.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(&tmp, &png)?;
    tw_core::fsutil::rename(&tmp, &out)?;
    prune_thumbnails(out.parent().unwrap_or(Path::new(".")), THUMBNAIL_CAP);
    Ok(Some(out))
}

/// Keep the newest `cap` first-page thumbnails (content-addressed: recent reads
/// bump the mtime, so the least recently read papers are dropped first).
fn prune_thumbnails(dir: &Path, cap: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(PathBuf, std::time::SystemTime)> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "png"))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((e.path(), m.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH)))
        })
        .collect();
    if files.len() <= cap {
        return;
    }
    files.sort_by_key(|(_, t)| *t);
    for (path, _) in files.drain(..files.len() - cap) {
        let _ = std::fs::remove_file(path);
    }
}

/// A served thumbnail becomes the most recently used one.
fn touch_thumbnail(path: &Path) {
    if let Ok(f) = std::fs::File::options().append(true).open(path) {
        let _ = f.set_modified(std::time::SystemTime::now());
    }
}

/// `twthumb://paper/<project-id>/<sha>` → the thumbnail file (rendered on first request).
pub fn resolve_paper_thumb(state: &AppState, rest: &str) -> Option<PathBuf> {
    let (project, sha) = rest.split_once('/')?;
    let sha = sha.trim_end_matches(".png");
    if !pdf::is_sha16(sha) {
        return None;
    }
    let cached = thumbnail_path(state, sha);
    if cached.is_file() {
        touch_thumbnail(&cached);
        return Some(cached);
    }
    // `--screen` runs prewarm every demo thumbnail before the window and answer
    // the scheme synchronously (a deferred response stalls WebKit's snapshot), so
    // a miss there falls back to the UI's page stand-in instead of rendering.
    if state.cli.screen.is_some() {
        return None;
    }
    // The live app answers `twthumb` off the main thread (lib.rs), so a miss
    // (new import, evicted by the 500-entry cap) renders here.
    let project_id: ProjectId = project.to_ascii_uppercase().parse().ok()?;
    let pdf = pdf_path(state, project_id, sha).ok()?;
    ensure_thumbnail(state, &pdf, sha).ok()
}

/// Settings › Library & PDFs: current tile cache size in bytes.
pub fn cache_size(state: &AppState) -> u64 {
    disk(state).size()
}

/// Settings › Library & PDFs › Clear: drop memory + disk tiles (thumbnails stay).
pub fn clear_cache(state: &AppState) -> AppResult<()> {
    lock(&state.reader.tiles).clear();
    disk(state).clear().map_err(AppError::from)
}

/// Settings › Library & PDFs: apply a new cache limit (evicts in the background on next write).
pub fn set_cache_limit_mb(state: &AppState, mb: u32) {
    disk(state).set_limit(mb.max(64) as u64 * 1024 * 1024);
}

#[cfg(test)]
#[path = "reader_tests.rs"]
mod tests;
