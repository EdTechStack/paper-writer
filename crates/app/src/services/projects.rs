//! Project lifecycle: create (scaffold → folder → registry → git → GitHub backup),
//! open (validate → reindex → touch → watch), status/archive/remove, import.

use std::path::{Path, PathBuf};

use chrono::Utc;
use search::{PaletteResults, StaticProvider};
use templates::{ScaffoldRequest, scaffold_project};
use tw_core::{
    AppError, AppResult, ErrorKind, ProjectId, fsutil,
    project::{
        Chapter, CreateProjectParams, DEFAULT_TYPST_VERSION, EngineKind, EngineSpec, Language, MANIFEST_FILE, Manifest,
        ManifestChange, Outline, Project, ProjectFiles, ProjectFilter, ProjectKind, ProjectList, ProjectSort,
        ProjectStatus, ProjectSummary, TemplateRef, VcsConfig, WritingConfig,
    },
};

use crate::events::FsChanged;
use crate::services::backup::{self, BackupJob, RemoteChoice};
use crate::services::blocking;
use crate::state::AppState;

/// Parent folder for new projects: explicit choice → Settings › General → `~/Thesis`.
pub fn parent_dir(state: &AppState, location: Option<&Path>) -> PathBuf {
    location
        .map(Path::to_path_buf)
        .or_else(|| state.settings().general.default_project_location)
        .unwrap_or_else(|| state.paths.projects_default.clone())
}

fn author(state: &AppState) -> vcs::Author {
    let p = state.profile();
    vcs::Author { name: p.name, email: p.email, time: None }
}

pub fn list(state: &AppState, filter: ProjectFilter, sort: ProjectSort) -> AppResult<ProjectList> {
    let projects = state.store.list_projects(filter, sort)?;
    let mut counts = state.store.project_counts()?;
    // The gallery (00D) is the source of truth for the "Templates" count.
    counts.templates = templates::list(&state.paths.components, &Default::default()).len() as u32;
    // ACROSS PROJECTS: papers from the library index; notes from the notes index (`notes` table).
    crate::services::library_index::spawn_index_all(state);
    counts.all_papers = state.store.library_count_all()?;
    counts.all_notes = state.store.library_all_notes_count().unwrap_or(0);
    Ok(ProjectList { projects, counts })
}

/// The engine a new project starts on (G11): the one chosen in Settings › New
/// projects, else the last created project's, else the onboarding choice, else Typst.
pub fn default_engine(state: &AppState) -> EngineKind {
    let settings = state.settings();
    if let Some(engine) = settings.general.new_project_engine {
        return engine;
    }
    if let Ok(Some(last)) = state.store.last_created_project() {
        return last.engine;
    }
    match settings.onboarding.engine.as_deref() {
        Some("latex") => EngineKind::Latex,
        _ => EngineKind::Typst,
    }
}

/// `projects_create` (00C → Create).
pub async fn create(state: &AppState, params: CreateProjectParams) -> AppResult<ProjectSummary> {
    let parent = parent_dir(state, params.location.as_deref());
    let author = author(state);
    let store = state.store.clone();
    let now = state.now();
    let p2 = params.clone();
    let writing = writing_for_new_project(params.language, &state.settings().editor.spell_languages);
    let components = state.components.clone();
    let components_dir = state.paths.components.clone();
    let profile = state.profile();
    let default_style = state.settings().citations.default_style.clone();
    let (summary, root) = blocking(move || {
        // Font planning (folder / system scans) and scaffolding are disk work:
        // keep them off the async thread. A typical font answers without any scan.
        let manifest = templates::registry::manifest(&components_dir, &p2.template_id).map(|(m, _)| m);
        let mut p2 = p2;
        let font = match &manifest {
            Some(manifest) => crate::services::fonts::plan_for_create(&components, manifest, &mut p2)?,
            None => None,
        };
        let own_style = crate::services::citation_style::prepare_own_style(&mut p2)?;
        let req =
            ScaffoldRequest { params: p2.clone(), profile, components_dir, citation_style: default_style, own_style };
        // The template decides main file and `[engine.latex]` (compiler, bibliography tool).
        let mut scaffold = scaffold_project(&req)?;
        if let (Some(plan), Some(manifest)) = (&font, &manifest) {
            crate::services::fonts::apply_to_scaffold(&mut scaffold, plan, manifest);
        }
        let files = ProjectFiles {
            files: scaffold.files.into_iter().map(|f| (f.path, f.contents)).collect(),
            chapters: scaffold.chapters,
            template_version: scaffold.template_version,
            engine_version: scaffold.engine_version,
            main: scaffold.main,
            latex: scaffold.latex,
        };
        let project = Project::create_with_writing(&p2, files, &parent, Utc::now(), writing)?;
        // Version history is on from the first keystroke, GitHub or not.
        vcs::init(&project.root, &author)?;
        let summary = store.reindex_and_upsert(&project.root)?;
        store.touch_project(summary.id, now)?;
        Ok((store.require_project(summary.id)?, project.root))
    })
    .await?;

    if state.github.is_connected() {
        let choice = remote_choice(state, &params, &root)?;
        backup::spawn(
            BackupJob { project_id: summary.id, root, choice },
            state.github.clone(),
            state.store.clone(),
            state.notifier(),
        );
    }
    if !summary.read_only {
        crate::services::thumbnails::spawn_for(
            state,
            summary.path.clone(),
            summary.engine,
            summary.engine_version.clone(),
        );
    }
    // Onboarding step 7: the staged library import runs into the first project.
    crate::services::import::run_staged(state, summary.id, summary.path.clone());
    state.projects_changed();
    Ok(summary)
}

/// Which remote a new project gets: the sheet's choice, else the repo prepared on 11F,
/// else a new private repo named like the folder. The 11F repo is consumed by the first
/// project bound to it, also when the sheet passes it explicitly (onboarding prefill), so
/// later projects never share it.
fn remote_choice(state: &AppState, params: &CreateProjectParams, root: &Path) -> AppResult<RemoteChoice> {
    let requested = params.github.as_ref().and_then(|g| g.remote.clone());
    let bound = state.update_settings(|settings| {
        Ok((settings.onboarding.pending_repo).take_if(|p| requested.as_ref().is_none_or(|url| *url == p.clone_url)))
    })?;
    if let Some(pending) = bound {
        return Ok(RemoteChoice::Existing { url: pending.clone_url.clone(), pending: Some(pending) });
    }
    if let Some(url) = requested {
        return Ok(RemoteChoice::Existing { url, pending: None });
    }
    let name = root.file_name().and_then(|n| n.to_str()).unwrap_or("thesis").to_string();
    let private = params.github.as_ref().map(|g| g.private).unwrap_or(true);
    Ok(RemoteChoice::Create { name, private })
}

/// `projects_open`: validate the folder, refresh the registry row, mark as opened,
/// and watch it for external edits.
pub async fn open(state: &AppState, id: ProjectId) -> AppResult<ProjectSummary> {
    let rec = state.store.require_project(id)?;
    let store = state.store.clone();
    let now = state.now();
    let path = rec.path.clone();
    let summary = blocking(move || {
        if let Err(e) = Project::open(&path) {
            store.verify_project_paths()?;
            return Err(if e.kind == ErrorKind::NotFound || !path.join(MANIFEST_FILE).is_file() {
                AppError::not_found("Moved or deleted")
                    .with_action(tw_core::ErrorAction::Locate)
                    .with_detail(path.display().to_string())
            } else {
                e
            });
        }
        let s = store.reindex_and_upsert(&path)?;
        store.touch_project(s.id, now)?;
        store.require_project(s.id)
    })
    .await;
    let summary = match summary {
        Ok(s) => s,
        Err(e) => {
            state.projects_changed();
            return Err(e);
        }
    };
    watch(state, summary.id, &summary.path);
    if !summary.read_only {
        crate::services::thumbnails::spawn_for(
            state,
            summary.path.clone(),
            summary.engine,
            summary.engine_version.clone(),
        );
    }
    state.projects_changed();
    Ok(summary)
}

/// `projects_locate`: point a missing project at its moved folder. The folder's
/// `thesis.toml` must belong to the same project (same id), so "Locate…" can't
/// silently swap in a different project.
pub async fn locate(state: &AppState, id: ProjectId, path: PathBuf) -> AppResult<ProjectSummary> {
    let store = state.store.clone();
    let summary = blocking(move || {
        let path = dunce::canonicalize(&path)
            .map_err(|_| AppError::not_found("Folder not found").with_action(tw_core::ErrorAction::Locate))?;
        let project = open_located(id, &path)?;
        store.set_project_path(id, &project.root)?;
        store.reindex_and_upsert(&project.root)
    })
    .await?;
    watch(state, summary.id, &summary.path);
    if !summary.read_only {
        crate::services::thumbnails::spawn_for(
            state,
            summary.path.clone(),
            summary.engine,
            summary.engine_version.clone(),
        );
    }
    state.projects_changed();
    Ok(summary)
}

/// Parse the located folder and refuse it when it is another project.
fn open_located(id: ProjectId, path: &Path) -> AppResult<Project> {
    let project = Project::open(path).map_err(|e| {
        if e.kind == ErrorKind::NotFound {
            AppError::not_found("Folder not found").with_action(tw_core::ErrorAction::Locate)
        } else {
            e
        }
    })?;
    if project.manifest.id != id {
        return Err(AppError::conflict("That folder is a different project").with_detail(format!(
            "{} belongs to {}",
            path.display(),
            project.manifest.id
        )));
    }
    Ok(project)
}

/// Watch the open project (replacing any previous watcher). External edits emit
/// `fs://changed` and refresh the registry row.
pub fn watch(state: &AppState, id: ProjectId, root: &Path) {
    let mut guard = state.watcher.lock().expect("watcher lock");
    if guard.as_ref().is_some_and(|(wid, _)| *wid == id) {
        return;
    }
    // Project switch: the project we leave gets its autosave (Issue 4 §1.1).
    if let Some((prev, _)) = guard.take() {
        crate::services::vcs::leave(state, prev);
    }
    let vcs = state.vcs.clone();
    vcs.register(crate::services::vcs::Ctx::with_root(state, id, root.to_path_buf()));
    // Issue 4 §13: one-time migration of PR #9 projects (background, idempotent).
    crate::services::vcs::migrate::on_open(state, id, root.to_path_buf());
    // Issue 4 §4.2: fetch GitHub's changes on open (background, sync slice).
    crate::services::sync::on_open(state, id);
    let notifier = state.notifier();
    let store = state.store.clone();
    let root_owned = root.to_path_buf();
    let write = state.write.clone();
    let library = crate::services::library_index::Ctx::from_state(state);
    let notes = state.notes.clone();
    let search = state.search.clone();
    match store::ProjectWatcher::start(root, move |paths| {
        crate::services::library_index::on_fs_changed(&library, id, &root_owned, &paths);
        crate::services::search::on_fs_changed(&search, &store, id, &root_owned, &paths);
        vcs.note_paths(id, &paths);
        let reindex = paths.iter().any(|p| p == MANIFEST_FILE || doc_tools::Lang::is_prose_path(p));
        // Open buffers reconcile (reload / conflict). The returned paths exclude our
        // own saves, so `fs://changed` never echoes an edit back to its writer.
        let external = write.on_fs_changed(id, paths.clone());
        crate::services::notes::on_fs_changed(&notes, &store, &*notifier, id, &root_owned, &paths);
        if !external.is_empty() {
            notifier.fs_changed(FsChanged { project_id: id.to_string(), paths: external });
        }
        if reindex {
            let before = store.get_project(id).ok().flatten();
            if let Ok(after) = store.reindex_and_upsert(&root_owned)
                && before.as_ref() != Some(&after)
            {
                notifier.projects_changed();
            }
        }
    }) {
        Ok(w) => {
            if let Some(note) = w.note() {
                tracing::warn!(note, "project watcher is polling");
            }
            *guard = Some((id, w));
        }
        Err(e) => tracing::warn!(error = %e, "could not watch project"),
    }
}

/// `projects_set_status` (Mark as Submitted, …): writes thesis.toml and the registry.
pub async fn set_status(state: &AppState, id: ProjectId, status: ProjectStatus) -> AppResult<()> {
    let rec = state.store.require_project(id)?;
    let store = state.store.clone();
    blocking(move || {
        if Project::open(&rec.path).is_ok() {
            // Keep comments and unknown keys; only the status changes.
            tw_core::project::edit_manifest(&rec.path, &ManifestChange::Status(status))?;
        }
        store.set_project_status(id, status)
    })
    .await?;
    state.vcs.note_paths(id, &[MANIFEST_FILE.to_string()]);
    state.projects_changed();
    Ok(())
}

/// `projects_archive`: archived ⇔ `status = "archived"`; unarchiving resumes writing.
pub async fn archive(state: &AppState, id: ProjectId, archived: bool) -> AppResult<()> {
    let status = if archived { ProjectStatus::Archived } else { ProjectStatus::Writing };
    set_status(state, id, status).await
}

/// `projects_remove`: forget the project (files stay on disk).
pub fn remove(state: &AppState, id: ProjectId) -> AppResult<()> {
    if !state.store.remove_project(id)? {
        return Err(AppError::not_found("Project not found"));
    }
    let mut w = state.watcher.lock().expect("watcher lock");
    if w.as_ref().is_some_and(|(wid, _)| *wid == id) {
        *w = None;
    }
    drop(w);
    state.projects_changed();
    Ok(())
}

/// `projects_import_folder`: register an existing project, or turn a folder of Typst
/// files into one (adds `thesis.toml` + `.gitignore`, starts version history).
pub async fn import_folder(state: &AppState, path: PathBuf) -> AppResult<ProjectSummary> {
    let store = state.store.clone();
    let author = author(state);
    let now = state.now();
    let summary = blocking(move || {
        let path = dunce::canonicalize(&path).map_err(|_| AppError::not_found("Folder not found"))?;
        if !path.is_dir() {
            return Err(AppError::invalid("Choose a folder"));
        }
        if path.join(MANIFEST_FILE).is_file() {
            let mut project = Project::open(&path)?;
            // A copied project keeps its id; give the copy a new one.
            if let Some(other) = store.get_project(project.manifest.id)?
                && other.path != path
                && other.path.join(MANIFEST_FILE).is_file()
            {
                project.manifest.id = ProjectId::new();
                project.save_manifest()?;
            }
        } else {
            let manifest = manifest_for_folder(&path, now)?;
            fsutil::write_atomic(&path.join(MANIFEST_FILE), manifest.to_toml()?.as_bytes())?;
            tw_core::project::fs::write_gitignore(&path)?;
        }
        vcs::init(&path, &author)?;
        let s = store.reindex_and_upsert(&path)?;
        store.touch_project(s.id, now)?;
        store.require_project(s.id)
    })
    .await?;
    state.projects_changed();
    Ok(summary)
}

/// Spell-check languages a new project starts with (Issue 13 §4): when the
/// general list is empty (spelling is off for all projects), every language
/// starts off (`None`). Otherwise German → German only; English + German →
/// both; English → inherit the general setting when it already includes
/// English, else an explicit English override.
pub(crate) fn writing_for_new_project(language: Language, general: &[String]) -> WritingConfig {
    let languages = if general.is_empty() {
        None
    } else {
        match language {
            Language::De => Some(vec!["de_DE".to_string()]),
            Language::EnDe => Some(vec!["en_US".to_string(), "de_DE".to_string()]),
            Language::En if general.iter().any(|l| l == "en_US") => None,
            Language::En => Some(vec!["en_US".to_string()]),
        }
    };
    WritingConfig { spell_languages: languages, ..Default::default() }
}

fn manifest_for_folder(path: &Path, now: chrono::DateTime<Utc>) -> AppResult<Manifest> {
    let typ_files = |dir: &Path| -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().to_str().map(str::to_string))
            .filter(|n| doc_tools::Lang::of_path(n) == Some(doc_tools::Lang::Typst))
            .collect();
        v.sort();
        v
    };
    let root_files = typ_files(path);
    if root_files.is_empty() {
        // LaTeX folders come through `adopt_detect` → the Set up sheet; one that reaches
        // this point has `.tex` files but no main document.
        let has_tex = std::fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| e.path().extension().is_some_and(|x| x == "tex"));
        return Err(AppError::invalid(if has_tex {
            "No file with \\documentclass found in this folder."
        } else {
            "No Typst files (.typ) found in this folder"
        }));
    }
    let main = if root_files.iter().any(|f| f == "main.typ") { "main.typ".to_string() } else { root_files[0].clone() };
    let chapters = typ_files(&path.join("chapters"))
        .into_iter()
        .map(|f| {
            let rel = format!("chapters/{f}");
            let title = std::fs::read_to_string(path.join(&rel))
                .ok()
                .and_then(|s| {
                    s.lines().find_map(|l| {
                        l.strip_prefix("= ").map(|t| t.split(" <").next().unwrap_or(t).trim().to_string())
                    })
                })
                .unwrap_or_else(|| humanize(f.trim_end_matches(".typ")));
            Chapter { file: rel, title, target_words: None, done: false }
        })
        .collect();
    let folder = path.file_name().and_then(|n| n.to_str()).unwrap_or("Imported project");
    Ok(Manifest {
        schema: 1,
        id: ProjectId::new(),
        title: humanize(folder),
        short_title: None,
        kind: ProjectKind::Paper,
        status: ProjectStatus::Writing,
        language: Language::En,
        field: None,
        due: None,
        page_limit: None,
        created: now,
        engine: EngineSpec { kind: EngineKind::Typst, version: DEFAULT_TYPST_VERSION.into(), main, latex: None },
        template: TemplateRef { id: "custom".into(), version: "0".into(), variant: None },
        outline: Outline { chapters },
        vcs: VcsConfig::default(),
        export: Default::default(),
        writing: Default::default(),
        collections: Vec::new(),
        extra: Default::default(),
    })
}

/// `01-related_work` → `Related work`, `my-thesis` → `My thesis`.
fn humanize(s: &str) -> String {
    let words: Vec<&str> = s
        .split(['-', '_', ' '])
        .filter(|w| !w.is_empty())
        .skip_while(|w| w.chars().all(|c| c.is_ascii_digit()))
        .collect();
    let joined = words.join(" ");
    let mut c = joined.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => s.to_string(),
    }
}

/// ⌘K: Actions + Projects.
pub fn palette(state: &AppState, query: &str) -> AppResult<PaletteResults> {
    static ACTIONS: std::sync::LazyLock<StaticProvider> = std::sync::LazyLock::new(search::actions_provider);
    let cached = state.palette_projects.read().expect("palette lock").clone();
    let projects = match cached {
        Some(p) => p,
        None => {
            let p = std::sync::Arc::new(search::projects_provider(&state.store.all_projects()?));
            *state.palette_projects.write().expect("palette lock") = Some(p.clone());
            p
        }
    };
    Ok(search::search(query, &[&*projects, &*ACTIONS]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locate_requires_the_same_project_id() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("moved");
        std::fs::create_dir_all(&dir).unwrap();
        let id: ProjectId = "01JC8ZK6Q3MZ2T5YH0A1B2C3D4".parse().unwrap();
        let other: ProjectId = "01JC8ZK6Q3MZ2T5YH0A1B2C3D5".parse().unwrap();
        let manifest = format!(
            "schema = 1\nid = \"{id}\"\ntitle = \"Moved\"\nkind = \"masters-thesis\"\ncreated = 2026-10-01T09:12:00Z\n\
             [engine]\nkind = \"typst\"\nversion = \"0.15.1\"\n\n[template]\nid = \"plain-report\"\nversion = \"1\"\n"
        );
        std::fs::write(dir.join(MANIFEST_FILE), manifest).unwrap();
        let found = open_located(id, &dir).unwrap();
        assert_eq!(found.manifest.id, id);
        let err = open_located(other, &dir).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Conflict);
        assert!(err.message.contains("different project"));
        let missing = open_located(id, &tmp.path().join("gone")).unwrap_err();
        assert_eq!(missing.action, Some(tw_core::ErrorAction::Locate));
    }

    #[test]
    fn onboarding_repo_binds_only_the_first_project() {
        use tw_core::settings::PendingRepo;
        let tmp = tempfile::tempdir().unwrap();
        let paths = tw_core::Paths::under(tmp.path());
        paths.ensure().unwrap();
        let store = store::Store::open(&paths.db()).unwrap();
        let state = AppState::new(crate::cli::Cli::default(), paths, store).unwrap();
        let url = "https://github.com/me/paper-test.git".to_string();
        let pend = |auto_backup| {
            let mut s = state.settings();
            s.onboarding.pending_repo = Some(PendingRepo {
                owner: "me".into(),
                name: "paper-test".into(),
                private: true,
                clone_url: url.clone(),
                auto_backup,
            });
            *state.settings.write().unwrap() = s;
        };
        let params = |remote: Option<&str>| CreateProjectParams {
            title: "T".into(),
            kind: ProjectKind::MastersThesis,
            engine: EngineKind::Typst,
            template_id: "plain-report".into(),
            template_variant: None,
            field: None,
            due: None,
            language: Language::En,
            location: None,
            github: Some(tw_core::project::GithubBinding { remote: remote.map(Into::into), private: true }),
            citation_style: None,
            body_font: None,
            body_size: None,
            parts: None,
            page_limit: None,
            abstract_languages: None,
        };
        let root = tmp.path().join("second");

        // Onboarding prefill passes the 11F repo explicitly: it is consumed (with its auto-backup).
        pend(false);
        match remote_choice(&state, &params(Some(&url)), &root).unwrap() {
            RemoteChoice::Existing { url: u, pending: Some(p) } => assert!(u == url && !p.auto_backup),
            other => panic!("{other:?}"),
        }
        assert!(state.settings().onboarding.pending_repo.is_none());
        assert!(matches!(remote_choice(&state, &params(None), &root).unwrap(), RemoteChoice::Create { .. }));

        // No choice in the sheet: the 11F repo is used once.
        pend(true);
        assert!(matches!(
            remote_choice(&state, &params(None), &root).unwrap(),
            RemoteChoice::Existing { pending: Some(_), .. }
        ));
        assert!(matches!(remote_choice(&state, &params(None), &root).unwrap(), RemoteChoice::Create { .. }));

        // Another explicit repo leaves the 11F repo for a later project.
        pend(true);
        let other = "https://github.com/me/other.git";
        assert!(matches!(
            remote_choice(&state, &params(Some(other)), &root).unwrap(),
            RemoteChoice::Existing { pending: None, .. }
        ));
        assert!(state.settings().onboarding.pending_repo.is_some());
    }

    #[cfg(unix)]
    #[test]
    fn remote_choice_with_nothing_pending_needs_no_settings_write() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let paths = tw_core::Paths::under(tmp.path());
        paths.ensure().unwrap();
        let store = store::Store::open(&paths.db()).unwrap();
        let state = AppState::new(crate::cli::Cli::default(), paths.clone(), store).unwrap();
        let params = CreateProjectParams {
            title: "T".into(),
            kind: ProjectKind::MastersThesis,
            engine: EngineKind::Typst,
            template_id: "plain-report".into(),
            template_variant: None,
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
        };
        let root = tmp.path().join("thesis");
        let config_dir = paths.settings().parent().unwrap().to_path_buf();
        std::fs::set_permissions(&config_dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let choice = remote_choice(&state, &params, &root);
        std::fs::set_permissions(&config_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches!(choice.unwrap(), RemoteChoice::Create { .. }), "no pending repo: no write needed");
    }

    #[test]
    fn humanizes_folder_names() {
        assert_eq!(humanize("my-thesis"), "My thesis");
        assert_eq!(humanize("01-related_work"), "Related work");
        assert_eq!(humanize("x"), "X");
    }

    #[test]
    fn default_engine_follows_settings_then_last_project_then_onboarding_then_typst() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = tw_core::Paths::under(tmp.path());
        paths.ensure().unwrap();
        let store = store::Store::open(&paths.db()).unwrap();
        let state = AppState::new(crate::cli::Cli::default(), paths, store).unwrap();
        assert_eq!(default_engine(&state), EngineKind::Typst, "nothing set = Typst");

        let mut settings = state.settings();
        settings.onboarding.engine = Some("latex".into());
        *state.settings.write().unwrap() = settings;
        assert_eq!(default_engine(&state), EngineKind::Latex, "onboarding choice");
        let mut settings = state.settings();
        settings.onboarding.engine = Some("both".into());
        *state.settings.write().unwrap() = settings;
        assert_eq!(default_engine(&state), EngineKind::Typst, "both = Typst default");

        let id = tw_core::ProjectId::new();
        let last = tw_core::project::ProjectSummary {
            id,
            path: tmp.path().join("last"),
            title: "Last".into(),
            short_title: None,
            kind: ProjectKind::MastersThesis,
            status: Default::default(),
            engine: EngineKind::Typst,
            engine_version: "0.15.1".into(),
            template_id: "plain-report".into(),
            template_variant: None,
            language: Language::En,
            field: None,
            due: None,
            last_opened: None,
            last_edited: None,
            word_count: None,
            page_count: None,
            chapter_progress: vec![],
            current_chapter: None,
            thumbnail_url: None,
            missing: false,
            archived: false,
            read_only: false,
        };
        state.store.upsert_project(&last, None).unwrap();
        assert_eq!(default_engine(&state), EngineKind::Typst, "last created project wins over onboarding");

        let mut settings = state.settings();
        settings.general.new_project_engine = Some(EngineKind::Latex);
        *state.settings.write().unwrap() = settings;
        assert_eq!(default_engine(&state), EngineKind::Latex, "the choice in Settings wins");
    }

    #[test]
    fn manifest_for_plain_typst_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("bachelor-arbeit");
        std::fs::create_dir_all(dir.join("chapters")).unwrap();
        std::fs::write(dir.join("main.typ"), "#include \"chapters/01-intro.typ\"").unwrap();
        std::fs::write(dir.join("chapters/01-intro.typ"), "= Einleitung <ch:intro>\n").unwrap();
        std::fs::write(dir.join("chapters/02-related.typ"), "text\n").unwrap();
        let m = manifest_for_folder(&dir, Utc::now()).unwrap();
        assert_eq!(m.title, "Bachelor arbeit");
        assert_eq!(m.engine.main, "main.typ");
        let titles: Vec<_> = m.outline.chapters.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, ["Einleitung", "Related"]);

        let empty = tmp.path().join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert!(manifest_for_folder(&empty, Utc::now()).is_err());
    }
}
