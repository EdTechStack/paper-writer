//! Tile caches (Issue 3 §5.1): an in-memory LRU (256 tiles) in front of a disk LRU
//! (`<app data>/cache/tiles`, capped by Settings › Library & PDFs › PDF cache size,
//! default 1 GB). Tiles are immutable: the PDF is content-addressed (sha16).

use std::collections::HashMap;
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// Every tile is a PNG; anything else in the cache is ignored and removed.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// One cached image of a paper page.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TileKey {
    pub sha: String,
    pub page: u32,
    /// `scale × 100`, rounded (the URL carries 2 decimals).
    pub scale: u32,
    /// `None` = the low-res whole page (`low.png`).
    pub tile: Option<(u32, u32)>,
}

impl TileKey {
    pub fn scale(&self) -> f32 {
        self.scale as f32 / 100.0
    }

    /// Path below the cache root: `<sha>/<page>/<scale>/<tx>_<ty>.png` or `<sha>/<page>/low.png`.
    pub fn rel_path(&self) -> PathBuf {
        let base = Path::new(&self.sha).join(self.page.to_string());
        match self.tile {
            Some((x, y)) => base.join(self.scale.to_string()).join(format!("{x}_{y}.png")),
            None => base.join("low.png"),
        }
    }
}

/// Small LRU (linear eviction scan; capacities are in the hundreds).
pub struct MemoryLru<K, V> {
    cap: usize,
    tick: u64,
    map: HashMap<K, (V, u64)>,
}

impl<K: Eq + Hash + Clone, V: Clone> MemoryLru<K, V> {
    pub fn new(cap: usize) -> Self {
        Self { cap: cap.max(1), tick: 0, map: HashMap::new() }
    }

    pub fn get(&mut self, k: &K) -> Option<V> {
        self.tick += 1;
        let t = self.tick;
        self.map.get_mut(k).map(|(v, used)| {
            *used = t;
            v.clone()
        })
    }

    pub fn put(&mut self, k: K, v: V) {
        self.tick += 1;
        self.map.insert(k, (v, self.tick));
        while self.map.len() > self.cap {
            let Some(oldest) = self.map.iter().min_by_key(|(_, (_, t))| *t).map(|(k, _)| k.clone()) else { break };
            self.map.remove(&oldest);
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn clear(&mut self) {
        self.map.clear();
    }

    pub fn retain(&mut self, mut f: impl FnMut(&K) -> bool) {
        self.map.retain(|k, _| f(k));
    }
}

/// Disk LRU of PNG files under `root`. Recency = file mtime (bumped on hits).
/// Eviction (down to 90 % of the limit) runs on a background thread when a write
/// pushes the total over the limit.
pub struct DiskCache {
    inner: Arc<DiskInner>,
}

struct DiskInner {
    root: PathBuf,
    limit: AtomicU64,
    /// `u64::MAX` = not measured yet.
    used: AtomicU64,
    evicting: AtomicBool,
    measure: Mutex<()>,
}

impl DiskCache {
    pub fn new(root: PathBuf, limit_bytes: u64) -> Self {
        Self {
            inner: Arc::new(DiskInner {
                root,
                limit: AtomicU64::new(limit_bytes),
                used: AtomicU64::new(u64::MAX),
                evicting: AtomicBool::new(false),
                measure: Mutex::new(()),
            }),
        }
    }

    pub fn root(&self) -> &Path {
        &self.inner.root
    }

    pub fn set_limit(&self, bytes: u64) {
        self.inner.limit.store(bytes, Ordering::Relaxed);
    }

    pub fn get(&self, key: &TileKey) -> Option<Vec<u8>> {
        let p = self.inner.root.join(key.rel_path());
        let bytes = std::fs::read(&p).ok()?;
        // A truncated/foreign file (old version, interrupted copy, manual edit) must never be
        // served as a tile: the page would stay blank forever because the URL is immutable.
        // Drop the entry so the next request renders the page again.
        if !bytes.starts_with(PNG_SIGNATURE) {
            tracing::debug!(path = %p.display(), "dropping corrupt tile cache entry");
            let _ = std::fs::remove_file(&p);
            return None;
        }
        if let Ok(f) = std::fs::File::options().append(true).open(&p) {
            let _ = f.set_modified(SystemTime::now());
        }
        Some(bytes)
    }

    pub fn put(&self, key: &TileKey, bytes: &[u8]) {
        let p = self.inner.root.join(key.rel_path());
        // Measure before writing so the new file is not counted twice.
        let before = self.inner.used_bytes();
        if let Err(e) = write_atomic(&p, bytes) {
            tracing::debug!(error = %e, path = %p.display(), "tile cache write failed");
            return;
        }
        let used = before.saturating_add(bytes.len() as u64);
        self.inner.used.store(used, Ordering::Relaxed);
        if used > self.inner.limit.load(Ordering::Relaxed) && !self.inner.evicting.swap(true, Ordering::AcqRel) {
            let inner = Arc::clone(&self.inner);
            let spawned = std::thread::Builder::new().name("tile-cache-evict".into()).spawn(move || {
                inner.evict();
                inner.evicting.store(false, Ordering::Release);
            });
            if spawned.is_err() {
                self.inner.evicting.store(false, Ordering::Release);
            }
        }
    }

    /// Total bytes on disk (measured once, then tracked).
    pub fn size(&self) -> u64 {
        self.inner.used_bytes()
    }

    /// Delete everything (Settings › Library & PDFs › Clear).
    pub fn clear(&self) -> std::io::Result<()> {
        let _g = self.inner.measure.lock().unwrap_or_else(|e| e.into_inner());
        match std::fs::remove_dir_all(&self.inner.root) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        self.inner.used.store(0, Ordering::Relaxed);
        Ok(())
    }

    /// Evict now (synchronously); for tests and "cache size lowered" in settings.
    pub fn evict_now(&self) {
        self.inner.evict();
    }
}

impl DiskInner {
    fn used_bytes(&self) -> u64 {
        let v = self.used.load(Ordering::Relaxed);
        if v != u64::MAX {
            return v;
        }
        let _g = self.measure.lock().unwrap_or_else(|e| e.into_inner());
        let v = self.used.load(Ordering::Relaxed);
        if v != u64::MAX {
            return v;
        }
        let total = files(&self.root).iter().map(|f| f.1).sum();
        self.used.store(total, Ordering::Relaxed);
        total
    }

    fn evict(&self) {
        let _g = self.measure.lock().unwrap_or_else(|e| e.into_inner());
        let limit = self.limit.load(Ordering::Relaxed);
        let target = limit / 10 * 9;
        let mut all = files(&self.root);
        let mut total: u64 = all.iter().map(|f| f.1).sum();
        if total > limit {
            all.sort_by_key(|f| f.2);
            for (path, len, _) in all {
                if total <= target {
                    break;
                }
                if std::fs::remove_file(&path).is_ok() {
                    total = total.saturating_sub(len);
                    if let Some(dir) = path.parent() {
                        // Prune empty dirs up to the root (ignore "not empty").
                        let mut d = dir.to_path_buf();
                        while d != self.root && std::fs::remove_dir(&d).is_ok() {
                            if !d.pop() {
                                break;
                            }
                        }
                    }
                }
            }
        }
        self.used.store(total, Ordering::Relaxed);
    }
}

fn files(root: &Path) -> Vec<(PathBuf, u64, SystemTime)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                stack.push(e.path());
            } else if m.is_file() {
                out.push((e.path(), m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
            }
        }
    }
    out
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().ok_or_else(|| std::io::Error::other("no parent"))?;
    std::fs::create_dir_all(dir)?;
    static N: AtomicU64 = AtomicU64::new(0);
    let tmp = dir.join(format!(".tmp-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&tmp, bytes)?;
    tw_core::fsutil::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn key(page: u32, tile: Option<(u32, u32)>) -> TileKey {
        TileKey { sha: "3f9a1c00e2aa0b11".into(), page, scale: 220, tile }
    }

    #[test]
    fn paths() {
        assert_eq!(key(3, Some((1, 2))).rel_path(), Path::new("3f9a1c00e2aa0b11/3/220/1_2.png"));
        assert_eq!(key(0, None).rel_path(), Path::new("3f9a1c00e2aa0b11/0/low.png"));
        assert_eq!(key(0, None).scale(), 2.2);
    }

    #[test]
    fn memory_lru_evicts_least_recent() {
        let mut m = MemoryLru::new(2);
        m.put(1, "a");
        m.put(2, "b");
        assert_eq!(m.get(&1), Some("a"));
        m.put(3, "c");
        assert_eq!(m.get(&2), None);
        assert_eq!(m.get(&1), Some("a"));
        assert_eq!(m.len(), 2);
    }

    #[test]
    fn disk_lru_evicts_oldest_to_90_percent() {
        let dir = tempfile::tempdir().unwrap();
        let c = DiskCache::new(dir.path().join("tiles"), 10_000);
        let png = |len: usize| {
            let mut b = PNG_SIGNATURE.to_vec();
            b.resize(len, 0);
            b
        };
        for i in 0..5 {
            c.put(&key(i, Some((0, 0))), &png(2_000));
            // distinct mtimes
            let p = dir.path().join("tiles").join(key(i, Some((0, 0))).rel_path());
            let f = std::fs::File::options().append(true).open(&p).unwrap();
            f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1000 + i as u64)).unwrap();
        }
        assert_eq!(c.size(), 10_000);
        // A hit makes page 0 the most recent.
        assert!(c.get(&key(0, Some((0, 0)))).is_some());
        c.put(&key(9, None), &png(2_000));
        // Wait for the background eviction.
        for _ in 0..200 {
            if !c.inner.evicting.load(Ordering::Acquire) && c.size() <= 9_000 {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(c.size() <= 9_000, "{}", c.size());
        assert!(c.get(&key(0, Some((0, 0)))).is_some(), "recently used survives");
        assert!(c.get(&key(1, Some((0, 0)))).is_none(), "oldest evicted");
        assert!(c.get(&key(9, None)).is_some());
        c.clear().unwrap();
        assert_eq!(c.size(), 0);
        assert!(c.get(&key(9, None)).is_none());
    }

    #[test]
    fn corrupt_cache_entries_are_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let c = DiskCache::new(dir.path().join("tiles"), 1 << 30);
        let k = key(2, Some((0, 0)));
        // Write a foreign/truncated file directly (as a crash or an old cache version would).
        let p = c.root().join(k.rel_path());
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"not a png").unwrap();
        assert_eq!(c.get(&k), None);
        assert!(!p.exists(), "the poisoned entry is removed");
        // The next put is served normally.
        c.put(&k, b"\x89PNG\r\n\x1a\nfake-but-well-formed-header");
        assert!(c.get(&k).is_some());
    }

    #[test]
    fn size_is_measured_lazily() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("tiles");
        DiskCache::new(root.clone(), 1 << 30).put(&key(0, None), &[0u8; 123]);
        assert_eq!(DiskCache::new(root, 1 << 30).size(), 123);
    }
}
