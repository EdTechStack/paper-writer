//! Issue 12: a normalized plain block (symbols, straight quotes shorthands,
//! dashes, ellipsis, no-break space, several paragraphs) compiles in Typst,
//! pdfLaTeX and LuaLaTeX and prints the same words.
//!
//! Runs when `TW_ENGINE_BIN` and `TW_TEX_ROOT` point at the tools; otherwise it
//! prints why it skipped (the normal dev env sets both).

use std::path::PathBuf;
use std::process::Command;

use doc_tools::Lang;
use engine_host::{EngineConfig, EngineHost, ExportPdf, OpenProject, Request, Response};
use templates::blocks::{Block, BlockField, BlockPlacement, BlockSyntax, normalize_plain_text, render_block};

fn now() -> chrono::DateTime<chrono::Utc> {
    "2026-12-26T10:00:00Z".parse().unwrap()
}

fn plain_block() -> Block {
    let raw = "50 % of #1, a_b & $5\n\n\"Smart quotes\" -- like this... with a master's degree and a ~ tie.\n\n- not a list\n\n1. not an enum\n\nValue: ⟦Answer⟧ and again ⟦Answer⟧.";
    Block {
        id: "01JC8ZK6Q3MZ2T5YH0A1B2C3D6".into(),
        name: "Plain compile".into(),
        syntax: BlockSyntax::Plain,
        language: "en".into(),
        text: normalize_plain_text(raw, "en"),
        fields: vec![BlockField { name: "Answer".into(), default: Some("7 %".into()) }],
        created: now(),
        updated: now(),
    }
}

/// Words as letters/digits only: PDF text extraction differs in how it maps
/// curly quotes, dashes and ligatures to Unicode, but the words stay the same.
fn alnum_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

fn pdf_text(path: &std::path::Path) -> String {
    let pages = pdf::PdfEngine::global().full_text(path).expect("read PDF text");
    pages.join("\n")
}

fn tex_bin() -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os("TW_TEX_ROOT")?);
    let arches =
        ["universal-darwin", "aarch64-apple-darwin", "x86_64-apple-darwin", "windows", "x86_64-linux", "aarch64-linux"];
    for arch in arches {
        let dir = root.join("bin").join(arch);
        if tw_core::process::tool(&dir, "pdflatex").is_file() && tw_core::process::tool(&dir, "lualatex").is_file() {
            return Some(dir);
        }
    }
    None
}

fn compile_tex(bin: &std::path::Path, dir: &std::path::Path, program: &str, src: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("main.tex"), src).unwrap();
    let out = Command::new(tw_core::process::tool(bin, program))
        .args(["-interaction=nonstopmode", "-halt-on-error", "-file-line-error", "main.tex"])
        .current_dir(dir)
        .env("PATH", tw_core::process::search_path(bin))
        .output()
        .unwrap_or_else(|e| panic!("{program} did not start: {e}"));
    assert!(
        out.status.success(),
        "{program} failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn plain_block_compiles_in_typst_pdflatex_and_lualatex_with_the_same_words() {
    let Some(engine_bin) = std::env::var_os("TW_ENGINE_BIN").map(PathBuf::from).filter(|p| p.is_file()) else {
        eprintln!("skipped: TW_ENGINE_BIN not set");
        return;
    };
    let block = plain_block();
    assert!(block.text.contains('“') && block.text.contains("master’s"), "{}", block.text);
    assert!(block.text.contains('–') && block.text.contains('…') && block.text.contains('\u{a0}'), "{}", block.text);
    let typst = render_block(&block, Lang::Typst, "", "").unwrap();
    let latex = render_block(&block, Lang::Latex, "", "").unwrap();
    assert_eq!(typst.placement, BlockPlacement::OwnLines);
    assert!(typst.text.contains("\\#1"), "escaped: {}", typst.text);
    assert!(latex.text.contains("\\%"));
    assert!(!typst.text.contains("⟦Answer⟧"));
    assert!(typst.text.contains("7 %"));
    assert!(latex.text.contains("7 \\%"));
    let want = alnum_words(&typst.text);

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

    // ── LaTeX: pdfLaTeX and LuaLaTeX ────────────────────────────────────────
    let Some(bin) = tex_bin() else {
        eprintln!("skipped: TW_TEX_ROOT has no pdflatex/lualatex");
        return;
    };
    let pdflatex_dir = tmp.path().join("pdflatex");
    let pdflatex_src = format!(
        "\\documentclass{{article}}\n\\usepackage[T1]{{fontenc}}\n\\usepackage[utf8]{{inputenc}}\n\\pagestyle{{empty}}\n\\begin{{document}}\n{}\n\\end{{document}}\n",
        latex.text
    );
    compile_tex(&bin, &pdflatex_dir, "pdflatex", &pdflatex_src);
    let lualatex_dir = tmp.path().join("lualatex");
    let lualatex_src = format!(
        "\\documentclass{{article}}\n\\usepackage{{fontspec}}\n\\pagestyle{{empty}}\n\\begin{{document}}\n{}\n\\end{{document}}\n",
        latex.text
    );
    compile_tex(&bin, &lualatex_dir, "lualatex", &lualatex_src);

    // ── Same words ──────────────────────────────────────────────────────────
    for (name, pdf) in [
        ("typst", &typst_pdf),
        ("pdflatex", &pdflatex_dir.join("main.pdf")),
        ("lualatex", &lualatex_dir.join("main.pdf")),
    ] {
        let text = pdf_text(pdf);
        assert_eq!(alnum_words(&text), want, "{name} PDF text: {text:?}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn empty_field_names_with_specials_compile_in_typst() {
    let Some(engine_bin) = std::env::var_os("TW_ENGINE_BIN").map(PathBuf::from).filter(|p| p.is_file()) else {
        eprintln!("skipped: TW_ENGINE_BIN not set");
        return;
    };
    let names =
        ["employee_id", "Discount %", "$ amount", "a & b", "a#b", "a~b", "a^b", r"a\b", "a*b", "a@b", "a<b", "a`b"];
    let text = names.iter().map(|n| format!("⟦{n}⟧")).collect::<Vec<_>>().join(", ");
    let block = Block {
        id: "01JC8ZK6Q3MZ2T5YH0A1B2C3D6".into(),
        name: "Special fields".into(),
        syntax: BlockSyntax::Typst,
        language: "en".into(),
        text,
        fields: vec![],
        created: now(),
        updated: now(),
    };
    let rendered = render_block(&block, Lang::Typst, "", "").unwrap();
    let back: Vec<String> = doc_tools::placeholders(Lang::Typst, &rendered.text).into_iter().map(|p| p.name).collect();
    assert_eq!(back, names);
    assert_eq!(
        rendered.text,
        rendered
            .parts
            .iter()
            .map(|p| match p {
                templates::blocks::BlockPart::Text { text } => text.as_str(),
                templates::blocks::BlockPart::Field { text, .. } => text.as_str(),
            })
            .collect::<String>()
    );

    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("typst");
    std::fs::create_dir_all(&dir).unwrap();
    let src = format!("#set page(width: 14cm, height: auto, margin: 1.2cm)\n\n{}\n", rendered.text);
    std::fs::write(dir.join("main.typ"), src).unwrap();
    let host = EngineHost::new(EngineConfig::new(engine_bin));
    host.call(Request::Open(OpenProject {
        root: dir,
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
    host.shutdown().await;
}
