//! `paper-writer --demo [--fresh] --smoke`: headless scripted flow over the real
//! services (no window). Exits non-zero on the first failure. Later issues extend
//! it (type, compile, export, save version).

use std::time::Instant;

use tw_core::project::{
    CreateProjectParams, EngineKind, Language, MANIFEST_FILE, Manifest, ProjectFilter, ProjectKind, ProjectSort,
    ProjectStatus,
};

use crate::services::projects as svc;
use crate::state::AppState;

macro_rules! check {
    ($cond:expr, $($msg:tt)+) => {
        if !$cond {
            return Err(format!($($msg)+));
        }
    };
}

fn step(name: &str, t: Instant) {
    println!("smoke: ok  {name} ({} ms)", t.elapsed().as_millis());
}

pub fn run(state: &AppState) -> Result<(), String> {
    state.set_notifier(crate::smoke_write::recorder());
    tauri::async_runtime::block_on(flow(state))
}

async fn flow(state: &AppState) -> Result<(), String> {
    let e = |e: tw_core::AppError| e.to_string();

    // 1. Seeded demo world is listed with the design's counts.
    let t = Instant::now();
    let list = svc::list(state, ProjectFilter::All, ProjectSort::Recent).map_err(e)?;
    let c = &list.counts;
    let base_all = c.all;
    // Issue 4: the design's own project counts (no sharing).
    // Issue 6b adds the registered foreign LaTeX folder (needs setup) to All and Papers & Reports.
    check!(c.all == 8 && c.theses == 3 && c.papers_reports == 5 && c.archive == 2, "unexpected counts {c:?}");
    check!(list.projects.iter().any(|p| p.id.to_string() == tw_demo::MASTERS_THESIS_ID), "master's thesis missing");
    let recent = state.store.recent_project().map_err(e)?;
    check!(recent.is_some(), "no recent project");
    step(&format!("list: {} projects, counts {:?}", list.projects.len(), c), t);

    // 1b. Issue 4 demo data: the 05A history and the fake remote.
    let t = Instant::now();
    let root = tw_demo::masters_thesis_root(&state.paths);
    let latest = vcs::latest_version(&root).map_err(e)?;
    check!(latest.as_ref().map(|(v, _)| *v) == Some(tw_demo::history::VERSIONS), "05A history: {latest:?}");
    let remote = state.paths.data.parent().unwrap_or(&state.paths.data).join(tw_demo::history::REMOTE_DIR);
    check!(vcs::remote_url(&root).map_err(e)? == Some(remote.display().to_string()), "fake remote {remote:?}");
    check!(root.join("exports/Thesis_v22_review.pdf").is_file(), "milestone PDF missing");
    step("demo history", t);

    // 2. Create a project from the Plain Report scaffold.
    let t = Instant::now();
    let params = CreateProjectParams {
        title: "Smoke Test: Retrieval Notes".into(),
        kind: ProjectKind::Paper,
        engine: EngineKind::Typst,
        template_id: "plain-report".into(),
        template_variant: None,
        field: Some("Computer Science".into()),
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
    let created = svc::create(state, params).await.map_err(e)?;
    let root = created.path.clone();
    let result = verify_created(state, &created).await;
    // Always clean up the smoke project, even on failure.
    let _ = svc::remove(state, created.id);
    let _ = std::fs::remove_dir_all(&root);
    result?;
    step("create + open + verify", t);

    // 3. Registry is back to the seeded state (background refreshes never re-add a removed project).
    let after = svc::list(state, ProjectFilter::All, ProjectSort::Recent).map_err(e)?;
    check!(after.counts.all == base_all, "cleanup failed: {:?}", after.counts);

    // 4. Palette.
    let t = Instant::now();
    let r = svc::palette(state, "new proj").map_err(e)?;
    check!(r.items.first().map(|i| i.id.as_str()) == Some("action:project.new"), "palette: {:?}", r.items.first());
    let r = svc::palette(state, "when retrieve").map_err(e)?;
    check!(
        r.items.first().map(|i| i.id.clone()) == Some(format!("project:{}", tw_demo::MASTERS_THESIS_ID)),
        "palette project: {:?}",
        r.items.first()
    );
    step("palette", t);

    // 5. Writing: open the thesis, type, compile, pages + diagnostics (Issue 2).
    crate::smoke_write::flow(state).await?;
    // Issue 6: a LaTeX project goes through the same services (skipped without TeX).
    crate::smoke_latex::flow(state).await?;
    println!("smoke: PASS");
    Ok(())
}

async fn verify_created(state: &AppState, created: &tw_core::project::ProjectSummary) -> Result<(), String> {
    let e = |e: tw_core::AppError| e.to_string();
    let root = &created.path;
    check!(root.starts_with(&state.paths.projects_default), "created outside ~/Thesis: {}", root.display());
    check!(root.ends_with("smoke-test-retrieval-notes"), "unexpected folder {}", root.display());
    let manifest =
        Manifest::parse(&std::fs::read_to_string(root.join(MANIFEST_FILE)).map_err(|x| x.to_string())?).map_err(e)?;
    check!(manifest.id == created.id, "thesis.toml id mismatch");
    check!(manifest.template.id == "plain-report", "template not pinned");
    check!(!manifest.engine.version.is_empty(), "engine version not pinned");
    check!(root.join("main.typ").is_file(), "main.typ missing");
    check!(root.join(".gitignore").is_file(), ".gitignore missing");
    check!(root.join(".git").is_dir(), "not a git repository");
    let head = vcs::head_message(root).map_err(e)?;
    check!(head.starts_with("Create thesis") && head.contains("Thesis-Version: 1"), "bad initial commit: {head:?}");

    let opened = svc::open(state, created.id).await.map_err(e)?;
    check!(opened.last_opened.is_some(), "open did not touch last_opened");
    check!(!opened.read_only, "typst project must be writable");
    let recent = state.store.recent_project().map_err(e)?;
    check!(recent.map(|p| p.id) == Some(created.id), "opened project is not the most recent");
    check!(state.watcher.lock().map(|w| w.as_ref().map(|(id, _)| *id)).ok().flatten() == Some(created.id), "watcher");

    svc::set_status(state, created.id, ProjectStatus::Submitted).await.map_err(e)?;
    let m = Manifest::parse(&std::fs::read_to_string(root.join(MANIFEST_FILE)).unwrap_or_default()).map_err(e)?;
    check!(m.status == ProjectStatus::Submitted, "status not written to thesis.toml");
    svc::archive(state, created.id, true).await.map_err(e)?;
    let a = state.store.list_projects(ProjectFilter::Archive, ProjectSort::Recent).map_err(e)?;
    check!(a.iter().any(|p| p.id == created.id), "archive filter");
    svc::archive(state, created.id, false).await.map_err(e)?;
    Ok(())
}
