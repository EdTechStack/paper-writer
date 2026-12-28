//! 00J Open from GitHub and clone on first open.
//!
//! Lists are cached under `<data>/sync/` so they show offline, in the demo world, and
//! instantly.

use std::path::{Path, PathBuf};

use chrono::Utc;
use tw_core::{
    AppError, AppResult, ProjectId, fsutil,
    project::{MANIFEST_FILE, Manifest, Project, ProjectSummary},
};

use crate::commands::sync::{CloneProgress, RemoteProject, RemoteProjectList};
use crate::services::blocking;
use crate::state::AppState;

pub const OWN_CACHE: &str = "sync/github-projects.json";

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

pub fn write_json<T: serde::Serialize>(path: &Path, v: &T) -> AppResult<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let bytes = serde_json::to_vec_pretty(v).map_err(|e| AppError::internal(e.to_string()))?;
    fsutil::write_atomic(path, &bytes)?;
    Ok(())
}

/// `~/Thesis/<name>` (or `<name>-2`, … when taken by something else).
pub fn target_dir(parent: &Path, name: &str) -> PathBuf {
    let first = parent.join(name);
    if !first.exists() {
        return first;
    }
    (2..100).map(|n| parent.join(format!("{name}-{n}"))).find(|p| !p.exists()).unwrap_or(first)
}

/// `owner/name` of every registered project → its id (via the remote URL).
fn local_index(state: &AppState) -> Vec<(String, ProjectId)> {
    let mut out = Vec::new();
    for p in state.store.all_projects().unwrap_or_default() {
        if p.missing {
            continue;
        }
        if let Ok(Some(url)) = vcs::remote_url(&p.path)
            && let Some((o, n)) = super::parse_github_url(&url)
        {
            out.push((format!("{o}/{n}").to_ascii_lowercase(), p.id));
        }
    }
    out
}

fn fill_local(state: &AppState, mut list: RemoteProjectList) -> RemoteProjectList {
    let index = local_index(state);
    for p in &mut list.projects {
        let key = format!("{}/{}", p.owner, p.name).to_ascii_lowercase();
        // A clone that is not in the registry yet (the demo seed, a cancelled open):
        // keep its id while the folder still exists; `open` registers it on first use.
        let cached_local = p.local_project.filter(|_| Path::new(&p.target_path).is_dir());
        p.local_project = index.iter().find(|(k, _)| *k == key).map(|(_, id)| *id).or(cached_local);
        if p.local_project.is_none() && !Path::new(&p.target_path).is_dir() {
            p.target_path = target_dir(&state.paths.projects_default, &p.name).display().to_string();
        }
    }
    list
}

fn remote_project(repo: &github::RepoInfo, manifest_text: &str, parent: &Path) -> RemoteProject {
    let manifest = Manifest::parse(manifest_text).ok();
    RemoteProject {
        owner: repo.owner.clone(),
        name: repo.name.clone(),
        html_url: repo.html_url.clone(),
        private: repo.private,
        updated_at: repo.updated_at.clone(),
        title: manifest
            .as_ref()
            .map(|m| m.title.clone())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| repo.name.clone()),
        kind: manifest.as_ref().map(|m| m.kind),
        engine: manifest.as_ref().map(|m| crate::services::sync::enum_name(&m.engine.kind)),
        local_project: None,
        target_path: target_dir(parent, &repo.name).display().to_string(),
    }
}

/// 00J: the user's own thesis repositories.
pub async fn github_projects(state: &AppState) -> AppResult<RemoteProjectList> {
    let cache_path = state.paths.data.join(OWN_CACHE);
    let cached: Option<RemoteProjectList> = read_json(&cache_path);
    if !state.github.is_connected() || state.frozen_now().is_some() {
        return match cached {
            Some(c) => Ok(fill_local(state, c)),
            None if state.github.is_connected() => {
                Ok(RemoteProjectList { projects: vec![], fetched_at: None, stale: false })
            }
            None => {
                Err(AppError::auth("Connect GitHub in Settings › All projects › Account to open projects from GitHub"))
            }
        };
    }
    match state.github.own_theses().await {
        Ok(found) => {
            let parent = state.paths.projects_default.clone();
            let projects = found.iter().map(|(r, text)| remote_project(r, text, &parent)).collect();
            let list = RemoteProjectList { projects, fetched_at: Some(Utc::now()), stale: false };
            write_json(&cache_path, &list)?;
            Ok(fill_local(state, list))
        }
        Err(e) => match cached {
            Some(mut c) => {
                c.stale = true;
                tracing::warn!(error = %e, "github projects refresh failed; showing the cache");
                Ok(fill_local(state, c))
            }
            None => Err(e),
        },
    }
}

/// Open a GitHub project: the local clone if there is one, else clone it into
/// `~/Thesis/<name>`, register and open.
pub async fn open_remote(
    state: &AppState,
    owner: String,
    name: String,
    on_progress: impl Fn(CloneProgress) + Send + Sync + 'static,
) -> AppResult<ProjectSummary> {
    let key = format!("{owner}/{name}").to_ascii_lowercase();
    if let Some((_, id)) = local_index(state).into_iter().find(|(k, _)| *k == key) {
        on_progress(CloneProgress::Done);
        return crate::services::projects::open(state, id).await;
    }
    let cached: Vec<RemoteProject> =
        read_json::<RemoteProjectList>(&state.paths.data.join(OWN_CACHE)).map(|l| l.projects).unwrap_or_default();
    let known = cached.into_iter().find(|p| p.owner.eq_ignore_ascii_case(&owner) && p.name.eq_ignore_ascii_case(&name));
    // A cached clone that the registry doesn't know yet (demo seed, interrupted open):
    // register it on first open instead of downloading it again.
    if let Some(cached) = known.as_ref().filter(|k| k.local_project.is_some()) {
        let path = PathBuf::from(&cached.target_path);
        if path.is_dir() {
            let store = state.store.clone();
            let summary = blocking(move || store.reindex_and_upsert(&path)).await?;
            on_progress(CloneProgress::Done);
            return crate::services::projects::open(state, summary.id).await;
        }
    }
    let url = format!("https://github.com/{owner}/{name}.git");
    let creds = if state.github.is_connected() {
        Some(vcs::Credentials::github_token(state.github.access_token().await?))
    } else {
        return Err(AppError::auth("Connect GitHub in Settings › All projects › Account to download this project"));
    };
    let dest = target_dir(&state.paths.projects_default, &name);
    let store = state.store.clone();
    let now = state.now();
    let progress = std::sync::Arc::new(on_progress);
    let p2 = progress.clone();
    let summary = blocking(move || {
        vcs::clone::clone(&url, &dest, creds.as_ref(), |p| {
            p2(match p {
                vcs::clone::CloneProgress::Downloading { received, total, bytes } => CloneProgress::Downloading {
                    received_objects: received,
                    total_objects: total,
                    received_bytes: bytes,
                },
                vcs::clone::CloneProgress::CheckingOut => CloneProgress::CheckingOut,
            })
        })?;
        match register_clone(&store, &dest, now) {
            Ok(summary) => Ok(summary),
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dest);
                Err(e)
            }
        }
    })
    .await?;
    progress(CloneProgress::Done);
    crate::services::projects::open(state, summary.id).await
}

/// Register a clone: a normal project, or a LaTeX repo without `thesis.toml` kept as
/// "needs setup" (its Set up sheet runs on first open). Anything else is refused.
fn register_clone(store: &store::Store, dest: &Path, now: chrono::DateTime<Utc>) -> AppResult<ProjectSummary> {
    if let Err(e) = Project::open(dest) {
        let has_manifest = dest.join(MANIFEST_FILE).is_file();
        if has_manifest || !crate::services::adopt::write_needs_setup(dest, now)? {
            return Err(e);
        }
    }
    // `.thesis/` and `exports/` are gitignored, so they don't come with the clone.
    tw_core::project::fs::write_gitignore(dest)?;
    super::backup::record_push(dest, now)?;
    store.reindex_and_upsert(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_dir_avoids_existing_folders() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(target_dir(tmp.path(), "legal-qa"), tmp.path().join("legal-qa"));
        std::fs::create_dir_all(tmp.path().join("legal-qa")).unwrap();
        assert_eq!(target_dir(tmp.path(), "legal-qa"), tmp.path().join("legal-qa-2"));
    }

    #[test]
    fn remote_project_reads_the_manifest() {
        let repo = github::RepoInfo {
            owner: "jkeller".into(),
            name: "legal-qa".into(),
            private: true,
            clone_url: "https://github.com/jkeller/legal-qa.git".into(),
            html_url: "https://github.com/jkeller/legal-qa".into(),
            updated_at: None,
            language: None,
        };
        let toml = "schema = 1\nid = \"01JC8ZK6Q3MZ2T5YH0A1B2C3D4\"\ntitle = \"Sparse Retrieval for Legal QA\"\n\
                    kind = \"masters-thesis\"\ncreated = 2026-10-01T09:12:00Z\n[engine]\nkind = \"typst\"\n\
                    version = \"0.15.1\"\nmain = \"main.typ\"\n[template]\nid = \"uni-ms-thesis\"\nversion = \"0.1.0\"\n";
        let p = remote_project(&repo, toml, Path::new("/x"));
        assert_eq!(p.title, "Sparse Retrieval for Legal QA");
        assert_eq!(p.kind, Some(tw_core::project::ProjectKind::MastersThesis));
        assert_eq!(p.engine.as_deref(), Some("typst"));
        // Unparsable manifests still list the repository.
        let p = remote_project(&repo, "not toml [", Path::new("/x"));
        assert_eq!(p.title, "legal-qa");
    }

    #[tokio::test]
    async fn latex_repo_without_manifest_registers_needs_setup() {
        use crate::services::frontmatter::tests::demo;
        let d = demo();
        let src = tempfile::tempdir().unwrap();
        let root = src.path().join("seminar");
        std::fs::create_dir_all(root.join("chapters")).unwrap();
        std::fs::write(
            root.join("main.tex"),
            "\\documentclass{article}\n\\begin{document}\n\\input{chapters/01-intro}\n\\end{document}\n",
        )
        .unwrap();
        std::fs::write(root.join("chapters/01-intro.tex"), "\\section{Intro}\nHi\n").unwrap();
        let author = vcs::Author { name: Some("Lena".into()), email: None, time: None };
        vcs::init(&root, &author).unwrap();

        let dest = src.path().join("clone");
        vcs::clone::clone(&tw_core::fsutil::file_url(&root), &dest, None, |_| {}).unwrap();
        let summary = register_clone(&d.state.store, &dest, d.state.now()).unwrap();
        assert!(summary.read_only, "foreign LaTeX is registered as needs-setup");
        let manifest = tw_core::project::read_manifest(&dest).unwrap();
        assert_eq!(manifest.engine.kind, tw_core::project::EngineKind::Latex);
        assert_eq!(manifest.engine.main, "main.tex");
        assert!(manifest.engine.latex.is_none(), "no [engine.latex] until the Set up sheet");
        assert_eq!(manifest.outline.chapters[0].file, "chapters/01-intro.tex");
        assert!(dest.join(MANIFEST_FILE).is_file());
    }
}
