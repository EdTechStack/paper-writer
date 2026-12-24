//! Adopt (Issue 6b §1): detection mapping, in-place setup, bib import, re-adopt.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Utc;
use tw_core::project::{BibTool, EngineKind, LatexCompiler, MANIFEST_FILE, ProjectKind, read_manifest};
use tw_core::{Paths, ProjectId};

use super::*;
use crate::cli::Cli;
use crate::commands::adopt::AdoptParams;
use crate::events::{FsChanged, ResearchEvent, VcsStatus};
use crate::state::{AppState, Notifier};
use library::import::ImportProgress;

#[derive(Default)]
struct Events {
    progress: Mutex<Vec<ImportProgress>>,
}

impl Notifier for Events {
    fn projects_changed(&self) {}
    fn fs_changed(&self, _: FsChanged) {}
    fn vcs_status(&self, _: VcsStatus) {}
    fn research_event(&self, e: ResearchEvent) {
        if let ResearchEvent::ImportProgress(p) = e {
            self.progress.lock().unwrap().push(p.progress);
        }
    }
}

struct Demo {
    _tmp: tempfile::TempDir,
    state: AppState,
    root: PathBuf,
    events: Arc<Events>,
}

fn demo() -> Demo {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::under(tmp.path());
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    let state = AppState::new(Cli::default(), paths, store).unwrap();
    let events = Arc::new(Events::default());
    state.set_notifier(events.clone());
    let root = tmp.path().join("seminar-thesis");
    Demo { _tmp: tmp, state, root, events }
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn layout(root: &Path) {
    write(
        root,
        "main.tex",
        "% !TEX program = pdflatex\n\\documentclass{scrreprt}\n\\usepackage[backend=biber]{biblatex}\n\
         \\title{Seminar Thesis (Overleaf export)}\n\\begin{document}\n\
         \\include{chapters/01-introduction}\n\\include{chapters/02-method}\n\\end{document}\n",
    );
    write(root, "chapters/01-introduction.tex", "\\chapter{Introduction}\nText.\n");
    write(root, "chapters/02-method.tex", "\\chapter{Method}\nText.\n");
    write(root, "references.bib", "@article{a,\n  title = {A}\n}\n\n@book{b,\n  title = {B}\n}\n");
    write(root, ".gitignore", "# mine\nbuild/\n");
}

fn params(root: &Path) -> AdoptParams {
    AdoptParams {
        path: root.display().to_string(),
        title: "Seminar Thesis (Overleaf export)".into(),
        kind: ProjectKind::SeminarReport,
        main: "main.tex".into(),
        compiler: LatexCompiler::Pdflatex,
        bibliography: BibTool::Biber,
    }
}

fn foreign_manifest(id: &str) -> String {
    format!(
        "schema = 1\nid = \"{id}\"\ntitle = \"Seminar Thesis (Overleaf export)\"\nkind = \"seminar-report\"\n\
         status = \"writing\"\nlanguage = \"en\"\ncreated = 2026-11-02T09:00:00Z\n\n\
         [engine]\nkind = \"latex\"\nversion = \"tex-2026\"\nmain = \"main.tex\"\n\n\
         [template]\nid = \"custom\"\nversion = \"0\"\n"
    )
}

fn bytes(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    for rel in ["main.tex", "chapters/01-introduction.tex", "chapters/02-method.tex", "references.bib", ".gitignore"] {
        out.insert(PathBuf::from(rel), std::fs::read(root.join(rel)).unwrap());
    }
    out
}

#[tokio::test]
async fn detect_maps_values_and_marks_registered_read_only_projects() {
    let d = demo();
    layout(&d.root);
    let found = detect_folder(d.root.clone()).await.unwrap().expect("a LaTeX folder");
    assert_eq!(found.title, "Seminar Thesis (Overleaf export)");
    assert_eq!(found.main.as_deref(), Some("main.tex"));
    assert_eq!(found.compiler, LatexCompiler::Pdflatex);
    assert_eq!(found.compiler_reason, crate::commands::adopt::CompilerReason::MagicComment);
    assert_eq!(found.bibliography, BibTool::Biber);
    assert_eq!(found.chapters, ["chapters/01-introduction.tex", "chapters/02-method.tex"]);
    assert_eq!(found.bib_files, ["references.bib"]);
    assert_eq!(found.bib_entries, 2);
    assert_eq!(found.kind, ProjectKind::MastersThesis, "scrreprt guesses a thesis");
    assert_eq!(found.registered, None);

    let id: ProjectId = "01JC8ZK6Q3MZ2T5YH0A1B2C3E1".parse().unwrap();
    std::fs::write(d.root.join(MANIFEST_FILE), foreign_manifest(&id.to_string())).unwrap();
    let summary = d.state.store.reindex_and_upsert(&d.root).unwrap();
    assert!(summary.read_only);
    let found = detect(&d.state, d.root.clone()).await.unwrap().unwrap();
    assert_eq!(found.registered, Some(id));
}

#[tokio::test]
async fn apply_keeps_files_byte_identical_and_makes_the_project_editable() {
    let d = demo();
    layout(&d.root);
    let before = bytes(&d.root);
    let summary = apply(&d.state, params(&d.root)).await.unwrap();
    assert!(!summary.read_only);
    assert_eq!(summary.engine, EngineKind::Latex);
    assert_eq!(summary.kind, ProjectKind::SeminarReport);

    assert_eq!(bytes(&d.root), before, "existing files stay byte-identical");
    let manifest = read_manifest(&d.root).unwrap();
    assert_eq!(manifest.engine.main, "main.tex");
    assert_eq!(manifest.engine.latex.unwrap().bibliography, BibTool::Biber);
    assert_eq!(
        manifest.outline.chapters.iter().map(|c| c.file.as_str()).collect::<Vec<_>>(),
        ["chapters/01-introduction.tex", "chapters/02-method.tex"]
    );
    assert!(d.root.join(".git").is_dir(), "version history starts on adopt");
    assert_eq!(std::fs::read_to_string(d.root.join(".gitignore")).unwrap(), "# mine\nbuild/\n");

    if latex_host::dist::find(&d.state.paths.components, crate::services::latex::PINNED_VERSION).is_none() {
        eprintln!("skip adopt compile: no TeX Live found (TW_TEX_ROOT / managed component)");
        return;
    }
    let session = d.state.write.get(&d.state, summary.id).unwrap();
    let host = session.engine().await.expect("LaTeX engine starts for an adopted project");
    let compiled = host.compile(1).await.unwrap().expect("compile result");
    assert!(compiled.ok, "adopted project does not compile: {:?}", compiled.diagnostics);
}

#[tokio::test]
async fn re_adopting_a_registered_read_only_project_keeps_its_id() {
    let d = demo();
    layout(&d.root);
    let id: ProjectId = "01JC8ZK6Q3MZ2T5YH0A1B2C3E2".parse().unwrap();
    std::fs::write(d.root.join(MANIFEST_FILE), foreign_manifest(&id.to_string())).unwrap();
    d.state.store.reindex_and_upsert(&d.root).unwrap();

    let summary = apply(&d.state, params(&d.root)).await.unwrap();
    assert_eq!(summary.id, id);
    assert!(!summary.read_only);
    let manifest = read_manifest(&d.root).unwrap();
    assert_eq!(manifest.id, id);
    assert_eq!(manifest.engine.kind, EngineKind::Latex);
    assert!(manifest.engine.latex.is_some());
}

#[tokio::test]
async fn bib_entries_are_imported_into_the_library() {
    let d = demo();
    layout(&d.root);
    let summary = apply(&d.state, params(&d.root)).await.unwrap();
    let started = Instant::now();
    loop {
        let papers = library::LibraryService::new(&d.root).papers().unwrap();
        // The store index follows the file write; wait for both.
        if papers.len() == 2 && d.state.store.library_count_all().unwrap() == 2 {
            let keys: Vec<_> = papers.iter().map(|p| p.citekey.as_str()).collect();
            assert!(keys.contains(&"a") && keys.contains(&"b"), "{keys:?}");
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "BibTeX import did not finish: {:?}",
            d.events.progress.lock().unwrap()
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let _ = summary;
}

#[test]
fn write_needs_setup_refuses_typst_folders_and_writes_a_minimal_latex_manifest() {
    let tmp = tempfile::tempdir().unwrap();
    let typst = tmp.path().join("typst");
    std::fs::create_dir_all(&typst).unwrap();
    std::fs::write(typst.join("main.typ"), "= Hi\n").unwrap();
    assert!(!write_needs_setup(&typst, Utc::now()).unwrap());
    assert!(!typst.join(MANIFEST_FILE).exists());

    let latex = tmp.path().join("latex");
    layout(&latex);
    assert!(write_needs_setup(&latex, Utc::now()).unwrap());
    let manifest = read_manifest(&latex).unwrap();
    assert_eq!(manifest.engine.kind, EngineKind::Latex);
    assert!(manifest.engine.latex.is_none(), "needs the Set up sheet");
    assert_eq!(manifest.engine.main, "main.tex");
}

/// Overleaf round trip: our own source zip carries `thesis.toml` with `[engine.latex]`.
/// The copy is offered for setup (prefilled) and gets its own id.
#[tokio::test]
async fn a_copy_of_an_app_made_latex_project_is_offered_and_gets_a_new_id() {
    let d = demo();
    layout(&d.root);
    let original = apply(&d.state, params(&d.root)).await.unwrap();
    assert!(detect_folder(d.root.clone()).await.unwrap().is_none(), "already set up");

    let copy = d.root.with_file_name("seminar-thesis-overleaf");
    for rel in ["main.tex", "chapters/01-introduction.tex", "chapters/02-method.tex", "references.bib", MANIFEST_FILE] {
        write(&copy, rel, &std::fs::read_to_string(d.root.join(rel)).unwrap());
    }
    let found = detect_imported(copy.clone()).await.unwrap().expect("copy is offered");
    assert_eq!(found.title, "Seminar Thesis (Overleaf export)");
    assert_eq!(found.main.as_deref(), Some("main.tex"));

    let mut p = params(&copy);
    p.title = "Seminar Thesis (copy)".into();
    let summary = apply(&d.state, p).await.unwrap();
    assert_ne!(summary.id, original.id, "the copy must not take over the original's id");
    assert_eq!(
        dunce::canonicalize(&d.state.store.require_project(original.id).unwrap().path).unwrap(),
        dunce::canonicalize(&d.root).unwrap()
    );
}
