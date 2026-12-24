//! The engine's Typst `World`: project root + in-memory overlay of open
//! buffers (edited in place with `Source::edit`, so comemo caches stay warm),
//! fonts only from the given directories (plus system fonts on request),
//! packages from the components cache / local template namespace, downloads
//! allow-listed to `packages.typst.org` with progress events.

use std::any::Any;
use std::collections::{BTreeMap, HashMap};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration as StdDuration, Instant};

use ecow::EcoString;
use engine_protocol::{EngineEvent, OpenProject, TextEdit};
use typst::diag::{FileResult, PackageError, PackageResult};
use typst::foundations::{Bytes, Datetime, Dict, Duration, IntoValue, Str};
use typst::syntax::package::PackageSpec;
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_ide::IdeWorld;
use typst_kit::datetime::Time;
use typst_kit::downloader::{Downloader, SystemDownloader};
use typst_kit::files::{FileLoader, FileStore, FsRoot};
use typst_kit::packages::{FsPackages, UniversePackages};

use super::fonts::Fonts;
use crate::EventSink;

/// The only host the engine may contact (overview §11).
pub const PACKAGE_HOST: &str = "packages.typst.org";

pub struct EngineWorld {
    root: PathBuf,
    main: FileId,
    library: LazyHash<Library>,
    fonts: Arc<Fonts>,
    files: FileStore<Loader>,
    /// Open buffers, edited in place (`Source::edit`).
    overlays: HashMap<FileId, Source>,
    time: Time,
    /// Project files for path completions (scanned lazily once per `Open`).
    file_list: OnceLock<Vec<FileId>>,
}

/// Build the `Library` for a set of `sys.inputs`.
pub fn library(inputs: &BTreeMap<String, String>) -> LazyHash<Library> {
    let mut dict = Dict::new();
    for (k, v) in inputs {
        dict.insert(Str::from(k.as_str()), Str::from(v.as_str()).into_value());
    }
    LazyHash::new(Library::builder().with_inputs(dict).build())
}

impl EngineWorld {
    pub fn new(open: &OpenProject, fonts: Arc<Fonts>, events: EventSink) -> Result<Self, String> {
        let root = dunce::canonicalize(&open.root).map_err(|e| format!("project root {}: {e}", open.root.display()))?;
        let main = file_id(&open.main)?;

        let packages = Packages {
            exact: open
                .local_packages
                .iter()
                .filter_map(|p| p.spec.parse::<PackageSpec>().ok().map(|s| (s, p.path.clone())))
                .collect(),
            namespaces: open.package_namespaces.iter().map(|n| (n.namespace.clone(), n.dir.clone())).collect(),
            cache: open.package_cache.clone().map(FsPackages::new),
            universe: open.allow_package_downloads.then(|| {
                UniversePackages::new(AllowListed {
                    inner: SystemDownloader::new(concat!("tw-typst-engine/", env!("CARGO_PKG_VERSION"))),
                    events: events.clone(),
                })
            }),
            events,
        };

        let loader = Loader { project: FsRoot::new(root.clone()), packages };
        Ok(Self {
            root,
            main,
            library: library(&open.inputs),
            fonts,
            files: FileStore::new(loader),
            overlays: HashMap::new(),
            time: Time::system(),
            file_list: OnceLock::new(),
        })
    }

    /// Replace `sys.inputs` (takes effect on the next compile).
    pub fn set_library(&mut self, library: LazyHash<Library>) -> LazyHash<Library> {
        std::mem::replace(&mut self.library, library)
    }

    /// Set (or clear) an overlay file. A new overlay reuses the parsed disk
    /// version (if any) and replaces its text incrementally.
    pub fn set_overlay(&mut self, path: &str, content: Option<String>) -> Result<(), String> {
        let id = file_id(path)?;
        match content {
            Some(text) => {
                if let Some(source) = self.overlays.get_mut(&id) {
                    source.replace(&text);
                } else {
                    let source = match self.files.source(id) {
                        Ok(mut s) => {
                            s.replace(&text);
                            s
                        }
                        Err(_) => Source::new(id, text),
                    };
                    self.overlays.insert(id, source);
                }
            }
            None => {
                self.overlays.remove(&id);
            }
        }
        self.file_list.take();
        Ok(())
    }

    /// Apply incremental edits to a file (an overlay is created from the disk
    /// version when the file isn't open yet).
    pub fn update(&mut self, path: &str, edits: &[TextEdit]) -> Result<(), String> {
        let id = file_id(path)?;
        if !self.overlays.contains_key(&id) {
            let source = self.files.source(id).map_err(|e| format!("{path}: {e}"))?;
            self.overlays.insert(id, source);
        }
        let source = self.overlays.get_mut(&id).expect("overlay present");
        for (i, edit) in edits.iter().enumerate() {
            let text = source.text();
            let (start, end) = (edit.start as usize, edit.end as usize);
            if start > end || end > text.len() || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
                return Err(format!(
                    "{path}: edit {i} ({start}..{end}) is out of bounds or splits a character (len {})",
                    text.len()
                ));
            }
            source.edit(start..end, &edit.text);
        }
        Ok(())
    }

    /// Current text of a project file (overlay, else disk).
    pub fn source_of(&self, path: &str) -> Result<Source, String> {
        let id = file_id(path)?;
        self.source(id).map_err(|e| format!("{path}: {e}"))
    }

    /// Mark disk files stale before a compile (keeps parsed sources for
    /// incremental reparsing) and refresh "today".
    pub fn reset(&mut self) {
        self.files.reset();
        self.time.reset();
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn fonts(&self) -> &Fonts {
        &self.fonts
    }
}

/// Project file id of a project-relative path.
pub fn file_id(path: &str) -> Result<FileId, String> {
    let vpath = VirtualPath::new(path).map_err(|e| format!("invalid path {path}: {e:?}"))?;
    Ok(RootedPath::new(VirtualRoot::Project, vpath).intern())
}

impl World for EngineWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        self.fonts.book()
    }
    fn main(&self) -> FileId {
        self.main
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if let Some(source) = self.overlays.get(&id) {
            return Ok(source.clone());
        }
        self.files.source(id)
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if let Some(source) = self.overlays.get(&id) {
            return Ok(Bytes::from_string(source.clone()));
        }
        self.files.file(id)
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.font(index)
    }
    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        self.time.today(offset)
    }
}

impl IdeWorld for EngineWorld {
    fn upcast(&self) -> &dyn World {
        self
    }

    fn files(&self) -> Vec<FileId> {
        self.file_list
            .get_or_init(|| {
                let mut out = Vec::new();
                scan_files(&self.root, &self.root, 0, &mut out);
                for id in self.overlays.keys() {
                    if !out.contains(id) {
                        out.push(*id);
                    }
                }
                out
            })
            .clone()
    }
}

/// Project files for path completion (skips hidden dirs and `exports/`).
fn scan_files(root: &Path, dir: &Path, depth: usize, out: &mut Vec<FileId>) {
    if depth > 6 || out.len() > 2000 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || (depth == 0 && name == "exports") {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            scan_files(root, &path, depth + 1, out);
        } else if let Ok(rel) = path.strip_prefix(root) {
            let rel = rel.to_string_lossy().replace('\\', "/");
            if let Ok(id) = file_id(&rel) {
                out.push(id);
            }
        }
    }
}

struct Loader {
    project: FsRoot,
    packages: Packages,
}

impl FileLoader for Loader {
    fn load(&self, id: FileId) -> FileResult<Bytes> {
        match id.root() {
            VirtualRoot::Project => self.project.load(id.vpath()).map(|bytes| plain_line_ends(id, bytes)),
            VirtualRoot::Package(spec) => self.packages.obtain(spec)?.load(id.vpath()),
        }
    }
}

/// Project sources use `\n` in the engine, like `tw_core::fsutil::read_text` in the app:
/// positions in a file with Windows line ends must mean the same on both sides.
fn plain_line_ends(id: FileId, bytes: Bytes) -> Bytes {
    match std::str::from_utf8(&bytes) {
        Ok(text) if id.vpath().get_with_slash().ends_with(".typ") && text.contains("\r\n") => {
            Bytes::from_string(text.replace("\r\n", "\n"))
        }
        _ => bytes,
    }
}

struct Packages {
    exact: Vec<(PackageSpec, PathBuf)>,
    namespaces: Vec<(String, PathBuf)>,
    cache: Option<FsPackages>,
    universe: Option<UniversePackages>,
    events: EventSink,
}

impl Packages {
    fn obtain(&self, spec: &PackageSpec) -> PackageResult<FsRoot> {
        if let Some((_, path)) = self.exact.iter().find(|(s, _)| s == spec)
            && path.is_dir()
        {
            return Ok(FsRoot::new(path.clone()));
        }
        if let Some((_, dir)) = self.namespaces.iter().find(|(ns, _)| ns.as_str() == spec.namespace.as_str()) {
            return find_versioned(&dir.join(spec.name.as_str()), &spec.version.to_string())
                .map(FsRoot::new)
                .ok_or_else(|| PackageError::NotFound(spec.clone()));
        }
        let Some(cache) = &self.cache else { return Err(PackageError::NotFound(spec.clone())) };
        drop_broken(cache, spec);
        if let Some(root) = cache.obtain(spec) {
            return Ok(root);
        }
        match &self.universe {
            Some(universe) if spec.namespace == UniversePackages::NAMESPACE => {
                let result = universe.package(spec).and_then(|mut archive| {
                    cache.store(spec, |dir| {
                        archive.unpack(dir).map_err(|e| PackageError::MalformedArchive(Some(e.to_string().into())))
                    })?;
                    cache.obtain(spec).ok_or_else(|| PackageError::NotFound(spec.clone()))
                });
                (self.events)(EngineEvent::PackageProgress {
                    spec: spec.to_string(),
                    downloaded: 0,
                    total: None,
                    done: true,
                });
                result
            }
            _ => Err(PackageError::NotFound(spec.clone())),
        }
    }
}

/// A cached package folder counts as present as soon as it exists. One that lost its
/// files (an interrupted copy, a temp-folder cleaner) would then fail every compile
/// with "file not found": drop it so the package is fetched again.
fn drop_broken(cache: &FsPackages, spec: &PackageSpec) {
    let dir = cache.path().join(spec.namespace.as_str()).join(spec.name.as_str()).join(spec.version.to_string());
    if dir.is_dir() && !dir.join("typst.toml").is_file() {
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// `<dir>/<version>` or, for template components with build metadata,
/// the highest `<dir>/<version>+…` (e.g. `0.1.0+tw.2` over `0.1.0+tw.1`).
fn find_versioned(dir: &Path, version: &str) -> Option<PathBuf> {
    let exact = dir.join(version);
    if exact.is_dir() {
        return Some(exact);
    }
    let prefix = format!("{version}+");
    let mut best: Option<(u64, String)> = None;
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if let Some(build) = name.strip_prefix(&prefix) {
            let rev = build.rsplit('.').next().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
            if best.as_ref().is_none_or(|(r, _)| rev > *r) {
                best = Some((rev, name));
            }
        }
    }
    best.map(|(_, name)| dir.join(name))
}

/// Network access only to [`PACKAGE_HOST`] over HTTPS; reports download
/// progress for package archives.
struct AllowListed<D> {
    inner: D,
    events: EventSink,
}

impl<D: Downloader> Downloader for AllowListed<D> {
    fn stream(&self, key: &dyn Any, url: &str) -> io::Result<(Option<usize>, Box<dyn Read>)> {
        if !is_allowed_url(url) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("network access to {url} is not allowed"),
            ));
        }
        let (hint, reader) = self.inner.stream(key, url)?;
        let Some(spec) = key.downcast_ref::<PackageSpec>() else { return Ok((hint, reader)) };
        let progress = Progress {
            inner: reader,
            spec: EcoString::from(spec.to_string()),
            total: hint.map(|h| h as u64),
            downloaded: 0,
            last: None,
            events: self.events.clone(),
        };
        progress.emit();
        Ok((hint, Box::new(progress)))
    }
}

/// Reader wrapper emitting throttled `PackageProgress` events.
struct Progress {
    inner: Box<dyn Read>,
    spec: EcoString,
    total: Option<u64>,
    downloaded: u64,
    last: Option<Instant>,
    events: EventSink,
}

impl Progress {
    fn emit(&self) {
        (self.events)(EngineEvent::PackageProgress {
            spec: self.spec.to_string(),
            downloaded: self.downloaded,
            total: self.total,
            done: false,
        });
    }
}

impl Read for Progress {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.downloaded += n as u64;
        let due = self.last.is_none_or(|t| t.elapsed() >= StdDuration::from_millis(100));
        if n > 0 && due {
            self.last = Some(Instant::now());
            self.emit();
        }
        Ok(n)
    }
}

pub fn is_allowed_url(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|rest| rest.split(['/', '?', '#']).next())
        .is_some_and(|host| host.eq_ignore_ascii_case(PACKAGE_HOST))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_emptied_package_folder_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let cache = FsPackages::new(dir.path());
        let spec: PackageSpec = "@preview/outrageous:0.4.1".parse().unwrap();
        let pkg = dir.path().join("preview/outrageous/0.4.1");
        std::fs::create_dir_all(&pkg).unwrap();
        drop_broken(&cache, &spec);
        assert!(!pkg.exists() && cache.obtain(&spec).is_none());
        std::fs::create_dir_all(&pkg).unwrap();
        std::fs::write(pkg.join("typst.toml"), "[package]\n").unwrap();
        drop_broken(&cache, &spec);
        assert!(cache.obtain(&spec).is_some(), "a complete package stays");
    }

    #[test]
    fn allow_list() {
        assert!(is_allowed_url("https://packages.typst.org/preview/outrageous-0.4.1.tar.gz"));
        assert!(!is_allowed_url("http://packages.typst.org/preview/x.tar.gz"));
        assert!(!is_allowed_url("https://packages.typst.org.evil.com/x"));
        assert!(!is_allowed_url("https://example.com/packages.typst.org"));
    }

    #[test]
    fn versioned_dirs() {
        let t = tempfile::tempdir().unwrap();
        for v in ["0.1.0+tw.1", "0.1.0+tw.10", "0.1.0+tw.2", "0.2.0"] {
            std::fs::create_dir_all(t.path().join(v)).unwrap();
        }
        assert_eq!(find_versioned(t.path(), "0.1.0").unwrap().file_name().unwrap(), "0.1.0+tw.10");
        assert_eq!(find_versioned(t.path(), "0.2.0").unwrap().file_name().unwrap(), "0.2.0");
        assert!(find_versioned(t.path(), "0.3.0").is_none());
    }
}
