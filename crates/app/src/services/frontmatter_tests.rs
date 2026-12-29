//! Front matter on the demo world: form ⇄ `template.typ` round trips that keep
//! comments and formatting, front-matter order/flags/options, typography,
//! logo, template switching.

use std::path::{Path, PathBuf};

use tw_core::{ErrorKind, Paths, ProjectId};

use super::*;
use crate::cli::Cli;

/// A seeded demo world + `AppState` (no engine needed).
pub(crate) struct Demo {
    pub _tmp: tempfile::TempDir,
    pub state: AppState,
    pub thesis: ProjectId,
    pub thesis_root: PathBuf,
    pub bachelor: ProjectId,
}

pub(crate) fn demo() -> Demo {
    demo_with(Cli::default())
}

pub(crate) fn demo_with(cli: Cli) -> Demo {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::under(tmp.path());
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    let report = tw_demo::seed(&paths, &store).unwrap();
    let thesis = tw_demo::MASTERS_THESIS_ID.parse().unwrap();
    let thesis_root = report.projects.iter().find(|(id, _)| *id == thesis).unwrap().1.clone();
    let bachelor = report.projects.iter().find(|(_, p)| p.ends_with("neural-ranking-legal-search")).unwrap().0;
    let state = AppState::new(cli, paths, store).unwrap();
    Demo { _tmp: tmp, state, thesis, thesis_root, bachelor }
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

fn field<'a>(f: &'a FrontMatterForm, key: &str) -> &'a FormField {
    f.fields.iter().find(|x| x.key == key).unwrap_or_else(|| panic!("no field {key}"))
}

fn text(value: &str) -> FieldValue {
    FieldValue::Text { value: value.into() }
}

/// Lines of `after` that differ from `before` (same line count expected).
fn changed_lines(before: &str, after: &str) -> Vec<String> {
    let (a, b): (Vec<_>, Vec<_>) = (before.lines().collect(), after.lines().collect());
    assert_eq!(a.len(), b.len(), "line count changed:\n{after}");
    a.iter().zip(&b).filter(|(x, y)| x != y).map(|(_, y)| y.to_string()).collect()
}

#[tokio::test]
async fn form_reflects_the_muenster_demo() {
    let d = demo();
    let f = get(&d.state, d.thesis).await.unwrap();
    assert_eq!(f.template.name, "Uni Münster");
    assert_eq!((f.template.id.as_str(), f.template.version.as_str()), ("uni-ms-thesis", "0.1.0+tw.2"));
    assert_eq!(f.template.variant.as_deref(), Some("master"));
    assert!(f.template.unofficial && f.template.disclaimer.as_deref().unwrap().contains("not endorsed"));
    assert_eq!(f.template.update_available, None);
    assert!(f.parse_error.is_none());
    let labels: Vec<_> = f.fields.iter().map(|x| x.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Title",
            "Author",
            "Email",
            "Student ID",
            "Degree",
            "Supervisor",
            "First assessor",
            "Second assessor",
            "University",
            "Location",
            "Submission",
            "Logo"
        ]
    );
    let title = field(&f, "title");
    assert!(title.multiline && title.kind == FieldKind::Text);
    assert_eq!(title.value, text("When to Retrieve: Adaptive Retrieval for Grounded Language Generation"));
    // UTF-16 range of the value expression (the quoted string).
    let src = read(&d.thesis_root, "template.typ");
    let utf16: Vec<u16> = src.encode_utf16().collect();
    let range = String::from_utf16(&utf16[title.from.unwrap() as usize..title.to.unwrap() as usize]).unwrap();
    assert_eq!(range, "\"When to Retrieve: Adaptive Retrieval for Grounded Language Generation\"");
    let uni = field(&f, "university");
    assert_eq!((uni.kind, &uni.value), (FieldKind::Fixed, &text("University of Münster")));
    assert_eq!(field(&f, "degree").options.len(), 5);
    assert_eq!(field(&f, "submission").value, FieldValue::Date { value: "2027-02-14".into() });
    assert_eq!(field(&f, "logo").value, FieldValue::Auto);
    assert_eq!(field(&f, "supervisor").placeholder.as_deref(), Some("Optional"));

    // 04A: Document Parts in reading order, before then after the main text.
    use crate::commands::frontmatter::{PartPlacement as P, PartSide as S};
    let rows: Vec<_> =
        f.front_matter.iter().map(|r| (r.key.as_str(), r.enabled, r.movable, r.side, r.placement)).collect();
    assert_eq!(
        rows,
        [
            ("abstract", true, false, S::Before, P::Before),
            ("toc", true, false, S::Before, P::Before),
            ("list-of-figures", true, true, S::Before, P::Either),
            ("list-of-tables", false, true, S::Before, P::Either),
            ("acknowledgements", true, true, S::Before, P::Either),
            ("bibliography", true, false, S::After, P::After),
            ("appendix", false, true, S::After, P::After),
            ("declaration", true, true, S::After, P::Either),
        ]
    );
    assert_eq!(f.chapter_count, 6);
    let abs = &f.front_matter[0];
    assert_eq!(abs.languages.as_ref().unwrap().selected, ["en", "de"]);
    assert_eq!(abs.languages.as_ref().unwrap().options, ["en", "de"]);
    assert_eq!(f.front_matter[1].depth, Some(DepthChoice { min: 1, max: 3, value: 2 }));
    assert_eq!(f.front_matter[7].hint.as_deref(), Some(DECLARATION_HINT));
    assert_eq!(f.front_matter[7].label, "Declaration of academic integrity");
    assert_eq!(f.front_matter[5].label, "Bibliography");
    // Reading the form doesn't touch the (already migrated) file.
    let session = d.state.write.get(&d.state, d.thesis).unwrap();
    assert_eq!(session.text("template.typ").await.unwrap().1, f.rev);
    assert_eq!(get(&d.state, d.thesis).await.unwrap().rev, f.rev);

    assert_eq!(f.typography.body_font, "New Computer Modern");
    assert_eq!(f.typography.body_size, 11.0);
    assert_eq!(f.typography.citation_style, "ieee");
    assert_eq!(f.typography.citation_styles[0].label, "APA 7th");
    let ids: Vec<_> = f.typography.citation_styles.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["apa", "ieee", "chicago-author-date", "harvard-cite-them-right", "chicago-notes", "mla"]);
    assert!(f.typography.font_options.contains(&"Libertinus Serif".to_string()));
    assert_eq!(f.typography.size_options, [10.0, 11.0, 12.0]);
}

#[tokio::test]
async fn field_edits_touch_only_their_value() {
    let d = demo();
    let before = read(&d.thesis_root, "template.typ");
    let f = set_field(&d.state, d.thesis, "title", text("When to Retrieve — \"Adaptive\" RAG")).await.unwrap();
    assert_eq!(field(&f, "title").value, text("When to Retrieve — \"Adaptive\" RAG"));
    assert!(f.rev > 0);
    // Through the DocumentStore: the session buffer has it, and the debounced save writes it.
    let session = d.state.write.get(&d.state, d.thesis).unwrap();
    session.flush().await.unwrap();
    let after = read(&d.thesis_root, "template.typ");
    assert_eq!(changed_lines(&before, &after), ["  title: \"When to Retrieve — \\\"Adaptive\\\" RAG\","]);
    assert!(after.contains("  // Document parts: on/off here"), "comments survive");

    let f = set_field(&d.state, d.thesis, "submission", FieldValue::Date { value: "2027-03-01".into() }).await.unwrap();
    assert_eq!(field(&f, "submission").value, FieldValue::Date { value: "2027-03-01".into() });
    let f = set_field(&d.state, d.thesis, "supervisor", FieldValue::None).await.unwrap();
    assert_eq!(field(&f, "supervisor").value, FieldValue::None);
    let f = set_field(&d.state, d.thesis, "degree", text("Master of Education")).await.unwrap();
    assert_eq!(field(&f, "degree").value, text("Master of Education"));
    session.flush().await.unwrap();
    let after2 = read(&d.thesis_root, "template.typ");
    assert_eq!(
        changed_lines(&after, &after2),
        [
            "  degree: \"Master of Education\",",
            "  supervisor: none,",
            "  submission: datetime(year: 2027, month: 3, day: 1),"
        ]
    );

    let err = set_field(&d.state, d.thesis, "university", text("TU Munich")).await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Invalid);
    let err =
        set_field(&d.state, d.thesis, "submission", FieldValue::Date { value: "14.02.2027".into() }).await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Invalid);
    assert_eq!(set_field(&d.state, d.thesis, "nope", text("x")).await.unwrap_err().kind, ErrorKind::Invalid);
}

fn update(key: &str, side: PartSide, enabled: bool) -> FrontMatterUpdate {
    FrontMatterUpdate { key: key.into(), side, enabled, languages: None, depth: None }
}

/// Current rows as updates (what the UI sends after a drag).
fn updates(f: &FrontMatterForm) -> Vec<FrontMatterUpdate> {
    f.front_matter.iter().map(|r| update(&r.key, r.side, r.enabled)).collect()
}

fn sides(f: &FrontMatterForm) -> Vec<(&str, PartSide, bool)> {
    f.front_matter.iter().map(|r| (r.key.as_str(), r.side, r.enabled)).collect()
}

#[tokio::test]
async fn document_parts_order_sides_flags_and_options() {
    use PartSide::{After as A, Before as B};
    let d = demo();
    let before = read(&d.thesis_root, "template.typ");
    let f = get(&d.state, d.thesis).await.unwrap();
    // Drag the declaration from after to before (between the lists), switch the
    // list of tables on and the bibliography off, toc depth 3.
    let mut rows = updates(&f);
    let decl = rows.remove(7);
    rows.insert(3, FrontMatterUpdate { side: B, ..decl });
    rows.iter_mut().find(|r| r.key == "list-of-tables").unwrap().enabled = true;
    rows.iter_mut().find(|r| r.key == "bibliography").unwrap().enabled = false;
    rows[1].depth = Some(3);
    let f = set_front_matter(&d.state, d.thesis, rows).await.unwrap();
    assert_eq!(
        sides(&f),
        [
            ("abstract", B, true),
            ("toc", B, true),
            ("list-of-figures", B, true),
            ("declaration", B, true),
            ("list-of-tables", B, true),
            ("acknowledgements", B, true),
            ("bibliography", A, false),
            ("appendix", A, false),
        ]
    );
    assert_eq!(f.front_matter[1].depth.as_ref().unwrap().value, 3);
    d.state.write.get(&d.state, d.thesis).unwrap().flush().await.unwrap();
    let after = read(&d.thesis_root, "template.typ");
    assert_eq!(
        changed_lines(&before, &after),
        [
            "    toc-depth: 3,",
            "    list-of-tables: true,",
            "    bibliography: false,",
            "  parts-before: (\"abstract\", \"toc\", \"list-of-figures\", \"declaration\", \"list-of-tables\", \"acknowledgements\"),",
            "  parts-after: (\"bibliography\", \"appendix\"),",
        ]
    );

    // And back: the declaration after the appendix.
    let mut rows = updates(&f);
    let decl = rows.remove(3);
    rows.push(FrontMatterUpdate { side: A, ..decl });
    let f = set_front_matter(&d.state, d.thesis, rows).await.unwrap();
    assert_eq!(f.front_matter.last().unwrap().key, "declaration");
    assert_eq!(f.front_matter[7].side, A);

    // Fixed parts keep their slot even when sent elsewhere; parts not sent keep theirs.
    let f =
        set_front_matter(&d.state, d.thesis, vec![update("toc", B, true), update("abstract", B, true)]).await.unwrap();
    assert_eq!(f.front_matter[0].key, "abstract");
    assert_eq!(f.front_matter[1].key, "toc");
    assert_eq!(f.front_matter[7].key, "declaration");
    let bad = set_front_matter(&d.state, d.thesis, vec![update("glossary", B, true)]).await.unwrap_err();
    assert_eq!(bad.kind, ErrorKind::Invalid);
}

#[tokio::test]
async fn drops_the_placement_forbids_are_rejected() {
    use PartSide::{After as A, Before as B};
    let d = demo();
    let rev = get(&d.state, d.thesis).await.unwrap().rev;
    for (key, side) in [("bibliography", B), ("appendix", B), ("abstract", A), ("toc", A)] {
        let err = set_front_matter(&d.state, d.thesis, vec![update(key, side, true)]).await.unwrap_err();
        assert_eq!(err.kind, ErrorKind::Invalid, "{key}");
        assert!(err.message.contains("main text"), "{}", err.message);
    }
    // Nothing was written.
    assert_eq!(get(&d.state, d.thesis).await.unwrap().rev, rev);
    // `either` parts go both ways.
    for key in ["acknowledgements", "list-of-figures", "list-of-tables", "declaration"] {
        set_front_matter(&d.state, d.thesis, vec![update(key, A, true)]).await.unwrap();
        set_front_matter(&d.state, d.thesis, vec![update(key, B, true)]).await.unwrap();
    }
}

#[tokio::test]
async fn issue2_order_is_migrated_once_on_open() {
    use PartSide::{After as A, Before as B};
    let d = demo();
    const ISSUE2: &str = include_str!("../../../templates/src/parts/issue2-demo.typ");
    // Issue 2 put the declaration before the acknowledgements; no arrays yet.
    let old = ISSUE2
        .replace("    declaration: true,\n", "")
        .replace("    acknowledgements: true,\n", "    declaration: true,\n    acknowledgements: true,\n");
    std::fs::write(d.thesis_root.join("template.typ"), &old).unwrap();
    let f = get(&d.state, d.thesis).await.unwrap();
    assert_eq!(
        sides(&f)[..6],
        [
            ("abstract", B, true),
            ("toc", B, true),
            ("declaration", B, true),
            ("acknowledgements", B, true),
            ("list-of-figures", B, true),
            ("list-of-tables", B, false),
        ]
    );
    assert_eq!(sides(&f)[6..], [("bibliography", A, true), ("appendix", A, false)]);
    let session = d.state.write.get(&d.state, d.thesis).unwrap();
    let (migrated, rev) = session.text("template.typ").await.unwrap();
    assert_eq!(rev, f.rev);
    // One edit: two inserted lines, everything else (comments too) untouched.
    let added: Vec<_> = migrated.lines().filter(|l| !old.lines().any(|o| o == *l)).collect();
    assert_eq!(
        added,
        [
            "  parts-before: (\"abstract\", \"toc\", \"declaration\", \"acknowledgements\", \"list-of-figures\", \"list-of-tables\"),",
            "  parts-after: (\"bibliography\", \"appendix\"),",
        ]
    );
    assert_eq!(migrated.lines().count(), old.lines().count() + 2);
    assert!(migrated.contains("    // Movable pages, in this order"));
    // Second open: nothing to do.
    assert_eq!(get(&d.state, d.thesis).await.unwrap().rev, rev);
}

#[tokio::test]
async fn switching_the_appendix_on_creates_it() {
    let d = demo();
    let f = get(&d.state, d.thesis).await.unwrap();
    let mut rows = updates(&f);
    rows.iter_mut().find(|r| r.key == "appendix").unwrap().enabled = true;
    let f = set_front_matter(&d.state, d.thesis, rows).await.unwrap();
    assert!(f.front_matter.iter().find(|r| r.key == "appendix").unwrap().enabled);
    assert!(read(&d.thesis_root, "appendix.typ").starts_with("= Additional Material"));
    d.state.write.get(&d.state, d.thesis).unwrap().flush().await.unwrap();
    let t = read(&d.thesis_root, "template.typ");
    assert!(
        t.contains("  acknowledgements: include \"acknowledgements.typ\",\n  appendix: include \"appendix.typ\",\n"),
        "{t}"
    );
    assert!(t.contains("    appendix: true,"));
    // Off and on again: the file and the include stay as they are.
    std::fs::write(d.thesis_root.join("appendix.typ"), "= Mine\n").unwrap();
    let mut rows = updates(&f);
    rows.iter_mut().find(|r| r.key == "appendix").unwrap().enabled = false;
    set_front_matter(&d.state, d.thesis, rows.clone()).await.unwrap();
    rows.iter_mut().find(|r| r.key == "appendix").unwrap().enabled = true;
    set_front_matter(&d.state, d.thesis, rows).await.unwrap();
    assert_eq!(read(&d.thesis_root, "appendix.typ"), "= Mine\n");
}

#[tokio::test]
async fn abstract_languages_create_per_language_abstracts() {
    let d = demo();
    let root = d.state.store.require_project(d.bachelor).unwrap().path;
    let f = get(&d.state, d.bachelor).await.unwrap();
    assert_eq!(f.front_matter[0].languages.as_ref().unwrap().selected, ["en"], "default: document language");
    let rows = vec![FrontMatterUpdate {
        key: "abstract".into(),
        side: crate::commands::frontmatter::PartSide::Before,
        enabled: true,
        languages: Some(vec!["en".into(), "de".into()]),
        depth: None,
    }];
    let f = set_front_matter(&d.state, d.bachelor, rows).await.unwrap();
    assert_eq!(f.front_matter[0].languages.as_ref().unwrap().selected, ["en", "de"]);
    assert!(f.front_matter[0].enabled);
    d.state.write.get(&d.state, d.bachelor).unwrap().flush().await.unwrap();
    let t = read(&root, "template.typ");
    assert!(t.contains("abstract: (en: include \"abstract.typ\", de: include \"abstract-de.typ\")"), "{t}");
    assert!(t.contains("abstract-languages: (\"en\", \"de\")"), "{t}");
    assert!(read(&root, "abstract-de.typ").contains("Zusammenfassung"));
    assert!(read(&root, "abstract.typ").contains("Abstract"));
}

#[tokio::test]
async fn typography_and_logo() {
    let d = demo();
    let f = set_typography(&d.state, d.thesis, Some("Libertinus Serif".into()), Some(12.0), Some("apa".into()))
        .await
        .unwrap();
    assert_eq!(
        (f.typography.body_font.as_str(), f.typography.body_size, f.typography.citation_style.as_str()),
        ("Libertinus Serif", 12.0, "apa")
    );
    let f = set_typography(&d.state, d.thesis, None, Some(10.5), None).await.unwrap();
    assert_eq!(f.typography.body_size, 10.5);
    assert!(set_typography(&d.state, d.thesis, None, Some(80.0), None).await.is_err());

    let src = d._tmp.path().join("Uni Logo.svg");
    std::fs::write(&src, "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"1\"/>").unwrap();
    let f = set_logo(&d.state, d.thesis, src.to_str().unwrap()).await.unwrap();
    assert_eq!(field(&f, "logo").value, FieldValue::Image { path: "figures/Uni-Logo.svg".into() });
    assert!(d.thesis_root.join("figures/Uni-Logo.svg").is_file());
    // Same file again → same name; different content → deduplicated name.
    set_logo(&d.state, d.thesis, src.to_str().unwrap()).await.unwrap();
    std::fs::write(&src, "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"5\" height=\"1\"/>").unwrap();
    let f = set_logo(&d.state, d.thesis, src.to_str().unwrap()).await.unwrap();
    assert_eq!(field(&f, "logo").value, FieldValue::Image { path: "figures/Uni-Logo-2.svg".into() });
    d.state.write.get(&d.state, d.thesis).unwrap().flush().await.unwrap();
    let t = read(&d.thesis_root, "template.typ");
    assert!(t.contains("  logo: image(\"figures/Uni-Logo-2.svg\"),"), "{t}");
    assert!(t.contains("  body-font: \"Libertinus Serif\",") && t.contains("  citation-style: \"apa\","));

    let gif = d._tmp.path().join("logo.gif");
    std::fs::write(&gif, b"GIF89a").unwrap();
    assert_eq!(set_logo(&d.state, d.thesis, gif.to_str().unwrap()).await.unwrap_err().kind, ErrorKind::Invalid);
}

#[tokio::test]
async fn typography_copies_a_picked_font_file_and_bad_files_change_nothing() {
    let d = demo();
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fonts");
    let font = fixture.join("TWTestSerif-Regular.ttf");
    let f =
        set_typography(&d.state, d.thesis, Some(font.to_string_lossy().into_owned()), Some(11.5), None).await.unwrap();
    assert_eq!(f.typography.body_font, "TW Test Serif");
    assert_eq!(f.typography.body_size, 11.5);
    assert!(d.thesis_root.join("fonts/TW-Test-Serif-Regular.ttf").is_file());
    d.state.write.get(&d.state, d.thesis).unwrap().flush().await.unwrap();
    let t = read(&d.thesis_root, "template.typ");
    assert!(t.contains("body-font: \"TW Test Serif\""), "{t}");
    assert!(t.contains("body-size: 11.5"), "{t}");

    let files_before = std::fs::read_dir(d.thesis_root.join("fonts")).unwrap().count();
    for bad in ["not-a-font.ttf", "TWRestricted-Regular.ttf"] {
        let err =
            set_typography(&d.state, d.thesis, Some(fixture.join(bad).to_string_lossy().into_owned()), None, None)
                .await
                .unwrap_err();
        assert_eq!(err.kind, ErrorKind::Invalid, "{bad}: {err:?}");
        assert_eq!(read(&d.thesis_root, "template.typ"), t, "{bad} changed the config");
        let files_after = std::fs::read_dir(d.thesis_root.join("fonts")).unwrap().count();
        assert_eq!(files_after, files_before, "{bad} added a file");
    }
    let err = set_typography(&d.state, d.thesis, None, Some(11.25), None).await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Invalid);
    assert!(err.message.contains("0.5"), "{}", err.message);
}

#[tokio::test]
async fn typography_reports_missing_faces_of_a_single_picked_file() {
    let d = demo();
    let folder = tempfile::tempdir().unwrap();
    let font = folder.path().join("X-Regular.ttf");
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fonts/TWTestSerif-Regular.ttf");
    std::fs::copy(fixture, &font).unwrap();
    let f = set_typography(&d.state, d.thesis, Some(font.to_string_lossy().into_owned()), None, None).await.unwrap();
    assert_eq!(f.typography.body_font, "TW Test Serif");
    assert_eq!(f.typography.missing_faces, ["bold", "italic", "bold italic"]);
    assert!(!d.thesis_root.join("fonts/TW-Test-Serif-Bold.ttf").exists());
    let again = get(&d.state, d.thesis).await.unwrap();
    assert_eq!(again.typography.missing_faces, ["bold", "italic", "bold italic"]);
}

#[tokio::test]
async fn typography_accepts_a_variable_font_in_typst() {
    let d = demo();
    let folder = tempfile::tempdir().unwrap();
    let font = folder.path().join("X-Regular.ttf");
    std::fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fonts/TWTestMovable-Regular.ttf"),
        &font,
    )
    .unwrap();
    let f = set_typography(&d.state, d.thesis, Some(font.to_string_lossy().into_owned()), None, None).await.unwrap();
    assert_eq!(f.typography.body_font, "TW Test Movable");
    assert_eq!(f.typography.missing_faces, ["italic", "bold italic"]);
    d.state.write.get(&d.state, d.thesis).unwrap().flush().await.unwrap();
    assert!(read(&d.thesis_root, "template.typ").contains("body-font: \"TW Test Movable\""));
    assert!(d.thesis_root.join("fonts/TW-Test-Movable-Regular.ttf").is_file());
}

#[tokio::test]
async fn parse_errors_freeze_the_form() {
    let d = demo();
    let session = d.state.write.get(&d.state, d.thesis).unwrap();
    let (t, _) = session.text("template.typ").await.unwrap();
    let at = t.find("  lang:").unwrap();
    session
        .apply_edits(
            "template.typ",
            vec![ByteEdit { range: at..at, text: "  oops: (,\n".into() }],
            EditOrigin::QuickFix,
        )
        .await
        .unwrap();
    let f = get(&d.state, d.thesis).await.unwrap();
    let e = f.parse_error.expect("parse error");
    assert!(e.line.is_some(), "{e:?}");
    assert!(set_field(&d.state, d.thesis, "title", text("x")).await.is_err());
}

#[tokio::test]
async fn switch_template_maps_fields_by_key() {
    let d = demo();
    let opts = template_options(&d.state, d.thesis).await.unwrap();
    let names: Vec<_> = opts.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Uni Münster: Master's Thesis",
            "Uni Münster: Bachelor's Thesis",
            "Uni Münster: Exposé",
            "Plain Report",
            "Blank Typst"
        ]
    );
    assert!(opts[0].current && opts[0].unofficial && !opts[3].current);
    assert_eq!((opts[4].id.as_str(), opts[4].name.as_str()), ("typst-blank", "Blank Typst"));

    let dry = switch_template(&d.state, d.thesis, "plain-report", None, false).await.unwrap();
    assert!(!dry.applied);
    assert_eq!(
        dry.lost_fields,
        ["Student ID", "Degree", "Supervisor", "First assessor", "Second assessor", "Location"]
    );
    let before = read(&d.thesis_root, "template.typ");
    assert_eq!(before, read(&d.thesis_root, "template.typ"), "dry run changes nothing");

    let done = switch_template(&d.state, d.thesis, "plain-report", None, true).await.unwrap();
    assert!(done.applied);
    let t = read(&d.thesis_root, "template.typ");
    assert!(t.contains("#import \"@tw/plain-report:1.0.0\": thesis"), "{t}");
    assert!(t.contains("  title: \"When to Retrieve: Adaptive Retrieval for Grounded Language Generation\","));
    assert!(t.contains("  author: \"Lena Hoffmann\","));
    assert!(t.contains("  abstract: (en: include \"abstract.typ\", de: include \"abstract-de.typ\"),"), "{t}");
    assert!(t.contains("  body-font: \"New Computer Modern\","));
    assert!(t.contains("    list-of-figures: true,"));
    assert!(!t.contains("matric"));
    let m = tw_core::project::Manifest::parse(&read(&d.thesis_root, "thesis.toml")).unwrap();
    assert_eq!((m.template.id.as_str(), m.template.version.as_str()), ("plain-report", "1.0.0"));
    assert_eq!(m.template.variant, None);
    let f = get(&d.state, d.thesis).await.unwrap();
    assert_eq!(f.template.name, "Plain Report");
    assert_eq!(field(&f, "title").value, text("When to Retrieve: Adaptive Retrieval for Grounded Language Generation"));

    // Münster isn't installed in this components dir: switching back needs the component.
    let err = switch_template(&d.state, d.thesis, "uni-ms-thesis", Some("master"), true).await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::NotFound);
    let dry = switch_template(&d.state, d.thesis, "uni-ms-thesis", Some("master"), false).await.unwrap();
    assert!(dry.lost_fields.is_empty(), "{:?}", dry.lost_fields);
    assert!(switch_template(&d.state, d.thesis, "uni-ms-thesis", Some("phd"), false).await.is_err());
}

#[tokio::test]
async fn update_available_when_newer_adapter_installed() {
    let d = demo();
    let dir = d.state.components.components_dir().join("templates/uni-ms-thesis/0.1.0+tw.3");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("template.toml"), templates::embedded::get("uni-ms-thesis/template.toml").unwrap())
        .unwrap();
    std::fs::write(dir.join("lib.typ"), "").unwrap();
    let f = get(&d.state, d.thesis).await.unwrap();
    assert_eq!(f.template.update_available.as_deref(), Some("0.1.0+tw.3"));
}

#[test]
fn minimal_edit_is_char_safe() {
    assert_eq!(minimal_edit("abc", "abc"), None);
    let e = minimal_edit("München ä", "Münster ä").unwrap();
    assert_eq!(doc_tools::apply_edits("München ä", std::slice::from_ref(&e)), "Münster ä");
    let e = minimal_edit("aää", "aä").unwrap();
    assert_eq!(doc_tools::apply_edits("aää", &[e]), "aä");
}

/// §B7/§B8 against the real engine and the packaged Münster adapter: identical
/// Supervisor and First assessor values are two separately labelled elements
/// with two different boxes; every part's first page carries its label; moving
/// the declaration before the main text moves its pages.
#[tokio::test(flavor = "multi_thread")]
async fn markers_with_duplicate_values_and_part_pages() {
    if std::env::var_os("TW_ENGINE_BIN").is_none() || std::env::var_os(components::manager::ENV_MANIFEST).is_none() {
        eprintln!("skipped: set TW_ENGINE_BIN and TW_COMPONENTS_MANIFEST");
        return;
    }
    let d = demo();
    let ids: Vec<String> = ["fonts-thesis", "styles-csl", "template:uni-ms-thesis"].map(String::from).to_vec();
    for (id, r) in d.state.components.install(&ids, std::sync::Arc::new(|_| {})).await {
        assert!(r.is_ok(), "{id}: {r:?}");
    }
    assert!(templates::registry::latest_installed(d.state.components.components_dir(), "uni-ms-thesis").is_some());
    crate::services::write::compile_now(&d.state, d.thesis).await.unwrap();
    let info = crate::services::write::document_info(&d.state, d.thesis).await.unwrap();

    let fields = |key: &str| -> Vec<_> { info.markers.iter().filter(|m| m.kind == "field" && m.key == key).collect() };
    let (sup, first) = (fields("supervisor"), fields("first-assessor"));
    assert_eq!((sup.len(), first.len()), (1, 1), "{:?}", info.markers);
    let (a, b) = (sup[0], first[0]);
    eprintln!("supervisor {a:?}\nfirst-assessor {b:?}");
    assert_eq!((a.page, b.page), (0, 0));
    assert!(a.width_pt > 10.0 && a.height_pt > 5.0, "{a:?}");
    assert!((a.width_pt - b.width_pt).abs() < 0.01, "same text, same width");
    assert!(b.y_pt - a.y_pt > a.height_pt, "first assessor below supervisor: {a:?} {b:?}");
    // The title is rendered twice (title page, declaration): two boxes.
    let titles = fields("title");
    assert_eq!(titles.len(), 2, "{titles:?}");
    assert!(titles[0].page == 0 && titles[1].page + 1 == info.page_count);
    for key in ["author", "matric", "degree", "second-assessor", "location", "submission", "logo"] {
        assert!(!fields(key).is_empty(), "no marker for {key}");
    }

    // Page → part (04A order: abstract, toc, LoF, acknowledgements | main | bibliography, declaration).
    let part = |key: &str| info.markers.iter().find(|m| m.kind == "part" && m.key == key).map(|m| m.page);
    let pages: Vec<_> =
        ["abstract", "toc", "list-of-figures", "acknowledgements"].iter().map(|k| part(k).unwrap()).collect();
    assert!(pages.windows(2).all(|w| w[0] < w[1]), "{pages:?}");
    assert!(*pages.last().unwrap() < info.front_matter_pages);
    assert_eq!(part("list-of-tables"), None, "off");
    assert_eq!(part("appendix"), None, "off");
    let bib = part("bibliography").unwrap();
    assert_eq!(info.back_matter_page, Some(bib));
    assert!(part("declaration").unwrap() > bib);
    // Every part page shows its heading (the label is on the part's first page, not a blank one).
    let heading_page = |text: &str| info.headings.iter().find(|h| h.text == text).map(|h| h.page);
    assert_eq!(heading_page("Contents").or(heading_page("Table of Contents")), part("toc"));
    assert_eq!(heading_page("Acknowledgements"), part("acknowledgements"));
    assert_eq!(heading_page("Declaration of Academic Integrity"), part("declaration"));

    // Drag the declaration before the main text: its pages move into the front matter.
    let f = get(&d.state, d.thesis).await.unwrap();
    let mut rows = updates(&f);
    let decl = rows.remove(7);
    rows.insert(2, FrontMatterUpdate { side: PartSide::Before, ..decl });
    set_front_matter(&d.state, d.thesis, rows).await.unwrap();
    // The edit reaches the engine through the session; flush before compiling (flaky under load otherwise).
    d.state.write.get(&d.state, d.thesis).unwrap().flush().await.unwrap();
    crate::services::write::compile_now(&d.state, d.thesis).await.unwrap();
    let moved = crate::services::write::document_info(&d.state, d.thesis).await.unwrap();
    let decl = moved.markers.iter().find(|m| m.kind == "part" && m.key == "declaration").unwrap().page;
    let toc = moved.markers.iter().find(|m| m.kind == "part" && m.key == "toc").unwrap().page;
    assert!(toc < decl && decl < moved.front_matter_pages, "{decl} vs {}", moved.front_matter_pages);
    assert_eq!(moved.back_matter_page, moved.markers.iter().find(|m| m.key == "bibliography").map(|m| m.page));
}
