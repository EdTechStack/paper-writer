//! Rendered LaTeX diffs through latexdiff (skipped with a printed reason when no
//! TeX is installed). The dev TeX Live from `TW_TEX_ROOT` must ship latexdiff.

use std::path::{Path, PathBuf};
use std::time::Duration;

use latex_host::diff::{self, ChangeKind, DiffRequest};
use latex_host::dist::{DistKind, Distribution};
use tw_core::project::{BibTool, LatexCompiler, LatexSpec};

fn distribution() -> Option<Distribution> {
    let root = std::env::var_os("TW_TEX_ROOT").map(PathBuf::from)?;
    let bin = root.join("bin");
    let bin_dir = if bin.join("universal-darwin").is_dir() {
        bin.join("universal-darwin")
    } else {
        std::fs::read_dir(&bin).ok()?.filter_map(Result::ok).map(|e| e.path()).find(|p| p.is_dir())?
    };
    let dist = Distribution { kind: DistKind::Env, bin_dir, label: "TeX Live test".into() };
    (dist.tool("pdflatex").is_file() && dist.tool("latexdiff").is_file()).then_some(dist)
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

fn spec() -> LatexSpec {
    LatexSpec { compiler: LatexCompiler::Pdflatex, bibliography: BibTool::None, shell_escape: false }
}

/// Three chapters; `main.tex` also inputs a separate preamble file (valid TeX).
fn project(
    root: &Path,
    preamble_in_main: bool,
    mut make: impl FnMut(&mut Vec<(String, String)>),
) -> Vec<(String, String)> {
    let mut files = vec![
        (
            "main.tex".into(),
            if preamble_in_main {
                "\\documentclass{article}\n\\begin{document}\n\\input{chapters/one}\n\\input{chapters/two}\n\\input{chapters/three}\n\\end{document}\n".to_string()
            } else {
                "\\input{preamble}\n\\input{chapters/one}\n\\input{chapters/two}\n\\input{chapters/three}\n\\end{document}\n".to_string()
            },
        ),
        ("preamble.tex".into(), "\\documentclass{article}\n\\begin{document}\n".into()),
        ("chapters/one.tex".into(), "\\section{One}\\label{sec:one}\nAlpha text.\n".into()),
        ("chapters/two.tex".into(), "\\section{Two}\\label{sec:two}\nBeta text stays.\n".into()),
        ("chapters/three.tex".into(), "\\section{Three}\\label{sec:three}\nGamma text.\n".into()),
    ];
    make(&mut files);
    for (path, text) in &files {
        let full = root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }
    files
}

fn write_tree(root: &Path, files: &[(String, String)]) {
    for (path, text) in files {
        let full = root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }
}

fn replace(files: &mut [(String, String)], path: &str, from: &str, to: &str) {
    let file = files.iter_mut().find(|(p, _)| p == path).expect(path);
    assert!(file.1.contains(from), "{path} lacks {from:?}");
    file.1 = file.1.replace(from, to);
}

#[tokio::test(flavor = "multi_thread")]
async fn marks_changes_in_document_order() {
    use_dev_pdfium();
    let Some(dist) = distribution() else {
        eprintln!("skipping marks_changes_in_document_order: no TeX/latexdiff (TW_TEX_ROOT)");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().join("base");
    let target = tmp.path().join("target");
    std::fs::create_dir_all(&base).unwrap();
    std::fs::create_dir_all(&target).unwrap();
    let mut v1 = Vec::new();
    project(&target, true, |files| v1 = files.clone());
    let mut v2 = v1.clone();
    replace(&mut v1, "chapters/two.tex", "Beta text stays.", "Beta text was shorter.");
    replace(&mut v2, "chapters/two.tex", "Beta text stays.", "Beta text stays and gains a sentence.");
    replace(&mut v2, "chapters/three.tex", "Gamma text.", "Gamma text changed.");
    write_tree(&base, &v1);
    write_tree(&target, &v2);
    let changed = vec!["chapters/two.tex".to_string(), "chapters/three.tex".to_string()];
    let marked = diff::build(DiffRequest {
        dist,
        spec: spec(),
        base_root: base,
        target_root: target,
        main: "main.tex".into(),
        changed,
        scratch: tmp.path().join("scratch"),
        font_dirs: Vec::new(),
        timeout: Duration::from_secs(120),
        pdfa: false,
        mode: Some("diff".into()),
    })
    .await
    .expect("marked diff");

    assert!(marked.pdf.is_file());
    assert!(!marked.pages.is_empty());
    assert!(marked.changes.len() >= 2, "{:?}", marked.changes);
    assert!(marked.changes.iter().any(|c| c.kind == ChangeKind::Insert));
    assert!(
        marked.changes.windows(2).all(|w| (w[0].page, w[0].y_pt) <= (w[1].page, w[1].y_pt)),
        "changes are in document order: {:?}",
        marked.changes
    );
    assert!(marked.unmarked.is_empty(), "{:?}", marked.unmarked);
}

#[tokio::test(flavor = "multi_thread")]
async fn falls_back_per_file_when_whole_diff_cannot_parse() {
    use_dev_pdfium();
    let Some(dist) = distribution() else {
        eprintln!("skipping falls_back_per_file_when_whole_diff_cannot_parse: no TeX/latexdiff (TW_TEX_ROOT)");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().join("base");
    let target = tmp.path().join("target");
    std::fs::create_dir_all(&base).unwrap();
    std::fs::create_dir_all(&target).unwrap();
    // The documentclass lives in an input file: TeX compiles, whole-document
    // latexdiff refuses ("\end{document} present but not \begin{document}").
    let mut v1 = Vec::new();
    project(&target, false, |files| v1 = files.clone());
    let mut v2 = v1.clone();
    replace(&mut v2, "chapters/three.tex", "Gamma text.", "Gamma text with a new sentence.");
    write_tree(&base, &v1);
    write_tree(&target, &v2);
    let marked = diff::build(DiffRequest {
        dist,
        spec: spec(),
        base_root: base,
        target_root: target,
        main: "main.tex".into(),
        changed: vec!["chapters/three.tex".into()],
        scratch: tmp.path().join("scratch"),
        font_dirs: Vec::new(),
        timeout: Duration::from_secs(120),
        pdfa: false,
        mode: None,
    })
    .await
    .expect("per-file fallback");
    assert!(marked.pdf.is_file());
    assert!(!marked.changes.is_empty(), "the changed chapter is still marked");
    assert!(marked.unmarked.is_empty(), "{:?}", marked.unmarked);
}

#[tokio::test(flavor = "multi_thread")]
async fn reports_verbatim_only_changes_as_unmarked() {
    use_dev_pdfium();
    let Some(dist) = distribution() else {
        eprintln!("skipping reports_verbatim_only_changes_as_unmarked: no TeX/latexdiff (TW_TEX_ROOT)");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().join("base");
    let target = tmp.path().join("target");
    std::fs::create_dir_all(&base).unwrap();
    std::fs::create_dir_all(&target).unwrap();
    let mut v1 = Vec::new();
    project(&target, true, |files| {
        files.push((
            "chapters/appendix.tex".into(),
            "\\section{Appendix A: Listings}\nSame prose.\n\\begin{verbatim}\nold code\n\\end{verbatim}\n".into(),
        ));
        *files.iter_mut().find(|(p, _)| p == "main.tex").unwrap() = (
            "main.tex".into(),
            "\\documentclass{article}\n\\begin{document}\n\\input{chapters/one}\n\\input{chapters/two}\n\\input{chapters/three}\n\\input{chapters/appendix}\n\\end{document}\n".into(),
        );
        v1 = files.clone();
    });
    let mut v2 = v1.clone();
    replace(&mut v2, "chapters/appendix.tex", "old code", "new code");
    replace(&mut v2, "chapters/three.tex", "Gamma text.", "Gamma text changed.");
    write_tree(&base, &v1);
    write_tree(&target, &v2);
    let marked = diff::build(DiffRequest {
        dist,
        spec: spec(),
        base_root: base,
        target_root: target,
        main: "main.tex".into(),
        changed: vec!["chapters/three.tex".into(), "chapters/appendix.tex".into()],
        scratch: tmp.path().join("scratch"),
        font_dirs: Vec::new(),
        timeout: Duration::from_secs(120),
        pdfa: false,
        mode: None,
    })
    .await
    .expect("marked diff");
    assert!(!marked.changes.is_empty());
    assert_eq!(marked.unmarked, vec!["Appendix A".to_string()]);
    // The note is true: the listing shows the new code without latexdiff's own marks.
    let flat = std::fs::read_to_string(tmp.path().join("scratch/main.tex")).unwrap();
    let body = flat.split("\\begin{document}").nth(1).unwrap_or_default();
    assert!(!body.contains("DIFcode") && !body.contains("DIFverbatim"), "listing still marked: {body}");
    assert!(flat.contains("\\begin{verbatim}\nnew code\n\\end{verbatim}"), "new listing text: {flat}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_added_chapter_is_marked_not_reported_unmarked() {
    use_dev_pdfium();
    let Some(dist) = distribution() else {
        eprintln!("skipping an_added_chapter_is_marked_not_reported_unmarked: no TeX/latexdiff (TW_TEX_ROOT)");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().join("base");
    let target = tmp.path().join("target");
    std::fs::create_dir_all(&base).unwrap();
    let v1 = project(&target, true, |_| {});
    write_tree(&base, &v1);
    let mut v2 = v1.clone();
    replace(&mut v2, "main.tex", "\\input{chapters/three}", "\\input{chapters/three}\n\\input{chapters/four}");
    v2.push(("chapters/four.tex".into(), "\\section{Four}\nDelta text is new.\n".into()));
    write_tree(&target, &v2);
    let marked = diff::build(DiffRequest {
        dist,
        spec: spec(),
        base_root: base,
        target_root: target,
        main: "main.tex".into(),
        changed: vec!["main.tex".into(), "chapters/four.tex".into()],
        scratch: tmp.path().join("scratch"),
        font_dirs: Vec::new(),
        timeout: Duration::from_secs(120),
        pdfa: false,
        mode: Some("diff".into()),
    })
    .await
    .expect("marked diff");
    assert!(marked.changes.iter().any(|c| c.kind == ChangeKind::Insert), "{:?}", marked.changes);
    assert!(marked.unmarked.is_empty(), "a new chapter is marked, not 'unmarked': {:?}", marked.unmarked);
}
