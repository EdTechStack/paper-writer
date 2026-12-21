//! Issue 6b UI deep-link scenarios: the demo seminar paper's compiler can be
//! XeLaTeX for the export sheet, and the Templates gallery can show an imported
//! LaTeX template. Both states are reset for every other screen so Typst and the
//! other 6b snapshots stay exactly as they were.

use std::path::PathBuf;

use tw_core::project::{LatexCompiler, MANIFEST_FILE, Manifest};
use tw_core::{AppResult, Paths};

/// Imported LaTeX template shown on 00Q-tex (slug of "Uni Stuttgart Thesis").
pub const IMPORTED_TEMPLATE_ID: &str = "uni-stuttgart-thesis";
const IMPORTED_TEMPLATE_NAME: &str = "Uni Stuttgart Thesis";

/// First page the imported template card shows until TeX builds a real preview.
const PREVIEW_PNG: &[u8] = include_bytes!("../../templates/latex-thesis/previews/master.png");

/// Apply the state a 6b deep link needs. Runs before the registry verifies folders.
pub fn apply(paths: &Paths, screen: Option<&str>) -> AppResult<()> {
    set_seminar_compiler(paths, screen == Some("06A-tex-xelatex"))?;
    if screen == Some("00Q-tex") {
        ensure_imported_template(paths)?;
    } else {
        remove_imported_template(paths)?;
    }
    Ok(())
}

/// XeLaTeX for the blocked-PDF/A export sheet, pdfLaTeX everywhere else.
fn set_seminar_compiler(paths: &Paths, xelatex: bool) -> AppResult<()> {
    let file = paths.projects_default.join(crate::SEMINAR_PAPER_FOLDER).join(MANIFEST_FILE);
    let Ok(text) = std::fs::read_to_string(&file) else { return Ok(()) };
    let mut manifest = Manifest::parse(&text)?;
    let Some(latex) = manifest.engine.latex.as_mut() else { return Ok(()) };
    let compiler = if xelatex { LatexCompiler::Xelatex } else { LatexCompiler::Pdflatex };
    if latex.compiler == compiler {
        return Ok(());
    }
    latex.compiler = compiler;
    std::fs::write(file, manifest.to_toml()?)?;
    Ok(())
}

fn template_root(paths: &Paths) -> PathBuf {
    paths.components.join("templates").join(IMPORTED_TEMPLATE_ID)
}

fn ensure_imported_template(paths: &Paths) -> AppResult<()> {
    let source = paths.data.join("demo-import").join(IMPORTED_TEMPLATE_NAME);
    let _ = std::fs::remove_dir_all(&source);
    std::fs::create_dir_all(&source)?;
    std::fs::write(
        source.join("main.tex"),
        "\\documentclass{stuttgartthesis}\n\\title{Titel der Arbeit}\n\\author{Vanessa Nachname}\n\
         \\begin{document}\n\\maketitle\n\\chapter{Einleitung}\nText.\n\\end{document}\n",
    )?;
    std::fs::write(
        source.join("stuttgartthesis.cls"),
        "\\NeedsTeXFormat{LaTeX2e}\n\\ProvidesClass{stuttgartthesis}\n\\LoadClass{report}\n",
    )?;
    let imported = templates::import(&paths.components, &source)?;
    let previews = imported.dir.join("previews");
    std::fs::create_dir_all(&previews)?;
    std::fs::write(previews.join("default.png"), PREVIEW_PNG)?;
    Ok(())
}

fn remove_imported_template(paths: &Paths) -> AppResult<()> {
    let root = template_root(paths);
    if root.exists() {
        std::fs::remove_dir_all(root)?;
    }
    let _ = std::fs::remove_dir_all(paths.data.join("demo-import"));
    Ok(())
}

/// The gallery list contains the imported card after [`ensure_imported_template`].
#[cfg(test)]
fn has_imported_template(paths: &Paths) -> bool {
    templates::list(&paths.components, &std::collections::HashMap::new()).iter().any(|t| t.id == IMPORTED_TEMPLATE_ID)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        paths.ensure().unwrap();
        let root = paths.projects_default.join(crate::SEMINAR_PAPER_FOLDER);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join(MANIFEST_FILE),
            r#"schema = 1
id = "01JC8ZK6Q3MZ2T5YH0A1B2C3D2"
title = "Sparse vs. Dense Retrieval"
kind = "seminar-report"
created = "2026-10-12T14:00:00Z"

[engine]
kind = "latex"
version = "tex-2026"
main = "main.tex"

[engine.latex]
compiler = "pdflatex"
bibliography = "biber"
shell_escape = false

[template]
id = "latex-blank"
version = "1.0.0"
"#,
        )
        .unwrap();
        tmp
    }

    fn compiler(paths: &Paths) -> LatexCompiler {
        let file = paths.projects_default.join(crate::SEMINAR_PAPER_FOLDER).join(MANIFEST_FILE);
        Manifest::parse(&std::fs::read_to_string(file).unwrap()).unwrap().engine.latex.unwrap().compiler
    }

    #[test]
    fn flips_the_seminar_compiler_and_resets_it() {
        let tmp = project();
        let paths = Paths::under(tmp.path());
        apply(&paths, Some("06A-tex-xelatex")).unwrap();
        assert_eq!(compiler(&paths), LatexCompiler::Xelatex);
        apply(&paths, Some("06A-tex")).unwrap();
        assert_eq!(compiler(&paths), LatexCompiler::Pdflatex);
    }

    #[test]
    fn imports_the_stuttgart_template_only_for_00q() {
        let tmp = project();
        let paths = Paths::under(tmp.path());
        apply(&paths, Some("00Q-tex")).unwrap();
        assert!(has_imported_template(&paths));
        apply(&paths, Some("00Q-tex-error")).unwrap();
        assert!(!has_imported_template(&paths));
    }
}
