//! Issue 11 §8: every kind × engine × template creates a project that compiles,
//! with citation style, font, size and parts set where the template supports them.
//! Real-engine tests skip with a printed reason when their tools are missing.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use app_lib::cli::Cli;
use app_lib::state::AppState;
use engine_host::{EngineConfig, EngineHost, OpenProject, Request, Response, default_inputs, open_for_project};
use latex_host::{LatexConfig, LatexHost};
use templates::TemplateManifest;
use tw_core::Paths;
use tw_core::project::{CreateProjectParams, EngineKind, Language, Project, ProjectFiles, ProjectKind};

fn app_state() -> (tempfile::TempDir, AppState) {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::under(tmp.path());
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    let state = AppState::new(Cli::default(), paths, store).unwrap();
    *state.profile.write().unwrap() = tw_core::profile::Profile {
        name: Some("Lena Hoffmann".into()),
        university: Some("University of Münster".into()),
        email: Some("lena@uni-muenster.de".into()),
        degree: Some(tw_core::profile::Degree::Master),
        ..Default::default()
    };
    (tmp, state)
}

async fn install(state: &AppState, ids: &[&str]) {
    let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
    for (id, r) in state.components.install(&ids, Arc::new(|_| {})).await {
        assert!(r.is_ok(), "install {id}: {:?}", r.err());
    }
}

fn kinds_for(manifest: &TemplateManifest) -> Vec<ProjectKind> {
    if !manifest.kinds.is_empty() {
        return manifest.kinds.clone();
    }
    let mut out = Vec::new();
    for v in &manifest.variants {
        for k in &v.kinds {
            if !out.contains(k) {
                out.push(*k);
            }
        }
    }
    out
}

fn params(template: &str, manifest: &TemplateManifest, kind: ProjectKind, engine: EngineKind) -> CreateProjectParams {
    let ty = manifest.typography.clone().unwrap_or_default();
    let has_typo = !ty.citation_styles.is_empty();
    let parts =
        (!manifest.front_matter.is_empty()).then(|| manifest.front_matter.iter().map(|i| i.key.clone()).collect());
    CreateProjectParams {
        title: "When to Retrieve: A Study".into(),
        kind,
        engine,
        template_id: template.into(),
        template_variant: manifest.variant_for(kind).map(|v| v.id.clone()),
        field: Some("Computer Science".into()),
        due: chrono::NaiveDate::from_ymd_opt(2027, 2, 14),
        language: Language::En,
        location: None,
        github: None,
        citation_style: has_typo.then(|| if engine == EngineKind::Latex { "numeric".into() } else { "apa".into() }),
        body_font: if has_typo { ty.body_font.first().cloned() } else { None },
        body_size: has_typo.then_some(12.0),
        parts: if has_typo { parts } else { None },
        page_limit: Some(80),
        abstract_languages: (template == "uni-ms-thesis").then(|| vec!["en".into(), "de".into()]),
    }
}

fn create_project(
    state: &AppState,
    manifest: &TemplateManifest,
    template: &str,
    kind: ProjectKind,
) -> tw_core::project::Project {
    let engine = manifest.engine;
    let p = params(template, manifest, kind, engine);
    let scaffold = templates::scaffold_project(&templates::ScaffoldRequest {
        params: p.clone(),
        profile: state.profile(),
        components_dir: state.paths.components.clone(),
        citation_style: None,
        own_style: None,
    })
    .unwrap_or_else(|e| panic!("{template} {kind:?}: scaffold failed: {e}"));
    let files = ProjectFiles {
        files: scaffold.files.into_iter().map(|f| (f.path, f.contents)).collect::<Vec<_>>(),
        chapters: scaffold.chapters,
        template_version: scaffold.template_version,
        engine_version: scaffold.engine_version,
        main: scaffold.main,
        latex: scaffold.latex,
    };
    let parent = state.paths.projects_default.clone();
    Project::create(&p, files, &parent, chrono::Utc::now())
        .unwrap_or_else(|e| panic!("{template} {kind:?}: create failed: {e}"))
}

fn check_written_settings(project: &tw_core::project::Project, template: &str, has_typo: bool) {
    assert_eq!(project.manifest.page_limit, Some(80));
    if !has_typo {
        return;
    }
    let root = &project.root;
    if project.manifest.engine.kind == EngineKind::Latex {
        let settings = std::fs::read_to_string(root.join("settings.tex")).unwrap();
        assert!(settings.contains("\\twset{citation-style}{numeric}"), "{template}");
        assert!(settings.contains("\\twset{body-size}{12}"), "{template}");
        assert!(settings.contains("\\twset{body-font}{"), "{template}");
        assert!(settings.contains("\\twset{part-abstract}{true}"), "{template}");
    } else {
        let config = std::fs::read_to_string(root.join("template.typ")).unwrap();
        assert!(config.contains("citation-style: \"apa\""), "{template}");
        assert!(config.contains("body-size: 12"), "{template}");
        assert!(config.contains("body-font: \""), "{template}");
        // A blank page has no document parts.
        assert_eq!(config.contains("list-of-figures: true"), template != "typst-blank", "{template}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_typst_kind_compiles_with_style_font_and_parts() {
    if std::env::var_os("TW_ENGINE_BIN").is_none_or(|v| !std::path::Path::new(&v).is_file()) {
        eprintln!("skipped: TW_ENGINE_BIN not set");
        return;
    }
    if std::env::var_os("TW_COMPONENTS_MANIFEST").is_none() {
        eprintln!("skipped: TW_COMPONENTS_MANIFEST not set");
        return;
    }
    let (_tmp, state) = app_state();
    install(&state, &["fonts-thesis", "styles-csl", "template:uni-ms-thesis"]).await;
    let components = state.paths.components.clone();
    let bin = PathBuf::from(std::env::var("TW_ENGINE_BIN").unwrap());
    let host = EngineHost::new(EngineConfig::new(bin));
    for template in ["plain-report", "typst-blank", "uni-ms-thesis"] {
        let (manifest, _) = templates::registry::manifest(&components, template).unwrap();
        for kind in kinds_for(&manifest) {
            let project = create_project(&state, &manifest, template, kind);
            check_written_settings(
                &project,
                template,
                !manifest.typography.as_ref().is_some_and(|t| t.citation_styles.is_empty()),
            );
            let fonts = app_lib::services::fonts::project_font_dirs(&state.components, &project.root);
            let open = open_for_project(&project.root, &components, fonts, false, default_inputs()).unwrap();
            host.call(Request::Open(open)).await.unwrap_or_else(|e| panic!("{template} {kind:?}: open: {e}"));
            let result = match host.call(Request::Compile { rev: 1 }).await.unwrap() {
                Response::Compiled(c) => c,
                other => panic!("{template} {kind:?}: {other:?}"),
            };
            if !result.ok {
                let log = std::fs::read_to_string(project.root.join(".thesis/build/last.log")).unwrap_or_default();
                let main = std::fs::read_to_string(project.root.join(project.manifest.engine.main.clone()))
                    .unwrap_or_default();
                panic!(
                    "{template} {kind:?}: compile failed: {:#?}\n--- main.tex ---\n{main}\n--- log ---\n{}",
                    result.diagnostics.iter().map(|d| format!("{:?}: {}", d.severity, d.message)).collect::<Vec<_>>(),
                    log.lines().rev().take(60).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")
                );
            }
            assert!(result.page_count > 0, "{template} {kind:?}: no pages");
        }
    }
    host.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_latex_kind_compiles_with_style_font_and_parts() {
    let Some(dist) = latex_host::dist::from_env() else {
        eprintln!("skipped: set TW_TEX_ROOT");
        return;
    };
    if std::env::var_os("TW_COMPONENTS_MANIFEST").is_none() {
        eprintln!("skipped: TW_COMPONENTS_MANIFEST not set (fonts)");
        return;
    }
    let (_tmp, state) = app_state();
    install(&state, &["fonts-thesis", "styles-csl"]).await;
    let components = state.paths.components.clone();
    for template in ["latex-thesis", "acl-paper", "ieee-conference", "latex-blank"] {
        let (manifest, _) = templates::registry::manifest(&components, template).unwrap();
        for kind in kinds_for(&manifest) {
            let project = create_project(&state, &manifest, template, kind);
            let has_typo = manifest.typography.as_ref().is_some_and(|t| !t.citation_styles.is_empty());
            check_written_settings(&project, template, has_typo);
            let spec = project.manifest.engine.latex.unwrap();
            let mut config = LatexConfig::new(Some(dist.clone()), spec, components.clone());
            config.font_dirs = app_lib::services::fonts::project_font_dirs(&state.components, &project.root);
            config.full_build_after = Duration::ZERO;
            let host = LatexHost::new(config);
            host.start().await.unwrap_or_else(|e| panic!("{template} {kind:?}: start: {e}"));
            host.request(Request::Open(OpenProject {
                root: project.root.clone(),
                main: project.manifest.engine.main.clone(),
                ..Default::default()
            }))
            .await
            .unwrap();
            let result = host
                .compile(1)
                .await
                .unwrap_or_else(|e| panic!("{template} {kind:?}: compile: {e}"))
                .unwrap_or_else(|| panic!("{template} {kind:?}: compile superseded"));
            if !result.ok {
                let log = std::fs::read_to_string(project.root.join(".thesis/build/last.log")).unwrap_or_default();
                let main = std::fs::read_to_string(project.root.join(project.manifest.engine.main.clone()))
                    .unwrap_or_default();
                panic!(
                    "{template} {kind:?}: compile failed: {:#?}\n--- main.tex ---\n{main}\n--- log ---\n{}",
                    result.diagnostics.iter().map(|d| format!("{:?}: {}", d.severity, d.message)).collect::<Vec<_>>(),
                    log.lines().rev().take(60).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")
                );
            }
            assert!(result.page_count > 0, "{template} {kind:?}: no pages");
        }
    }
}
