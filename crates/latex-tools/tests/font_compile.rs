//! Every curated pdfLaTeX font must compile with the dev TeX Live (Issue 6b).
//! Skips with a printed reason when `TW_TEX_ROOT` is not set.

use std::path::{Path, PathBuf};
use std::process::Command;

use latex_tools::preamble::FONT_FAMILIES;
use tw_core::process::{search_path, tool};

fn bin_dir() -> Option<PathBuf> {
    let root = std::env::var_os("TW_TEX_ROOT").map(PathBuf::from)?;
    let mut dirs = std::fs::read_dir(root.join("bin")).ok()?.flatten().map(|e| e.path());
    dirs.find(|dir| tool(dir, "pdflatex").is_file())
}

fn compile(bin: &Path, dir: &Path, package: Option<&str>) {
    let mut doc =
        String::from("\\documentclass[11pt]{article}\n\\usepackage[T1]{fontenc}\n\\usepackage[utf8]{inputenc}\n");
    if let Some(package) = package {
        doc.push_str(&format!("\\usepackage{{{package}}}\n"));
    }
    doc.push_str("\\begin{document}\nBody text 123.\n\\end{document}\n");
    std::fs::write(dir.join("main.tex"), doc).unwrap();
    let out = Command::new(tool(bin, "pdflatex"))
        .args(["-interaction=nonstopmode", "-halt-on-error", "main.tex"])
        .current_dir(dir)
        .env("PATH", search_path(bin))
        .output()
        .unwrap();
    assert!(out.status.success(), "pdflatex failed for {package:?}:\n{}", String::from_utf8_lossy(&out.stdout));
    assert!(dir.join("main.pdf").is_file());
}

#[test]
fn every_curated_pdftex_font_compiles() {
    let Some(bin) = bin_dir() else {
        eprintln!("skipped: set TW_TEX_ROOT to a TeX Live with pdflatex");
        return;
    };
    for (label, package) in FONT_FAMILIES {
        let tmp = tempfile::tempdir().unwrap();
        compile(&bin, tmp.path(), *package);
        println!("{label}: ok");
    }
}
