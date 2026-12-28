//! Scaffold → compile every LaTeX template and variant (Issue 6 §5).
//! Skips with a printed reason when no TeX distribution is available.
//!
//! `TW_WRITE_PREVIEWS=1 cargo test -p templates --test latex_compile -- --ignored`
//! also renders `templates/<id>/previews/<variant>.png` from page 1.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use templates::{Scaffold, ScaffoldRequest, scaffold_project};
use tw_core::process;
use tw_core::profile::{Degree, Profile};
use tw_core::project::{CreateProjectParams, EngineKind, Language, LatexSpec, ProjectKind};

fn tex_bin() -> Option<PathBuf> {
    let arches =
        ["universal-darwin", "aarch64-apple-darwin", "x86_64-apple-darwin", "windows", "x86_64-linux", "aarch64-linux"];
    if let Ok(root) = std::env::var("TW_TEX_ROOT") {
        for arch in arches {
            let dir = Path::new(&root).join("bin").join(arch);
            if process::tool(&dir, "lualatex").is_file() {
                return Some(dir);
            }
        }
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).find(|dir| process::tool(dir, "lualatex").is_file())
}

fn request(id: &str, variant: Option<&str>, kind: ProjectKind, language: Language) -> ScaffoldRequest {
    ScaffoldRequest {
        params: CreateProjectParams {
            title: "Sparse vs Dense Retrieval: A Survey".into(),
            kind,
            engine: EngineKind::Latex,
            template_id: id.into(),
            template_variant: variant.map(Into::into),
            field: Some("Computer Science".into()),
            due: chrono::NaiveDate::from_ymd_opt(2027, 2, 14),
            language,
            location: None,
            github: None,
            citation_style: None,
            body_font: None,
            body_size: None,
            parts: None,
            page_limit: None,
            abstract_languages: None,
        },
        profile: Profile {
            name: Some("Lena Hoffmann".into()),
            university: Some("University of Münster".into()),
            degree: Some(Degree::Master),
            email: Some("lena@uni-muenster.de".into()),
            ..Default::default()
        },
        components_dir: PathBuf::from("/nonexistent-components"),
        citation_style: None,
        own_style: None,
    }
}

fn write(scaffold: &Scaffold, dir: &Path) {
    for file in &scaffold.files {
        let path = dir.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
}

fn run(bin: &Path, dir: &Path, program: &str, args: &[&str]) -> Output {
    Command::new(process::tool(bin, program))
        .args(args)
        .current_dir(dir)
        .env("PATH", process::search_path(bin))
        .output()
        .unwrap_or_else(|e| panic!("{program} did not start: {e}"))
}

fn compile(bin: &Path, dir: &Path, spec: LatexSpec, main: &str) -> Result<(), String> {
    let compiler = spec.compiler.program();
    let args = ["-interaction=nonstopmode", "-file-line-error", "-synctex=1", "-no-shell-escape", main];
    let first = run(bin, dir, compiler, &args);
    if !first.status.success() && !dir.join(main.replace(".tex", ".pdf")).is_file() {
        return Err(format!("{compiler} failed:\n{}", tail(&dir.join("main.log"))));
    }
    match spec.bibliography {
        tw_core::project::BibTool::Biber => {
            let _ = run(bin, dir, "biber", &["main"]);
        }
        tw_core::project::BibTool::Bibtex => {
            let _ = run(bin, dir, "bibtex", &["main"]);
        }
        tw_core::project::BibTool::None => {}
    }
    for _ in 0..2 {
        let out = run(bin, dir, compiler, &args);
        if !out.status.success() && !dir.join(main.replace(".tex", ".pdf")).is_file() {
            return Err(format!("{compiler} failed:\n{}", tail(&dir.join("main.log"))));
        }
    }
    let pdf = dir.join(main.replace(".tex", ".pdf"));
    if !pdf.is_file() || std::fs::metadata(&pdf).unwrap().len() == 0 {
        return Err(format!("no PDF written\n{}", tail(&dir.join("main.log"))));
    }
    Ok(())
}

fn tail(path: &Path) -> String {
    let log = std::fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<&str> = log.lines().collect();
    lines[lines.len().saturating_sub(25)..].join("\n")
}

fn cases() -> Vec<(&'static str, Option<&'static str>, ProjectKind, Language)> {
    vec![
        ("latex-thesis", Some("master"), ProjectKind::MastersThesis, Language::En),
        ("latex-thesis", Some("bachelor"), ProjectKind::BachelorsThesis, Language::De),
        ("latex-thesis", Some("expose"), ProjectKind::Expose, Language::En),
        ("acl-paper", None, ProjectKind::Paper, Language::En),
        ("ieee-conference", None, ProjectKind::Paper, Language::En),
        ("latex-blank", None, ProjectKind::Paper, Language::En),
    ]
}

#[test]
fn every_latex_template_and_variant_compiles() {
    let Some(bin) = tex_bin() else {
        eprintln!("skipping LaTeX compile test: no TeX distribution (set TW_TEX_ROOT)");
        return;
    };
    for (id, variant, kind, language) in cases() {
        let scaffold = scaffold_project(&request(id, variant, kind, language)).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        write(&scaffold, tmp.path());
        compile(&bin, tmp.path(), scaffold.latex.unwrap(), &scaffold.main)
            .unwrap_or_else(|e| panic!("{id} {variant:?}: {e}"));
        if id == "latex-thesis" {
            let pdf = tmp.path().join("main.pdf");
            let text = pdf::PdfEngine::global().full_text(&pdf).expect("read PDF text").join("\n");
            let date = if language == Language::De { "14. Februar 2027" } else { "February 14, 2027" };
            for expected in ["University of Münster", "Sparse vs Dense Retrieval", "Lena Hoffmann", date] {
                assert!(text.contains(expected), "{id} {variant:?}: title page lacks {expected:?}\n{text}");
            }
            assert!(!text.contains("tw@first-assessor"), "{id} {variant:?}: empty optional field leaked");
            assert!(
                text.contains("Abstract") || text.contains("Zusammenfassung"),
                "{id} {variant:?}: abstract missing"
            );
            let aux = std::fs::read_to_string(tmp.path().join("main.aux")).unwrap();
            for label in [
                "tw-front-matter-end",
                "tw-back-matter-start",
                "tw-part:abstract",
                "tw-part:declaration",
                "tw-field:title",
            ] {
                assert!(aux.contains(label), "{id} {variant:?}: label {label} missing");
            }
        }
    }
}

/// Render the committed gallery previews from the fresh scaffolds.
#[test]
#[ignore = "writes templates/<id>/previews/*.png"]
fn write_template_previews() {
    if std::env::var("TW_WRITE_PREVIEWS").as_deref() != Ok("1") {
        eprintln!("set TW_WRITE_PREVIEWS=1 to write previews");
        return;
    }
    let Some(bin) = tex_bin() else {
        eprintln!("skipping preview render: no TeX distribution (set TW_TEX_ROOT)");
        return;
    };
    for (id, variant, kind, language) in cases() {
        let mut req = request(id, variant, kind, language);
        // Neutral sample text on the gallery pictures (never a foreign project title).
        req.params.title = match language {
            Language::De => "Titel Ihrer Arbeit",
            _ => "Title of your thesis",
        }
        .into();
        let scaffold = scaffold_project(&req).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        write(&scaffold, tmp.path());
        compile(&bin, tmp.path(), scaffold.latex.unwrap(), &scaffold.main)
            .unwrap_or_else(|e| panic!("{id} {variant:?}: {e}"));
        let pdf = tmp.path().join(scaffold.main.replace(".tex", ".pdf"));
        let png = pdf::PdfEngine::global().thumbnail(&pdf).expect("render preview");
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../templates").join(id).join("previews");
        std::fs::create_dir_all(&dir).unwrap();
        let name = variant.unwrap_or("default");
        std::fs::write(dir.join(format!("{name}.png")), png).unwrap();
    }
}

/// The text `citationText` writes for a biblatex inline/block quote (see
/// `ui/src/features/research/__tests__/format.test.ts`): csquotes is loaded by
/// `twthesis.sty` and biblatex gets bare pages with `--` ranges.
#[test]
fn inserted_biblatex_quote_compiles_in_latex_thesis() {
    let Some(bin) = tex_bin() else {
        eprintln!("skipping LaTeX compile test: no TeX distribution (set TW_TEX_ROOT)");
        return;
    };
    let scaffold =
        scaffold_project(&request("latex-thesis", Some("master"), ProjectKind::MastersThesis, Language::En)).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    write(&scaffold, tmp.path());
    let chapter = tmp.path().join("chapters/01-introduction.tex");
    let long = "Retrieval grounds an answer in the selected passages so a reader can check every claim against the source text.";
    let mut text = std::fs::read_to_string(&chapter).unwrap();
    text.push_str(&format!(
        "\nAn inline quote: \\enquote{{Selecting evidence matters}}~\\autocite[4]{{abernathy2020selecting}}.\n\n\\begin{{quote}}\n{long}~\\autocite[4455--4456]{{abernathy2020selecting}}\n\\end{{quote}}\n"
    ));
    std::fs::write(&chapter, text).unwrap();
    compile(&bin, tmp.path(), scaffold.latex.unwrap(), &scaffold.main).unwrap();
}

/// LaTeX block quotes keep their double quotes as TeX ligatures (` ``/'' `):
/// in German babel a straight `"` is a shorthand and would turn `"archive"`
/// into `ärchive`. Compile the exact shape `citationText` writes, in both languages.
#[test]
fn block_quote_with_double_quotes_compiles_in_german_and_english() {
    let Some(bin) = tex_bin() else {
        eprintln!("skipping LaTeX compile test: no TeX distribution (set TW_TEX_ROOT)");
        return;
    };
    for (language, main) in [(Language::En, "english"), (Language::De, "ngerman")] {
        let scaffold =
            scaffold_project(&request("latex-thesis", Some("master"), ProjectKind::MastersThesis, language)).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        write(&scaffold, tmp.path());
        let chapter = tmp.path().join("chapters/01-introduction.tex");
        let mut text = std::fs::read_to_string(&chapter).unwrap();
        text.push_str(
            "\nInline: ``the 'archive' word''~\\autocite[4]{abernathy2020selecting}.\n\n\
             \\begin{quote}\nA letter from an office is never only a message. It is a record of who was allowed to speak, and of what the people who use it remember. In the end the ``archive'' word stays exactly as it was.~\\autocite[4]{abernathy2020selecting}\n\\end{quote}\n",
        );
        std::fs::write(&chapter, text).unwrap();
        compile(&bin, tmp.path(), scaffold.latex.unwrap(), &scaffold.main).unwrap_or_else(|e| panic!("{main}: {e}"));
        let pdf = pdf::PdfEngine::global().full_text(&tmp.path().join("main.pdf")).expect("read PDF text").join(" ");
        assert!(pdf.contains("archive"), "{main}: quote text missing:\n{pdf}");
        assert!(!pdf.contains("ärchive"), "{main}: straight quote became a German umlaut:\n{pdf}");
    }
}

/// A natbib document without csquotes gets `\citep[p.~4]{key}` and TeX quotes.
#[test]
fn inserted_natbib_quote_compiles() {
    let Some(bin) = tex_bin() else {
        eprintln!("skipping LaTeX compile test: no TeX distribution (set TW_TEX_ROOT)");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    std::fs::write(
        root.join("main.tex"),
        "\\documentclass{article}\n\\usepackage[round]{natbib}\n\\begin{document}\n\
         Citations: \\citep{khan2018} and \\citep[p.~4]{khan2018}.\n\n\
         Inline: ``the whole output''~\\citep[p.~4]{khan2018}.\n\n\
         German: ``die ganze Ausgabe''~\\citep[S.~4]{khan2018}.\n\n\
         \\begin{quote}\nA longer quotation that becomes a block quote in the document.~\\citep[4455--4456]{khan2018}\n\\end{quote}\n\n\
         Plain: \\cite[p.~4]{khan2018}\n\
         \\bibliographystyle{plainnat}\n\\bibliography{refs}\n\\end{document}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("refs.bib"),
        "@book{khan2018,\n  author = {Khan, Rahim},\n  title = {On Office Letters},\n  publisher = {UPL},\n  year = {2018}\n}\n",
    )
    .unwrap();
    let spec = LatexSpec {
        compiler: tw_core::project::LatexCompiler::Pdflatex,
        bibliography: tw_core::project::BibTool::Bibtex,
        shell_escape: false,
    };
    compile(&bin, root, spec, "main.tex").unwrap();
}

/// `escapeLatex` output for every special character compiles in a quote.
#[test]
fn escaped_quote_with_all_special_characters_compiles() {
    let Some(bin) = tex_bin() else {
        eprintln!("skipping LaTeX compile test: no TeX distribution (set TW_TEX_ROOT)");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let escaped = r"A \textbackslash{} B \textasciicircum{} C \textasciitilde{} D \_ \% \# \& \{ \} \$";
    let main = format!(
        r#"\documentclass{{article}}
\usepackage[round]{{natbib}}
\usepackage{{csquotes}}
\begin{{document}}
Inline: \enquote{{{escaped}}}~\citep[p.~4]{{khan2018}}.

\begin{{quote}}
{escaped}~\citep[4455--4456]{{khan2018}}
\end{{quote}}

\bibliographystyle{{plainnat}}
\bibliography{{refs}}
\end{{document}}
"#
    );
    std::fs::write(root.join("main.tex"), main).unwrap();
    std::fs::write(
        root.join("refs.bib"),
        "@book{khan2018,\n  author = {Khan, Rahim},\n  title = {On Office Letters},\n  publisher = {UPL},\n  year = {2018}\n}\n",
    )
    .unwrap();
    let spec = LatexSpec {
        compiler: tw_core::project::LatexCompiler::Pdflatex,
        bibliography: tw_core::project::BibTool::Bibtex,
        shell_escape: false,
    };
    compile(&bin, root, spec, "main.tex").unwrap();
}

#[test]
fn generated_chapter_files_use_the_class_heading() {
    let thesis =
        scaffold_project(&request("latex-thesis", Some("master"), ProjectKind::MastersThesis, Language::En)).unwrap();
    let chapter = thesis.files.iter().find(|f| f.path == Path::new("chapters/01-introduction.tex")).unwrap();
    assert_eq!(
        std::str::from_utf8(&chapter.contents).unwrap(),
        "\\chapter{Introduction}\n\\label{chap:introduction}\n\n"
    );
    let acl = scaffold_project(&request("acl-paper", None, ProjectKind::Paper, Language::En)).unwrap();
    let section = acl.files.iter().find(|f| f.path == Path::new("chapters/01-introduction.tex")).unwrap();
    assert!(std::str::from_utf8(&section.contents).unwrap().starts_with("\\section{Introduction}"));
}

/// Issue 11 §2/§7: every LaTeX citation style compiles in the LaTeX Thesis with
/// a page citation in English and German.
#[test]
fn every_latex_style_compiles_with_a_page_citation_in_english_and_german() {
    let Some(bin) = tex_bin() else {
        eprintln!("skipping LaTeX style compile test: no TeX distribution (set TW_TEX_ROOT)");
        return;
    };
    let expected_en: &[(&str, &str)] = &[
        ("apa", "(Khan, 2018, p. 4)"),
        ("ieee", "[1, p. 4]"),
        ("chicago-author-date", "(Khan 2018, 4)"),
        ("chicago-notes", "Rahim Khan"),
        ("mla", "(Khan 4)"),
        ("authoryear", "(Khan 2018, p. 4)"),
        ("numeric", "[1, p. 4]"),
        ("alphabetic", "[Kha18, p. 4]"),
    ];
    for (style, expected) in expected_en {
        for language in [Language::En, Language::De] {
            let mut r = request("latex-thesis", Some("master"), ProjectKind::MastersThesis, language);
            r.params.citation_style = Some((*style).into());
            let scaffold = scaffold_project(&r).unwrap();
            let tmp = tempfile::tempdir().unwrap();
            write(&scaffold, tmp.path());
            std::fs::write(
                tmp.path().join("refs.bib"),
                "@book{khan2018,\n  author = {Khan, Rahim},\n  title = {On Office Letters},\n  publisher = {UPL},\n  address = {Dhaka},\n  year = {2018},\n}\n",
            )
            .unwrap();
            let chapter = tmp.path().join("chapters/01-introduction.tex");
            let mut text = std::fs::read_to_string(&chapter).unwrap();
            text.push_str("\nA page citation \\autocite[4]{khan2018}.\n");
            std::fs::write(&chapter, text).unwrap();
            compile(&bin, tmp.path(), scaffold.latex.unwrap(), &scaffold.main)
                .unwrap_or_else(|e| panic!("{style} {language:?}: {e}"));
            let log = std::fs::read_to_string(tmp.path().join("main.log")).unwrap_or_default();
            assert!(
                !log.contains("Undefined control sequence"),
                "{style} {language:?}: undefined command\n{}",
                tail(&tmp.path().join("main.log"))
            );
            assert!(
                !log.contains("Package biblatex Error"),
                "{style} {language:?}: biblatex error\n{}",
                tail(&tmp.path().join("main.log"))
            );
            let pdf = tmp.path().join("main.pdf");
            let pages = pdf::PdfEngine::global().full_text(&pdf).expect("read PDF text");
            let joined = pages.join("\n");
            let flat: String = joined.chars().filter(|c| !c.is_whitespace()).collect();
            let expected_flat: String = expected.chars().filter(|c| !c.is_whitespace()).collect();
            if language == Language::En {
                assert!(flat.contains(&expected_flat), "{style} en: expected {expected:?} in:\n{joined}");
            } else {
                assert!(
                    joined.contains("Khan") && joined.contains('4'),
                    "{style} de: page citation missing in:\n{joined}"
                );
            }
        }
    }
}

/// `\twlang` follows the current language (not only the main one), so an
/// other-language abstract keeps its own caption while the declaration and
/// main captions stay in the main language. "English & German" stays English
/// in the LaTeX thesis (single abstract in the main language).
#[test]
fn language_labels_stay_in_their_language() {
    let Some(bin) = tex_bin() else {
        eprintln!("skipping language label test: no TeX distribution (set TW_TEX_ROOT)");
        return;
    };
    let compile_case = |language: Language, chapter_extra: &str, expected: &[&str], absent: &[&str]| {
        let scaffold =
            scaffold_project(&request("latex-thesis", Some("master"), ProjectKind::MastersThesis, language)).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        write(&scaffold, tmp.path());
        let chapter = tmp.path().join("chapters/01-introduction.tex");
        let mut text = std::fs::read_to_string(&chapter).unwrap();
        text.push_str(chapter_extra);
        std::fs::write(&chapter, text).unwrap();
        compile(&bin, tmp.path(), scaffold.latex.unwrap(), &scaffold.main)
            .unwrap_or_else(|e| panic!("{language:?}: {e}"));
        let joined =
            pdf::PdfEngine::global().full_text(&tmp.path().join("main.pdf")).expect("read PDF text").join("\n");
        for want in expected {
            assert!(joined.contains(want), "{language:?}: missing {want:?} in:\n{joined}");
        }
        for unwanted in absent {
            assert!(!joined.contains(unwanted), "{language:?}: unexpected {unwanted:?} in:\n{joined}");
        }
    };
    let english_figure = "\n\\begin{figure}[h]\\caption{English figure}\\end{figure}\n";
    compile_case(
        Language::En,
        english_figure,
        &["Abstract", "Figure", "Declaration of academic integrity", "February 14, 2027"],
        &["Zusammenfassung", "Abbildung", "Erklärung zur akademischen Integrität", "14. Februar"],
    );
    compile_case(
        Language::De,
        "\n\\begin{figure}[h]\\caption{Deutsche Abbildung}\\end{figure}\n",
        &["Zusammenfassung", "Abbildung", "Erklärung zur akademischen Integrität", "14. Februar 2027"],
        &["Abstract", "English figure", "Declaration of academic integrity", "February 14"],
    );
    compile_case(
        Language::EnDe,
        english_figure,
        &["Abstract", "Figure", "Declaration of academic integrity"],
        &["Zusammenfassung", "Abbildung"],
    );
    // A German abstract in an English thesis: its heading and caption are German,
    // the English caption after it and the declaration stay English.
    let other_language = "\n\\begin{otherlanguage}{ngerman}\n\\section*{\\twlang{Abstract}{Zusammenfassung}}\n\\begin{figure}[h]\\caption{Deutsche Abbildung}\\end{figure}\n\\end{otherlanguage}\n\\begin{figure}[h]\\caption{English figure}\\end{figure}\n";
    compile_case(
        Language::En,
        other_language,
        &["Zusammenfassung", "Abbildung", "English figure", "Figure", "Declaration of academic integrity"],
        &["Erklärung zur akademischen Integrität"],
    );
}
