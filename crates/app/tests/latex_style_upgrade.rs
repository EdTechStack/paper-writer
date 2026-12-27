//! Issue 11 review: LaTeX Thesis projects made with the shipped 0.9.0/0.10.0
//! `twthesis.sty` upgrade that file on the first style change, and every
//! offered style then compiles with a page citation in English and German.

use std::path::Path;

use app_lib::cli::Cli;
use app_lib::services::citation_style::set_style;
use app_lib::state::AppState;
use latex_host::{LatexConfig, LatexHost};
use templates::{ScaffoldRequest, scaffold_project};
use tw_core::Paths;
use tw_core::project::{CreateProjectParams, EngineKind, Language, ProjectFiles, ProjectKind};
use tw_core::profile::Profile;

const OLD_TWTHESIS: &str = include_str!("fixtures/twthesis-0.10.0.sty");

fn new_state(tmp: &Path) -> AppState {
    let paths = Paths::under(tmp);
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    AppState::new(Cli::default(), paths, store).unwrap()
}

fn make_project(
    state: &AppState,
    language: Language,
    style: &str,
) -> (tw_core::ProjectId, std::path::PathBuf) {
    let params = CreateProjectParams {
        title: "Old LaTeX thesis".into(),
        kind: ProjectKind::MastersThesis,
        engine: EngineKind::Latex,
        template_id: "latex-thesis".into(),
        template_variant: Some("master".into()),
        field: None,
        due: None,
        language,
        location: None,
        github: None,
        citation_style: None,
        body_font: None,
        body_size: None,
        parts: None,
        page_limit: None,
        abstract_languages: None,
    };
    let scaffold = scaffold_project(&ScaffoldRequest {
        params: params.clone(),
        profile: Profile {
            name: Some("Lena Hoffmann".into()),
            university: Some("University of Münster".into()),
            email: Some("lena@uni-muenster.de".into()),
            ..Default::default()
        },
        components_dir: state.paths.components.clone(),
        citation_style: None,
    })
    .unwrap();
    let files = ProjectFiles {
        files: scaffold.files.into_iter().map(|f| (f.path, f.contents)).collect(),
        chapters: scaffold.chapters,
        template_version: scaffold.template_version,
        engine_version: scaffold.engine_version,
        main: scaffold.main,
        latex: scaffold.latex,
    };
    let project = tw_core::project::Project::create(
        &params,
        files,
        &state.paths.projects_default,
        chrono::Utc::now(),
    )
    .unwrap();
    let root = project.root.clone();
    std::fs::write(root.join("twthesis.sty"), OLD_TWTHESIS).unwrap();
    std::fs::write(
        root.join("refs.bib"),
        "@book{khan2018,\n  author = {Khan, Rahim},\n  title = {On Office Letters},\n  publisher = {UPL},\n  address = {Dhaka},\n  year = {2018},\n}\n",
    )
    .unwrap();
    let chapter = root.join("chapters/01-introduction.tex");
    let mut text = std::fs::read_to_string(&chapter).unwrap();
    text.push_str("\nA page citation \\autocite[4]{khan2018}.\n");
    std::fs::write(&chapter, text).unwrap();
    let summary = state.store.reindex_and_upsert(&root).unwrap();
    let _ = style;
    (summary.id, root)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn old_style_file_upgrades_and_every_style_compiles_en_and_de() {
    let Some(dist) = latex_host::dist::from_env()
        .or_else(|| latex_host::dist::find_with(&std::env::temp_dir(), "tex-2026", None, &[]))
    else {
        eprintln!("skipped: set TW_TEX_ROOT (TeX Live with lualatex and biber)");
        return;
    };
    let styles = tw_core::citation::styles()
        .into_iter()
        .filter(|s| s.biblatex.is_some())
        .map(|s| s.id)
        .collect::<Vec<_>>();
    let current = templates::embedded::get("latex-thesis/scaffold/twthesis.sty").unwrap();
    for language in [Language::En, Language::De] {
        for style in &styles {
            let tmp = tempfile::tempdir().unwrap();
            let state = new_state(tmp.path());
            let (id, root) = make_project(&state, language, style);
            let before = std::fs::read_to_string(root.join("twthesis.sty")).unwrap();
            assert_eq!(before, OLD_TWTHESIS);
            set_style(&state, id, style)
                .await
                .unwrap_or_else(|e| panic!("{style} {language:?}: set_style: {e}"));
            assert_eq!(std::fs::read(root.join("twthesis.sty")).unwrap(), current, "{style} {language:?}");
            let manifest = tw_core::project::read_manifest(&root).unwrap();
            let spec = manifest.engine.latex.unwrap();
            let mut config = LatexConfig::new(Some(dist.clone()), spec, state.paths.components.clone());
            config.full_build_after = std::time::Duration::ZERO;
            let host = LatexHost::new(config);
            host.start().await.unwrap_or_else(|e| panic!("{style} {language:?}: start: {e}"));
            host.request(engine_host::Request::Open(engine_host::OpenProject {
                root: root.clone(),
                main: manifest.engine.main.clone(),
                ..Default::default()
            }))
            .await
            .unwrap();
            let result = host
                .compile(1)
                .await
                .unwrap_or_else(|e| panic!("{style} {language:?}: compile: {e}"))
                .unwrap_or_else(|| panic!("{style} {language:?}: superseded"));
            if !result.ok {
                let log = std::fs::read_to_string(root.join(".thesis/build/last.log")).unwrap_or_default();
                panic!(
                    "{style} {language:?}: compile failed: {:?}\n{}",
                    result.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>(),
                    log.lines().rev().take(30).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")
                );
            }
            host.shutdown().await;
        }
    }
}
