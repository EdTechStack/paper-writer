//! Document Settings on an app-made LaTeX project (Issue 6 §4): the form reads
//! `settings.tex` (`\twset`) and commands in `main.tex`, and every edit patches
//! only the value group.

use std::path::{Path, PathBuf};

use chrono::Utc;
use templates::{ScaffoldRequest, scaffold_project};
use tw_core::project::{
    Chapter, CreateProjectParams, EngineKind, EngineSpec, Language, LatexCompiler, LatexSpec, MANIFEST_FILE, Manifest,
    Outline, ProjectKind, TemplateRef, VcsConfig,
};
use tw_core::{Paths, ProjectId};

use super::*;
use crate::cli::Cli;

struct Demo {
    _tmp: tempfile::TempDir,
    state: AppState,
    id: ProjectId,
    root: PathBuf,
}

fn project(template: &str, variant: Option<&str>, kind: ProjectKind) -> Demo {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::under(tmp.path());
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    let state = AppState::new(Cli::default(), paths, store).unwrap();
    let params = CreateProjectParams {
        title: "Sparse vs Dense Retrieval: A Survey".into(),
        kind,
        engine: EngineKind::Latex,
        template_id: template.into(),
        template_variant: variant.map(Into::into),
        field: Some("Computer Science".into()),
        due: chrono::NaiveDate::from_ymd_opt(2027, 2, 14),
        language: Language::En,
        location: None,
        github: None,
        citation_style: None,
        body_font: None,
        body_size: None,
        parts: None,
        page_limit: None,
        abstract_languages: None,
    };
    let scaffold = scaffold_project(&ScaffoldRequest {
        params: params.clone(),
        profile: state.profile(),
        components_dir: state.paths.components.clone(),
        citation_style: None,
        own_style: None,
    })
    .unwrap();
    let root = tmp.path().join("sparse-dense");
    for file in &scaffold.files {
        let path = root.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let manifest = Manifest {
        schema: 1,
        id: ProjectId::new(),
        title: params.title.clone(),
        short_title: None,
        kind,
        status: Default::default(),
        language: Language::En,
        field: params.field.clone(),
        due: params.due,
        page_limit: None,
        created: Utc::now(),
        engine: EngineSpec {
            kind: EngineKind::Latex,
            version: scaffold.engine_version.clone(),
            main: scaffold.main.clone(),
            latex: scaffold.latex,
        },
        template: TemplateRef {
            id: template.into(),
            version: scaffold.template_version.clone(),
            variant: variant.map(Into::into),
        },
        outline: Outline {
            chapters: scaffold
                .chapters
                .iter()
                .map(|(file, title)| Chapter {
                    file: file.clone(),
                    title: title.clone(),
                    target_words: None,
                    done: false,
                })
                .collect(),
        },
        vcs: VcsConfig::default(),
        export: Default::default(),
        writing: Default::default(),
        collections: Vec::new(),
        extra: Default::default(),
    };
    tw_core::fsutil::write_toml_atomic(&root.join(MANIFEST_FILE), &manifest).unwrap();
    let summary = state.store.reindex_and_upsert(&root).unwrap();
    Demo { _tmp: tmp, state, id: summary.id, root }
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

async fn flush(d: &Demo) {
    d.state.write.get(&d.state, d.id).unwrap().flush().await.unwrap();
}

fn field<'a>(f: &'a FrontMatterForm, key: &str) -> &'a FormField {
    f.fields.iter().find(|x| x.key == key).unwrap_or_else(|| panic!("no field {key}"))
}

#[tokio::test]
async fn reads_the_latex_thesis_form() {
    let d = project("latex-thesis", Some("master"), ProjectKind::MastersThesis);
    let f = get(&d.state, d.id).await.unwrap();
    assert_eq!(f.template.id, "latex-thesis");
    assert_eq!(f.path, "settings.tex");
    assert_eq!(f.chapter_count, 3);
    let title = field(&f, "title");
    assert_eq!(title.value, FieldValue::Text { value: "Sparse vs Dense Retrieval: A Survey".into() });
    assert_eq!(field(&f, "date").value, FieldValue::Text { value: "2027-02-14".into() });
    assert_eq!(field(&f, "author").value, FieldValue::Text { value: "Lena Hoffmann".into() });
    let parts: Vec<_> = f.front_matter.iter().map(|r| (r.key.as_str(), r.enabled)).collect();
    assert_eq!(
        parts,
        [
            ("abstract", true),
            ("toc", true),
            ("list-of-figures", false),
            ("list-of-tables", false),
            ("acknowledgements", false),
            ("bibliography", true),
            ("appendix", false),
            ("declaration", true),
        ]
    );
    assert_eq!(f.typography.body_font, "Libertinus Serif");
    assert_eq!(f.typography.body_size, 11.0);
    assert_eq!(f.typography.citation_style, "authoryear");
    assert_eq!(f.typography.citation_styles.iter().find(|s| s.id == "authoryear").unwrap().label, "Author and year");
    // A value with a backslash is shown as code; no macro is invented.
    assert!(field(&f, "supervisor").value == FieldValue::None);
    let latex = f.latex.unwrap();
    assert_eq!(latex.spec.compiler, LatexCompiler::Lualatex);
    assert_eq!(latex.spec.bibliography, tw_core::project::BibTool::Biber);
    assert_eq!(latex.version, "tex-2026");
    assert!(latex.versions.contains(&"tex-2026".to_string()));
}

#[tokio::test]
async fn field_edits_patch_only_the_value_and_escape() {
    let d = project("latex-thesis", Some("master"), ProjectKind::MastersThesis);
    let before = read(&d.root, "settings.tex");
    let f = set_field(&d.state, d.id, "title", FieldValue::Text { value: "New & Better".into() }).await.unwrap();
    flush(&d).await;
    let after = read(&d.root, "settings.tex");
    assert_eq!(after, before.replace("Sparse vs Dense Retrieval: A Survey", "New \\& Better"));
    assert!(after.contains("% Title page"));
    assert!(after.contains("% Document parts"));
    assert_eq!(field(&f, "title").value, FieldValue::Text { value: "New & Better".into() });
    // Date and author stay plain.
    let before = after;
    set_field(&d.state, d.id, "date", FieldValue::Date { value: "2028-03-01".into() }).await.unwrap();
    flush(&d).await;
    assert_eq!(read(&d.root, "settings.tex"), before.replace("2027-02-14", "2028-03-01"));
}

#[tokio::test]
async fn document_parts_toggle_and_reorder() {
    let d = project("latex-thesis", Some("master"), ProjectKind::MastersThesis);
    let before = read(&d.root, "settings.tex");
    let f = get(&d.state, d.id).await.unwrap();
    let mut rows: Vec<FrontMatterUpdate> = f
        .front_matter
        .iter()
        .map(|r| FrontMatterUpdate {
            key: r.key.clone(),
            side: r.side,
            enabled: r.enabled,
            languages: None,
            depth: None,
        })
        .collect();
    rows.iter_mut().find(|r| r.key == "list-of-tables").unwrap().enabled = true;
    // Move the declaration before the main text, last.
    let declaration = rows.iter_mut().find(|r| r.key == "declaration").unwrap();
    declaration.side = PartSide::Before;
    let mut ordered: Vec<FrontMatterUpdate> = rows.iter().filter(|r| r.side == PartSide::Before).cloned().collect();
    ordered.extend(rows.iter().filter(|r| r.side == PartSide::After).cloned());
    let f = set_front_matter(&d.state, d.id, ordered).await.unwrap();
    flush(&d).await;
    let after = read(&d.root, "settings.tex");
    assert!(after.contains("\\twset{part-list-of-tables}{true}"));
    assert!(after.contains("\\twset{part-declaration}{true}"));
    assert!(
        after.contains(
            "\\twset{parts-before}{abstract,toc,list-of-figures,list-of-tables,acknowledgements,declaration}"
        )
    );
    assert!(after.contains("\\twset{parts-after}{bibliography,appendix}"));
    // Everything outside the changed macros is untouched.
    assert_eq!(after.lines().count(), before.lines().count());
    assert!(f.front_matter.iter().any(|r| r.key == "declaration" && r.side == PartSide::Before));
}

#[tokio::test]
async fn typography_patches_the_three_macros() {
    let d = project("latex-thesis", Some("master"), ProjectKind::MastersThesis);
    let f = set_typography(&d.state, d.id, Some("Latin Modern Roman".into()), Some(12.0), Some("numeric".into()))
        .await
        .unwrap();
    assert_eq!(f.typography.body_font, "Latin Modern Roman");
    assert_eq!(f.typography.body_size, 12.0);
    assert_eq!(f.typography.citation_style, "numeric");
    flush(&d).await;
    let settings = read(&d.root, "settings.tex");
    assert!(settings.contains("\\twset{body-font}{Latin Modern Roman}"));
    assert!(settings.contains("\\twset{body-size}{12}"));
    assert!(settings.contains("\\twset{citation-style}{numeric}"));
}

#[tokio::test]
async fn citation_context_reads_the_latex_thesis_style_file() {
    let d = project("latex-thesis", Some("master"), ProjectKind::MastersThesis);
    let c = crate::services::citation_context::context(&d.state, d.id, "chapters/01-introduction.tex").await.unwrap();
    assert_eq!(c.syntax, tw_core::citation::CiteSyntax::Latex);
    assert_eq!(c.bib_package, Some(tw_core::citation::BibPackage::Biblatex));
    assert!(c.csquotes, "twthesis.sty loads csquotes");
    assert_eq!(c.style, "authoryear");
    assert_eq!(c.page_wording, tw_core::citation::PageWording::Bare);
    assert_eq!(c.language, "en");
    let f = set_typography(&d.state, d.id, None, None, Some("numeric".into())).await.unwrap();
    assert_eq!(f.typography.citation_style, "numeric");
    let c = crate::services::citation_context::context(&d.state, d.id, "chapters/01-introduction.tex").await.unwrap();
    assert_eq!(c.style, "numeric");
}

#[tokio::test]
async fn document_settings_offers_every_latex_style_in_order() {
    let d = project("latex-thesis", Some("master"), ProjectKind::MastersThesis);
    let f = get(&d.state, d.id).await.unwrap();
    let ids: Vec<&str> = f.typography.citation_styles.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(
        ids,
        ["apa", "ieee", "chicago-author-date", "chicago-notes", "mla", "authoryear", "numeric", "alphabetic"]
    );
}

#[tokio::test]
async fn latex_projects_do_not_offer_template_switching() {
    let d = project("latex-thesis", Some("master"), ProjectKind::MastersThesis);
    assert!(template_options(&d.state, d.id).await.unwrap().is_empty());
    assert!(switch_template(&d.state, d.id, "latex-blank", None, false).await.is_err());
}

#[tokio::test]
async fn paper_template_edits_standard_macros_in_the_main_file() {
    let d = project("acl-paper", None, ProjectKind::Paper);
    let f = get(&d.state, d.id).await.unwrap();
    assert_eq!(f.path, "main.tex");
    assert_eq!(field(&f, "title").value, FieldValue::Text { value: "Sparse vs Dense Retrieval: A Survey".into() });
    let before = read(&d.root, "main.tex");
    let f = set_field(&d.state, d.id, "title", FieldValue::Text { value: "A Shorter Title".into() }).await.unwrap();
    flush(&d).await;
    assert_eq!(
        read(&d.root, "main.tex"),
        before.replace("\\title{Sparse vs Dense Retrieval: A Survey}", "\\title{A Shorter Title}")
    );
    assert_eq!(field(&f, "title").value, FieldValue::Text { value: "A Shorter Title".into() });
    let spec: LatexSpec = f.latex.unwrap().spec;
    assert_eq!(spec.compiler, LatexCompiler::Pdflatex);
}

const DEMO_MAIN: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/demo/projects/sparse-vs-dense-retrieval/main.tex"
));

/// The demo seminar paper: a foreign LaTeX folder (no `settings.tex`).
fn seminar() -> Demo {
    let d = project("latex-blank", None, ProjectKind::SeminarReport);
    std::fs::write(d.root.join("main.tex"), DEMO_MAIN).unwrap();
    d
}

fn rows_of(f: &FrontMatterForm) -> Vec<FrontMatterUpdate> {
    f.front_matter
        .iter()
        .map(|r| FrontMatterUpdate {
            key: r.key.clone(),
            side: r.side,
            enabled: r.enabled,
            languages: None,
            depth: r.depth.as_ref().map(|d| d.value),
        })
        .collect()
}

#[tokio::test]
async fn foreign_seminar_fields_are_plain_text() {
    let d = seminar();
    let f = get(&d.state, d.id).await.unwrap();
    assert_eq!(f.path, "main.tex");
    assert_eq!(f.template.name, "Own template · article");
    assert_eq!(field(&f, "title").value, FieldValue::Text { value: "Sparse vs. Dense Retrieval: A Survey".into() });
    assert_eq!(field(&f, "author").value, FieldValue::Text { value: "Lena Hoffmann\nUniversity of Münster".into() });
    assert_eq!(
        field(&f, "date").value,
        FieldValue::Text { value: "Seminar on Information Retrieval\nWinter 2026/27".into() }
    );
    assert!(field(&f, "author").multiline && field(&f, "date").multiline);
    assert_eq!(field(&f, "date").kind, FieldKind::Text, "a two-line \\date is free text, not a calendar date");
    assert!(field(&f, "title").from.is_some());

    let f = set_field(&d.state, d.id, "title", FieldValue::Text { value: "Retrieval & Generation, 100% Ready".into() })
        .await
        .unwrap();
    flush(&d).await;
    let main = read(&d.root, "main.tex");
    assert!(main.contains(r"\title{Retrieval \& Generation, 100\% Ready}"));
    // Author text stays two lines, accents as UTF-8.
    set_field(&d.state, d.id, "author", FieldValue::Text { value: "Lena Hoffmann\nUniversity of Münster".into() })
        .await
        .unwrap();
    flush(&d).await;
    let main = read(&d.root, "main.tex");
    assert!(main.contains("\\author{Lena Hoffmann\\\\University of Münster}"), "{main}");
    assert_eq!(field(&f, "title").value, FieldValue::Text { value: "Retrieval & Generation, 100% Ready".into() });
}

#[tokio::test]
async fn foreign_parts_are_detected_and_toggle_round_trips() {
    let d = seminar();
    let f = get(&d.state, d.id).await.unwrap();
    let parts: Vec<_> = f.front_matter.iter().map(|r| (r.key.as_str(), r.enabled, r.movable)).collect();
    assert_eq!(
        parts,
        [
            ("abstract", true, true),
            ("toc", true, true),
            ("list-of-figures", false, false),
            ("list-of-tables", false, false),
            ("appendix", true, true),
            ("bibliography", true, true),
        ]
    );
    assert!(f.front_matter[0].side == PartSide::Before);
    assert!(f.front_matter[3].side == PartSide::Before, "missing lists are offered before the main text");
    assert!(f.front_matter[4].side == PartSide::After);
    assert!(f.front_matter[1].depth.is_none());

    let before = read(&d.root, "main.tex");
    let mut rows = rows_of(&f);
    rows.iter_mut().find(|r| r.key == "abstract").unwrap().enabled = false;
    let after = set_front_matter(&d.state, d.id, rows.clone()).await.unwrap();
    flush(&d).await;
    let off = read(&d.root, "main.tex");
    assert!(off.contains("% \\begin{abstract}"));
    assert!(off.contains("% \\end{abstract}"));
    assert!(off.contains("\\tableofcontents"));
    assert!(!after.front_matter.iter().find(|r| r.key == "abstract").unwrap().enabled);

    rows.iter_mut().find(|r| r.key == "abstract").unwrap().enabled = true;
    set_front_matter(&d.state, d.id, rows.clone()).await.unwrap();
    flush(&d).await;
    assert_eq!(read(&d.root, "main.tex"), before);

    // A part the document lacks is inserted when switched on.
    rows.iter_mut().find(|r| r.key == "list-of-figures").unwrap().enabled = true;
    let on = set_front_matter(&d.state, d.id, rows).await.unwrap();
    flush(&d).await;
    let main = read(&d.root, "main.tex");
    assert!(main.contains("\\tableofcontents\n\n\\listoffigures\n"), "{main}");
    assert!(on.front_matter.iter().find(|r| r.key == "list-of-figures").unwrap().enabled);
}

#[tokio::test]
async fn foreign_parts_move_in_the_main_file() {
    let d = seminar();
    let f = get(&d.state, d.id).await.unwrap();
    let before = read(&d.root, "main.tex");
    let mut rows = rows_of(&f);
    // Contents above the abstract, bibliography above the appendix.
    let order = ["toc", "abstract", "list-of-figures", "list-of-tables", "bibliography", "appendix"];
    rows.sort_by_key(|r| order.iter().position(|k| *k == r.key).unwrap());
    let moved = set_front_matter(&d.state, d.id, rows).await.unwrap();
    flush(&d).await;
    let keys: Vec<_> = moved.front_matter.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys, order);
    let main = read(&d.root, "main.tex");
    let at = |needle: &str| main.find(needle).unwrap_or_else(|| panic!("{needle} in {main}"));
    assert!(at("\\tableofcontents") < at("\\begin{abstract}"));
    assert!(at("\\printbibliography") < at("\\appendix"));
    assert!(at("\\appendix") < at("\\input{chapters/06-appendix}"), "the appendix keeps its files");

    // Across the main text: the abstract after it, the bibliography before it.
    let mut rows = rows_of(&moved);
    for r in &mut rows {
        match r.key.as_str() {
            "abstract" => r.side = PartSide::After,
            "bibliography" => r.side = PartSide::Before,
            _ => {}
        }
    }
    let order = ["toc", "bibliography", "list-of-figures", "list-of-tables", "appendix", "abstract"];
    rows.sort_by_key(|r| order.iter().position(|k| *k == r.key).unwrap());
    let crossed = set_front_matter(&d.state, d.id, rows).await.unwrap();
    flush(&d).await;
    let side = |k: &str| crossed.front_matter.iter().find(|r| r.key == k).unwrap().side;
    assert!(side("abstract") == PartSide::After && side("bibliography") == PartSide::Before);
    assert!(crossed.front_matter.iter().find(|r| r.key == "appendix").unwrap().placement == PartPlacement::After);
    let main = read(&d.root, "main.tex");
    let at = |needle: &str| main.find(needle).unwrap_or_else(|| panic!("{needle} in {main}"));
    assert!(at("\\printbibliography") < at("\\input{chapters/01"));
    assert!(at("\\begin{abstract}") > at("\\input{chapters/06-appendix}"));

    // And back: the file is as it was, apart from blank lines between parts.
    let squash = |t: &str| t.split('\n').filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\n");
    set_front_matter(&d.state, d.id, rows_of(&f)).await.unwrap();
    flush(&d).await;
    assert_eq!(squash(&read(&d.root, "main.tex")), squash(&before));
}

#[tokio::test]
async fn foreign_typography_reads_and_patches_the_preamble() {
    let d = seminar();
    let f = get(&d.state, d.id).await.unwrap();
    assert_eq!(f.typography.body_font, "Latin Modern Roman");
    assert_eq!(f.typography.body_size, 11.0);
    assert_eq!(f.typography.citation_style, "numeric");
    assert!(f.typography.font_options.contains(&"Palatino".to_string()));
    assert_eq!(f.typography.size_options, [10.0, 11.0, 12.0]);

    let f =
        set_typography(&d.state, d.id, Some("Palatino".into()), Some(12.0), Some("authoryear".into())).await.unwrap();
    assert_eq!(f.typography.body_font, "Palatino");
    assert_eq!(f.typography.body_size, 12.0);
    assert_eq!(f.typography.citation_style, "authoryear");
    flush(&d).await;
    let main = read(&d.root, "main.tex");
    assert!(main.contains("\\documentclass[12pt,a4paper]{article}"));
    assert!(main.contains("\\usepackage{newpxtext}"));
    assert!(!main.contains("\\usepackage{lmodern}"));
    assert!(main.contains("style=authoryear"));
    assert_eq!(main.matches("\\usepackage[T1]{fontenc}").count(), 1);
}

#[tokio::test]
async fn chicago_biblatex_style_name_maps_to_the_picker_id() {
    let d = project("latex-thesis", Some("master"), ProjectKind::MastersThesis);
    crate::services::latex::tests::install_stand_in_tex(&d.state);
    let f = set_typography(&d.state, d.id, None, None, Some("chicago-author-date".into())).await.unwrap();
    assert_eq!(f.typography.citation_style, "chicago-author-date");
    let row = f.typography.citation_styles.iter().find(|s| s.id == "chicago-author-date").unwrap();
    assert_eq!(row.label, "Chicago author-date");
    assert_eq!(f.typography.citation_styles.iter().filter(|s| s.id == "chicago-authordate").count(), 0);

    let d = seminar();
    crate::services::latex::tests::install_stand_in_tex(&d.state);
    crate::services::citation_style::set_style(&d.state, d.id, "chicago-author-date").await.unwrap();
    let f = get(&d.state, d.id).await.unwrap();
    assert_eq!(f.typography.citation_style, "chicago-author-date");
    assert_eq!(f.typography.citation_styles.iter().filter(|s| s.id == "chicago-authordate").count(), 0);
}

#[tokio::test]
async fn outline_lists_the_abstract_of_the_latex_thesis_and_foreign_docs() {
    let thesis = project("latex-thesis", Some("master"), ProjectKind::MastersThesis);
    let session = thesis.state.write.get(&thesis.state, thesis.id).unwrap();
    let outline = session.outline().await.unwrap();
    let abstract_part = outline.parts_before.iter().find(|p| p.key == "abstract").unwrap();
    assert_eq!(abstract_part.files[0].path, "abstract.tex");
    assert_eq!(abstract_part.files[0].offset, None);

    let seminar = seminar();
    let session = seminar.state.write.get(&seminar.state, seminar.id).unwrap();
    let outline = session.outline().await.unwrap();
    let abstract_part = outline.parts_before.iter().find(|p| p.key == "abstract").unwrap();
    assert_eq!(abstract_part.files[0].path, "main.tex");
    assert!(abstract_part.files[0].offset.unwrap() > 0);
}

#[tokio::test]
async fn foreign_template_falls_back_to_blank_for_imported_folders() {
    let d = seminar();
    let mut manifest = tw_core::project::read_manifest(&d.root).unwrap();
    manifest.template.id = "custom".into();
    manifest.template.version = "0".into();
    tw_core::fsutil::write_toml_atomic(&d.root.join(MANIFEST_FILE), &manifest).unwrap();
    let f = get(&d.state, d.id).await.unwrap();
    assert_eq!(f.template.name, "Own template · article");
}

#[tokio::test]
async fn latex_set_typography_copies_font_file_and_writes_path_keys() {
    let d = project("latex-thesis", Some("master"), ProjectKind::MastersThesis);
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fonts/TWTestSerif-Regular.ttf");
    let f = set_typography(
        &d.state,
        d.id,
        Some(fixture.to_string_lossy().into_owned()),
        Some(11.5),
        Some("authoryear".into()),
    )
    .await
    .unwrap();
    assert_eq!(f.typography.body_font, "TW Test Serif");
    assert_eq!(f.typography.body_size, 11.5);
    assert_eq!(f.typography.citation_style, "authoryear");
    assert!(d.root.join("fonts/TW-Test-Serif-Regular.ttf").is_file());
    flush(&d).await;
    let settings = read(&d.root, "settings.tex");
    assert!(settings.contains("\\twset{body-font-family}{TW Test Serif}"), "{settings}");
    assert!(settings.contains("\\twset{body-font}{}"), "{settings}");
    assert!(settings.contains("\\twset{body-font-regular}{TW-Test-Serif-Regular.ttf}"), "{settings}");
    assert!(settings.contains("\\setmainfont{TW-Test-Serif-Regular.ttf}[Path=./fonts/"), "{settings}");
    assert!(settings.contains("BoldFont=TW-Test-Serif-Bold.ttf"), "{settings}");
    assert!(settings.contains("\\twset{body-size}{11.5}"), "{settings}");
    // Reading the form reports 11.5 (not the old 11 default).
    let again = get(&d.state, d.id).await.unwrap();
    assert_eq!(again.typography.body_size, 11.5);
    assert_eq!(again.typography.body_font, "TW Test Serif");
    // A bad file changes nothing.
    let before = read(&d.root, "settings.tex");
    let bad = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fonts/TWRestricted-Regular.ttf");
    let err = set_typography(&d.state, d.id, Some(bad.to_string_lossy().into_owned()), None, None).await.unwrap_err();
    assert_eq!(err.kind, tw_core::ErrorKind::Invalid);
    assert_eq!(read(&d.root, "settings.tex"), before);

    // Back to a bundled/template font: the project block and face keys are gone.
    let f = set_typography(&d.state, d.id, Some("Libertinus Serif".into()), None, None).await.unwrap();
    assert_eq!(f.typography.body_font, "Libertinus Serif");
    flush(&d).await;
    let settings = read(&d.root, "settings.tex");
    assert!(settings.contains("\\twset{body-font}{Libertinus Serif}"), "{settings}");
    assert!(!settings.contains("tw-project-font-start"), "{settings}");
    assert!(!settings.contains("\\twset{body-font-regular}{TW"), "{settings}");
}

#[tokio::test]
async fn latex_set_typography_refuses_variable_fonts() {
    let d = project("latex-thesis", Some("master"), ProjectKind::MastersThesis);
    let before = read(&d.root, "settings.tex");
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fonts/TWTestMovable-Regular.ttf");
    let err =
        set_typography(&d.state, d.id, Some(fixture.to_string_lossy().into_owned()), None, None).await.unwrap_err();
    assert_eq!(err.kind, tw_core::ErrorKind::Invalid);
    assert_eq!(
        err.message,
        "This is a variable font. LaTeX can't use its bold and italic; choose a font with separate files."
    );
    assert_eq!(read(&d.root, "settings.tex"), before);
    assert!(!d.root.join("fonts").exists());
}

#[tokio::test]
async fn publisher_templates_lock_their_citation_style() {
    for (template, fixed) in [("acl-paper", "plainnat"), ("ieee-conference", "ieee")] {
        let d = project(template, None, ProjectKind::Paper);
        let f = get(&d.state, d.id).await.unwrap();
        assert!(f.typography.set_by_template, "{template}");
        assert_eq!(f.typography.citation_style, fixed, "{template}");
        let style = crate::services::citation_style::document_style(&d.state, d.id).await.unwrap();
        assert!(style.set_by_template, "{template}");
        assert_eq!(style.id, fixed, "{template}");
        assert_eq!(style.name, if template == "acl-paper" { "ACL" } else { "IEEE" }, "{template}");
        let before = read(&d.root, "main.tex");
        let err = crate::services::citation_style::set_style(&d.state, d.id, "apa").await.unwrap_err();
        assert!(err.message.contains("sets the citation style"), "{}", err.message);
        assert_eq!(read(&d.root, "main.tex"), before, "{template}");
        let picker = crate::services::citation_style::picker(&d.state, d.id).await.unwrap();
        assert!(picker.set_by_template, "{template}");
        assert_eq!(picker.current, fixed, "{template}");
        let current = picker.styles.iter().find(|s| s.current).unwrap();
        assert_eq!(current.name, if template == "acl-paper" { "ACL" } else { "IEEE" }, "{template}");
        assert_ne!(current.name, "plainnat", "{template}");
        assert!(picker.styles.iter().all(|s| s.set_by_template), "{template}");
        assert_eq!(picker.styles.iter().filter(|s| s.current).count(), 1, "{template}");
        assert!(picker.own_files.is_empty(), "{template}");
    }
}
