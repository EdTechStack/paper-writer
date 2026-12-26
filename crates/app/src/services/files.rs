//! Issue 2b: Folder pane file operations (§B4), bibliography entries (§B3), the
//! preview window's saved state (§B5, window handling in `crate::window`) and
//! one-time UI hints (§B1).
//!
//! Every operation emits `fs://changed` with the touched paths right away (the
//! project watcher reports them too, ~150 ms later), so the Folder pane can
//! refetch `files_tree` without waiting for FSEvents.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tw_core::project::Manifest;
use tw_core::{AppError, AppResult, ProjectId};

use crate::commands::files::{BibEntryDto, FileNode, FileNodeKind, PreviewWindowState};
use crate::events::FsChanged;
use crate::services::write::store::{check_rel_path, content_hash};
use crate::services::write::{self, WriteSession};
use crate::state::AppState;

// ── Paths ───────────────────────────────────────────────────────────────────

/// Never listed in the Folder pane (and never served by `twfile://`).
pub fn is_hidden(name: &str, top_level: bool) -> bool {
    matches!(name, ".git" | ".thesis" | ".DS_Store") || (top_level && name == "exports")
}

/// Validate a project-relative path for the Folder pane: no `..`/absolute
/// paths, no hidden segments (`.git`, `.thesis`, dotfiles), not under
/// `exports/`, and (after resolving symlinks of the existing part) inside the
/// project root.
pub fn resolve(root: &Path, rel: &str) -> AppResult<PathBuf> {
    check_rel_path(rel)?;
    let first = rel.split('/').next().unwrap_or("");
    if rel.split('/').any(|s| s.starts_with('.')) || first == "exports" {
        return Err(AppError::invalid("That location is not part of the project").with_detail(rel.to_string()));
    }
    let abs = root.join(rel);
    let canon_root = dunce::canonicalize(root)?;
    // The deepest existing ancestor must stay inside the project (symlinks).
    let mut probe = abs.as_path();
    loop {
        if let Ok(c) = dunce::canonicalize(probe) {
            if !c.starts_with(&canon_root) {
                return Err(AppError::invalid("That location is outside the project").with_detail(rel.to_string()));
            }
            break;
        }
        match probe.parent() {
            Some(p) => probe = p,
            None => break,
        }
    }
    Ok(abs)
}

fn session(state: &AppState, project_id: ProjectId) -> AppResult<Arc<WriteSession>> {
    state.write.get(state, project_id)
}

fn fs_changed(state: &AppState, project_id: ProjectId, paths: Vec<String>) {
    state.notifier().fs_changed(FsChanged { project_id: project_id.to_string(), paths });
}

// ── Tree ────────────────────────────────────────────────────────────────────

pub fn node_kind(name: &str, is_dir: bool) -> FileNodeKind {
    if is_dir {
        return FileNodeKind::Folder;
    }
    if doc_tools::Lang::is_prose_path(name) {
        return FileNodeKind::Typ;
    }
    match name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).as_deref() {
        Some("bib") => FileNodeKind::Bib,
        Some("toml") => FileNodeKind::Toml,
        Some("png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "bmp" | "tif" | "tiff" | "heic") => FileNodeKind::Image,
        Some("pdf") => FileNodeKind::Pdf,
        Some("txt" | "md" | "csv" | "tsv" | "json" | "yml" | "yaml" | "csl" | "tex" | "xml" | "html" | "css") => {
            FileNodeKind::Text
        }
        _ => FileNodeKind::Other,
    }
}

/// The project tree for 03F. `bib_count` returns the entry count of a `.bib` file.
pub fn build_tree(root: &Path, manifest: Option<&Manifest>, bib_count: &dyn Fn(&str) -> usize) -> Vec<FileNode> {
    fn walk(
        root: &Path,
        dir: &Path,
        rel_dir: &str,
        manifest: Option<&Manifest>,
        bib_count: &dyn Fn(&str) -> usize,
    ) -> Vec<FileNode> {
        let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
        let mut out: Vec<FileNode> = Vec::new();
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if is_hidden(&name, rel_dir.is_empty()) {
                continue;
            }
            // Follow symlinks for the type, but never recurse out of the project.
            let Ok(meta) = std::fs::metadata(e.path()) else { continue };
            let path = if rel_dir.is_empty() { name.clone() } else { format!("{rel_dir}/{name}") };
            let is_dir = meta.is_dir();
            let inside = !e.file_type().is_ok_and(|t| t.is_symlink())
                || dunce::canonicalize(e.path())
                    .is_ok_and(|c| dunce::canonicalize(root).is_ok_and(|r| c.starts_with(r)));
            let children =
                if is_dir && inside { walk(root, &e.path(), &path, manifest, bib_count) } else { Vec::new() };
            let detail =
                if is_dir { Some(children.len().to_string()) } else { file_detail(&path, &name, manifest, bib_count) };
            out.push(FileNode { kind: node_kind(&name, is_dir), name, path, is_dir, detail, children });
        }
        out.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then(a.name.cmp(&b.name))
        });
        out
    }
    walk(root, root, "", manifest, bib_count)
}

fn file_detail(
    path: &str,
    name: &str,
    manifest: Option<&Manifest>,
    bib_count: &dyn Fn(&str) -> usize,
) -> Option<String> {
    if let Some(c) = manifest.and_then(|m| m.outline.chapters.iter().find(|c| c.file == path)) {
        return Some(c.title.clone());
    }
    if path == "template.typ" {
        return Some("Document Settings".into());
    }
    if path == "dictionary.txt" {
        return Some("Spelling".into());
    }
    if name.to_ascii_lowercase().ends_with(".bib") {
        let n = bib_count(path);
        return Some(if n == 1 { "1 reference".into() } else { format!("{n} references") });
    }
    None
}

pub async fn tree(state: &AppState, project_id: ProjectId) -> AppResult<Vec<FileNode>> {
    let s = session(state, project_id)?;
    // Entry counts from the same (cached) parse as `bib_entries`.
    let mut counts: HashMap<String, usize> = HashMap::new();
    for (file, text) in bib_texts(&s).await {
        counts.insert(file.clone(), parse_bib_cached(&file, &text).len());
    }
    let root = s.root().to_path_buf();
    let manifest = s.manifest().ok();
    crate::services::blocking(move || {
        Ok(build_tree(&root, manifest.as_ref(), &|p| {
            counts.get(p).copied().unwrap_or_else(|| count_bib_file(&root, p))
        }))
    })
    .await
}

/// `.bib` files outside the scanned set (e.g. under `library/`): parse from disk.
fn count_bib_file(root: &Path, rel: &str) -> usize {
    std::fs::read_to_string(root.join(rel)).map(|t| parse_bib_cached(rel, &t).len()).unwrap_or(0)
}

// ── Create / rename / trash / import ────────────────────────────────────────

pub async fn create(state: &AppState, project_id: ProjectId, path: &str, is_dir: bool) -> AppResult<String> {
    let s = session(state, project_id)?;
    let abs = resolve(s.root(), path)?;
    tw_core::names::check_new(s.root(), path)?;
    if std::fs::symlink_metadata(&abs).is_ok() {
        return Err(AppError::conflict("An item with this name already exists").with_detail(path.to_string()));
    }
    if is_dir {
        std::fs::create_dir_all(&abs)?;
    } else {
        if let Some(dir) = abs.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::OpenOptions::new().write(true).create_new(true).open(&abs)?;
    }
    fs_changed(state, project_id, vec![path.to_string()]);
    Ok(path.to_string())
}

pub async fn rename(state: &AppState, project_id: ProjectId, from: &str, to: &str) -> AppResult<String> {
    let s = session(state, project_id)?;
    resolve(s.root(), from)?;
    resolve(s.root(), to)?;
    if to.rsplit('/').next().is_some_and(|n| n.trim().is_empty()) {
        return Err(AppError::invalid("Give it a name"));
    }
    tw_core::names::check_new(s.root(), to)?;
    s.move_path(from, to).await?;
    fs_changed(state, project_id, vec![from.to_string(), to.to_string()]);
    Ok(to.to_string())
}

pub async fn trash(state: &AppState, project_id: ProjectId, path: &str) -> AppResult<()> {
    let s = session(state, project_id)?;
    resolve(s.root(), path)?;
    s.trash_path(path).await?;
    fs_changed(state, project_id, vec![path.to_string()]);
    Ok(())
}

/// `name.ext` → `name 2.ext`, `name 3.ext`, … (Finder style) until free.
pub fn unique_name(dir: &Path, name: &str) -> String {
    if std::fs::symlink_metadata(dir.join(name)).is_err() {
        return name.to_string();
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    (2..)
        .map(|n| format!("{stem} {n}{ext}"))
        .find(|c| std::fs::symlink_metadata(dir.join(c)).is_err())
        .expect("unbounded")
}

pub fn import_into(root: &Path, sources: &[String], dir: &str) -> AppResult<Vec<String>> {
    let target = if dir.is_empty() { root.to_path_buf() } else { resolve(root, dir)? };
    std::fs::create_dir_all(&target)?;
    let mut out = Vec::with_capacity(sources.len());
    for src in sources {
        let src = PathBuf::from(src);
        if !src.is_absolute() || !src.is_file() {
            return Err(AppError::not_found("Only files can be added").with_detail(src.display().to_string()));
        }
        let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".into());
        let name = unique_name(&target, &name);
        std::fs::copy(&src, target.join(&name))?;
        out.push(if dir.is_empty() { name } else { format!("{dir}/{name}") });
    }
    Ok(out)
}

pub async fn import(
    state: &AppState,
    project_id: ProjectId,
    sources: Vec<String>,
    dir: &str,
) -> AppResult<Vec<String>> {
    let s = session(state, project_id)?;
    let root = s.root().to_path_buf();
    let dir_owned = dir.trim_matches('/').to_string();
    let out = crate::services::blocking(move || import_into(&root, &sources, &dir_owned)).await?;
    fs_changed(state, project_id, out.clone());
    Ok(out)
}

// ── Finder / Quick Look / default app ───────────────────────────────────────

fn existing(state: &AppState, project_id: ProjectId, path: &str) -> AppResult<PathBuf> {
    let s = session(state, project_id)?;
    let abs = resolve(s.root(), path)?;
    if !abs.exists() {
        return Err(AppError::not_found("File not found").with_detail(path.to_string()));
    }
    Ok(abs)
}

pub async fn reveal(state: &AppState, project_id: ProjectId, path: Option<&str>) -> AppResult<()> {
    let is_folder = path.is_none_or(|p| p.is_empty());
    let abs = match path {
        Some(p) if !p.is_empty() => existing(state, project_id, p)?,
        _ => session(state, project_id)?.root().to_path_buf(),
    };
    #[cfg(target_os = "linux")]
    {
        // FileManager1.ShowItems handles both a file (select it) and the folder (open it).
        let _ = is_folder;
        reveal_item(&abs)
    }
    #[cfg(not(target_os = "linux"))]
    {
        if is_folder {
            // The project folder itself: open it in the file manager (Mac opens the folder).
            return open_path(&abs);
        }
        tauri_plugin_opener::reveal_item_in_dir(&abs)
            .map_err(|e| AppError::internal("Could not reveal the item").with_detail(e.to_string()))
    }
}

/// Reveal a file (selected) or a folder in the system file manager.
/// Linux asks `org.freedesktop.FileManager1.ShowItems`; when no file manager
/// owns that name it opens the parent folder with `xdg-open`.
pub fn reveal_item(abs: &Path) -> AppResult<()> {
    #[cfg(target_os = "linux")]
    {
        let path = abs.to_path_buf();
        let via_dbus = std::thread::scope(|s| {
            s.spawn(|| reveal_linux(&path)).join().unwrap_or_else(|_| Err("file manager thread panicked".into()))
        });
        match via_dbus {
            Ok(()) => Ok(()),
            Err(e) => {
                tracing::info!(error = %e, path = %abs.display(), "FileManager1.ShowItems unavailable; using xdg-open");
                let folder = if abs.is_dir() { abs } else { abs.parent().unwrap_or(abs) };
                xdg_open(folder)
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        tauri_plugin_opener::reveal_item_in_dir(abs)
            .map_err(|e| AppError::internal("Could not reveal the item").with_detail(e.to_string()))
    }
}

#[cfg(target_os = "linux")]
fn reveal_linux(path: &Path) -> Result<(), String> {
    use zbus::proxy;

    #[proxy(
        interface = "org.freedesktop.FileManager1",
        default_service = "org.freedesktop.FileManager1",
        default_path = "/org/freedesktop/FileManager1"
    )]
    trait FileManager1 {
        fn ShowItems(&self, uris: Vec<&str>, startup_id: &str) -> zbus::Result<()>;
    }

    let uri = url::Url::from_file_path(path).map_err(|_| "not a local path".to_string())?;
    let connection = zbus::blocking::connection::Builder::session()
        .and_then(|b| b.method_timeout(std::time::Duration::from_secs(3)).build())
        .map_err(|e| e.to_string())?;
    let proxy = FileManager1ProxyBlocking::new(&connection).map_err(|e| e.to_string())?;
    proxy.ShowItems(vec![uri.as_str()], "").map_err(|e| e.to_string())
}

/// `xdg-open` on a folder, through the app's spawn seam (minimal environment + own group).
/// `launch_detached` does not tie it to this thread with `PR_SET_PDEATHSIG`.
#[cfg(target_os = "linux")]
fn xdg_open(folder: &Path) -> AppResult<()> {
    use std::process::{Command, Stdio};
    let mut cmd = Command::new("xdg-open");
    cmd.arg(folder).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // clean_env already passes DISPLAY, WAYLAND_DISPLAY, DBUS_SESSION_BUS_ADDRESS,
    // XDG_RUNTIME_DIR, XDG_CURRENT_DESKTOP, XDG_SESSION_TYPE, XDG_CONFIG_HOME,
    // USER, LOGNAME, HOME and locale. These are the rest a desktop opener needs.
    tw_core::process::clean_env(
        &mut cmd,
        &["PATH", "XDG_DATA_DIRS", "XDG_CONFIG_DIRS", "XDG_DATA_HOME", "XDG_CACHE_HOME"],
    );
    tw_core::process::launch_detached(&mut cmd).map_err(|e| {
        AppError::internal(format!("Could not open {}", tw_core::words::FILE_MANAGER)).with_detail(e.to_string())
    })
}

pub async fn quick_look(state: &AppState, project_id: ProjectId, path: &str) -> AppResult<()> {
    let abs = existing(state, project_id, path)?;
    if cfg!(target_os = "macos") {
        // Detached: the panel stays until the user closes it.
        std::process::Command::new("/usr/bin/qlmanage")
            .arg("-p")
            .arg(&abs)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| AppError::internal("Quick Look failed").with_detail(e.to_string()))?;
        return Ok(());
    }
    open_path(&abs)
}

pub async fn open_default(state: &AppState, project_id: ProjectId, path: &str) -> AppResult<()> {
    open_path(&existing(state, project_id, path)?)
}

fn open_path(abs: &Path) -> AppResult<()> {
    tauri_plugin_opener::open_path(abs, None::<&str>)
        .map_err(|e| AppError::internal("Could not open the item").with_detail(e.to_string()))
}

// ── Bibliography (§B3) ──────────────────────────────────────────────────────

/// Parsed entries per `.bib` path, keyed by content hash (open buffer or disk).
type BibCache = Mutex<HashMap<String, (u64, Arc<Vec<BibEntryDto>>)>>;
static BIB_CACHE: std::sync::OnceLock<BibCache> = std::sync::OnceLock::new();

/// Folders whose `.bib` files are not the project's bibliography (Issue 3 library).
const BIB_SKIP_DIRS: &[&str] = &["library"];

/// The project's `.bib` files (root first, `refs.bib` first) with their text.
async fn bib_texts(s: &WriteSession) -> Vec<(String, String)> {
    let mut files: Vec<String> = write::walk_files(s.root())
        .into_iter()
        .filter(|f| f.to_ascii_lowercase().ends_with(".bib"))
        .filter(|f| !BIB_SKIP_DIRS.contains(&f.split('/').next().unwrap_or("")) || !f.contains('/'))
        .collect();
    files.sort_by_key(|f| (f.contains('/'), f != "refs.bib", f.clone()));
    let mut out = Vec::with_capacity(files.len());
    for f in files {
        if let Some(t) = s.text_opt(&f).await {
            out.push((f, t));
        }
    }
    out
}

fn parse_bib_cached(file: &str, text: &str) -> Arc<Vec<BibEntryDto>> {
    let h = content_hash(text);
    let cache = BIB_CACHE.get_or_init(Default::default);
    if let Some((hash, entries)) = cache.lock().expect("bib cache").get(file)
        && *hash == h
    {
        return entries.clone();
    }
    let entries = Arc::new(parse_bib(file, text));
    cache.lock().expect("bib cache").insert(file.to_string(), (h, entries.clone()));
    entries
}

/// Parse a `.bib` file. A syntax error anywhere makes `biblatex` reject the
/// whole file, so on failure each `@entry` is parsed on its own (a half-typed
/// entry doesn't hide the others).
pub fn parse_bib(file: &str, text: &str) -> Vec<BibEntryDto> {
    if let Ok(bib) = biblatex::Bibliography::parse(text) {
        return bib.iter().map(|e| entry_dto(e, file)).collect();
    }
    let mut out = Vec::new();
    let mut starts: Vec<usize> = text.match_indices('@').map(|(i, _)| i).filter(|&i| at_line_start(text, i)).collect();
    starts.push(text.len());
    for w in starts.windows(2) {
        if let Ok(bib) = biblatex::Bibliography::parse(&text[w[0]..w[1]]) {
            out.extend(bib.iter().map(|e| entry_dto(e, file)));
        }
    }
    out
}

fn at_line_start(text: &str, i: usize) -> bool {
    text[..i].chars().rev().take_while(|c| *c != '\n').all(char::is_whitespace)
}

fn entry_dto(e: &biblatex::Entry, file: &str) -> BibEntryDto {
    use biblatex::ChunksExt;
    let field = |k: &str| e.get(k).map(|c| clean_latex(&c.format_verbatim())).filter(|s| !s.is_empty());
    let authors = e
        .get_as::<Vec<biblatex::Person>>("author")
        .or_else(|_| e.get_as::<Vec<biblatex::Person>>("editor"))
        .map(|ps| {
            ps.iter()
                .map(|p| {
                    let name = clean_latex(&p.name);
                    if p.prefix.is_empty() { name } else { format!("{} {name}", clean_latex(&p.prefix)) }
                })
                .filter(|n| !n.is_empty() && n != "others")
                .collect()
        })
        .unwrap_or_default();
    let year = field("year").or_else(|| field("date")).and_then(|d| {
        let digits: String = d.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
        (digits.len() == 4).then_some(digits)
    });
    let venue = ["journal", "journaltitle", "booktitle", "publisher", "school", "institution", "organization"]
        .iter()
        .find_map(|k| field(k));
    BibEntryDto {
        key: e.key.clone(),
        authors,
        year,
        title: field("title").unwrap_or_default(),
        venue,
        entry_type: e.entry_type.to_string().to_ascii_lowercase(),
        file: file.to_string(),
    }
}

/// Strip what `biblatex` leaves of LaTeX markup: braces, `\emph{…}`-style
/// commands, `~`, doubled spaces.
pub fn clean_latex(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' => {}
            '~' => out.push(' '),
            '\\' => {
                // `\&`, `\%`, `\_` → the character; `\emph`, `\textit` → dropped.
                match chars.peek() {
                    Some(n) if !n.is_ascii_alphabetic() => {
                        out.push(*n);
                        chars.next();
                    }
                    _ => {
                        while chars.peek().is_some_and(char::is_ascii_alphabetic) {
                            chars.next();
                        }
                    }
                }
            }
            _ => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub async fn bib_entries(state: &AppState, project_id: ProjectId) -> AppResult<Vec<BibEntryDto>> {
    let s = session(state, project_id)?;
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (file, text) in bib_texts(&s).await {
        for e in parse_bib_cached(&file, &text).iter() {
            // The first file wins on duplicate keys (Typst would reject them anyway).
            if seen.insert(e.key.clone()) {
                out.push(e.clone());
            }
        }
    }
    Ok(out)
}

// ── Preview window state + hints (`.thesis/ui.json`) ────────────────────────

pub async fn preview_window_open(app: &tauri::AppHandle, state: &AppState, project_id: ProjectId) -> AppResult<()> {
    crate::window::open_preview_window(app, state, project_id)
}

pub async fn preview_window_close(app: &tauri::AppHandle, project_id: ProjectId) -> AppResult<()> {
    crate::window::close_preview_window(app, project_id);
    Ok(())
}

pub async fn preview_window_is_open(app: &tauri::AppHandle, project_id: ProjectId) -> AppResult<bool> {
    Ok(crate::window::preview_window(app, project_id).is_some())
}

pub async fn preview_window_state_get(
    state: &AppState,
    project_id: ProjectId,
) -> AppResult<Option<PreviewWindowState>> {
    Ok(write::read_ui_file(session(state, project_id)?.root()).preview_window)
}

/// The UI persists zoom here. The frame is owned by Rust (saved on move/resize),
/// so an already saved frame is kept; the given one is used only when none exists.
pub async fn preview_window_state_set(state: &AppState, project_id: ProjectId, s: PreviewWindowState) -> AppResult<()> {
    write::update_ui_file(session(state, project_id)?.root(), |f| {
        f.preview_window = Some(match f.preview_window.take() {
            Some(old) => PreviewWindowState { zoom: s.zoom, ..old },
            None => s,
        });
    })
}

pub async fn hints_seen(state: &AppState, project_id: ProjectId) -> AppResult<Vec<String>> {
    Ok(write::read_ui_file(session(state, project_id)?.root()).hints)
}

pub async fn hint_mark_seen(state: &AppState, project_id: ProjectId, hint: &str) -> AppResult<()> {
    let hint = hint.trim();
    if hint.is_empty() {
        return Err(AppError::invalid("Empty hint id"));
    }
    write::update_ui_file(session(state, project_id)?.root(), |f| {
        if !f.hints.iter().any(|h| h == hint) {
            f.hints.push(hint.to_string());
        }
    })
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
