//! Issue 11 §8 B: an own `.csl` answer on Create becomes `styles/<stem>.csl` in
//! the project; a bad file is refused by its stable code.

use std::path::PathBuf;

use app_lib::cli::Cli;
use app_lib::state::AppState;
use tw_core::Paths;
use tw_core::project::{CreateProjectParams, EngineKind, Language, ProjectKind};

fn app_state() -> (tempfile::TempDir, AppState) {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::under(tmp.path());
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    (tmp, AppState::new(Cli::default(), paths, store).unwrap())
}

fn params(style: String) -> CreateProjectParams {
    CreateProjectParams {
        title: "When to Retrieve".into(),
        kind: ProjectKind::MastersThesis,
        engine: EngineKind::Typst,
        template_id: "plain-report".into(),
        template_variant: None,
        field: None,
        due: None,
        language: Language::En,
        location: None,
        github: None,
        citation_style: Some(style),
        body_font: None,
        body_size: None,
        parts: None,
        page_limit: None,
        abstract_languages: None,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn create_copies_own_style_file_into_the_project_and_refuses_bad_files() {
    let (_tmp, state) = app_state();
    let src_dir = tempfile::tempdir().unwrap();
    let csl = src_dir.path().join("uni-bonn.csl");
    std::fs::write(&csl, templates::MLA_CSL).unwrap();
    let summary =
        app_lib::services::projects::create(&state, params(csl.to_string_lossy().into_owned())).await.unwrap();
    let root = PathBuf::from(&summary.path);
    assert_eq!(std::fs::read(root.join("styles/uni-bonn.csl")).unwrap(), templates::MLA_CSL.as_bytes());
    let tpl = std::fs::read_to_string(root.join("template.typ")).unwrap();
    assert!(tpl.contains("citation-style: path(\"styles/uni-bonn.csl\")"), "{tpl}");
    // The answer file at its source is untouched and alone.
    assert_eq!(std::fs::read(&csl).unwrap(), templates::MLA_CSL.as_bytes());
    assert_eq!(std::fs::read_dir(src_dir.path()).unwrap().count(), 1);

    let bad = src_dir.path().join("bad.csl");
    std::fs::write(&bad, "<not-a-style/>").unwrap();
    let err =
        app_lib::services::projects::create(&state, params(bad.to_string_lossy().into_owned())).await.unwrap_err();
    assert_eq!(err.detail.as_deref(), Some("csl:not-style"));
    assert!(!src_dir.path().join("styles").exists());
}
