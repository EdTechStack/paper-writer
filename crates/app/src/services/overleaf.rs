//! Issue 6b: Overleaf zip + git import (`06b-agent-brief.md`, slice `overleaf`).
//!
//! A zip is unpacked into a staging folder under `~/Thesis` (zip-slip safe, no
//! symlinks, size limits) and a git project is cloned with the user's personal
//! token. Both end at `services::adopt::detect_folder` for the Set up sheet; the
//! folder is renamed to the project title first.

use std::collections::{BTreeSet, HashSet};
use std::ffi::OsStr;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use tw_core::{AppError, AppResult, ErrorKind};
use zip::ZipArchive;

use crate::commands::adopt::AdoptDetection;
use crate::commands::sync::CloneProgress;
use crate::services::blocking;
use crate::state::AppState;

pub(crate) mod token;

/// Zip limits from `06-latex.md` §10.
const MAX_ENTRIES: usize = 20_000;
const MAX_FILE_BYTES: u64 = 200 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;

const NO_TEX: &str = "This project has no .tex file with \\documentclass.";
const NOT_CREATED: &str = "This folder wasn't created by an Overleaf import.";

/// Folders this run imported and nobody has registered yet. `overleaf_discard`
/// only deletes one of these (Cancel on the Set up sheet).
fn created() -> &'static Mutex<HashSet<PathBuf>> {
    static CREATED: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    CREATED.get_or_init(|| Mutex::new(HashSet::new()))
}

fn record_created(path: &Path) {
    let path = dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    created().lock().expect("overleaf created folders").insert(path);
}

/// Unpack an Overleaf source zip into a new project folder under `~/Thesis`.
pub async fn import_zip(state: &AppState, path: PathBuf) -> AppResult<AdoptDetection> {
    let parent = state.paths.projects_default.clone();
    std::fs::create_dir_all(&parent)?;
    let base = path.file_stem().and_then(|s| s.to_str()).unwrap_or("overleaf-project");
    let root_name = tw_core::project::fs::folder_slug(base, "overleaf-project");
    let staging = staging_dir(&parent)?;
    let root = staging.path().join(root_name);
    blocking({
        let zip = path;
        let root = root.clone();
        move || extract_zip(&zip, &root)
    })
    .await?;
    let detection = detect(&root).await?;
    let target = move_to_projects(&parent, &root, &detection.title).await?;
    record_created(&target);
    Ok(located(detection, target))
}

/// Clone `https://git.overleaf.com/<id>` with a personal token into `~/Thesis`.
/// The clone's `origin` is removed afterwards: nothing can be pushed back.
pub async fn clone(
    state: &AppState,
    url: String,
    token: Option<String>,
    remember_token: bool,
    on_progress: impl Fn(CloneProgress) + Send + Sync + 'static,
) -> AppResult<AdoptDetection> {
    let url = normalize_git_url(&url)?;
    let explicit = token.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let store = token::keychain();
    let secret = resolve_token(explicit.clone(), store.as_ref())?;

    let parent = state.paths.projects_default.clone();
    std::fs::create_dir_all(&parent)?;
    let staging = staging_dir(&parent)?;
    let root = staging.path().join("overleaf-project");
    let progress = Arc::new(on_progress);
    let p = progress.clone();
    let credentials = vcs::Credentials::overleaf_token(&secret);
    blocking({
        let root = root.clone();
        move || {
            clone_repo(&url, &root, Some(credentials), |event| {
                p(match event {
                    vcs::clone::CloneProgress::Downloading { received, total, bytes } => CloneProgress::Downloading {
                        received_objects: received,
                        total_objects: total,
                        received_bytes: bytes,
                    },
                    vcs::clone::CloneProgress::CheckingOut => CloneProgress::CheckingOut,
                })
            })
        }
    })
    .await?;
    if remember_token && explicit.is_some() {
        store.set(&secret)?;
    }
    let detection = detect(&root).await?;
    let target = move_to_projects(&parent, &root, &detection.title).await?;
    record_created(&target);
    progress(CloneProgress::Done);
    Ok(located(detection, target))
}

/// A token is saved in the keyring (account `overleaf`) or kept for this session.
pub async fn token_saved(_state: &AppState) -> AppResult<bool> {
    Ok(token::keychain().state()?.has_token())
}

/// Where the Overleaf token lives: none, saved in the keyring, or kept until quitting.
pub async fn token_state(_state: &AppState) -> AppResult<token::OverleafTokenState> {
    token::keychain().state()
}

/// The user asked for the token in a locked keyring (Linux): waits for the desktop's dialog.
pub async fn unlock_token(_state: &AppState) -> AppResult<token::OverleafTokenState> {
    blocking(|| {
        token::unlock()?;
        token::keychain().state()
    })
    .await
}

pub async fn forget_token(_state: &AppState) -> AppResult<()> {
    token::keychain().forget()
}

/// Delete a folder this run imported for the Set up sheet, if it was not registered.
pub async fn discard(state: &AppState, path: PathBuf) -> AppResult<()> {
    let canonical = dunce::canonicalize(&path).unwrap_or_else(|_| path.clone());
    let parent =
        dunce::canonicalize(&state.paths.projects_default).unwrap_or_else(|_| state.paths.projects_default.clone());
    if canonical.parent() != Some(parent.as_path()) {
        return Err(AppError::invalid(NOT_CREATED));
    }
    if !created().lock().expect("overleaf created folders").contains(&canonical) {
        return Err(AppError::invalid(NOT_CREATED));
    }
    let registered = state
        .store
        .all_projects()?
        .into_iter()
        .any(|p| dunce::canonicalize(&p.path).map(|c| c == canonical).unwrap_or_else(|_| p.path == canonical));
    if registered {
        return Err(AppError::conflict("This project is already in use."));
    }
    let to_remove = canonical.clone();
    blocking(move || {
        if to_remove.exists() {
            std::fs::remove_dir_all(&to_remove)?;
        }
        Ok(())
    })
    .await?;
    created().lock().expect("overleaf created folders").remove(&canonical);
    Ok(())
}

// ── Helpers ──────────────────────────────────────────────────────────────────

fn staging_dir(parent: &Path) -> AppResult<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix(".overleaf-")
        .tempdir_in(parent)
        .map_err(|e| AppError::internal("Could not prepare the import folder").with_detail(e.to_string()))
}

/// Run the adopt detection and turn "no LaTeX project" into the sheet's error.
async fn detect(root: &Path) -> AppResult<AdoptDetection> {
    crate::services::adopt::detect_imported(root.to_path_buf()).await?.ok_or_else(|| AppError::invalid(NO_TEX))
}

/// Rename the detected folder to `<title-slug>` (`-2`, … when taken). Staging is
/// on the same filesystem, so this is a rename, never a copy.
async fn move_to_projects(parent: &Path, root: &Path, title: &str) -> AppResult<PathBuf> {
    let parent = parent.to_path_buf();
    let root = root.to_path_buf();
    let title = title.to_string();
    blocking(move || {
        let base = tw_core::project::fs::folder_slug(&title, "overleaf-project");
        let target = tw_core::project::fs::unique_dir(&parent, &base);
        tw_core::fsutil::rename(&root, &target)?;
        Ok(target)
    })
    .await
}

fn located(mut detection: AdoptDetection, path: PathBuf) -> AdoptDetection {
    detection.path = path.display().to_string();
    detection.path_display = tw_core::paths::display(&path);
    detection.registered = None;
    detection
}

fn overleaf_error(e: AppError) -> AppError {
    match e.kind {
        ErrorKind::Auth => AppError::auth("Overleaf refused the token."),
        _ => e,
    }
}

/// The token the clone uses: what the user typed, else the saved one. The store is
/// injected so tests never touch the Keychain.
fn resolve_token(explicit: Option<String>, store: &dyn token::TokenStore) -> AppResult<String> {
    if let Some(token) = explicit {
        return Ok(token);
    }
    store.get()?.filter(|t| !t.trim().is_empty()).ok_or_else(|| AppError::auth("Add your Overleaf token to continue."))
}

/// The clone half without detection (also used by tests). Blocking; removes the
/// remote so a later backup can never push to Overleaf.
fn clone_repo(
    url: &str,
    dest: &Path,
    credentials: Option<vcs::Credentials>,
    progress: impl FnMut(vcs::clone::CloneProgress),
) -> AppResult<()> {
    vcs::clone::clone(url, dest, credentials.as_ref(), progress).map_err(overleaf_error)?;
    vcs::remove_remote(dest)?;
    Ok(())
}

/// `https://git.overleaf.com/<id>` or `https://www.overleaf.com/project/<id>` →
/// the canonical git URL. Anything else is refused in plain words.
pub fn normalize_git_url(raw: &str) -> AppResult<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(bad_url());
    }
    let url = url::Url::parse(raw).map_err(|_| bad_url())?;
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(bad_url());
    }
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let segments: Vec<&str> =
        url.path_segments().map(|s| s.filter(|part| !part.is_empty()).collect()).unwrap_or_default();
    let id = match (host.as_str(), segments.as_slice()) {
        ("git.overleaf.com", [id]) => *id,
        ("www.overleaf.com" | "overleaf.com", ["project", id]) => *id,
        _ => return Err(bad_url()),
    };
    let id = id.strip_suffix(".git").unwrap_or(id);
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(bad_url());
    }
    Ok(format!("https://git.overleaf.com/{id}"))
}

fn bad_url() -> AppError {
    AppError::invalid("Use the Git URL from Overleaf (https://git.overleaf.com/…).")
}

// ── Zip unpacking ────────────────────────────────────────────────────────────

fn zip_err(e: zip::result::ZipError) -> AppError {
    AppError::invalid("Could not read the zip file").with_detail(e.to_string())
}

fn check_entries(entries: usize) -> AppResult<()> {
    if entries > MAX_ENTRIES {
        return Err(AppError::invalid("This zip has too many files (20,000 max)."));
    }
    Ok(())
}

fn check_sizes(file: u64, total: u64) -> AppResult<()> {
    if file > MAX_FILE_BYTES {
        return Err(AppError::invalid("A file in the zip is larger than 200 MB."));
    }
    if total > MAX_TOTAL_BYTES {
        return Err(AppError::invalid("This zip is larger than 2 GB when unpacked."));
    }
    Ok(())
}

/// Path of a safe, wanted entry: `None` is skipped junk. Refuses symlinks,
/// absolute paths and any `..`, even ones `enclosed_name` would fold away.
fn safe_name<R: Read>(entry: &zip::read::ZipFile<'_, R>) -> AppResult<Option<PathBuf>> {
    if entry.is_symlink() {
        return Err(AppError::invalid("This zip contains a symbolic link. Import refused."));
    }
    let name = entry.name().map_err(zip_err)?;
    let raw = Path::new(name.as_ref());
    if raw.is_absolute() || raw.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(AppError::invalid("This zip contains an unsafe file path. Import refused."));
    }
    let Some(rel) = entry.enclosed_name() else {
        return Err(AppError::invalid("This zip contains an unsafe file path. Import refused."));
    };
    let mut components = rel.components().filter_map(|c| match c {
        Component::Normal(name) => Some(name),
        _ => None,
    });
    let Some(first) = components.next() else { return Ok(None) };
    if first == OsStr::new("__MACOSX") || first == OsStr::new(".DS_Store") {
        return Ok(None);
    }
    if cfg!(windows) {
        tw_core::names::check_portable(&rel.to_string_lossy().replace('\\', "/"))?;
    }
    Ok(Some(rel))
}

/// Unpack `zip_path` into `root` after checking every limit. A zip with exactly
/// one top folder is flattened (Overleaf wraps some exports).
fn extract_zip(zip_path: &Path, root: &Path) -> AppResult<()> {
    let file = std::fs::File::open(zip_path)
        .map_err(|e| AppError::invalid("Could not open the zip file").with_detail(e.to_string()))?;
    let mut archive = ZipArchive::new(file).map_err(zip_err)?;
    check_entries(archive.len())?;

    // First pass: limits, safety, and the single top folder (if any).
    let mut tops: BTreeSet<PathBuf> = BTreeSet::new();
    let mut all_nested = true;
    let mut total = 0u64;
    for i in 0..archive.len() {
        let entry = archive
            .by_index_with_options(i, zip::ZipReadOptions::new().enforce_header_consistency(true))
            .map_err(zip_err)?;
        let Some(rel) = safe_name(&entry)? else { continue };
        let size = entry.size();
        total = total.saturating_add(size);
        check_sizes(size, total)?;
        let mut components = rel.components().filter_map(|c| match c {
            Component::Normal(name) => Some(name),
            _ => None,
        });
        let Some(first) = components.next() else { continue };
        if components.next().is_none() && !entry.is_dir() {
            all_nested = false;
        }
        tops.insert(PathBuf::from(first));
    }
    let top = if all_nested && tops.len() == 1 { tops.into_iter().next() } else { None };

    // Second pass: write. Files are capped again while copying (a lying header
    // must not fill the disk).
    std::fs::create_dir_all(root)?;
    let mut written = 0u64;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index_with_options(i, zip::ZipReadOptions::new().enforce_header_consistency(true))
            .map_err(zip_err)?;
        let Some(rel) = safe_name(&entry)? else { continue };
        let rel = match &top {
            Some(top) => match rel.strip_prefix(top) {
                Ok(inside) => inside.to_path_buf(),
                Err(_) => continue,
            },
            None => rel,
        };
        if rel.as_os_str().is_empty() {
            continue;
        }
        let out = root.join(&rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out_file = std::fs::File::create(&out)?;
        let mut limited = entry.by_ref().take(MAX_FILE_BYTES + 1);
        let copied = std::io::copy(&mut limited, &mut out_file)?;
        if copied > MAX_FILE_BYTES {
            let _ = out_file.flush();
            return Err(AppError::invalid("A file in the zip is larger than 200 MB."));
        }
        written = written.saturating_add(copied);
        if written > MAX_TOTAL_BYTES {
            let _ = out_file.flush();
            return Err(AppError::invalid("This zip is larger than 2 GB when unpacked."));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "overleaf_tests.rs"]
mod tests;
