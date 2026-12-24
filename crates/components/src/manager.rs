//! `ComponentsManager`: manifest (fetch + offline cache + signature policy),
//! status/plan, parallel installs (max 3) with progress, cancel, remove.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::Semaphore;

use crate::download::{CancelToken, download, fetch_bytes, http_client};
use crate::error::{ComponentError, Result};
use crate::installed::{Installed, InstalledComponent, InstalledExtra, key};
use crate::layout::{default_label, executables, install_rel_path};
use crate::manifest::{Manifest, ManifestEntry, Requirement, SCHEMA, version_key};
use crate::model::{ComponentState, ComponentStatus, ComponentsOverview, InstallPlan, InstallProgress};
use crate::unpack::{dir_size, unpack_tar_gz_atomic, unpack_tar_zst_atomic};
use crate::verify::{sha256_bytes, sha256_file, verify_minisign_bytes, verify_minisign_file, verify_sha256};
use crate::{pubkey, throughput::Throughput};

/// Env var: dev manifest URL (`file:///…/components/dist/dev-manifest.json`).
pub const ENV_MANIFEST: &str = "TW_COMPONENTS_MANIFEST";
/// Env var: allow unsigned dev manifests in release builds (always allowed in debug builds).
pub const ENV_ALLOW_UNSIGNED: &str = "TW_ALLOW_UNSIGNED_DEV";
const CACHE_FILE: &str = "manifest-cache.json";
const DOWNLOADS_DIR: &str = ".downloads";
/// Display order of the core components (11D rows).
const CORE: [&str; 3] = ["typst-engine", "fonts-thesis", "styles-csl"];

/// A Typst engine shipped inside the app package (Linux deb/rpm/AppImage)
/// instead of downloaded into the components folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundledEngine {
    pub version: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct ManagerConfig {
    pub components_dir: PathBuf,
    /// Where `components.json` comes from (`None` = not configured: offline/fallback only).
    pub manifest_url: Option<String>,
    /// The URL came from `TW_COMPONENTS_MANIFEST` (dev override).
    pub dev_override: bool,
    /// Base64 minisign public key.
    pub public_key: Option<String>,
    /// Unsigned manifests are accepted iff `dev_override && manifest.dev && allow_unsigned_dev`.
    pub allow_unsigned_dev: bool,
    /// Typst Universe base URL for package pre-fetch.
    pub packages_url: String,
    pub max_parallel: usize,
    /// Engine inside the package, reported as installed when present.
    pub bundled_engine: Option<BundledEngine>,
}

impl ManagerConfig {
    /// Production config, honoring `TW_COMPONENTS_MANIFEST` for development.
    pub fn from_env(components_dir: PathBuf) -> Self {
        let dev = std::env::var(ENV_MANIFEST).ok().filter(|s| !s.trim().is_empty());
        Self {
            components_dir,
            dev_override: dev.is_some(),
            manifest_url: dev.or_else(pubkey::default_manifest_url),
            public_key: pubkey::COMPONENTS_PUBLIC_KEY.map(Into::into),
            allow_unsigned_dev: cfg!(debug_assertions) || std::env::var(ENV_ALLOW_UNSIGNED).is_ok_and(|v| v == "1"),
            packages_url: "https://packages.typst.org".into(),
            max_parallel: 3,
            bundled_engine: None,
        }
    }
}

#[derive(Debug, Clone)]
struct Loaded {
    manifest: Arc<Manifest>,
    offline: bool,
    /// Signatures are skipped (dev manifest).
    unsigned: bool,
}

#[derive(Default)]
struct Inner {
    loaded: Option<Loaded>,
    /// Installs in flight (state + cancel).
    active: HashMap<String, (ComponentState, CancelToken)>,
    /// Last failure per component (row shows "Couldn't download · Retry").
    failed: HashMap<String, String>,
}

pub type ProgressFn = Arc<dyn Fn(InstallProgress) + Send + Sync>;

pub struct ComponentsManager {
    cfg: ManagerConfig,
    http: reqwest::Client,
    inner: Mutex<Inner>,
    /// Serializes `installed.toml` read-modify-write.
    registry: Mutex<()>,
    semaphore: Arc<Semaphore>,
}

impl ComponentsManager {
    pub fn new(cfg: ManagerConfig) -> Self {
        let permits = cfg.max_parallel.max(1);
        Self {
            cfg,
            http: http_client(),
            inner: Mutex::default(),
            registry: Mutex::new(()),
            semaphore: Arc::new(Semaphore::new(permits)),
        }
    }

    pub fn config(&self) -> &ManagerConfig {
        &self.cfg
    }
    pub fn components_dir(&self) -> &Path {
        &self.cfg.components_dir
    }

    pub fn installed(&self) -> Installed {
        let mut i = Installed::load(&self.cfg.components_dir);
        i.prune_missing(&self.cfg.components_dir);
        if let Some(bundled) = &self.cfg.bundled_engine {
            let newer_installed = i.latest("typst-engine").is_some_and(|c| {
                crate::manifest::version_key(&c.version) >= crate::manifest::version_key(&bundled.version)
            });
            if !newer_installed {
                i.components.insert(
                    key("typst-engine", &bundled.version),
                    InstalledComponent {
                        id: "typst-engine".into(),
                        version: bundled.version.clone(),
                        revision: 0,
                        sha256: String::new(),
                        path: bundled.path.to_string_lossy().into_owned(),
                        size: 0,
                        installed_at: chrono::DateTime::<chrono::Utc>::UNIX_EPOCH,
                        extras: Default::default(),
                        packages: Vec::new(),
                    },
                );
            }
        }
        i
    }

    /// Font dirs for the engine: the newest installed `fonts-thesis`.
    pub fn font_dirs(&self) -> Vec<PathBuf> {
        self.installed().dir(&self.cfg.components_dir, "fonts-thesis").into_iter().collect()
    }

    /// Newest installed version of a component.
    pub fn installed_version(&self, id: &str) -> Option<String> {
        self.installed().latest(id).map(|c| c.version.clone())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().expect("components lock")
    }

    // ── Manifest ────────────────────────────────────────────────────────────

    /// Load the manifest (network, verified), falling back to the cached copy
    /// when offline. Cached in memory until `refresh`.
    async fn load(&self, refresh: bool) -> Result<Loaded> {
        if !refresh && let Some(l) = self.lock().loaded.clone() {
            return Ok(l);
        }
        let loaded = match self.fetch_manifest().await {
            Ok(l) => l,
            Err(e @ (ComponentError::Network(_) | ComponentError::Manifest(_))) => {
                tracing::warn!(error = %e, "manifest unavailable; trying offline cache");
                self.load_cache().map_err(|_| e)?
            }
            Err(e) => return Err(e),
        };
        self.lock().loaded = Some(loaded.clone());
        Ok(loaded)
    }

    async fn fetch_manifest(&self) -> Result<Loaded> {
        let url = self
            .cfg
            .manifest_url
            .clone()
            .ok_or_else(|| ComponentError::Manifest("no manifest URL configured".into()))?;
        let bytes = fetch_bytes(&self.http, &url).await?;
        let manifest = Manifest::parse(&bytes).map_err(|e| ComponentError::Manifest(e.to_string()))?;
        let unsigned = self.unsigned_ok(&manifest);
        let sig = if unsigned {
            None
        } else {
            let key = self.cfg.public_key.as_deref().ok_or(ComponentError::NoKey)?;
            let sig_bytes = fetch_bytes(&self.http, &format!("{url}.minisig")).await?;
            let sig = String::from_utf8_lossy(&sig_bytes).to_string();
            verify_minisign_bytes(key, &bytes, &sig)?;
            Some(sig)
        };
        if manifest.schema != SCHEMA {
            return Err(ComponentError::Manifest(format!("unsupported schema {}", manifest.schema)));
        }
        // Offline cache (+ its signature so it is re-verified on load).
        let dir = &self.cfg.components_dir;
        let _ = tw_core::fsutil::write_atomic(&dir.join(CACHE_FILE), &bytes);
        match &sig {
            Some(s) => {
                let _ = tw_core::fsutil::write_atomic(&dir.join(format!("{CACHE_FILE}.minisig")), s.as_bytes());
            }
            None => {
                let _ = std::fs::remove_file(dir.join(format!("{CACHE_FILE}.minisig")));
            }
        }
        Ok(Loaded { manifest: Arc::new(manifest), offline: false, unsigned })
    }

    fn load_cache(&self) -> Result<Loaded> {
        let dir = &self.cfg.components_dir;
        let bytes = std::fs::read(dir.join(CACHE_FILE))?;
        let manifest = Manifest::parse(&bytes).map_err(|e| ComponentError::Manifest(e.to_string()))?;
        let unsigned = self.unsigned_ok(&manifest);
        if !unsigned {
            let key = self.cfg.public_key.as_deref().ok_or(ComponentError::NoKey)?;
            let sig = std::fs::read_to_string(dir.join(format!("{CACHE_FILE}.minisig")))?;
            verify_minisign_bytes(key, &bytes, &sig)?;
        }
        Ok(Loaded { manifest: Arc::new(manifest), offline: true, unsigned })
    }

    /// The debug-only / dev-manifest-only "skip signature" rule.
    fn unsigned_ok(&self, m: &Manifest) -> bool {
        self.cfg.dev_override && m.dev && self.cfg.allow_unsigned_dev
    }

    // ── Status & plan ──────────────────────────────────────────────────────

    fn row(&self, entry: &ManifestEntry, installed: &Installed, inner: &Inner) -> ComponentStatus {
        let (label, detail_default) = default_label(&entry.id);
        let inst = installed.latest(&entry.id);
        let pack = |version: &str, revision: u32| (version_key(version), revision);
        let state = if let Some((s, _)) = inner.active.get(&entry.id) {
            s.clone()
        } else if let Some(reason) = inner.failed.get(&entry.id) {
            ComponentState::Failed { reason: reason.clone() }
        } else {
            match inst {
                Some(i) if pack(&i.version, i.revision) >= pack(&entry.version, entry.revision) => {
                    ComponentState::Installed
                }
                Some(_) => ComponentState::UpdateAvailable,
                None => ComponentState::NotInstalled,
            }
        };
        ComponentStatus {
            id: entry.id.clone(),
            label: entry.label.clone().unwrap_or(label),
            detail: entry.detail.clone().or(detail_default),
            version: entry.version.clone(),
            installed_version: inst.map(|i| i.version.clone()),
            size: entry.size,
            installed_size: if entry.installed_size > 0 { entry.installed_size } else { entry.size },
            state,
        }
    }

    fn display_entries(m: &Manifest) -> Vec<&ManifestEntry> {
        let mut ids: Vec<String> = CORE.iter().map(|s| s.to_string()).collect();
        for e in m.offered() {
            if !ids.contains(&e.id) {
                ids.push(e.id.clone());
            }
        }
        ids.iter().filter_map(|id| m.resolve(&Requirement { id: id.clone(), version: None })).collect()
    }

    /// Settings › Account and onboarding 11D/11C.
    pub async fn overview(&self) -> ComponentsOverview {
        let loaded = self.load(false).await;
        self.overview_from(loaded)
    }

    /// Like [`Self::overview`] but never touches the network: the manifest in
    /// memory or the verified disk cache (first paint / `app_bootstrap`).
    pub fn overview_now(&self) -> ComponentsOverview {
        let loaded = self.lock().loaded.clone();
        let loaded = match loaded {
            Some(l) => Ok(l),
            None => self.load_cache(),
        };
        self.overview_from(loaded)
    }

    /// Re-fetch the manifest in the background (startup, Retry). `true` if online.
    pub async fn refresh(&self) -> bool {
        matches!(self.load(true).await, Ok(l) if !l.offline)
    }

    /// Download sizes per component id (latest offered), for the template gallery.
    pub fn download_sizes(&self) -> HashMap<String, u64> {
        let loaded = self.lock().loaded.clone().or_else(|| self.load_cache().ok());
        loaded
            .map(|l| Self::display_entries(&l.manifest).into_iter().map(|e| (e.id.clone(), e.size)).collect())
            .unwrap_or_default()
    }

    fn overview_from(&self, loaded: Result<Loaded>) -> ComponentsOverview {
        let installed = self.installed();
        match loaded {
            Ok(l) => {
                let inner = self.lock();
                let components: Vec<_> =
                    Self::display_entries(&l.manifest).into_iter().map(|e| self.row(e, &installed, &inner)).collect();
                ComponentsOverview {
                    latest_typst: l.manifest.resolve(&Requirement::parse("typst-engine")).map(|e| e.version.clone()),
                    typst_ready: typst_ready(&installed),
                    offline: l.offline,
                    components,
                }
            }
            Err(e) => {
                tracing::info!(error = %e, "no manifest; showing installed + fallback rows");
                let inner = self.lock();
                let components = crate::fallback::rows(&installed, &inner.active, &inner.failed);
                ComponentsOverview {
                    latest_typst: Some(crate::fallback::TYPST_VERSION.into()),
                    typst_ready: typst_ready(&installed),
                    offline: true,
                    components,
                }
            }
        }
    }

    /// Requirements resolver: `ensure(["typst-engine@0.15.1", "fonts-thesis", "template:uni-ms-thesis"])`.
    pub async fn plan(&self, requirements: &[String]) -> InstallPlan {
        let installed = self.installed();
        match self.load(false).await {
            Ok(l) => {
                let entries = resolve_all(&l.manifest, requirements);
                let inner = self.lock();
                let mut download_size = 0;
                let mut installed_size = 0;
                let items: Vec<_> = entries
                    .iter()
                    .map(|e| {
                        if !installed.has(e) {
                            download_size += e.size;
                            installed_size += if e.installed_size > 0 { e.installed_size } else { e.size };
                        }
                        let mut row = self.row(e, &installed, &inner);
                        // A pinned older version that is missing is "not installed" even if newer exists.
                        if !installed.has(e) && row.state == ComponentState::Installed {
                            row.state = ComponentState::NotInstalled;
                        }
                        row
                    })
                    .collect();
                InstallPlan { items, download_size, installed_size, offline: l.offline }
            }
            Err(_) => {
                let inner = self.lock();
                let ids: Vec<String> = requirements.iter().map(|r| Requirement::parse(r).id).collect();
                let items: Vec<_> = crate::fallback::rows(&installed, &inner.active, &inner.failed)
                    .into_iter()
                    .filter(|r| ids.contains(&r.id))
                    .collect();
                let missing = items.iter().filter(|r| r.state != ComponentState::Installed);
                InstallPlan {
                    download_size: missing.clone().map(|r| r.size).sum(),
                    installed_size: missing.map(|r| r.installed_size).sum(),
                    items,
                    offline: true,
                }
            }
        }
    }

    // ── Install ────────────────────────────────────────────────────────────

    /// Install (or update) the requirements and their `requires`. Up to
    /// `max_parallel` downloads run at once. Progress goes to `on_progress`;
    /// returns one result per component. Failures are reported, never panics.
    pub async fn install(
        self: &Arc<Self>,
        requirements: &[String],
        on_progress: ProgressFn,
    ) -> Vec<(String, Result<()>)> {
        let loaded = match self.load(false).await {
            Ok(l) => l,
            Err(e) => {
                let reason = e.reason();
                return requirements
                    .iter()
                    .map(|r| {
                        let id = Requirement::parse(r).id;
                        self.lock().failed.insert(id.clone(), reason.clone());
                        on_progress(progress(
                            &id,
                            ComponentState::Failed { reason: reason.clone() },
                            None,
                            Some(e.to_string()),
                        ));
                        (id, Err(e.clone()))
                    })
                    .collect();
            }
        };
        let installed = self.installed();
        let mut tasks = Vec::new();
        let mut results = Vec::new();
        for entry in resolve_all(&loaded.manifest, requirements) {
            let id = entry.id.clone();
            if installed.has(&entry) && !self.lock().failed.contains_key(&id) {
                on_progress(progress(&id, ComponentState::Installed, None, None));
                results.push((id, Ok(())));
                continue;
            }
            let cancel = CancelToken::default();
            {
                let mut inner = self.lock();
                if inner.active.contains_key(&id) {
                    // Already running (e.g. onboarding started it): don't start twice.
                    continue;
                }
                inner.failed.remove(&id);
                inner.active.insert(id.clone(), (ComponentState::Queued, cancel.clone()));
            }
            on_progress(progress(&id, ComponentState::Queued, None, None));
            let this = Arc::clone(self);
            let cb = on_progress.clone();
            let unsigned = loaded.unsigned;
            tasks.push(tokio::spawn(async move {
                let permit = this.semaphore.clone().acquire_owned().await;
                let r = match permit {
                    Ok(_permit) => this.install_one(&entry, unsigned, &cancel, &cb).await,
                    Err(_) => Err(ComponentError::Cancelled),
                };
                let state = match &r {
                    Ok(()) => ComponentState::Installed,
                    Err(e) => ComponentState::Failed { reason: e.reason() },
                };
                {
                    let mut inner = this.lock();
                    inner.active.remove(&entry.id);
                    if let Err(e) = &r {
                        inner.failed.insert(entry.id.clone(), e.reason());
                    }
                }
                cb(progress(&entry.id, state, None, r.as_ref().err().map(|e| e.to_string())));
                (entry.id.clone(), r)
            }));
        }
        for t in tasks {
            match t.await {
                Ok(r) => results.push(r),
                Err(e) => tracing::error!(error = %e, "install task panicked"),
            }
        }
        results
    }

    fn set_state(&self, id: &str, state: ComponentState) {
        if let Some(entry) = self.lock().active.get_mut(id) {
            entry.0 = state;
        }
    }

    async fn install_one(
        &self,
        entry: &ManifestEntry,
        unsigned: bool,
        cancel: &CancelToken,
        cb: &ProgressFn,
    ) -> Result<()> {
        cancel.check()?;
        let dir = self.cfg.components_dir.clone();
        let safe_id = entry.id.replace([':', '/', '\\'], "-");
        let part = dir.join(DOWNLOADS_DIR).join(format!("{safe_id}-{}.part", entry.version));

        // Downloading
        let host = url::Url::parse(&entry.url)
            .ok()
            .and_then(|u| u.host_str().map(String::from))
            .unwrap_or_else(|| "local file".into());
        let log =
            format!("{host} · {} · sha {}", human_size(entry.size), entry.sha256.get(..8).unwrap_or(&entry.sha256));
        self.set_state(&entry.id, ComponentState::Downloading { bytes: 0, total: entry.size });
        cb(progress(&entry.id, ComponentState::Downloading { bytes: 0, total: entry.size }, None, Some(log)));
        let mut meter = Throughput::default();
        let mut last_emit = Instant::now() - Duration::from_secs(1);
        let id = entry.id.clone();
        let expected = (entry.size > 0).then_some(entry.size);
        let mut on_bytes = |done: u64, total: u64| {
            let now = Instant::now();
            meter.record(now, done);
            if now.duration_since(last_emit) >= Duration::from_millis(100) || done == total {
                last_emit = now;
                let state = ComponentState::Downloading { bytes: done, total };
                self.set_state(&id, state.clone());
                cb(progress(&id, state, meter.bytes_per_sec(), None));
            }
        };
        download(&self.http, &entry.url, &part, expected, cancel, &mut on_bytes).await?;
        cancel.check()?;

        // Verifying
        self.set_state(&entry.id, ComponentState::Verifying);
        cb(progress(&entry.id, ComponentState::Verifying, None, None));
        let (p, sha, sig, pubkey) =
            (part.clone(), entry.sha256.clone(), entry.minisig.clone(), self.cfg.public_key.clone());
        let verified = tokio::task::spawn_blocking(move || -> Result<()> {
            verify_sha256(&p, &sha)?;
            if !unsigned {
                let key = pubkey.ok_or(ComponentError::NoKey)?;
                let sig = sig.ok_or_else(|| ComponentError::Signature("component has no signature".into()))?;
                verify_minisign_file(&key, &p, &sig)?;
            }
            Ok(())
        })
        .await
        .map_err(|e| ComponentError::Io(e.to_string()))?;
        if let Err(e) = verified {
            // A corrupt/tampered file must not be resumed.
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
        cancel.check()?;

        // Installing
        self.set_state(&entry.id, ComponentState::Installing);
        cb(progress(&entry.id, ComponentState::Installing, None, None));
        let rel = install_rel_path(&entry.id, &entry.version);
        let dest = dir.join(&rel);
        let (p, d, id) = (part.clone(), dest.clone(), entry.id.clone());
        tokio::task::spawn_blocking(move || -> Result<()> {
            unpack_tar_zst_atomic(&p, &d)?;
            #[cfg(unix)]
            for exe in executables(&id) {
                use std::os::unix::fs::PermissionsExt;
                let f = d.join(exe);
                if f.is_file() {
                    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755))?;
                }
            }
            #[cfg(not(unix))]
            let _ = executables(&id);
            Ok(())
        })
        .await
        .map_err(|e| ComponentError::Io(e.to_string()))??;

        let mut extras = std::collections::BTreeMap::new();
        for extra in &entry.extras {
            let (sha, placeholder) = self.install_extra(extra, &dest, &entry.id).await;
            extras.insert(extra.id.clone(), InstalledExtra { sha256: sha, placeholder });
        }
        let mut packages = Vec::new();
        for spec in &entry.packages {
            match self.prefetch_package(spec).await {
                Ok(()) => packages.push(spec.clone()),
                // Not fatal: the engine downloads it on first compile when online.
                Err(e) => tracing::warn!(%spec, error = %e, "package pre-fetch failed"),
            }
        }

        let size = dir_size(&dest);
        {
            let _g = self.registry.lock().expect("registry lock");
            let mut installed = Installed::load(&dir);
            // Fonts/styles/dicts: keep only the newest version on disk.
            if !(entry.id == "typst-engine" || entry.id.starts_with("template:")) {
                let old: Vec<InstalledComponent> =
                    installed.versions(&entry.id).into_iter().filter(|c| c.version != entry.version).cloned().collect();
                for c in old {
                    let _ = std::fs::remove_dir_all(dir.join(&c.path));
                    installed.components.remove(&key(&c.id, &c.version));
                }
            }
            installed.components.insert(
                key(&entry.id, &entry.version),
                InstalledComponent {
                    id: entry.id.clone(),
                    version: entry.version.clone(),
                    revision: entry.revision,
                    sha256: entry.sha256.clone(),
                    path: rel.to_string_lossy().replace('\\', "/"),
                    size,
                    installed_at: chrono::Utc::now(),
                    extras,
                    packages,
                },
            );
            installed.save(&dir)?;
        }
        let _ = std::fs::remove_file(&part);
        tracing::info!(id = %entry.id, version = %entry.version, "component installed");
        Ok(())
    }

    /// Download + verify an extra (Münster logo) into the install dir. On any
    /// failure copy the shipped fallback (placeholder) instead. Never fatal.
    async fn install_extra(&self, extra: &crate::manifest::Extra, dest: &Path, id: &str) -> (String, bool) {
        let target = dest.join(extra.dest());
        let fetched = async {
            let bytes = fetch_bytes(&self.http, &extra.url).await?;
            let actual = sha256_bytes(&bytes);
            if !actual.eq_ignore_ascii_case(&extra.sha256) {
                return Err(ComponentError::Checksum { expected: extra.sha256.clone(), actual });
            }
            tw_core::fsutil::write_atomic(&target, &bytes)?;
            Ok(actual)
        }
        .await;
        match fetched {
            Ok(sha) => (sha, false),
            Err(e) => {
                tracing::warn!(%id, extra = %extra.id, error = %e, "extra download failed; using placeholder");
                if let Some(fallback) = &extra.fallback {
                    let src = dest.join(fallback);
                    if let Some(parent) = target.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    if std::fs::copy(&src, &target).is_ok() {
                        return (sha256_file(&target).unwrap_or_default(), true);
                    }
                }
                (String::new(), true)
            }
        }
    }

    /// `@preview/name:x.y.z` → `<components>/packages/preview/name/x.y.z/`.
    pub async fn prefetch_package(&self, spec: &str) -> Result<()> {
        let (ns, rest) = spec
            .strip_prefix('@')
            .and_then(|s| s.split_once('/'))
            .ok_or_else(|| ComponentError::Manifest(format!("bad package spec {spec}")))?;
        let (name, version) =
            rest.split_once(':').ok_or_else(|| ComponentError::Manifest(format!("bad package spec {spec}")))?;
        if ns != "preview" {
            return Err(ComponentError::Manifest(format!("only @preview packages can be pre-fetched ({spec})")));
        }
        let dest = self.cfg.components_dir.join("packages").join(ns).join(name).join(version);
        if dest.join("typst.toml").is_file() {
            return Ok(());
        }
        let url = format!("{}/{ns}/{name}-{version}.tar.gz", self.cfg.packages_url.trim_end_matches('/'));
        let bytes = fetch_bytes(&self.http, &url).await?;
        tokio::task::spawn_blocking(move || unpack_tar_gz_atomic(&bytes, &dest).map(|_| ()))
            .await
            .map_err(|e| ComponentError::Io(e.to_string()))?
    }

    // ── Cancel / remove ────────────────────────────────────────────────────

    /// Cancel one running install, or all (`None`). Partial downloads are kept for resume.
    pub fn cancel(&self, id: Option<&str>) {
        let inner = self.lock();
        for (k, (_, token)) in inner.active.iter() {
            if id.is_none_or(|i| i == k) {
                token.cancel();
            }
        }
    }

    /// Remove a component: `id` (all versions) or `id@version`.
    pub fn remove(&self, spec: &str) -> Result<()> {
        let req = Requirement::parse(spec);
        if self.lock().active.contains_key(&req.id) {
            return Err(ComponentError::Io("component is being installed".into()));
        }
        let dir = &self.cfg.components_dir;
        let _g = self.registry.lock().expect("registry lock");
        let mut installed = self.installed();
        let victims: Vec<InstalledComponent> = installed
            .versions(&req.id)
            .into_iter()
            .filter(|c| req.version.as_ref().is_none_or(|v| v == &c.version))
            .cloned()
            .collect();
        if victims.is_empty() {
            return Err(ComponentError::NotFound(spec.to_string()));
        }
        for c in victims {
            // A bundled engine lives in the app package, not in the components folder.
            if std::path::Path::new(&c.path).is_absolute() {
                installed.components.remove(&key(&c.id, &c.version));
                continue;
            }
            let p = dir.join(&c.path);
            if p.exists() {
                std::fs::remove_dir_all(&p)?;
            }
            installed.components.remove(&key(&c.id, &c.version));
        }
        self.lock().failed.remove(&req.id);
        installed.save(dir)
    }
}

fn typst_ready(installed: &Installed) -> bool {
    installed.latest("typst-engine").is_some() && installed.latest("fonts-thesis").is_some()
}

/// Requirements + transitive `requires`, deduplicated, in request order.
fn resolve_all(m: &Manifest, requirements: &[String]) -> Vec<ManifestEntry> {
    let mut out: Vec<ManifestEntry> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut queue: Vec<Requirement> = requirements.iter().map(|r| Requirement::parse(r)).collect();
    queue.reverse();
    while let Some(req) = queue.pop() {
        if !seen.insert(req.id.clone()) {
            continue;
        }
        match m.resolve(&req) {
            Some(e) => {
                for dep in e.requires.iter().rev() {
                    queue.push(Requirement::parse(dep));
                }
                out.push(e.clone());
            }
            None => tracing::warn!(id = %req.id, version = ?req.version, "requirement not in manifest"),
        }
    }
    out
}

fn progress(id: &str, state: ComponentState, bytes_per_sec: Option<u64>, log: Option<String>) -> InstallProgress {
    InstallProgress { id: id.to_string(), state, bytes_per_sec, log }
}

pub fn human_size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= MB { format!("{:.1} MB", bytes as f64 / MB) } else { format!("{} KB", bytes.div_ceil(1024)) }
}
