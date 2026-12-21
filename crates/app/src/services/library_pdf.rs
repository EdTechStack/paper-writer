//! Missing PDFs (§8): download from `source_url` / arXiv / open-access DOI, choose a
//! file by hand, and re-place highlights when the file is a different version. The
//! blocking domain work is in `library::download` / `library::reanchor`; this module
//! schedules it, emits `import://progress` and refreshes the index + full text.

use std::path::PathBuf;
use std::sync::Arc;

use library::LibraryService;
use library::download::{accept, fetch};
use library::import::http::{Http, HttpConfig};
use library::import::resolve::{Endpoints, Resolver};
use library::view::PaperDetail;
use tw_core::settings::Settings;
use tw_core::{AppError, AppResult, ProjectId};

use crate::events::ImportProgressEvent;
use crate::events::LibraryChangeKind as Kind;
use crate::events::ResearchEvent;
use crate::services::blocking;
use crate::services::library::{changed, open, paper, with_svc};
use crate::services::library_index::{Ctx, spawn_fulltext};
use crate::services::write::spawn;
use crate::state::AppState;

/// Batch id the UI recognizes as "missing PDFs", not imported papers.
pub const MISSING_BATCH: &str = "missing-pdfs";

#[derive(Clone)]
struct Env {
    ctx: Ctx,
    root: PathBuf,
    cache: PathBuf,
    settings: Settings,
    http: Arc<Http>,
}

impl Env {
    fn of(state: &AppState, ctx: Ctx, root: PathBuf) -> Env {
        let settings = state.settings();
        let email = settings.library.unpaywall_email.clone().filter(|e| e.contains('@'));
        let http = Arc::new(Http::new(HttpConfig::new(Some(state.paths.cache.join("http")), email.as_deref())));
        Env { ctx, root, cache: state.paths.cache.clone(), settings, http }
    }

    fn resolver(&self) -> Resolver {
        let lib = &self.settings.library;
        let mut r = Resolver::new(self.http.clone(), lib.sources.clone(), lib.unpaywall_email.clone());
        r.endpoints = Endpoints::default();
        r
    }
}

fn missing_keys(svc: &LibraryService) -> AppResult<Vec<String>> {
    Ok(svc
        .papers()?
        .into_iter()
        .filter(|p| p.primary_pdf().is_some_and(|a| !svc.pdf_path(&a.sha).is_file()))
        .map(|p| p.citekey)
        .collect())
}

async fn download_one(env: &Env, project: ProjectId, key: &str) -> AppResult<library::download::AcceptedPdf> {
    let (k, root) = (key.to_string(), env.root.clone());
    let paper = with_svc(&env.root, move |s| s.paper(&k)).await?;
    let downloaded = fetch(&paper, &env.resolver(), &env.cache.join("import"))
        .await
        .map_err(|e| AppError::internal("Couldn't download the PDF").with_detail(e.to_string()))?
        .ok_or_else(|| AppError::not_found("No source to download this PDF from").with_detail(key.to_string()))?;
    let path = downloaded.path.clone();
    let cleanup = path.clone();
    let source_url = downloaded.source_url.clone();
    let file_name = Some(downloaded.file_name.clone());
    let key2 = key.to_string();
    let result = blocking(move || accept(&LibraryService::new(&root), &key2, &path, Some(source_url), file_name)).await;
    let _ = std::fs::remove_file(&cleanup);
    let accepted = result?;
    changed(&env.ctx, project, &env.root, Kind::Updated, vec![key.to_string()], false).await;
    spawn_fulltext(&env.ctx, project, env.root.clone());
    Ok(accepted)
}

/// `library_download_pdf`: fetch one paper's PDF and return the refreshed detail.
pub async fn download_pdf(state: &AppState, project_id: ProjectId, citekey: String) -> AppResult<PaperDetail> {
    let (ctx, root) = open(state, project_id).await?;
    let env = Env::of(state, ctx, root);
    download_one(&env, project_id, &citekey).await?;
    paper(state, project_id, citekey).await
}

/// `library_choose_pdf`: a file the user picked; same rules as a download.
pub async fn choose_pdf(
    state: &AppState,
    project_id: ProjectId,
    citekey: String,
    path: String,
) -> AppResult<PaperDetail> {
    let (ctx, root) = open(state, project_id).await?;
    let file = PathBuf::from(path);
    if !file.is_file() {
        return Err(AppError::not_found("File not found").with_detail(file.display().to_string()));
    }
    let key = citekey.clone();
    let r = root.clone();
    let file_name = library::service::file_name_of(&file);
    let accepted = blocking(move || accept(&LibraryService::new(&r), &key, &file, None, Some(file_name))).await?;
    let _ = accepted;
    changed(&ctx, project_id, &root, Kind::Updated, vec![citekey.clone()], false).await;
    spawn_fulltext(&ctx, project_id, root);
    paper(state, project_id, citekey).await
}

/// `library_download_missing`: queue every missing PDF in the background.
pub async fn download_missing(state: &AppState, project_id: ProjectId) -> AppResult<u32> {
    let (ctx, root) = open(state, project_id).await?;
    let keys = with_svc(&root, missing_keys).await?;
    if keys.is_empty() {
        return Ok(0);
    }
    let env = Env::of(state, ctx, root);
    let total = keys.len() as u32;
    let batch = format!("{MISSING_BATCH}:{project_id}");
    spawn(async move {
        let mut done = 0u32;
        let mut failed = 0u32;
        for key in &keys {
            emit(&env, project_id, &batch, total, done, key, "fetching", Some("Downloading…"), false, None);
            match download_one(&env, project_id, key).await {
                Ok(_) => {
                    done += 1;
                    emit(&env, project_id, &batch, total, done, key, "done", None, false, None);
                }
                Err(e) => {
                    done += 1;
                    failed += 1;
                    emit(&env, project_id, &batch, total, done, key, "failed", Some(&e.message), false, None);
                }
            }
        }
        let summary = match failed {
            0 => format!("Downloaded {} missing PDF{}", total, plural(total)),
            n if n == total => "Couldn't download the missing PDFs".to_string(),
            n => format!("Downloaded {} PDFs · {n} failed", total - n),
        };
        emit(&env, project_id, &batch, total, done, "", "done", None, true, Some(&summary));
    });
    Ok(total)
}

fn plural(n: u32) -> &'static str {
    if n == 1 { "" } else { "s" }
}

#[allow(clippy::too_many_arguments)]
fn emit(
    env: &Env,
    project: ProjectId,
    batch: &str,
    total: u32,
    done: u32,
    key: &str,
    state: &str,
    message: Option<&str>,
    finished: bool,
    summary: Option<&str>,
) {
    let state = match state {
        "fetching" => library::import::types::PendingState::Fetching,
        "done" => library::import::types::PendingState::Done,
        "failed" => library::import::types::PendingState::Failed,
        _ => library::import::types::PendingState::Queued,
    };
    let item = library::import::types::PendingImport {
        id: format!("{batch}:{key}"),
        batch_id: batch.to_string(),
        label: if key.is_empty() { "Missing PDFs".into() } else { key.to_string() },
        state,
        message: message.map(str::to_string),
        citekey: (!key.is_empty()).then(|| key.to_string()),
    };
    env.ctx.notifier.research_event(ResearchEvent::ImportProgress(ImportProgressEvent {
        progress: library::import::types::ImportProgress {
            project_id: project.to_string(),
            batch_id: batch.to_string(),
            done,
            total,
            eta_secs: None,
            items: vec![item],
            finished,
            summary: summary.map(str::to_string),
        },
    }));
}
