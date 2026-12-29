//! Issue 11 §8 fonts: a font that only exists in the project's `fonts/` folder
//! is loaded by preview, PDF export, history comparison and LuaLaTeX.
//! Real-engine tests skip with a printed reason when their tools are missing.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app_lib::cli::Cli;
use app_lib::state::AppState;
use engine_host::{EngineConfig, EngineHost, Request, Response, default_inputs, open_for_project};
use tw_core::Paths;
use tw_core::project::{CreateProjectParams, EngineKind, Language, ProjectKind};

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

async fn install(state: &AppState, ids: &[&str]) -> bool {
    let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
    for (id, r) in state.components.install(&ids, Arc::new(|_| {})).await {
        if let Err(e) = r {
            eprintln!("skipped: could not install {id}: {e}");
            return false;
        }
    }
    true
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fonts").join(name)
}

fn params(template: &str, engine: EngineKind) -> CreateProjectParams {
    CreateProjectParams {
        title: "When to Retrieve: A Study".into(),
        kind: ProjectKind::MastersThesis,
        engine,
        template_id: template.into(),
        template_variant: None,
        field: Some("Computer Science".into()),
        due: chrono::NaiveDate::from_ymd_opt(2027, 2, 14),
        language: Language::En,
        location: None,
        github: None,
        citation_style: None,
        body_font: None,
        body_size: Some(11.5),
        parts: None,
        page_limit: None,
        abstract_languages: None,
    }
}

fn commit_all(root: &Path, msg: &str) -> git2::Oid {
    let repo = git2::Repository::open(root).unwrap();
    let mut index = repo.index().unwrap();
    index.add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None).unwrap();
    index.update_all(["*"].iter(), None).unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let sig = git2::Signature::now("Test", "test@example.org").unwrap();
    let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    let parents: Vec<&git2::Commit> = parent.iter().collect();
    repo.commit(Some("HEAD"), &sig, &sig, msg, &tree, &parents).unwrap()
}

fn contains_font(pdf: &[u8], needle: &str) -> bool {
    use std::io::Read;
    if String::from_utf8_lossy(pdf).contains(needle) {
        return true;
    }
    // LuaLaTeX puts font dictionaries in Flate-compressed object streams.
    let mut rest = pdf;
    while let Some(start) = rest.windows(7).position(|w| w == b"stream\n" || w == b"stream\r") {
        let after = &rest[start + 6..];
        let Some(end) = after.windows(9).position(|w| w == b"endstream") else { break };
        let mut data = &after[..end];
        while matches!(data.first(), Some(b'\r' | b'\n')) {
            data = &data[1..];
        }
        let mut out = Vec::new();
        if flate2::read::ZlibDecoder::new(data).read_to_end(&mut out).is_ok()
            && String::from_utf8_lossy(&out).contains(needle)
        {
            return true;
        }
        rest = &after[end + 9..];
    }
    false
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn typst_preview_export_and_diff_use_only_project_font() {
    let Some(bin) = std::env::var_os("TW_ENGINE_BIN").map(PathBuf::from).filter(|p| p.is_file()) else {
        eprintln!("skipped: TW_ENGINE_BIN not set");
        return;
    };
    if std::env::var_os("TW_COMPONENTS_MANIFEST").is_none() {
        eprintln!("skipped: TW_COMPONENTS_MANIFEST not set");
        return;
    }
    let (_tmp, state) = app_state();
    if !install(&state, &["fonts-thesis", "styles-csl"]).await {
        return;
    }
    let mut p = params("plain-report", EngineKind::Typst);
    p.body_font = Some(fixture("TWTestSerif-Regular.ttf").to_string_lossy().into_owned());
    let summary = app_lib::services::projects::create(&state, p).await.unwrap();
    let root = &summary.path;
    let config = std::fs::read_to_string(root.join("template.typ")).unwrap();
    assert!(config.contains("body-font: \"TW Test Serif\""), "{config}");
    assert!(config.contains("body-size: 11.5"), "{config}");
    let face = root.join("fonts/TW-Test-Serif-Regular.ttf");
    assert!(face.is_file(), "font not copied into project: {face:?}");
    assert!(!state.components.font_dirs().iter().any(|d| d.join("TW-Test-Serif-Regular.ttf").is_file()));
    let listed = app_lib::services::fonts::list(&state, Some(summary.id), None, None).await.unwrap();
    let family = listed.families.iter().find(|f| f.name == "TW Test Serif").expect("project family listed");
    assert!(family.in_project && !family.bundled, "{family:?}");
    assert_eq!(family.files.regular.as_deref(), Some("TW-Test-Serif-Regular.ttf"));

    // History: the font is in the first commit; a later copied face is autosaved too.
    let head_has = |rel: &str| {
        let repo = git2::Repository::open(root).unwrap();
        let tree = repo.head().unwrap().peel_to_tree().unwrap();
        tree.get_path(Path::new(rel)).is_ok()
    };
    assert!(head_has("fonts/TW-Test-Serif-Regular.ttf"), "first commit misses the font");
    let italic = fixture("TWTestSerif-Italic.ttf").to_string_lossy().into_owned();
    let form =
        app_lib::services::frontmatter::set_typography(&state, summary.id, Some(italic), None, None).await.unwrap();
    assert_eq!(form.typography.body_font, "TW Test Serif");
    let _ = app_lib::services::vcs::autosave_now(&state, summary.id).await.unwrap();
    assert!(head_has("fonts/TW-Test-Serif-Italic.ttf"), "autosave missed the new font file");

    // Preview engine: sees and uses the project font.
    let fonts = app_lib::services::fonts::project_font_dirs(&state.components, root);
    assert!(fonts.iter().any(|d| d == &root.join("fonts")), "{fonts:?}");
    let open =
        open_for_project(root, state.components.components_dir(), fonts.clone(), false, default_inputs()).unwrap();
    let host = EngineHost::new(EngineConfig::new(bin.clone()));
    host.call(Request::Open(open)).await.unwrap();
    match host.call(Request::ListFonts).await.unwrap() {
        Response::Fonts(list) => assert!(list.iter().any(|f| f.name == "TW Test Serif"), "{list:?}"),
        other => panic!("unexpected font list: {other:?}"),
    }
    match host.call(Request::Compile { rev: 1 }).await.unwrap() {
        Response::Compiled(c) => assert!(c.ok, "preview compile: {:?}", c.diagnostics),
        other => panic!("unexpected compile: {other:?}"),
    }
    match host.call(Request::RenderThumbnail { page: 0, width_px: 360 }).await.unwrap() {
        Response::Thumbnail { png, .. } => assert!(png.starts_with(b"\x89PNG")),
        other => panic!("unexpected thumbnail: {other:?}"),
    }

    // PDF export: the project font is embedded (its PostScript name is in the PDF).
    let out = root.join("exports/project-font.pdf");
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    let exported = host
        .call(Request::ExportPdf(engine_host::ExportPdf {
            out: out.clone(),
            standard: None,
            pages: None,
            inputs: Some(default_inputs()),
            ident: Some(summary.id.to_string()),
        }))
        .await
        .unwrap();
    assert!(matches!(exported, Response::Exported { .. }), "{exported:?}");
    let pdf = std::fs::read(&out).unwrap();
    assert!(contains_font(&pdf, "TWTest"), "project font not embedded in PDF export");
    host.shutdown().await;

    // History comparison: commit a text change and render the diff against the base.
    let base = commit_all(root, "base");
    let chapter = root.join("chapters/01-introduction.typ");
    let mut text = std::fs::read_to_string(&chapter).unwrap();
    text.push_str("\nA new sentence for the comparison.\n");
    std::fs::write(&chapter, text).unwrap();
    let target = commit_all(root, "target");
    let rendered = app_lib::services::diff::render(&state, summary.id, &base.to_string(), &target.to_string(), None)
        .await
        .unwrap();
    assert_eq!(rendered.fallback, None, "comparison fell back: {rendered:?}");
    assert!(!rendered.pages.is_empty());
    assert!(!rendered.changes.is_empty());
    state.diff.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lualatex_project_font_compiles_outside_the_app_and_embeds() {
    let Some(dist) = latex_host::dist::from_env() else {
        eprintln!("skipped: set TW_TEX_ROOT");
        return;
    };
    let (_tmp, state) = app_state();
    let mut p = params("latex-thesis", EngineKind::Latex);
    p.template_variant = Some("master".into());
    p.body_font = Some(fixture("TWTestSerif-Regular.ttf").to_string_lossy().into_owned());
    let summary = app_lib::services::projects::create(&state, p).await.unwrap();
    let root = summary.path.clone();
    let settings = std::fs::read_to_string(root.join("settings.tex")).unwrap();
    assert!(settings.contains("\\twset{body-font-family}{TW Test Serif}"), "{settings}");
    assert!(settings.contains("\\twset{body-font}{}"), "{settings}");
    assert!(settings.contains("\\twset{body-font-regular}{TW-Test-Serif-Regular.ttf}"), "{settings}");
    assert!(settings.contains("\\setmainfont{TW-Test-Serif-Regular.ttf}[Path=./fonts/"), "{settings}");
    assert!(settings.contains("BoldFont=TW-Test-Serif-Bold.ttf"), "{settings}");
    assert!(settings.contains("\\twset{body-size}{11.5}"), "{settings}");
    assert!(root.join("fonts/TW-Test-Serif-Regular.ttf").is_file());
    assert!(root.join("fonts/TW-Test-Serif-Bold.ttf").is_file());

    let manifest = tw_core::project::read_manifest(&root).unwrap();
    let spec = manifest.engine.latex.unwrap();
    let main = manifest.engine.main.clone();
    let compile = |font_dirs: Vec<PathBuf>| {
        let (dist, root, main) = (dist.clone(), root.clone(), main.clone());
        async move {
            let runner = latex_host::build::Runner::new(
                dist,
                root,
                main,
                spec,
                Arc::new(Mutex::new(None)),
                Arc::new(AtomicBool::new(false)),
                Duration::from_secs(180),
                font_dirs,
            );
            runner.run(latex_host::build::Mode::Full).await
        }
    };
    // Outside our app: no OSFONTDIR, only `Path=./fonts/` in the settings.
    let outcome = compile(Vec::new()).await.unwrap();
    assert!(!outcome.parsed.fatal, "LaTeX failed outside app: {:#?}", outcome.parsed);
    let pdf_path = outcome.pdf.expect("no PDF outside app");
    let pdf = std::fs::read(&pdf_path).unwrap();
    assert!(contains_font(&pdf, "TWTest"), "project font not embedded in LuaLaTeX PDF");

    // Inside our app: bundled + project font folders (OSFONTDIR).
    let in_app = app_lib::services::fonts::project_font_dirs(&state.components, &root);
    assert!(in_app.iter().any(|d| d == &root.join("fonts")), "{in_app:?}");
    let outcome = compile(in_app).await.unwrap();
    assert!(!outcome.parsed.fatal, "LaTeX failed with OSFONTDIR: {:#?}", outcome.parsed);
    let pdf = std::fs::read(outcome.pdf.expect("no PDF with OSFONTDIR")).unwrap();
    assert!(contains_font(&pdf, "TWTest"), "project font not embedded with OSFONTDIR");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lualatex_ttc_collection_uses_bold_face_index() {
    let Some(dist) = latex_host::dist::from_env() else {
        eprintln!("skipped: set TW_TEX_ROOT");
        return;
    };
    let (_tmp, state) = app_state();
    let mut p = params("latex-thesis", EngineKind::Latex);
    p.template_variant = Some("master".into());
    p.body_font = Some(fixture("TWTestCollectionAll.ttc").to_string_lossy().into_owned());
    let summary = app_lib::services::projects::create(&state, p).await.unwrap();
    let root = summary.path.clone();
    let settings = std::fs::read_to_string(root.join("settings.tex")).unwrap();
    assert!(settings.contains("FontIndex=0"), "{settings}");
    assert!(settings.contains("BoldFeatures={FontIndex=1}"), "{settings}");
    assert!(settings.contains("BoldFont=TW-Test-Collection-All-Regular.ttc"), "{settings}");
    assert!(settings.contains("ItalicFeatures={FontIndex=2}"), "{settings}");
    assert!(settings.contains("BoldItalicFeatures={FontIndex=3}"), "{settings}");
    let chapter = root.join("chapters/01-introduction.tex");
    let mut text = std::fs::read_to_string(&chapter).unwrap();
    text.push_str(
        "\n\n\\textbf{Bold face check}, \\emph{italic face check} and \\textbf{\\emph{bold italic check}}.\n",
    );
    std::fs::write(&chapter, text).unwrap();

    let manifest = tw_core::project::read_manifest(&root).unwrap();
    let spec = manifest.engine.latex.unwrap();
    let main = manifest.engine.main.clone();
    let font_dirs = app_lib::services::fonts::project_font_dirs(&state.components, &root);
    let runner = latex_host::build::Runner::new(
        dist,
        root,
        main,
        spec,
        Arc::new(Mutex::new(None)),
        Arc::new(AtomicBool::new(false)),
        Duration::from_secs(180),
        font_dirs,
    );
    let outcome = runner.run(latex_host::build::Mode::Full).await.unwrap();
    assert!(!outcome.parsed.fatal, "LaTeX failed: {:#?}", outcome.parsed);
    let pdf = std::fs::read(outcome.pdf.expect("no PDF")).unwrap();
    assert!(contains_font(&pdf, "TWTestCollectionAll-Regular"), "regular face missing");
    assert!(contains_font(&pdf, "TWTestCollectionAll-Bold"), "bold face missing (wrong TTC index?)");
    assert!(contains_font(&pdf, "TWTestCollectionAll-Italic"), "italic face missing (wrong TTC index?)");
    assert!(contains_font(&pdf, "TWTestCollectionAll-BoldItalic"), "bold italic face missing (wrong TTC index?)");
}

/// Compile one Typst document with only the project's `fonts/` folder and
/// return the preview PNG, the exported PDF bytes and the PDF's first page PNG.
async fn typst_variant(
    host: &EngineHost,
    open: &engine_host::OpenProject,
    root: &Path,
    chapter: &str,
    out_name: &str,
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let chapter_file = root.join("chapters/01-introduction.typ");
    std::fs::write(&chapter_file, chapter).unwrap();
    host.call(Request::Open(open.clone())).await.unwrap();
    let pages = match host.call(Request::Compile { rev: 1 }).await.unwrap() {
        Response::Compiled(c) => {
            assert!(c.ok, "compile failed: {:?}", c.diagnostics);
            c.page_count
        }
        other => panic!("unexpected compile: {other:?}"),
    };
    let info = match host.call(Request::DocumentInfo).await.unwrap() {
        Response::DocumentInfo(info) => info,
        other => panic!("unexpected info: {other:?}"),
    };
    // The chapter text is after the front matter (title page, abstract, contents).
    let page = info.front_matter_pages.min(pages.saturating_sub(1));
    let preview = match host.call(Request::RenderThumbnail { page, width_px: 480 }).await.unwrap() {
        Response::Thumbnail { png, .. } => png,
        other => panic!("unexpected thumbnail: {other:?}"),
    };
    let out = root.join("exports").join(out_name);
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    let exported = host
        .call(Request::ExportPdf(engine_host::ExportPdf {
            out: out.clone(),
            standard: None,
            pages: None,
            inputs: Some(default_inputs()),
            ident: Some("variable-font".into()),
        }))
        .await
        .unwrap();
    assert!(matches!(exported, Response::Exported { .. }), "{exported:?}");
    let pdf = std::fs::read(&out).unwrap();
    let pdf_path = out.clone();
    let pdf_png = tokio::task::spawn_blocking(move || {
        pdf::PdfEngine::global().render_page(&pdf_path, page, 1.5, pdf::Priority::Normal)
    })
    .await
    .unwrap()
    .unwrap_or_else(|e| panic!("PDFium could not render {out_name}: {e}"));
    (preview, pdf_png, pdf)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn typst_variable_font_prints_bold_and_sibling_italic_in_project_only() {
    let Some(bin) = std::env::var_os("TW_ENGINE_BIN").map(PathBuf::from).filter(|p| p.is_file()) else {
        eprintln!("skipped: TW_ENGINE_BIN not set");
        return;
    };
    if std::env::var_os("TW_COMPONENTS_MANIFEST").is_none() {
        eprintln!("skipped: TW_COMPONENTS_MANIFEST not set");
        return;
    }
    let (_tmp, state) = app_state();
    if !install(&state, &["fonts-thesis", "styles-csl"]).await {
        return;
    }
    let mut p = params("plain-report", EngineKind::Typst);
    p.body_font = Some(fixture("TWTestMovable-Regular.ttf").to_string_lossy().into_owned());
    let summary = app_lib::services::projects::create(&state, p).await.unwrap();
    let root = summary.path.clone();
    // The picked variable file brings its static italic sibling; bold comes from the wght axis.
    assert!(root.join("fonts/TW-Test-Movable-Regular.ttf").is_file());
    assert!(root.join("fonts/TW-Test-Movable-Italic.ttf").is_file());
    let listed = app_lib::services::fonts::list(&state, Some(summary.id), None, None).await.unwrap();
    let family = listed.families.iter().find(|f| f.name == "TW Test Movable").expect("variable family listed");
    assert_eq!(family.files.regular.as_deref(), Some("TW-Test-Movable-Regular.ttf"));
    assert_eq!(family.files.bold.as_deref(), Some("TW-Test-Movable-Regular.ttf"));
    assert_eq!(family.files.italic.as_deref(), Some("TW-Test-Movable-Italic.ttf"));
    assert_eq!(family.missing_faces, ["bold italic"]);

    // Only this project's fonts folder: no bundled fonts, no system fonts.
    let open = engine_host::OpenProject {
        root: root.clone(),
        main: "main.typ".into(),
        inputs: default_inputs(),
        font_dirs: vec![root.join("fonts")],
        system_fonts: false,
        ..Default::default()
    };
    // plain-report is a local package, not a font.
    let (manifest, _) = templates::registry::manifest(state.components.components_dir(), "plain-report").unwrap();
    let mut open = open;
    open.package_cache = Some(state.components.components_dir().join("packages"));
    open.local_packages = vec![engine_host::protocol::LocalPackage {
        spec: templates::tw_package_spec("plain-report", &manifest.version),
        path: templates::template_dir(state.components.components_dir(), "plain-report", &manifest.version),
    }];
    open.package_namespaces = vec![engine_host::protocol::PackageNamespace {
        namespace: "tw".into(),
        dir: state.components.components_dir().join("templates"),
    }];
    let host = EngineHost::new(EngineConfig::new(bin));
    let (regular_preview, regular_pdf_png, regular_pdf) =
        typst_variant(&host, &open, &root, "Hello world\n", "regular.pdf").await;
    let (bold_preview, bold_pdf_png, bold_pdf) =
        typst_variant(&host, &open, &root, "*Hello world*\n", "bold.pdf").await;
    let (italic_preview, italic_pdf_png, italic_pdf) =
        typst_variant(&host, &open, &root, "_Hello world_\n", "italic.pdf").await;
    host.shutdown().await;
    // Same text and place: only a real weight/italic instance changes the picture.
    assert_ne!(regular_preview, bold_preview, "preview bold looks like regular");
    assert_ne!(regular_pdf_png, bold_pdf_png, "PDF bold looks like regular (not really bold)");
    assert_ne!(regular_preview, italic_preview, "preview italic looks like regular");
    assert_ne!(regular_pdf_png, italic_pdf_png, "PDF italic looks like regular");
    assert!(contains_font(&regular_pdf, "TWTestMovable"), "variable font not embedded");
    assert!(contains_font(&bold_pdf, "TWTestMovable"), "bold instance/font not embedded");
    assert!(contains_font(&italic_pdf, "TWTestMovable") || contains_font(&italic_pdf, "TWTestMovable-Italic"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn typst_variable_slnt_axis_really_prints_italic() {
    let Some(bin) = std::env::var_os("TW_ENGINE_BIN").map(PathBuf::from).filter(|p| p.is_file()) else {
        eprintln!("skipped: TW_ENGINE_BIN not set");
        return;
    };
    if std::env::var_os("TW_COMPONENTS_MANIFEST").is_none() {
        eprintln!("skipped: TW_COMPONENTS_MANIFEST not set");
        return;
    }
    let (_tmp, state) = app_state();
    if !install(&state, &["fonts-thesis", "styles-csl"]).await {
        return;
    }
    let mut p = params("plain-report", EngineKind::Typst);
    p.body_font = Some(fixture("TWTestSlant-Variable.ttf").to_string_lossy().into_owned());
    let summary = app_lib::services::projects::create(&state, p).await.unwrap();
    let root = summary.path.clone();
    let listed = app_lib::services::fonts::list(&state, Some(summary.id), None, None).await.unwrap();
    let family = listed.families.iter().find(|f| f.name == "TW Test Slant").expect("slnt family listed");
    assert_eq!(family.files.regular.as_deref(), Some("TW-Test-Slant-Regular.ttf"));
    assert_eq!(family.files.italic.as_deref(), Some("TW-Test-Slant-Regular.ttf"), "italic from slnt axis");
    assert!(family.files.bold.is_none());
    assert_eq!(family.missing_faces, ["bold", "bold italic"]);

    let (manifest, _) = templates::registry::manifest(state.components.components_dir(), "plain-report").unwrap();
    let open = engine_host::OpenProject {
        root: root.clone(),
        main: "main.typ".into(),
        inputs: default_inputs(),
        font_dirs: vec![root.join("fonts")],
        system_fonts: false,
        package_cache: Some(state.components.components_dir().join("packages")),
        local_packages: vec![engine_host::protocol::LocalPackage {
            spec: templates::tw_package_spec("plain-report", &manifest.version),
            path: templates::template_dir(state.components.components_dir(), "plain-report", &manifest.version),
        }],
        package_namespaces: vec![engine_host::protocol::PackageNamespace {
            namespace: "tw".into(),
            dir: state.components.components_dir().join("templates"),
        }],
        ..Default::default()
    };
    let host = EngineHost::new(EngineConfig::new(bin));
    let (regular_preview, regular_pdf_png, _) =
        typst_variant(&host, &open, &root, "Hello world\n", "slant-regular.pdf").await;
    let (italic_preview, italic_pdf_png, _) =
        typst_variant(&host, &open, &root, "_Hello world_\n", "slant-italic.pdf").await;
    host.shutdown().await;
    assert_ne!(regular_preview, italic_preview, "slnt axis italic looks like regular in preview");
    assert_ne!(regular_pdf_png, italic_pdf_png, "slnt axis italic looks like regular in PDF");
}
