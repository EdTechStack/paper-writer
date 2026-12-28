//! End-to-end check against a locally built dev manifest (Issue 1 §5/§6, §10):
//! install everything into a temp components dir, scaffold the Münster template
//! (master/bachelor/expose × en/de), compile with tw-mode final and review
//! (0 errors), render first-page thumbnails, export a PDF/A.
//!
//!   components/build-dev.sh
//!   TW_COMPONENTS_MANIFEST=file://$PWD/components/dist/dev-manifest.json \
//!     cargo test -p components --test e2e_dev_manifest -- --nocapture
//!
//! Skipped (passes trivially) when `TW_COMPONENTS_MANIFEST` is not set.
//! Thumbnails are copied to `.context/evidence/` (override: `TW_EVIDENCE_DIR`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use chrono::NaiveDate;
use components::{ComponentState, ComponentsManager, ManagerConfig};
use engine_host::{
    EngineConfig, EngineHost, PdfStandard, Request, Response, Severity, engine_binary_path, open_for_project,
};
use templates::{ScaffoldRequest, scaffold_project};
use tw_core::profile::{Degree, Profile};
use tw_core::project::{CreateProjectParams, EngineKind, Language, Project, ProjectFiles, ProjectKind};

fn evidence_dir() -> PathBuf {
    std::env::var_os("TW_EVIDENCE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.context/evidence"))
}

/// Compile `config` variations of a scaffolded Münster master project (Issue 2
/// §6: front-matter order/flags/depth, abstract languages, logo from the
/// project, fonts, citation style, `tw-front-numbering`), each without errors,
/// and check that `<tw-front-matter-end>` moves with the front matter.
async fn front_matter_variants(
    host: &EngineHost,
    root: &std::path::Path,
    components_dir: &std::path::Path,
    fonts: &[PathBuf],
) -> Vec<String> {
    let original = std::fs::read_to_string(root.join("template.typ")).unwrap();
    std::fs::write(root.join("abstract-de.typ"), "== Zusammenfassung\n\nKurzfassung.\n").unwrap();
    std::fs::write(
        root.join("figures/logo.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="10"><rect width="40" height="10" fill="teal"/></svg>"#,
    )
    .unwrap();
    let all_on = |t: &str| {
        t.replace("    acknowledgements: false,\n", "    acknowledgements: true,\n")
            .replace("    list-of-figures: false,\n", "    list-of-figures: true,\n")
            .replace("    list-of-tables: false,\n", "    list-of-tables: true,\n")
    };
    let cases: Vec<(&str, String, &str)> = vec![
        ("defaults", original.clone(), "roman"),
        ("all pages on", all_on(&original), "roman"),
        (
            "declaration moved up",
            all_on(&original)
                .replace("    declaration: true,\n", "")
                .replace("    acknowledgements: true,\n", "    declaration: true,\n    acknowledgements: true,\n"),
            "roman",
        ),
        (
            "abstract en+de, toc depth 3",
            original
                .replace(
                    "  abstract: include \"abstract.typ\",",
                    "  abstract: (en: include \"abstract.typ\", de: include \"abstract-de.typ\"),",
                )
                .replace("    abstract-languages: (\"en\",),", "    abstract-languages: (\"en\", \"de\"),")
                .replace("    toc-depth: 2,", "    toc-depth: 3,"),
            "roman",
        ),
        (
            "everything off",
            original
                .replace("    abstract: true,", "    abstract: false,")
                .replace("    toc: true,", "    toc: false,")
                .replace("    declaration: true,", "    declaration: false,"),
            "roman",
        ),
        (
            "logo, font, size, apa, arabic",
            original
                .replace("  logo: auto,", "  logo: image(\"figures/logo.svg\"),")
                .replace("  body-font: auto,", "  body-font: \"Libertinus Serif\",")
                .replace("  body-size: 11,", "  body-size: 12,")
                .replace("  citation-style: \"ieee\",", "  citation-style: \"apa\","),
            "arabic",
        ),
    ];
    let mut rows = Vec::new();
    for (name, template, numbering) in cases {
        assert!(name == "defaults" || template != original, "{name}: substitution did not apply");
        std::fs::write(root.join("template.typ"), &template).unwrap();
        let inputs = BTreeMap::from([
            ("tw-mode".to_string(), "final".to_string()),
            ("tw-front-numbering".to_string(), numbering.to_string()),
        ]);
        let open = open_for_project(root, components_dir, fonts.to_vec(), false, inputs).unwrap();
        host.call(Request::Open(open)).await.unwrap();
        let Response::Compiled(c) = host.call(Request::Compile { rev: 1 }).await.unwrap() else { panic!() };
        let errors: Vec<_> = c.diagnostics.iter().filter(|d| d.severity == Severity::Error).collect();
        assert!(errors.is_empty() && c.ok, "front matter variant {name:?}: {errors:#?}");
        let front = match host.call(Request::DocumentInfo).await {
            Ok(Response::DocumentInfo(info)) => {
                assert!(info.front_matter_pages > 0, "{name}: <tw-front-matter-end> not found");
                info.front_matter_pages.to_string()
            }
            other => format!("n/a ({other:?})"),
        };
        rows.push(format!("front matter {name:<30} pages={:<3} front-matter pages={front}", c.page_count));
    }
    std::fs::write(root.join("template.typ"), original).unwrap();
    rows
}

#[tokio::test(flavor = "multi_thread")]
async fn install_scaffold_compile_all_variants() {
    if std::env::var_os(components::manager::ENV_MANIFEST).is_none() {
        eprintln!("skipped: set TW_COMPONENTS_MANIFEST (see components/build-dev.sh)");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let components_dir = tmp.path().join("components");
    std::fs::create_dir_all(&components_dir).unwrap();

    // 1. Install via the dev manifest.
    let mgr = Arc::new(ComponentsManager::new(ManagerConfig::from_env(components_dir.clone())));
    let plan = mgr.plan(&["typst-engine".into(), "styles-csl".into(), "template:uni-ms-thesis".into()]).await;
    eprintln!("plan: {} items, {} bytes to download, offline={}", plan.items.len(), plan.download_size, plan.offline);
    let started = Instant::now();
    let results = mgr
        .install(
            &["typst-engine".into(), "styles-csl".into(), "template:uni-ms-thesis".into()],
            Arc::new(|p| {
                if !matches!(p.state, ComponentState::Downloading { .. }) || p.log.is_some() {
                    eprintln!("  {:<24} {:?} {}", p.id, p.state, p.log.unwrap_or_default());
                }
            }),
        )
        .await;
    for (id, r) in &results {
        assert!(r.is_ok(), "{id}: {r:?}");
    }
    eprintln!("installed {} components in {:?}", results.len(), started.elapsed());
    let installed = mgr.installed();
    let tpl = installed.latest("template:uni-ms-thesis").unwrap();
    let logo = &tpl.extras["logo"];
    eprintln!("logo extra: placeholder={} sha256={}", logo.placeholder, logo.sha256);
    assert!(!tpl.packages.is_empty() || std::env::var_os("TW_OFFLINE").is_some(), "outrageous pre-fetched");
    templates::ensure_builtin(&components_dir).unwrap();

    let engine_version = installed.latest("typst-engine").unwrap().version.clone();
    let host = EngineHost::new(EngineConfig::new(engine_binary_path(&components_dir, &engine_version)));
    eprintln!("engine: typst {}", host.start().await.unwrap());
    let fonts = mgr.font_dirs();
    assert_eq!(fonts.len(), 1);

    // 2. Scaffold + compile.
    let evidence = evidence_dir();
    std::fs::create_dir_all(&evidence).unwrap();
    let profile = Profile {
        name: Some("Lena Hoffmann".into()),
        university: Some("University of Münster".into()),
        degree: Some(Degree::Master),
        email: Some("l.hoffmann@uni-muenster.de".into()),
        ..Default::default()
    };
    let mut rows = Vec::new();
    let cases = [
        ("uni-ms-thesis", Some("master"), ProjectKind::MastersThesis),
        ("uni-ms-thesis", Some("bachelor"), ProjectKind::BachelorsThesis),
        ("uni-ms-thesis", Some("expose"), ProjectKind::Expose),
        ("plain-report", None, ProjectKind::SeminarReport),
    ];
    for (template, variant, kind) in cases {
        for lang in [Language::En, Language::De] {
            let params = CreateProjectParams {
                title: "When to Retrieve: Adaptive Retrieval for Grounded Language Generation".into(),
                kind,
                engine: EngineKind::Typst,
                template_id: template.into(),
                template_variant: variant.map(Into::into),
                field: Some("Computer Science".into()),
                due: NaiveDate::from_ymd_opt(2027, 2, 14),
                language: lang,
                location: None,
                github: None,
                citation_style: None,
                body_font: None,
                body_size: None,
                parts: None,
                page_limit: None,
                abstract_languages: None,
            };
            let req = ScaffoldRequest {
                params: params.clone(),
                profile: profile.clone(),
                components_dir: components_dir.clone(),
                citation_style: None,
                            own_style: None,
};
            let s = scaffold_project(&req).unwrap();
            let files = ProjectFiles {
                files: s.files.into_iter().map(|f| (f.path, f.contents)).collect(),
                chapters: s.chapters,
                template_version: s.template_version,
                engine_version: s.engine_version,
                main: "main.typ".into(),
                latex: None,
            };
            let project = Project::create(&params, files, &tmp.path().join("Thesis"), chrono::Utc::now()).unwrap();

            for mode in ["final", "review"] {
                let inputs = BTreeMap::from([
                    ("tw-mode".to_string(), mode.to_string()),
                    ("tw-link-color".to_string(), if mode == "final" { "black" } else { "blue" }.to_string()),
                ]);
                let open = open_for_project(&project.root, &components_dir, fonts.clone(), false, inputs).unwrap();
                host.call(Request::Open(open)).await.unwrap();
                let Response::Compiled(cold) = host.call(Request::Compile { rev: 1 }).await.unwrap() else { panic!() };
                let errors: Vec<_> = cold.diagnostics.iter().filter(|d| d.severity == Severity::Error).collect();
                assert!(errors.is_empty() && cold.ok, "{template} {variant:?} {lang:?} {mode}: {errors:#?}");
                let Response::Compiled(warm) = host.call(Request::Compile { rev: 1 }).await.unwrap() else { panic!() };
                let warnings: Vec<String> = cold
                    .diagnostics
                    .iter()
                    .filter(|d| d.severity == Severity::Warning)
                    .map(|d| d.message.clone())
                    .collect();

                let Response::Thumbnail { png, width, height } =
                    host.call(Request::RenderThumbnail { page: 0, width_px: 720 }).await.unwrap()
                else {
                    panic!()
                };
                assert!(png.starts_with(b"\x89PNG"));
                let name = format!(
                    "{}-{}-{}.png",
                    variant.unwrap_or("plain-report"),
                    if lang == Language::De { "de" } else { "en" },
                    mode
                );
                std::fs::write(evidence.join(&name), &png).unwrap();
                if variant == Some("master") && lang == Language::En {
                    // A main-part page: review mode shows line numbers + a wider right margin.
                    let Response::Thumbnail { png, .. } =
                        host.call(Request::RenderThumbnail { page: 10, width_px: 720 }).await.unwrap()
                    else {
                        panic!()
                    };
                    std::fs::write(evidence.join(format!("master-en-{mode}-page11.png")), &png).unwrap();
                }
                rows.push(format!(
                    "{:<12} {:<3} {:<6} pages={:<3} cold={:>5} ms warm={:>4} ms warnings={} thumb={}x{}",
                    variant.unwrap_or("plain"),
                    if lang == Language::De { "de" } else { "en" },
                    mode,
                    cold.page_count,
                    cold.duration_ms,
                    warm.duration_ms,
                    warnings.len(),
                    width,
                    height
                ));
                if !warnings.is_empty() {
                    let mut uniq = warnings.clone();
                    uniq.sort();
                    uniq.dedup();
                    rows.push(format!("             warnings: {uniq:?}"));
                }
            }
            if variant == Some("master") && lang == Language::En {
                let out = project.root.join("exports/thesis-pdfa.pdf");
                match host
                    .call(Request::ExportPdf(engine_host::ExportPdf {
                        out: out.clone(),
                        standard: Some(PdfStandard::A2b),
                        pages: None,
                        inputs: None,
                        ident: None,
                    }))
                    .await
                    .unwrap()
                {
                    Response::Exported { bytes, .. } => {
                        rows.push(format!("             PDF/A-2b export: {bytes} bytes"))
                    }
                    other => panic!("{other:?}"),
                }
                // The host-side helper writes `.thesis/thumb.png` (served via twthumb://).
                let r = engine_host::render_project_thumbnail(&host, &project.root, &components_dir, fonts.clone())
                    .await
                    .unwrap();
                assert!(r.ok && templates::thumbnail_path(&project.root).is_file());
                rows.extend(front_matter_variants(&host, &project.root, &components_dir, &fonts).await);
            }
        }
    }
    // 3. The demo world (`--demo`): every seeded Typst project compiles and gets
    //    its `.thesis/thumb.png` (what the app's background thumbnail job does).
    let demo_paths = tw_core::Paths::under(&tmp.path().join("demo"));
    demo_paths.ensure().unwrap();
    let store = store::Store::open(&demo_paths.db()).unwrap();
    let report = tw_demo::seed(&demo_paths, &store).unwrap();
    for (_, root) in &report.projects {
        let m = tw_core::project::Manifest::parse(&std::fs::read_to_string(root.join("thesis.toml")).unwrap()).unwrap();
        if m.engine.kind != EngineKind::Typst {
            continue;
        }
        let r = engine_host::render_project_thumbnail(&host, root, &components_dir, fonts.clone()).await.unwrap();
        let errors: Vec<_> = r.diagnostics.iter().filter(|d| d.severity == Severity::Error).collect();
        assert!(r.ok, "demo {}: {errors:#?}", root.display());
        let name = format!("demo-{}.png", root.file_name().unwrap().to_string_lossy());
        std::fs::copy(templates::thumbnail_path(root), evidence.join(&name)).unwrap();
        rows.push(format!(
            "demo {:<32} pages={:<3} {} ms",
            root.file_name().unwrap().to_string_lossy(),
            r.page_count,
            r.duration_ms
        ));
    }

    host.shutdown().await;
    eprintln!("\n{}", rows.join("\n"));
    eprintln!("thumbnails in {}", evidence.display());
}
