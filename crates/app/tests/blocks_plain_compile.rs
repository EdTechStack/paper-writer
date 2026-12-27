//! Issue 12: a plain block with symbols, smart quotes, dashes, accents and
//! several paragraphs compiles in Typst and pdfLaTeX and prints the same words.
//!
//! Runs when `TW_ENGINE_BIN` and `TW_TEX_ROOT` point at the tools; otherwise it
//! prints why it skipped (the normal dev env sets both).

use std::path::{Path, PathBuf};
use std::process::Command;

use doc_tools::Lang;
use engine_host::{EngineConfig, EngineHost, ExportPdf, OpenProject, Request, Response};
use templates::blocks::{Block, BlockField, BlockPlacement, BlockSyntax, render_block};

fn now() -> chrono::DateTime<chrono::Utc> {
    "2026-12-26T10:00:00Z".parse().unwrap()
}

fn plain_block() -> Block {
    Block {
        id: "01JC8ZK6Q3MZ2T5YH0A1B2C3D6".into(),
        name: "Plain compile".into(),
        syntax: BlockSyntax::Plain,
        language: "en".into(),
        text: "50 % of #1, a_b & $5\n\n“Smart quotes” — like this.\n\n- not a list\n\n1. not an enum\n\nValue: ⟦Answer⟧ and again ⟦Answer⟧."
            .into(),
        fields: vec![BlockField { name: "Answer".into(), default: Some("7 %".into()) }],
        created: now(),
        updated: now(),
    }
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| w.trim_matches(|c: char| c.is_whitespace() || c == '\u{a0}').to_string())
        .filter(|w| !w.is_empty())
        .collect()
}

fn pdf_text(path: &Path) -> String {
    let pages = pdf::PdfEngine::global().full_text(path).expect("read PDF text");
    pages.join("\n")
}

fn tex_bin() -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os("TW_TEX_ROOT")?);
    let arches =
        ["universal-darwin", "aarch64-apple-darwin", "x86_64-apple-darwin", "windows", "x86_64-linux", "aarch64-linux"];
    for arch in arches {
        let dir = root.join("bin").join(arch);
        if tw_core::process::tool(&dir, "lualatex").is_file() {
            return Some(dir);
        }
    }
    None
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn plain_block_compiles_in_typst_and_latex_with_the_same_words() {
    let Some(engine_bin) = std::env::var_os("TW_ENGINE_BIN").map(PathBuf::from).filter(|p| p.is_file()) else {
        eprintln!("skipped: TW_ENGINE_BIN not set");
        return;
    };
    let block = plain_block();
    let typst = render_block(&block, Lang::Typst, "", "").unwrap();
    let latex = render_block(&block, Lang::Latex, "", "").unwrap();
    assert_eq!(typst.placement, BlockPlacement::OwnLines);
    assert!(typst.text.contains("\\#1"), "escaped: {}", typst.text);
    assert!(latex.text.contains("\\%"));
    assert!(!typst.text.contains("⟦Answer⟧"));
    assert!(typst.text.contains("7 %"));
    assert!(latex.text.contains("7 \\%"));

    let tmp = tempfile::tempdir().unwrap();

    // ── Typst ───────────────────────────────────────────────────────────────
    let typst_dir = tmp.path().join("typst");
    std::fs::create_dir_all(&typst_dir).unwrap();
    let typst_src =
        format!("#set page(width: 14cm, height: auto, margin: 1.2cm)\n#set text(size: 11pt)\n\n{}\n", typst.text);
    std::fs::write(typst_dir.join("main.typ"), typst_src).unwrap();
    let host = EngineHost::new(EngineConfig::new(engine_bin));
    host.call(Request::Open(OpenProject {
        root: typst_dir.clone(),
        main: "main.typ".into(),
        system_fonts: true,
        ..Default::default()
    }))
    .await
    .expect("open Typst project");
    let compiled = host.compile(1).await.expect("Typst compile").expect("compile result");
    assert!(
        compiled.ok,
        "Typst compile failed: {:?}",
        compiled.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>()
    );
    let typst_pdf = typst_dir.join("main.pdf");
    let exported = host
        .call(Request::ExportPdf(ExportPdf {
            out: typst_pdf.clone(),
            standard: None,
            pages: None,
            inputs: None,
            ident: None,
        }))
        .await
        .expect("Typst export");
    assert!(matches!(exported, Response::Exported { .. }), "{exported:?}");
    host.shutdown().await;

    // ── LaTeX (pdfLaTeX) ────────────────────────────────────────────────────
    let Some(bin) = tex_bin() else {
        eprintln!("skipped: TW_TEX_ROOT has no pdflatex");
        return;
    };
    let latex_dir = tmp.path().join("latex");
    std::fs::create_dir_all(&latex_dir).unwrap();
    let latex_src = format!(
        "\\documentclass{{article}}\n\\usepackage{{fontspec}}\n\\pagestyle{{empty}}\n\\begin{{document}}\n{}\n\\end{{document}}\n",
        latex.text
    );
    std::fs::write(latex_dir.join("main.tex"), latex_src).unwrap();
    let out = Command::new(tw_core::process::tool(&bin, "lualatex"))
        .args(["-interaction=nonstopmode", "-halt-on-error", "-file-line-error", "main.tex"])
        .current_dir(&latex_dir)
        .env("PATH", tw_core::process::search_path(&bin))
        .output()
        .expect("pdflatex starts");
    assert!(
        out.status.success(),
        "pdflatex failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let latex_pdf = latex_dir.join("main.pdf");

    // ── Same words ──────────────────────────────────────────────────────────
    let typst_text = pdf_text(&typst_pdf);
    let latex_text = pdf_text(&latex_pdf);
    let want =
        words("50 % of #1, a_b & $5 “Smart quotes” — like this. - not a list 1. not an enum Value: 7 % and again 7 %.");
    let typst_words = words(&typst_text);
    let latex_words = words(&latex_text);
    assert_eq!(typst_words, want, "Typst PDF text: {typst_text:?}");
    assert_eq!(latex_words, want, "LaTeX PDF text: {latex_text:?}");
}
