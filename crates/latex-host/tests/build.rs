//! Real TeX builds through `LatexHost` (skipped with a printed reason when no
//! TeX is installed; never fails CI for a missing TeX).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use engine_host::{OpenProject, Request};
use latex_host::dist::Distribution;
use latex_host::{LatexConfig, LatexHost};
use tw_core::project::{BibTool, LatexCompiler, LatexSpec};

fn distribution() -> Option<Distribution> {
    latex_host::dist::from_env()
}

fn spec(compiler: LatexCompiler) -> LatexSpec {
    LatexSpec { compiler, bibliography: BibTool::Biber, shell_escape: false }
}

fn project(dir: &Path) {
    std::fs::create_dir_all(dir.join("chapters")).unwrap();
    std::fs::write(
        dir.join("main.tex"),
        r#"\documentclass{book}
\usepackage[backend=biber,style=authoryear]{biblatex}
\addbibresource{refs.bib}
\begin{document}
\tableofcontents
\include{chapters/01-intro}
\include{chapters/02-method}
\include{chapters/03-result}
\printbibliography
\end{document}
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("chapters/01-intro.tex"),
        "\\chapter{Introduction}\\label{ch:intro}\nRetrieval augments a model \\autocite{abernathy2020selecting}.\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("chapters/02-method.tex"),
        "\\chapter{Method}\\label{ch:method}\nAs shown in Chapter~\\ref{ch:intro}, we build on it.\n",
    )
    .unwrap();
    std::fs::write(dir.join("chapters/03-result.tex"), "\\chapter{Results}\\label{ch:results}\nNumbers follow.\n")
        .unwrap();
    std::fs::write(
        dir.join("refs.bib"),
        "@article{abernathy2020selecting,\n  author = {Abernathy, Dario},\n  title = {Retrieval-Grounded Generation},\n  journal = {NeurIPS},\n  year = {2020}\n}\n",
    )
    .unwrap();
}

async fn compile_with(compiler: LatexCompiler, overlay: Option<&str>) -> Option<(tempfile::TempDir, PathBuf)> {
    use_dev_pdfium();
    let Some(dist) = distribution() else {
        eprintln!("skipping: no TeX (TW_TEX_ROOT)");
        return None;
    };
    // A failed biber says why only in the app's log: show it with a failed test.
    let _ = tracing_subscriber::fmt().with_test_writer().try_init();
    let tmp = tempfile::tempdir().unwrap();
    // Signs that mean something to TeX may stand in the name of a folder.
    let root = tmp.path().join("50% of ~my #1 thesis");
    project(&root);
    let mut config = LatexConfig::new(Some(dist), spec(compiler), tmp.path().join("components"));
    // Every compile in this test is a full build (not the "typing" draft).
    config.full_build_after = Duration::ZERO;
    let host = Arc::new(LatexHost::new(config));
    host.start().await.unwrap();
    host.request(Request::Open(OpenProject { root: root.clone(), main: "main.tex".into(), ..Default::default() }))
        .await
        .unwrap();
    if let Some(text) = overlay {
        host.request(Request::SetFile { path: "chapters/03-result.tex".into(), content: Some(text.into()) })
            .await
            .unwrap();
    }
    let result = host.compile(1).await.unwrap().unwrap();
    assert!(result.ok, "compile failed: {:?}", result.diagnostics);
    assert!(result.page_count >= 3, "three chapters should be at least three pages");
    assert!(root.join(".thesis/build/last.log").is_file(), "last.log is written");
    assert!(root.join(".thesis/build/main.pdf").is_file());
    let log = std::fs::read_to_string(root.join(".thesis/build/last.log")).unwrap();
    assert!(!log.contains("Undefined control sequence"), "log looks clean");
    Some((tmp, root))
}

fn pdf_text(pdf: &Path) -> Option<String> {
    let engine = pdf::PdfEngine::global();
    engine.full_text(pdf).ok().map(|pages| pages.join("\n"))
}

fn use_dev_pdfium() {
    if std::env::var_os("TW_PDFIUM_LIB").is_some() {
        return;
    }
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for candidate in [
        base.join("vendor/lib/libpdfium.dylib"),
        base.join("vendor/pdfium/lib/libpdfium.dylib"),
        base.join("vendor/lib/libpdfium.so"),
        base.join("vendor/pdfium/lib/libpdfium.so"),
    ] {
        if candidate.is_file() {
            // SAFETY: called once at test start, before any thread reads the environment.
            unsafe { std::env::set_var("TW_PDFIUM_LIB", &candidate) };
            return;
        }
    }
}

#[tokio::test]
async fn pdf_latex_three_chapters_biblatex() {
    let Some((_tmp, root)) = compile_with(LatexCompiler::Pdflatex, None).await else { return };
    // The bibliography resolved (biber ran and the second pass saw the .bbl).
    let log = std::fs::read_to_string(root.join(".thesis/build/last.log")).unwrap();
    assert!(!log.contains("Please (re)run Biber"), "biber ran: {log}");
}

#[tokio::test]
async fn lua_latex_three_chapters_biblatex() {
    let Some((_tmp, root)) = compile_with(LatexCompiler::Lualatex, None).await else { return };
    let pdf = root.join(".thesis/build/main.pdf");
    use_dev_pdfium();
    if let Some(text) = pdf_text(&pdf) {
        assert!(text.contains("Introduction"), "PDF text: {text:?}");
    } else {
        eprintln!("skipping PDF text check: PDFium not available");
    }
}

async fn compile_raw(main: &str) -> Option<(tempfile::TempDir, PathBuf, engine_host::CompileResult)> {
    let Some(dist) = distribution() else {
        eprintln!("skipping: no TeX (TW_TEX_ROOT)");
        return None;
    };
    let _ = tracing_subscriber::fmt().with_test_writer().try_init();
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("p");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tex"), main).unwrap();
    let mut config = LatexConfig::new(Some(dist), spec(LatexCompiler::Pdflatex), tmp.path().join("components"));
    config.full_build_after = Duration::ZERO;
    let host = Arc::new(LatexHost::new(config));
    host.start().await.unwrap();
    host.request(Request::Open(OpenProject { root: root.clone(), main: "main.tex".into(), ..Default::default() }))
        .await
        .unwrap();
    let result = host.compile(1).await.unwrap().unwrap();
    Some((tmp, root, result))
}

#[tokio::test]
async fn pdflatex_prints_field_markers_as_brackets_without_a_missing_letters_warning() {
    let overlay = "\\chapter{Results}\\label{ch:results}\nCertificate for ⟦Name⟧ from ⟦Service period⟧.\n";
    let Some((_tmp, root)) = compile_with(LatexCompiler::Pdflatex, Some(overlay)).await else { return };
    let main = std::fs::read_to_string(root.join("main.tex")).unwrap();
    assert!(!main.contains("DeclareUnicodeCharacter"), "the user's main.tex stays untouched");
    let log = std::fs::read_to_string(root.join(".thesis/build/last.log")).unwrap();
    assert!(!log.contains("Missing letters"), "no missing-letters warning for field markers: {log}");
    assert!(!log.contains("Missing character"), "no missing glyph boxes: {log}");
    assert!(!log.contains("Unicode character"), "no Unicode error: {log}");
    assert!(root.join(".thesis/build/src/main.tex").is_file(), "the shadow main carries the definitions");
    let pdf = root.join(".thesis/build/main.pdf");
    use_dev_pdfium();
    if let Some(text) = pdf_text(&pdf) {
        assert!(text.contains("[Service period]"), "the field stays visible: {text:?}");
    } else {
        eprintln!("skipping PDF text check: PDFium not available");
    }
}

#[tokio::test]
async fn pdflatex_field_definitions_keep_source_line_numbers() {
    let main = "\\documentclass{article}\n\\begin{document}\nLine three.\nLine four with ⟦Name⟧.\nLine five.\n\\undefinedmacro\n\\end{document}\n";
    let Some((_tmp, _root, result)) = compile_raw(main).await else { return };
    assert!(!result.ok, "the undefined macro is an error");
    let err = result
        .diagnostics
        .iter()
        .find(|d| d.message.contains("Undefined control sequence"))
        .expect("undefined control sequence diagnostic");
    assert_eq!(err.span.as_ref().map(|s| s.line), Some(6), "line 6 stays line 6: {:?}", result.diagnostics);
    assert_eq!(
        err.span.as_ref().map(|s| s.path.as_str()),
        Some("main.tex"),
        "a shadow main error maps back to the project file (not .thesis/build/src/main.tex): {:?}",
        result.diagnostics
    );
}

#[tokio::test]
async fn pdflatex_ignores_a_commented_begin_document_when_shadowing_fields() {
    let main = "% \\begin{document}\n\\documentclass{article}\n\\begin{document}\nPrinted ⟦Name⟧.\n\\end{document}\n";
    let Some((_tmp, root, result)) = compile_raw(main).await else { return };
    assert!(result.ok, "{:?}", result.diagnostics);
    let shadow = std::fs::read_to_string(root.join(".thesis/build/src/main.tex")).unwrap();
    assert!(shadow.lines().next().unwrap().starts_with("% \\begin{document}"), "comment untouched");
    let real = shadow.lines().nth(2).unwrap();
    assert!(real.starts_with("\\RequirePackage{inputenc}"), "defs go on the real begin line: {real}");
    let log = std::fs::read_to_string(root.join(".thesis/build/last.log")).unwrap();
    assert!(!log.contains("Unicode character"), "no Unicode error: {log}");
    use_dev_pdfium();
    if let Some(text) = pdf_text(&root.join(".thesis/build/main.pdf")) {
        assert!(text.contains("[Name]"), "field markers print as brackets: {text:?}");
    } else {
        eprintln!("skipping PDF text check: PDFium not available");
    }
}

#[tokio::test]
async fn lualatex_missing_letter_in_an_included_chapter_names_the_chapter() {
    let Some(dist) = distribution() else {
        eprintln!("skipping: no TeX (TW_TEX_ROOT)");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("letters-lua");
    std::fs::create_dir_all(root.join("chapters")).unwrap();
    std::fs::write(
        root.join("main.tex"),
        "\\documentclass{article}\n\\begin{document}\n\\include{chapters/one}\n\\end{document}\n",
    )
    .unwrap();
    std::fs::write(root.join("chapters/one.tex"), "Clean chapter.\n").unwrap();
    let mut config = LatexConfig::new(Some(dist), spec(LatexCompiler::Lualatex), tmp.path().join("components"));
    config.full_build_after = Duration::ZERO;
    let host = Arc::new(LatexHost::new(config));
    host.start().await.unwrap();
    host.request(Request::Open(OpenProject { root: root.clone(), main: "main.tex".into(), ..Default::default() }))
        .await
        .unwrap();
    host.request(Request::SetFile {
        path: "chapters/one.tex".into(),
        content: Some("Included chapter with 王小明 here.\n".into()),
    })
    .await
    .unwrap();
    let result = host.compile(1).await.unwrap().unwrap();
    assert!(result.ok, "{:?}", result.diagnostics);
    let w = result
        .diagnostics
        .iter()
        .find(|d| d.message.starts_with("Missing letters"))
        .unwrap_or_else(|| panic!("no missing-letters warning: {:?}", result.diagnostics));
    let span = w.span.as_ref().expect("first place");
    assert_eq!(span.path, "chapters/one.tex", "LuaLaTeX gives no file; the chapter must be found: {w:?}");
    assert_eq!(span.line, 1);
    let text = "Included chapter with 王小明 here.\n";
    assert_eq!(&text[span.start as usize..span.end as usize], "王小明");
}

#[tokio::test]
async fn pdflatex_keeps_the_users_own_field_bracket_definition() {
    let main = "\\documentclass{article}\n\\usepackage{inputenc}\n\\DeclareUnicodeCharacter{27E6}{L}\n\\DeclareUnicodeCharacter{27E7}{R}\n\\begin{document}\nUser brackets ⟦x⟧.\n\\end{document}\n";
    let Some((_tmp, root, result)) = compile_raw(main).await else { return };
    assert!(result.ok, "{:?}", result.diagnostics);
    let log = std::fs::read_to_string(root.join(".thesis/build/last.log")).unwrap();
    assert!(!log.contains("Unicode character"), "no Unicode error: {log}");
    use_dev_pdfium();
    if let Some(text) = pdf_text(&root.join(".thesis/build/main.pdf")) {
        assert!(text.contains("LxR"), "the writer's own definition wins: {text:?}");
        assert!(!text.contains("[x]"), "our fallback must not override it: {text:?}");
    } else {
        eprintln!("skipping PDF text check: PDFium not available");
    }
}

#[tokio::test]
async fn pdflatex_without_field_markers_leaves_the_main_file_alone() {
    let main = "\\documentclass{article}\n\\begin{document}\nNo fields here.\n\\end{document}\n";
    let Some((_tmp, root, result)) = compile_raw(main).await else { return };
    assert!(result.ok, "{:?}", result.diagnostics);
    assert!(!root.join(".thesis/build/src/main.tex").exists(), "no shadow copy is needed without ⟦");
}

#[tokio::test]
async fn unsaved_overlay_text_appears_in_the_pdf() {
    let overlay = "\\chapter{Results}\\label{ch:results}\nOverlayUnicorn appears from an unsaved buffer.\n";
    let Some((_tmp, root)) = compile_with(LatexCompiler::Pdflatex, Some(overlay)).await else { return };
    let pdf = root.join(".thesis/build/main.pdf");
    use_dev_pdfium();
    if let Some(text) = pdf_text(&pdf) {
        assert!(text.contains("OverlayUnicorn"), "overlay text missing from PDF: {text:?}");
    } else {
        eprintln!("skipping PDF text check: PDFium not available");
    }
}

#[tokio::test]
async fn full_build_reruns_until_references_settle() {
    let Some(dist) = distribution() else {
        eprintln!("skipping: no TeX (TW_TEX_ROOT)");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    project(tmp.path());
    let running = Arc::new(std::sync::Mutex::new(None));
    let cancelled = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let runner = latex_host::build::Runner::new(
        dist,
        tmp.path().to_path_buf(),
        "main.tex".into(),
        spec(LatexCompiler::Pdflatex),
        running,
        cancelled,
        Duration::from_secs(120),
        Vec::new(),
    );
    let outcome = runner.run(latex_host::build::Mode::Full).await.unwrap();
    assert!(!outcome.cancelled);
    assert!(outcome.parsed.errors() == 0, "{:?}", outcome.parsed.diagnostics);
    assert!(outcome.passes >= 3, "toc + refs need several passes, got {}", outcome.passes);
    assert!(tmp.path().join(".thesis/build/chapters").is_dir(), "include subfolder pre-created");
}

#[cfg(unix)]
#[tokio::test]
async fn cancelling_kills_the_tex_process_group() {
    use latex_host::dist::DistKind;
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempfile::tempdir().unwrap();
    let bin = tmp.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let marker = tmp.path().join("child.pid");
    let script = bin.join("pdflatex");
    std::fs::write(&script, format!("#!/bin/sh\nsleep 100 &\necho $! > '{}'\nsleep 100\n", marker.display())).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let dist = Distribution { kind: DistKind::Env, bin_dir: bin, label: "fake".into() };
    let mut config = LatexConfig::new(Some(dist), spec(LatexCompiler::Pdflatex), tmp.path().join("c"));
    config.compile_timeout = Duration::from_secs(60);
    let host = Arc::new(LatexHost::new(config));
    host.request(Request::Open(OpenProject {
        root: tmp.path().to_path_buf(),
        main: "main.tex".into(),
        ..Default::default()
    }))
    .await
    .unwrap();
    std::fs::write(tmp.path().join("main.tex"), "\\documentclass{article}").unwrap();

    let compiling = {
        let host = host.clone();
        tokio::spawn(async move { host.compile(1).await })
    };
    let mut pid = None;
    for _ in 0..100 {
        if let Some(p) = host.pid().await {
            pid = Some(p);
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let pid = pid.expect("TeX pass started");
    // Wait until the child process exists.
    let mut child = None;
    for _ in 0..100 {
        if let Ok(text) = std::fs::read_to_string(&marker)
            && let Ok(p) = text.trim().parse::<i32>()
        {
            child = Some(p);
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let child = child.expect("child process started");

    host.request(Request::SetFile { path: "main.tex".into(), content: Some("\\documentclass{article}\n".into()) })
        .await
        .unwrap();
    let result = compiling.await.unwrap().unwrap();
    assert!(result.is_none(), "the cancelled compile is superseded");

    tokio::time::sleep(Duration::from_millis(300)).await;
    let alive = |p: i32| unsafe { libc::kill(p, 0) == 0 };
    assert!(!alive(pid as i32), "TeX process group leader still alive");
    assert!(!alive(child), "helper process still alive");
    let pgrep = std::process::Command::new("pgrep").arg("-f").arg(script.to_str().unwrap()).output().unwrap();
    assert!(pgrep.stdout.is_empty(), "pgrep found a TeX process: {}", String::from_utf8_lossy(&pgrep.stdout));
}
