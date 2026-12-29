use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::Instant;

use chrono::{DateTime, Utc};
use components::{ComponentsManager, ManagerConfig};
use github::{GithubConfig, GithubService, TokenStore};
use search::StaticProvider;
use store::{ProjectWatcher, Store};
use tw_core::{AppResult, Paths, ProjectId, profile::Profile, settings::Settings};

use crate::cli::Cli;
use crate::events::{FsChanged, VcsStatus};
use crate::services::thumbnails::EngineHosts;

/// Where background work reports to. The Tauri `AppHandle` emits typed events;
/// headless runs (smoke, tests) only log.
pub trait Notifier: Send + Sync + 'static {
    fn projects_changed(&self);
    fn fs_changed(&self, event: FsChanged);
    fn vcs_status(&self, event: VcsStatus);
    /// Component status changed outside an install channel (background install finished).
    fn components_changed(&self) {
        tracing::debug!("components changed");
    }
    /// Issue 2 events (compile results, documents, outline, export).
    fn write_event(&self, event: crate::events::WriteEvent) {
        tracing::debug!(?event, "write event");
    }
    /// Issue 3 events (library, import, notes).
    fn research_event(&self, event: crate::events::ResearchEvent) {
        tracing::debug!(?event, "research event");
    }
    /// Issue 4 `vcs://backup` (backup/sync state of a project).
    fn backup_status(&self, event: crate::commands::sync::BackupStatusEvent) {
        tracing::debug!(?event, "backup status");
    }
    /// Issue 4 `vcs://history` (new history entry).
    fn history_changed(&self, event: crate::commands::history::HistoryChanged) {
        tracing::debug!(?event, "history changed");
    }
    /// Issue 12 `blocks://changed` (saved, imported, deleted or restored).
    fn blocks_changed(&self) {
        tracing::debug!("blocks changed");
    }
}

pub struct LogNotifier;

impl Notifier for LogNotifier {
    fn projects_changed(&self) {
        tracing::debug!("projects changed");
    }
    fn fs_changed(&self, event: FsChanged) {
        tracing::debug!(?event, "fs changed");
    }
    fn vcs_status(&self, event: VcsStatus) {
        tracing::info!(project = %event.project_id, state = %event.state, message = ?event.message, "vcs status");
    }
}

/// Shared application state, managed by Tauri (`State<'_, AppState>`).
/// Domain services (store, components, engine host, github) are added here by
/// their owners; keep each behind its own lock / actor.
pub struct AppState {
    pub cli: Cli,
    pub paths: Paths,
    pub started: Instant,
    pub settings: RwLock<Settings>,
    pub profile: RwLock<Profile>,
    /// `app.db`: project registry (+ later the search index).
    pub store: Arc<Store>,
    pub github: Arc<GithubService>,
    /// File watcher on the open project (one at a time).
    pub watcher: Mutex<Option<(ProjectId, ProjectWatcher)>>,
    /// ⌘K Projects provider, rebuilt lazily after registry changes.
    pub palette_projects: RwLock<Option<Arc<StaticProvider>>>,
    /// Component installer (Typst engine, fonts, styles, templates).
    pub components: Arc<ComponentsManager>,
    /// One supervised `tw-typst-engine` per Typst version (thumbnails only).
    pub engines: Arc<EngineHosts>,
    /// Open writing sessions (DocumentStore + the project's own engine), Issue 2.
    pub write: Arc<crate::services::write::WriteSessions>,
    /// Issue 3 per-slice state (each owned by its slice; see docs/plan/03-agent-brief.md).
    pub library: Arc<crate::services::library::LibraryState>,
    /// Issue 11: undo tokens of citation style changes.
    pub style: Arc<crate::services::citation_style::StyleState>,
    pub import: Arc<crate::services::import::ImportState>,
    pub notes: Arc<crate::services::notes::NotesState>,
    pub reader: Arc<crate::services::reader::ReaderState>,
    pub search: Arc<crate::services::search::SearchState>,
    /// Issue 4: GitHub backup / sync / sharing state (`sync` slice).
    pub sync: Arc<crate::services::sync::SyncState>,
    /// Issue 4: rendered diff engines + cache.
    pub diff: Arc<crate::services::diff::DiffState>,
    /// Issue 4: version history (autosave scheduler, versions, restore); slice `vcs`.
    pub vcs: Arc<crate::services::vcs::VcsState>,
    /// Issue 7: in-app updates (state machine, scheduler, demo states).
    pub updater: Arc<crate::services::updater::UpdaterService>,
    /// Issue 11: New Project live preview (warm engine + scratch folder).
    pub new_project_preview: Arc<crate::services::new_project_preview::PreviewState>,
    notifier: OnceLock<Arc<dyn Notifier>>,
}

impl AppState {
    pub fn new(cli: Cli, paths: Paths, store: Store) -> AppResult<Self> {
        let mut settings: Settings = tw_core::fsutil::read_toml_or_default(&paths.settings()).unwrap_or_default();
        settings.migrate();
        let profile: Profile = tw_core::fsutil::read_toml_or_default(&paths.profile()).unwrap_or_default();
        let mut github_config = GithubConfig::production(&paths.data);
        github_config.demo = cli.demo;
        // 17B deep links: the backend demo seam seeds a session-only keyring state.
        if cli.demo
            && let Some(access) = tw_demo::states_keyring::keyring_access(cli.screen.as_deref())
        {
            let backend = match access {
                github::KeyringAccess::SessionLocked => github::RefusingKeyring::locked(),
                _ => github::RefusingKeyring::missing(),
            };
            let store = github::KeyringStore::new(Arc::new(backend));
            let _ = store.set(tw_demo::GITHUB_LOGIN, "demo-session-token");
            github_config.tokens = Arc::new(store);
        }
        let github = GithubService::new(github_config);
        let components = ComponentsManager::new(components_config(&paths));
        // The built-in Plain Report must resolve offline as `@tw/plain-report:<ver>`.
        if let Err(e) = templates::ensure_builtin(&paths.components) {
            tracing::warn!("installing built-in templates failed: {e}");
        }
        let engines = EngineHosts::new(paths.components.clone());
        let write = Arc::new(crate::services::write::WriteSessions::default());
        let vcs = Arc::new(crate::services::vcs::VcsState::default());
        vcs.attach_write(write.clone());
        let sync = Arc::new(crate::services::sync::SyncState::default());
        vcs.attach_sync(sync.clone());
        let updater = Arc::new(crate::services::updater::UpdaterService::new(
            cli.demo,
            cli.screen.as_deref(),
            settings.general.last_update_check.clone(),
        ));
        let new_project_preview =
            Arc::new(crate::services::new_project_preview::PreviewState::new(paths.cache.clone()));
        Ok(Self {
            cli,
            paths,
            started: Instant::now(),
            settings: RwLock::new(settings),
            profile: RwLock::new(profile),
            store: Arc::new(store),
            github: Arc::new(github),
            watcher: Mutex::new(None),
            palette_projects: RwLock::new(None),
            components: Arc::new(components),
            engines: Arc::new(engines),
            write,
            library: Arc::default(),
            style: Arc::default(),
            import: Arc::default(),
            notes: Arc::default(),
            reader: Arc::default(),
            search: Arc::default(),
            sync,
            diff: Arc::default(),
            vcs,
            updater,
            new_project_preview,
            notifier: OnceLock::new(),
        })
    }

    pub fn settings(&self) -> Settings {
        self.settings.read().expect("settings lock").clone()
    }

    /// Persist the last finished update check (Settings › General shows it).
    pub fn record_update_check(&self, at: DateTime<Utc>) {
        let mut settings = self.settings.write().expect("settings lock");
        settings.general.last_update_check = Some(at.to_rfc3339());
        if let Err(e) = tw_core::fsutil::write_toml_atomic(&self.paths.settings(), &*settings) {
            tracing::warn!(error = %e, "could not persist the update check time");
        }
    }
    pub fn profile(&self) -> Profile {
        self.profile.read().expect("profile lock").clone()
    }

    /// Install the event sink (the Tauri `AppHandle`, once the app is set up).
    pub fn set_notifier(&self, n: Arc<dyn Notifier>) {
        let _ = self.notifier.set(n);
    }

    pub fn notifier(&self) -> Arc<dyn Notifier> {
        self.notifier.get().cloned().unwrap_or_else(|| Arc::new(LogNotifier))
    }

    /// Registry changed: drop caches and tell the UI to refetch `projects_list`.
    pub fn projects_changed(&self) {
        *self.palette_projects.write().expect("palette lock") = None;
        self.notifier().projects_changed();
    }

    /// Frozen to the seed date in `--screen`/`--snapshot` mode (reproducible screenshots).
    pub fn frozen_now(&self) -> Option<DateTime<Utc>> {
        (self.cli.screen.is_some() || self.cli.snapshot.is_some()).then(tw_demo::seed_now)
    }

    pub fn now(&self) -> DateTime<Utc> {
        self.frozen_now().unwrap_or_else(Utc::now)
    }
}

/// Installer config. Debug builds fall back to the repo's locally built dev
/// manifest (`components/build-dev.sh` → `components/dist/dev-manifest.json`)
/// when `TW_COMPONENTS_MANIFEST` is unset, so `--demo` works out of the box.
fn components_config(paths: &Paths) -> ManagerConfig {
    let mut cfg = ManagerConfig::from_env(paths.components.clone());
    #[cfg(target_os = "linux")]
    if let Some(path) = engine_host::bundled_engine_path() {
        cfg.bundled_engine =
            Some(components::BundledEngine { version: tw_core::project::DEFAULT_TYPST_VERSION.to_string(), path });
    }
    if cfg!(debug_assertions) && !cfg.dev_override {
        let local = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../components/dist/dev-manifest.json");
        if let Ok(abs) = dunce::canonicalize(&local) {
            cfg.manifest_url = Some(tw_core::fsutil::file_url(&abs));
            cfg.dev_override = true;
        }
    }
    cfg
}
