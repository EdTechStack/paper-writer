//! Fast preview through `LatexHost` (Issue 6b §4): a dumped preamble format is
//! reused across body edits, rebuilt after a preamble edit, and a broken preamble
//! falls back to normal runs without a retry loop.
//!
//! Real TeX only; every test skips with a printed reason when `TW_TEX_ROOT` is
//! missing or has no pdfLaTeX.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use engine_host::{OpenProject, Request};
use latex_host::dist::{DistKind, Distribution};
use latex_host::{LatexConfig, LatexHost};
use tw_core::project::{BibTool, LatexCompiler, LatexSpec};

const LARGE: Duration = Duration::from_secs(3600);

fn distribution(tool: &str) -> Option<Distribution> {
    let root = std::env::var_os("TW_TEX_ROOT").map(PathBuf::from)?;
    let bin = root.join("bin");
    let bin_dir = if bin.join("universal-darwin").is_dir() {
        bin.join("universal-darwin")
    } else {
        std::fs::read_dir(&bin).ok()?.filter_map(Result::ok).map(|e| e.path()).find(|p| p.is_dir())?
    };
    let dist = Distribution { kind: DistKind::Env, bin_dir, label: "TeX Live test".into() };
    dist.tool(tool).is_file().then_some(dist)
}

fn spec(compiler: LatexCompiler) -> LatexSpec {
    LatexSpec { compiler, bibliography: BibTool::None, shell_escape: false }
}

fn host(dist: Distribution, compiler: LatexCompiler) -> Arc<LatexHost> {
    let mut config = LatexConfig::new(Some(dist), spec(compiler), std::env::temp_dir().join("components"));
    // Every compile in these tests is the "typing" draft.
    config.full_build_after = LARGE;
    Arc::new(LatexHost::new(config))
}

async fn open(host: &LatexHost, root: &Path) {
    host.start().await.unwrap();
    host.request(Request::Open(OpenProject {
        root: root.to_path_buf(),
        main: "main.tex".into(),
        ..Default::default()
    }))
    .await
    .unwrap();
}

async fn set(host: &LatexHost, path: &str, text: &str) {
    host.request(Request::SetFile { path: path.into(), content: Some(text.into()) }).await.unwrap();
}

fn formats(root: &Path) -> Vec<PathBuf> {
    let dir = root.join(".thesis/build/fmt");
    let Ok(entries) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut out: Vec<PathBuf> =
        entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "fmt")).collect();
    out.sort();
    out
}

fn failures(root: &Path) -> Vec<PathBuf> {
    let dir = root.join(".thesis/build/fmt");
    let Ok(entries) = std::fs::read_dir(&dir) else { return Vec::new() };
    entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "failed")).collect()
}

fn last_log(root: &Path) -> String {
    std::fs::read_to_string(root.join(".thesis/build/last.log")).unwrap_or_default()
}

fn project(root: &Path, preamble_extra: &str) {
    std::fs::create_dir_all(root.join("chapters")).unwrap();
    std::fs::write(
        root.join("main.tex"),
        format!(
            "\\documentclass{{article}}\n\\usepackage{{amsmath}}\n{preamble_extra}\\begin{{document}}\n\\input{{chapters/body}}\n\\end{{document}}\n"
        ),
    )
    .unwrap();
    std::fs::write(root.join("chapters/body.tex"), "First body.\n").unwrap();
}

#[tokio::test]
async fn format_is_reused_for_body_edits_and_rebuilt_for_a_preamble_edit() {
    let Some(dist) = distribution("pdflatex") else {
        eprintln!("skipping: no TeX (TW_TEX_ROOT)");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    project(tmp.path(), "");
    let host = host(dist, LatexCompiler::Pdflatex);
    open(&host, tmp.path()).await;

    set(&host, "chapters/body.tex", "First body.\n").await;
    let first = host.compile(1).await.unwrap().unwrap();
    assert!(first.ok, "draft build failed: {:?}", first.diagnostics);
    let dumped = formats(tmp.path());
    assert_eq!(dumped.len(), 1, "one format after the first draft: {dumped:?}");
    assert!(last_log(tmp.path()).contains("preloaded format"), "draft used the format");

    set(&host, "chapters/body.tex", "Second body, only the body changed.\n").await;
    let second = host.compile(2).await.unwrap().unwrap();
    assert!(second.ok, "second draft failed: {:?}", second.diagnostics);
    assert_eq!(formats(tmp.path()), dumped, "body edit reuses the same format");
    assert!(last_log(tmp.path()).contains("preloaded format"), "body edit still used the format");

    set(&host, "main.tex", "\\documentclass{article}\n\\usepackage{amsmath}\n\\newcommand{\\extra}{X}\n\\begin{document}\n\\input{chapters/body}\n\\end{document}\n").await;
    let third = host.compile(3).await.unwrap().unwrap();
    assert!(third.ok, "preamble-edit draft failed: {:?}", third.diagnostics);
    let rebuilt = formats(tmp.path());
    assert_eq!(rebuilt.len(), 1, "preamble edit replaced the old format: {rebuilt:?}");
    assert!(last_log(tmp.path()).contains("preloaded format"), "new format used");
    assert_ne!(rebuilt, dumped);
}

#[tokio::test]
async fn format_is_rebuilt_when_a_preamble_input_changes() {
    let Some(dist) = distribution("pdflatex") else {
        eprintln!("skipping: no TeX (TW_TEX_ROOT)");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    project(tmp.path(), "\\input{settings.tex}\n");
    std::fs::write(tmp.path().join("settings.tex"), "\\newcommand{\\who}{one}\n").unwrap();
    let host = host(dist, LatexCompiler::Pdflatex);
    open(&host, tmp.path()).await;

    set(&host, "chapters/body.tex", "\\who\n").await;
    assert!(host.compile(1).await.unwrap().unwrap().ok);
    let before = formats(tmp.path());
    assert_eq!(before.len(), 1);

    // `settings.tex` is pulled into the preamble; editing it must not reuse the
    // format with the old definitions.
    set(&host, "settings.tex", "\\newcommand{\\who}{two}\n").await;
    let result = host.compile(2).await.unwrap().unwrap();
    assert!(result.ok, "draft after a settings edit failed: {:?}", result.diagnostics);
    let after = formats(tmp.path());
    assert_eq!(after.len(), 1, "preamble input edit replaced the format: {after:?}");
    assert_ne!(after, before, "preamble input edit dumped a new format");
}

#[tokio::test]
async fn broken_preamble_falls_back_and_remembers_the_failure() {
    let Some(dist) = distribution("pdflatex") else {
        eprintln!("skipping: no TeX (TW_TEX_ROOT)");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    project(tmp.path(), "\\usepackage{thispackagedoesnotexist}\n");
    let host = host(dist, LatexCompiler::Pdflatex);
    open(&host, tmp.path()).await;

    set(&host, "chapters/body.tex", "Body.\n").await;
    let result = host.compile(1).await.unwrap().unwrap();
    assert!(!result.ok, "a missing preamble package must fail the normal fallback build");
    assert!(formats(tmp.path()).is_empty(), "no format from a broken preamble");
    assert_eq!(failures(tmp.path()).len(), 1, "failure remembered per preamble hash");

    // The same preamble is not dumped again (no retry loop).
    let result = host.compile(2).await.unwrap().unwrap();
    assert!(!result.ok);
    assert!(formats(tmp.path()).is_empty());
    assert_eq!(failures(tmp.path()).len(), 1, "still exactly one remembered failure");
}

#[tokio::test]
async fn lua_latex_never_dumps_a_format() {
    let Some(dist) = distribution("lualatex") else {
        eprintln!("skipping: no TeX (TW_TEX_ROOT)");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    project(tmp.path(), "");
    let host = host(dist, LatexCompiler::Lualatex);
    open(&host, tmp.path()).await;

    set(&host, "chapters/body.tex", "Lua body.\n").await;
    let result = host.compile(1).await.unwrap().unwrap();
    assert!(result.ok, "Lua draft failed: {:?}", result.diagnostics);
    assert!(formats(tmp.path()).is_empty(), "LuaLaTeX keeps normal runs");
    assert!(!last_log(tmp.path()).contains("preloaded format"));
}

#[tokio::test]
async fn a_local_style_edit_dumps_a_new_format_and_a_bad_format_falls_back() {
    let Some(dist) = distribution("pdflatex") else {
        eprintln!("skipping: no TeX (TW_TEX_ROOT)");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(
        tmp.path().join("main.tex"),
        "\\documentclass{article}\n\\usepackage{mystyle}\n\\begin{document}\n\\who\n\\end{document}\n",
    )
    .unwrap();
    std::fs::write(tmp.path().join("mystyle.sty"), "\\newcommand{\\who}{one}\n").unwrap();
    let host = host(dist, LatexCompiler::Pdflatex);
    open(&host, tmp.path()).await;
    set(&host, "mystyle.sty", "\\newcommand{\\who}{one}\n").await;
    assert!(host.compile(1).await.unwrap().unwrap().ok);
    let before = formats(tmp.path());
    assert_eq!(before.len(), 1);

    set(&host, "mystyle.sty", "\\newcommand{\\who}{two}\n").await;
    assert!(host.compile(2).await.unwrap().unwrap().ok);
    let after = formats(tmp.path());
    assert_eq!(after.len(), 1);
    assert_ne!(after, before, "a local .sty edit dumps a new format");

    // A damaged format (or one from another TeX build) must not break drafts.
    std::fs::write(&after[0], b"not a format").unwrap();
    set(
        &host,
        "main.tex",
        "\\documentclass{article}\n\\usepackage{mystyle}\n\\begin{document}\n\\who{} again\n\\end{document}\n",
    )
    .await;
    let result = host.compile(3).await.unwrap().unwrap();
    assert!(result.ok, "bad format falls back to a normal pass: {:?}", result.diagnostics);
}
