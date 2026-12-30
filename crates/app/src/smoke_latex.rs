//! Smoke flow part 3 (Issue 6): create a LaTeX project in the real services,
//! edit it, compile with TeX Live (skipped when none is installed), try a
//! preview jump, and export PDF + source zip.

use std::time::{Duration, Instant};

use tw_core::project::{
    BibTool, CreateProjectParams, EngineKind, ExportPreset, Language, LatexCompiler, LatexSpec, MANIFEST_FILE,
    Manifest, PresetFormat, Project, ProjectFiles, ProjectKind, read_manifest,
};

use crate::commands::write::DocChange;
use crate::services::export::{self, ExportIndex};
use crate::services::write as w;
use crate::state::AppState;

macro_rules! check {
    ($cond:expr, $($msg:tt)+) => {
        if !$cond {
            return Err(format!($($msg)+));
        }
    };
}

const MAIN: &str = "main.tex";

pub async fn flow(state: &AppState) -> Result<(), String> {
    if latex_host::dist::find(state.components.components_dir(), "tex-2026").is_none() {
        println!("smoke: skip LaTeX flow (no TeX Live: set TW_TEX_ROOT or install the tex component)");
        return Ok(());
    }
    seeded_seminar(state).await?;
    let e = |e: tw_core::AppError| e.to_string();
    let rec = crate::smoke_write::recorder();

    let parent = &state.paths.projects_default;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let params = CreateProjectParams {
        title: "Smoke LaTeX".into(),
        kind: ProjectKind::Paper,
        engine: EngineKind::Latex,
        template_id: "latex-blank".into(),
        template_variant: None,
        field: None,
        due: None,
        language: Language::En,
        location: Some(parent.clone()),
        github: None,
        citation_style: None,
        body_font: None,
        body_size: None,
        parts: None,
        page_limit: None,
        abstract_languages: None,
    };
    let files = ProjectFiles {
        files: vec![(
            MAIN.into(),
            b"\\documentclass{article}\n\\begin{document}\n\\section{Smoke}\nLaTeX smoke test.\n\n\\end{document}\n"
                .to_vec(),
        )],
        chapters: vec![],
        template_version: "0".into(),
        engine_version: "tex-2026".into(),
        main: MAIN.into(),
        latex: Some(LatexSpec { compiler: LatexCompiler::Pdflatex, bibliography: BibTool::None, shell_escape: false }),
    };
    let project = Project::create(&params, files, parent, state.now()).map_err(e)?;
    let root = project.root.clone();
    // Keep the smoke export simple: plain PDF + source zip.
    let mut m = read_manifest(&root).map_err(e)?;
    m.export.presets = vec![
        ExportPreset {
            id: "pdf".into(),
            name: "PDF".into(),
            default: true,
            format: PresetFormat::Pdf,
            standard: None,
            inputs: Default::default(),
            diff_against: None,
            description: None,
            extra: Default::default(),
        },
        ExportPreset {
            id: "source".into(),
            name: "Source bundle".into(),
            default: false,
            format: PresetFormat::Zip,
            standard: None,
            inputs: Default::default(),
            diff_against: None,
            description: None,
            extra: Default::default(),
        },
    ];
    tw_core::fsutil::write_toml_atomic_backup(&root.join(MANIFEST_FILE), &m).map_err(e)?;
    let author = vcs::Author { name: Some("Smoke".into()), email: Some("smoke@example.com".into()), time: None };
    vcs::init(&root, &author).map_err(e)?;
    let summary = state.store.reindex_and_upsert(&root).map_err(e)?;
    let id = summary.id;

    let result = run_project(state, id, &root, &rec).await;

    let _ = w::close_session(state, id).await;
    let _ = crate::services::projects::remove(state, id);
    let _ = std::fs::remove_dir_all(&root);
    result
}

async fn seeded_seminar(state: &AppState) -> Result<(), String> {
    let e = |e: tw_core::AppError| e.to_string();
    let root = tw_demo::seminar_paper_root(&state.paths);
    let project = Project::open(&root).map_err(e)?;
    check!(!project.read_only(), "seeded seminar paper is read-only (missing [engine.latex])");
    check!(project.manifest.engine.kind == EngineKind::Latex, "seeded seminar paper is not LaTeX");
    check!(project.manifest.engine.latex.is_some(), "seeded seminar paper has no [engine.latex]");
    let summary = state.store.reindex_and_upsert(&root).map_err(e)?;
    let id = summary.id;
    check!(!summary.read_only, "store: seeded seminar paper is read-only");
    state.store.touch_project(id, state.now()).map_err(e)?;

    let rec = crate::smoke_write::recorder();
    let t = Instant::now();
    let session = w::open_session(state, id).await.map_err(e)?;
    check!(session.engine_installed, "LaTeX distribution not found for the seeded paper");
    let ev = rec.wait_project(&id.to_string(), t, Duration::from_secs(180)).await?;
    check!(ev.ok, "seeded seminar paper does not compile: {:?}", ev.diagnostics.first());
    check!(ev.pages.len() >= 10, "seeded seminar paper: {} pages (< 10)", ev.pages.len());
    check!(ev.engine_label.as_deref() == Some("pdfLaTeX"), "engine label {:?}", ev.engine_label);
    let log = std::fs::read_to_string(root.join(".thesis/build/main.log")).map_err(|x| x.to_string())?;
    check!(!log.contains("There were undefined references"), "seeded seminar paper: bibliography not resolved");
    check!(!log.contains("Citation '"), "seeded seminar paper: undefined citation in the app build");
    println!(
        "smoke: ok  demo seminar paper: editable, {} pages ({}), bibliography resolved",
        ev.pages.len(),
        ev.engine_label.as_deref().unwrap_or("?")
    );
    w::close_session(state, id).await.map_err(e)?;
    Ok(())
}

async fn run_project(
    state: &AppState,
    id: tw_core::ProjectId,
    root: &std::path::Path,
    rec: &std::sync::Arc<crate::smoke_write::Recorder>,
) -> Result<(), String> {
    let e = |e: tw_core::AppError| e.to_string();
    let t = Instant::now();
    let project = Project::open(root).map_err(e)?;
    check!(!project.read_only(), "app-made LaTeX project is read-only");
    check!(project.manifest.engine.kind == EngineKind::Latex, "engine not LaTeX");
    state.store.touch_project(id, state.now()).map_err(e)?;
    let session = w::open_session(state, id).await.map_err(e)?;
    check!(session.engine_installed, "LaTeX distribution not found");
    let first = rec.wait_project(&id.to_string(), t, Duration::from_secs(120)).await?;
    check!(first.ok, "LaTeX smoke does not compile: {:?}", first.diagnostics.first());
    check!(!first.pages.is_empty(), "no pages");
    check!(first.engine_label.as_deref() == Some("pdfLaTeX"), "engine label {:?}", first.engine_label);
    println!(
        "smoke: ok  LaTeX open + compile: {} page(s), {} ({} ms)",
        first.pages.len(),
        first.engine_label.as_deref().unwrap_or("?"),
        first.duration_ms
    );

    // Edit → the next compile sees it.
    let session = state.write.get(state, id).map_err(e)?;
    let snap = session.open_doc(MAIN).await.map_err(e)?;
    let at = snap.text.find("\\end{document}").ok_or("no \\end{document}")?;
    let u = snap.text[..at].encode_utf16().count() as u32;
    let t = Instant::now();
    session
        .edit(MAIN, snap.rev, vec![DocChange { from: u, to: u, insert: "% smoke edit\n".into() }])
        .await
        .map_err(e)?;
    let ev = rec.wait_project(&id.to_string(), t, Duration::from_secs(60)).await?;
    check!(ev.ok, "edited LaTeX stopped compiling: {:?}", ev.diagnostics.first());
    session.flush().await.map_err(e)?;
    check!(
        std::fs::read_to_string(root.join(MAIN)).map_err(|x| x.to_string())?.contains("% smoke edit"),
        "edit not saved"
    );
    println!("smoke: ok  LaTeX edit + compile");

    // Jump needs SyncTeX (latex-view); report when the seam is still empty.
    match w::jump_from_click(state, id, 0, 100.0, 100.0).await {
        Ok(Some(_)) => println!("smoke: ok  LaTeX jump from click"),
        Ok(None) => println!("smoke: skip LaTeX jump (latex-view / SyncTeX not merged)"),
        Err(err) => println!("smoke: skip LaTeX jump ({err})"),
    }

    // Export PDF + source zip through the real job.
    for preset in ["pdf", "source"] {
        let options = crate::commands::export::ExportOptions {
            preset_id: preset.into(),
            format: None,
            file_name: None,
            folder: None,
            embed_fonts: true,
            bookmarks: true,
            page_range: None,
            front_matter_numbering: None,
            link_color: None,
            include_drafts: false,
            save_milestone: false,
            milestone_name: None,
            diff_base: None,
        };
        let job = export::run(state, id, options).await.map_err(e)?;
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            let index = ExportIndex::load(root);
            if let Some(rec) = index.records.iter().find(|r| r.id == job) {
                check!(rec.path.is_file(), "export file missing: {}", rec.path.display());
                println!("smoke: ok  LaTeX export {preset}: {}", rec.file_name);
                break;
            }
            if Instant::now() > deadline {
                return Err(format!("LaTeX export {preset} timed out"));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    // The writer is the source of truth for the manifest (read guards typos).
    let _ =
        Manifest::parse(&std::fs::read_to_string(root.join(MANIFEST_FILE)).map_err(|x| x.to_string())?).map_err(e)?;
    Ok(())
}
