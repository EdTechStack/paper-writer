use super::*;
use crate::model::{Author, HighlightColor};
use chrono::TimeZone;

const MANIFEST: &str = include_str!("../../tests/fixtures/thesis.toml");
const DEMO_BIB: &str = include_str!("../../tests/fixtures/refs18.bib");

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, 3, 10, 0, 0).unwrap()
}

fn project() -> (tempfile::TempDir, LibraryService) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(MANIFEST_FILE), MANIFEST).unwrap();
    let svc = LibraryService::new(dir.path());
    (dir, svc)
}

fn paper(key: &str, title: &str, family: &str, year: i32) -> PaperFile {
    let mut p = PaperFile::new(key, t0());
    p.title = title.into();
    p.authors = vec![Author { family: family.into(), given: Some("A".into()) }];
    p.year = Some(year);
    p.entry_type = "inproceedings".into();
    p.venue = Some("NeurIPS".into());
    p
}

fn highlight(id: &str, page: u32, note: Option<&str>) -> Highlight {
    Highlight {
        id: id.into(),
        color: HighlightColor::Yellow,
        kind: Default::default(),
        page,
        created: t0(),
        edited: None,
        text: "text".into(),
        rects: vec![[1.0, 2.0, 3.0, 4.0]],
        anchor: None,
        section: None,
        note: note.map(str::to_string),
        used_in: Vec::new(),
        not_found: false,
    }
}

#[test]
fn paper_toml_round_trips_with_extras() {
    let (_d, svc) = project();
    let mut p = paper("abernathy2020selecting", "Retrieval-Grounded Generation", "Abernathy", 2020);
    p.bibtex_extra.insert("publisher".into(), "Curran".into());
    p.extra.insert("future_field".into(), toml::Value::String("kept".into()));
    p.highlights.push(highlight("01JD0000000000000000000000", 4, Some("cf. @ballard2020twotower")));
    p.reading.queue_position = Some(1);
    svc.save(&p).unwrap();
    let text = fs::read_to_string(svc.paper_path("abernathy2020selecting")).unwrap();
    assert!(text.contains("future_field = \"kept\""), "{text}");
    assert!(text.contains("[bibtex_extra]") || text.contains("bibtex_extra"), "{text}");
    assert_eq!(svc.paper("abernathy2020selecting").unwrap(), p);
}

#[test]
fn damaged_paper_toml_is_restored_from_its_backup() {
    let (dir, svc) = project();
    let p = paper("abernathy2020", "Retrieval-Grounded Generation", "Abernathy", 2020);
    svc.save(&p).unwrap();
    let mut changed = p.clone();
    changed.title = "Changed later".into();
    svc.save(&changed).unwrap(); // writes the first version to abernathy2020.toml.bak
    fs::write(svc.paper_path("abernathy2020"), "title = [broken").unwrap();
    let loaded = svc.paper("abernathy2020").unwrap();
    assert_eq!(loaded.title, "Retrieval-Grounded Generation");
    assert!(dir.path().join("library/papers/abernathy2020.toml.corrupt").is_file());
    let notes = tw_core::recovery::list(dir.path());
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].kind, tw_core::recovery::RepairKind::Paper);
    assert_eq!(notes[0].path, "library/papers/abernathy2020.toml");
}

#[test]
fn add_generates_keys_and_dedupes() {
    let (_d, svc) = project();
    let a = svc
        .add_paper(paper("", "Hidden Index Lookup during Language Model Pre-Training", "Bellweather", 2020), None)
        .unwrap();
    assert_eq!(a, Added::Added { citekey: "bellweather2020hidden".into() });
    // Same normalized title → duplicate.
    let d = svc
        .add_paper(paper("", "hidden index lookup during language model pre-training", "Bellweather", 2020), None)
        .unwrap();
    assert_eq!(d, Added::Duplicate { citekey: "bellweather2020hidden".into() });
    // Collision → b.
    let b =
        svc.add_paper(paper("", "Hidden Index Lookup: Something else entirely", "Bellweather", 2020), None).unwrap();
    assert_eq!(b, Added::Added { citekey: "bellweather2020hiddenb".into() });
    // DOI duplicate (normalized).
    let mut p = paper("", "Another", "X", 2021);
    p.doi = Some("10.1/ABC".into());
    svc.add_paper(p, None).unwrap();
    assert_eq!(svc.find_duplicate(Some("https://doi.org/10.1/abc"), None, None).unwrap(), Some("x2021another".into()));
    // arXiv duplicate ignores the version.
    let mut p = paper("", "Arx", "Y", 2022);
    p.arxiv = Some("9912.10000".into());
    svc.add_paper(p, None).unwrap();
    assert_eq!(svc.find_duplicate(None, Some("arXiv:9912.10000v4"), None).unwrap(), Some("y2022arx".into()));
    // Imported keys are kept.
    let k = svc.add_paper(paper("ballard2020twotower", "Dense Passage Search", "Ballard", 2020), None).unwrap();
    assert_eq!(k, Added::Added { citekey: "ballard2020twotower".into() });
}

#[test]
fn pdf_is_content_addressed_and_deduped() {
    let (d, svc) = project();
    let pdf = d.path().join("in.pdf");
    fs::write(&pdf, b"%PDF-1.4 fake").unwrap();
    let a = svc.add_paper(paper("", "First Paper Title", "A", 2020), Some(&pdf)).unwrap();
    let Added::Added { citekey } = a else { panic!() };
    let p = svc.paper(&citekey).unwrap();
    let sha = &p.attachments[0].sha;
    assert_eq!(sha.len(), 16);
    assert!(p.attachments[0].primary);
    assert!(svc.pdf_path(sha).is_file());
    let dup = svc.add_paper(paper("", "Completely Different", "B", 2021), Some(&pdf)).unwrap();
    assert_eq!(dup, Added::Duplicate { citekey });
}

#[test]
fn rename_moves_file_and_rewrites_note_mentions() {
    let (_d, svc) = project();
    let mut a = paper("abernathy2020selecting", "RAG", "Abernathy", 2020);
    a.highlights.push(highlight("h1", 1, Some("see @bellweather2020hidden and @bellweather2020hiddenx")));
    svc.save(&a).unwrap();
    svc.save(&paper("bellweather2020hidden", "Quarry", "Bellweather", 2020)).unwrap();
    assert!(svc.rename("bellweather2020hidden", "abernathy2020selecting").is_err());
    assert!(svc.rename("bellweather2020hidden", "bad key").is_err());
    svc.rename("bellweather2020hidden", "bellweather2020").unwrap();
    assert!(!svc.key_taken("bellweather2020hidden"));
    assert_eq!(svc.paper("bellweather2020").unwrap().citekey, "bellweather2020");
    let a = svc.paper("abernathy2020selecting").unwrap();
    assert_eq!(a.highlights[0].note.as_deref(), Some("see @bellweather2020 and @bellweather2020hiddenx"));
    // Case-only rename works on case-insensitive file systems too.
    svc.rename("bellweather2020", "Bellweather2020").unwrap();
    assert_eq!(svc.papers().unwrap().iter().filter(|p| p.citekey.eq_ignore_ascii_case("bellweather2020")).count(), 1);
}

#[test]
fn remove_and_undo() {
    let (d, svc) = project();
    let pdf = d.path().join("in.pdf");
    fs::write(&pdf, b"%PDF-1.4 x").unwrap();
    svc.add_paper(paper("a2020x", "Aaa Paper", "A", 2020), Some(&pdf)).unwrap();
    svc.save(&paper("b2020y", "Bbb", "B", 2020)).unwrap();
    let sha = svc.paper("a2020x").unwrap().attachments[0].sha.clone();
    let token = svc.remove(&["a2020x".into()]).unwrap();
    assert!(!svc.key_taken("a2020x"));
    assert!(!svc.pdf_path(&sha).exists());
    assert_eq!(svc.papers().unwrap().len(), 1);
    assert_eq!(svc.undo_remove(&token).unwrap(), ["a2020x"]);
    assert!(svc.pdf_path(&sha).is_file());
    assert!(svc.undo_remove(&token).is_err());
    assert!(svc.undo_remove("../x").is_err());
}

#[test]
fn collections_and_queue() {
    let (_d, svc) = project();
    let to_read = {
        let mut f = svc.collections_file().unwrap();
        f.collections.push(CollectionDef {
            id: "to-read".into(),
            name: "To Read".into(),
            color: None,
            special: Some(CollectionSpecial::Queue),
        });
        svc.save_collections(&f).unwrap();
        "to-read".to_string()
    };
    let stored = fs::read_to_string(svc.root().join(COLLECTIONS_FILE)).unwrap();
    assert!(stored.contains("[[collections]]"), "collections live in library/collections.toml:\n{stored}");
    assert!(!fs::read_to_string(svc.root().join(MANIFEST_FILE)).unwrap().contains("[[collections]]"));
    let c = svc.collection_create("Retrieval Methods", None).unwrap();
    assert_eq!(c.id, "retrieval-methods");
    assert_eq!(c.color.as_deref(), Some("#2F6BEB"));
    let c2 = svc.collection_create("Retrieval Methods", None).unwrap();
    assert_eq!(c2.id, "retrieval-methods-2");
    assert_eq!(c2.color.as_deref(), Some("#7FA3F2"));
    assert!(svc.collection_create("  ", None).is_err());
    assert!(svc.collection_update(&c2.id, None, Some("blue".into())).is_err());
    svc.collection_update(&c2.id, Some("Dense".into()), Some("#abcdef".into())).unwrap();
    let defs = svc.collections().unwrap();
    assert_eq!(defs[2].name, "Dense");
    assert_eq!(defs[2].color.as_deref(), Some("#ABCDEF"));

    for k in ["a2020", "b2020", "c2020"] {
        svc.save(&paper(k, k, "A", 2020)).unwrap();
    }
    let keys: Vec<String> = ["a2020", "b2020", "c2020"].map(String::from).to_vec();
    let changed = svc.set_collections(&keys, &[to_read.clone(), c.id.clone()], &[]).unwrap();
    assert_eq!(changed.len(), 3);
    let pos: Vec<_> = keys.iter().map(|k| svc.paper(k).unwrap().reading.queue_position).collect();
    assert_eq!(pos, [Some(0), Some(1), Some(2)]);
    svc.reading_reorder(&["c2020".into(), "a2020".into(), "b2020".into()]).unwrap();
    assert_eq!(svc.paper("c2020").unwrap().reading.queue_position, Some(0));
    assert_eq!(svc.paper("b2020").unwrap().reading.queue_position, Some(2));
    svc.set_collections(&["a2020".into()], &[], std::slice::from_ref(&to_read)).unwrap();
    assert_eq!(svc.paper("a2020").unwrap().reading.queue_position, None);
    assert!(svc.set_collections(&keys, &["nope".into()], &[]).is_err());
    let touched = svc.collection_delete(&c.id).unwrap();
    assert_eq!(touched.len(), 3);
    assert!(svc.paper("a2020").unwrap().collections.is_empty());
    assert_eq!(svc.queue_collection().unwrap().as_deref(), Some("to-read"));
}

#[test]
fn legacy_collections_are_read_until_migrated_and_new_ones_go_to_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = format!("{}\n[[collections]]\nid = \"retrieval\"\nname = \"Retrieval\"\n", MANIFEST);
    fs::write(dir.path().join(MANIFEST_FILE), &manifest).unwrap();
    let svc = LibraryService::new(dir.path());
    assert_eq!(svc.collections().unwrap()[0].id, "retrieval");
    let c = svc.collection_create("Evaluation", None).unwrap();
    assert_eq!(c.id, "evaluation");
    let stored = fs::read_to_string(dir.path().join(COLLECTIONS_FILE)).unwrap();
    assert!(stored.contains("retrieval") && stored.contains("evaluation"), "{stored}");
    assert_eq!(
        fs::read_to_string(dir.path().join(MANIFEST_FILE)).unwrap(),
        manifest,
        "library never edits thesis.toml"
    );
}

#[test]
fn regenerate_bib_uses_the_papers_and_keeps_foreign_entries() {
    let (_d, svc) = project();
    svc.save(&paper("abernathy2020selecting", "Retrieval-Grounded Generation", "Abernathy", 2020)).unwrap();
    fs::write(
        svc.root().join("refs.bib"),
        format!("{}@article{{foreign2021,\n  title = {{Kept as written}},\n}}\n", crate::bib::HEADER),
    )
    .unwrap();
    assert!(svc.regenerate_bib().unwrap());
    let text = svc.refs_bib_text();
    assert!(text.contains("@inproceedings{abernathy2020selecting"), "{text}");
    assert!(text.contains("@article{foreign2021"), "{text}");
    assert!(!svc.regenerate_bib().unwrap(), "second run is a no-op");
}

#[test]
fn reading_progress_updates_state_and_percent() {
    let (_d, svc) = project();
    let mut p = paper("a2020", "A", "A", 2020);
    p.attachments.push(Attachment { sha: "0123456789abcdef".into(), pages: 19, primary: true, ..Default::default() });
    svc.save(&p).unwrap();
    let p = svc.reading_progress("a2020", 3, 60, t0()).unwrap();
    assert_eq!(p.reading.state, ReadingState::InProgress);
    assert_eq!((p.reading.page, p.reading.max_page, p.reading.percent), (3, 3, 21));
    let p = svc.reading_progress("a2020", 1, 30, t0()).unwrap();
    assert_eq!((p.reading.page, p.reading.max_page, p.reading.seconds_read), (1, 3, 90));
    let p = svc.reading_progress("a2020", 99, 0, t0()).unwrap();
    assert_eq!((p.reading.page, p.reading.percent), (18, 100));
}

#[test]
fn merge_folds_duplicates() {
    let (_d, svc) = project();
    let mut keep = paper("keep", "Title", "A", 2020);
    keep.highlights.push(highlight("h1", 2, None));
    keep.collections.push("x".into());
    let mut other = paper("other", "Title", "A", 2020);
    other.doi = Some("10.1/x".into());
    other.pages = Some("1--2".into());
    other.highlights.push(highlight("h2", 1, None));
    other.collections.push("y".into());
    other.reading.seconds_read = 100;
    svc.save(&keep).unwrap();
    svc.save(&other).unwrap();
    let m = svc.merge("keep", "other").unwrap();
    assert_eq!(m.doi.as_deref(), Some("10.1/x"));
    assert_eq!(m.pages.as_deref(), Some("1--2"));
    assert_eq!(m.highlights.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(), ["h2", "h1"]);
    assert_eq!(m.collections, ["x", "y"]);
    assert_eq!(m.reading.seconds_read, 100);
    assert!(!svc.key_taken("other"));
    assert!(svc.merge("keep", "keep").is_err());
}

#[test]
fn sync_bib_round_trip_on_disk() {
    let (d, svc) = project();
    let bib_path = d.path().join(REFS_BIB);
    fs::write(&bib_path, DEMO_BIB).unwrap();
    // Fresh project without papers: refs.bib is not touched.
    let s = svc.sync_bib().unwrap();
    assert!(!s.wrote);
    assert_eq!(s.foreign_keys.len(), 18);
    assert_eq!(fs::read_to_string(&bib_path).unwrap(), DEMO_BIB);

    // Library gets two of the papers (from the bib, keys kept).
    let (papers, _) = bib::papers_from_bibtex(DEMO_BIB, t0());
    for p in
        papers.into_iter().filter(|p| p.citekey == "abernathy2020selecting" || p.citekey == "bellweather2020hidden")
    {
        svc.add_paper(p, None).unwrap();
    }
    let s = svc.sync_bib().unwrap();
    assert!(s.wrote);
    assert_eq!(s.foreign_keys.len(), 16);
    let written = fs::read_to_string(&bib_path).unwrap();
    assert!(written.starts_with(bib::HEADER));
    // Stable.
    let s = svc.sync_bib().unwrap();
    assert!(!s.wrote && s.changed.is_empty());

    // Manual edit in refs.bib (add pages) flows into the library.
    let edited = written.replace(
        "  year          = {2020},\n  volume        = {57}",
        "  year          = {2020},\n  note          = {Oral},\n  volume        = {57}",
    );
    assert_ne!(edited, written);
    fs::write(&bib_path, &edited).unwrap();
    let s = svc.sync_bib().unwrap();
    assert_eq!(s.changed, ["abernathy2020selecting"]);
    assert!(s.wrote, "re-normalized");
    assert_eq!(svc.paper("abernathy2020selecting").unwrap().bibtex_extra.get("note").map(String::as_str), Some("Oral"));

    // Library edit flows into refs.bib.
    svc.update("bellweather2020hidden", |p| {
        p.pages = Some("1--99".into());
        Ok(())
    })
    .unwrap();
    svc.sync_bib().unwrap();
    assert!(fs::read_to_string(&bib_path).unwrap().contains("{1--99}"));

    // Foreign entries byte-for-byte.
    let after = fs::read_to_string(&bib_path).unwrap();
    for raw in bib::scan_entries(DEMO_BIB) {
        let key = raw.key.unwrap();
        if key != "abernathy2020selecting" && key != "bellweather2020hidden" {
            assert!(after.contains(&DEMO_BIB[raw.range]), "{key}");
        }
    }
    assert_eq!(svc.foreign_entries().len(), 16);

    // A broken manual edit is left alone.
    let broken = after
        .replace("@inproceedings{bellweather2020hidden,", "@inproceedings{bellweather2020hidden,\n  title = {Broken");
    fs::write(&bib_path, &broken).unwrap();
    let s = svc.sync_bib().unwrap();
    assert_eq!(s.unparsable, ["bellweather2020hidden"]);
    assert_eq!(fs::read_to_string(&bib_path).unwrap(), broken);
}

#[test]
fn add_pdf_to_paper_keeps_edits_made_while_the_pdf_is_stored() {
    let (d, svc) = project();
    let p = paper("abernathy2020", "Retrieval-Grounded Generation", "Abernathy", 2020);
    svc.save(&p).unwrap();
    let pdf = d.path().join("in.pdf");
    fs::write(&pdf, b"%PDF-1.4 fake").unwrap();
    let root = d.path().to_path_buf();
    AFTER_PDF_STORED.with(|hook| {
        *hook.borrow_mut() = Some(Box::new(move || {
            LibraryService::new(&root)
                .update("abernathy2020", |p| {
                    p.title = "Edited while the PDF was stored".into();
                    p.highlights.push(highlight("01JD0000000000000000000000", 0, None));
                    Ok(())
                })
                .unwrap();
        }));
    });
    let join = svc.add_pdf_to_paper("abernathy2020", &pdf, None, None).unwrap();
    AFTER_PDF_STORED.with(|hook| *hook.borrow_mut() = None);
    assert!(matches!(join, PdfJoin::Added { .. }));
    let after = svc.paper("abernathy2020").unwrap();
    assert_eq!(after.title, "Edited while the PDF was stored", "edit made during store_pdf kept");
    assert_eq!(after.highlights.len(), 1);
    assert_eq!(after.attachments.len(), 1);
}

#[test]
fn add_pdf_to_paper_checks_for_a_pdf_again_inside_update() {
    let (d, svc) = project();
    let p = paper("abernathy2020", "Retrieval-Grounded Generation", "Abernathy", 2020);
    svc.save(&p).unwrap();
    let pdf = d.path().join("in.pdf");
    fs::write(&pdf, b"%PDF-1.4 fake").unwrap();
    let root = d.path().to_path_buf();
    AFTER_PDF_STORED.with(|hook| {
        *hook.borrow_mut() = Some(Box::new(move || {
            LibraryService::new(&root)
                .update("abernathy2020", |p| {
                    p.attachments.push(Attachment {
                        sha: "0123456789abcdef".into(),
                        pages: 1,
                        primary: true,
                        ..Default::default()
                    });
                    Ok(())
                })
                .unwrap();
        }));
    });
    let join = svc.add_pdf_to_paper("abernathy2020", &pdf, None, None).unwrap();
    AFTER_PDF_STORED.with(|hook| *hook.borrow_mut() = None);
    assert_eq!(join, PdfJoin::AlreadyHasPdf);
    let after = svc.paper("abernathy2020").unwrap();
    assert_eq!(after.attachments.len(), 1);
    assert_eq!(after.attachments[0].sha, "0123456789abcdef");
}

#[test]
fn helpers() {
    assert_eq!(slug("Über Retrieval!"), "uber-retrieval");
    assert_eq!(slug("!!!"), "collection");
    assert_eq!(normalize_arxiv("arXiv:9912.10000v4"), "9912.10000");
    assert_eq!(normalize_arxiv("cs/0112017"), "cs/0112017");
    assert_eq!(normalize_doi("https://doi.org/10.1/AB"), "10.1/ab");
    assert_eq!(replace_cite_mentions("@a. @ab @a:x @a, (@a)", "a", "z"), "@z. @ab @a:x @z, (@z)");
}

#[test]
fn old_paper_toml_without_new_fields_loads() {
    let text = r#"
schema = 1
citekey = "old2020"
title = "A paper written before Issue 4"
added = 2026-10-03T10:00:00Z
entry_type = "article"

[[attachments]]
sha = "0123456789abcdef"
pages = 19
primary = true

[[highlights]]
id = "01JD0000000000000000000000"
page = 2
created = 2026-10-03T10:05:00Z
text = "a quote"
rects = [[1.0, 2.0, 3.0, 4.0]]
"#;
    let p = PaperFile::parse(text).expect("old file loads");
    assert_eq!(p.attachments.len(), 1);
    assert_eq!(p.attachments[0].source_url, None);
    assert_eq!(p.attachments[0].file_name, None);
    assert!(!p.attachments[0].version_changed);
    assert!(!p.highlights[0].not_found);
}

#[test]
fn paper_files_stay_byte_identical_when_saved() {
    let (_d, svc) = project();
    let mut p = paper("abernathy2020", "Retrieval-Grounded Generation", "Abernathy", 2020);
    p.attachments.push(Attachment { sha: "0123456789abcdef".into(), pages: 19, primary: true, ..Default::default() });
    svc.save(&p).unwrap();
    let path = svc.paper_path("abernathy2020");
    let before = fs::read_to_string(&path).unwrap();
    // Load and save again: the printed-page fields are gone; no new key appears.
    let loaded = svc.paper("abernathy2020").unwrap();
    svc.save(&loaded).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    assert!(!before.contains("first_page"), "{before}");
}
