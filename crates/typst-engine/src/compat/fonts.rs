//! Font book: built once per engine start (per font configuration) and shared
//! by every `Open`. The face index of font directories is cached on disk
//! (`<components>/cache/font-index.json`, keyed by path + size + mtime), so a
//! restarted engine doesn't re-parse every font file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use engine_protocol::FontFamily;
use serde::{Deserialize, Serialize};
use typst::text::{Font, FontBook, FontInfo};
use typst::utils::LazyHash;
use typst_kit::fonts::{FontPath, FontStore};

/// Bump when the cache layout (or `FontInfo`) changes.
const CACHE_VERSION: u32 = 1;
const FONT_EXTENSIONS: [&str; 4] = ["ttf", "otf", "ttc", "otc"];

/// What the font store was built from (an `Open` with the same key reuses it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontKey {
    pub dirs: Vec<PathBuf>,
    pub system: bool,
}

pub struct Fonts {
    store: FontStore,
    families: Vec<FontFamily>,
}

#[derive(Default, Serialize, Deserialize)]
struct IndexCache {
    version: u32,
    files: BTreeMap<String, CachedFile>,
}

#[derive(Serialize, Deserialize)]
struct CachedFile {
    len: u64,
    mtime_ns: u128,
    faces: Vec<FontInfo>,
}

impl Fonts {
    /// Scan `key.dirs` (recursively, cached in `cache_file` when given) and
    /// optionally the system fonts.
    pub fn load(key: &FontKey, cache_file: Option<&Path>) -> Self {
        let mut cache: IndexCache = cache_file
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<IndexCache>(&b).ok())
            .filter(|c| c.version == CACHE_VERSION)
            .unwrap_or_default();
        let mut fresh = IndexCache { version: CACHE_VERSION, files: BTreeMap::new() };
        let mut dirty = false;

        let mut store = FontStore::new();
        for dir in &key.dirs {
            let mut files = Vec::new();
            collect_font_files(dir, 0, &mut files);
            files.sort();
            for path in files {
                let Ok(meta) = std::fs::metadata(&path) else { continue };
                let len = meta.len();
                let mtime_ns =
                    meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
                let key = path.to_string_lossy().to_string();
                let cached = cache.files.remove(&key).filter(|c| c.len == len && c.mtime_ns == mtime_ns);
                let entry = match cached {
                    Some(c) => c,
                    None => {
                        dirty = true;
                        let faces = std::fs::read(&path).map(|data| faces_of(&data)).unwrap_or_default();
                        CachedFile { len, mtime_ns, faces }
                    }
                };
                for (index, info) in entry.faces.iter().enumerate() {
                    store.push((FontPath { path: path.clone(), index: index as u32 }, info.clone()));
                }
                fresh.files.insert(key, entry);
            }
        }
        if !cache.files.is_empty() {
            dirty = true;
        }
        if dirty
            && let Some(file) = cache_file
            && let Ok(bytes) = serde_json::to_vec(&fresh)
        {
            if let Some(parent) = file.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let tmp = file.with_extension("tmp");
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = tw_core::fsutil::rename(&tmp, file);
            }
        }
        if key.system {
            store.extend(typst_kit::fonts::system());
        }

        let families = store
            .book()
            .families()
            .map(|(name, infos)| FontFamily { name: name.to_string(), variants: infos.count() as u32 })
            .collect();
        Self { store, families }
    }

    pub fn book(&self) -> &LazyHash<FontBook> {
        self.store.book()
    }

    pub fn font(&self, index: usize) -> Option<Font> {
        self.store.font(index)
    }

    /// Font families, sorted by name.
    pub fn families(&self) -> &[FontFamily] {
        &self.families
    }
}

fn faces_of(data: &[u8]) -> Vec<FontInfo> {
    let mut out = Vec::new();
    let mut index = 0;
    while let Some(info) = FontInfo::new(data, index) {
        out.push(info);
        index += 1;
        if index > 256 {
            break;
        }
    }
    out
}

fn collect_font_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 8 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_font_files(&path, depth + 1, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| FONT_EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
        {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Index is written on the first load and reused (same book) on the next.
    #[test]
    fn index_cache_round_trip() {
        let fonts_src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../templates");
        let mut files = Vec::new();
        collect_font_files(Path::new("/System/Library/Fonts"), 7, &mut files);
        collect_font_files(&fonts_src, 0, &mut files);
        let Some(font) = files.into_iter().find(|f| f.extension().is_some_and(|e| e == "ttf")) else {
            return; // no font available on this machine
        };
        let dir = tempfile::tempdir().unwrap();
        std::fs::copy(&font, dir.path().join("a.ttf")).unwrap();
        let cache = dir.path().join("cache/font-index.json");
        let key = FontKey { dirs: vec![dir.path().to_path_buf()], system: false };

        let first = Fonts::load(&key, Some(&cache));
        assert!(cache.is_file());
        assert!(!first.families().is_empty());
        let written = std::fs::metadata(&cache).unwrap().modified().unwrap();
        let second = Fonts::load(&key, Some(&cache));
        assert_eq!(second.families(), first.families());
        assert_eq!(std::fs::metadata(&cache).unwrap().modified().unwrap(), written, "unchanged index not rewritten");
        assert!(second.font(0).is_some());
    }
}
