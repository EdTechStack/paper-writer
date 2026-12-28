//! Library services on the seeded demo world (Master's thesis: 128 papers, 64 cited,
//! To Read queue, `@dagnino2023fewshots` broken in Ch 3): list/search/cited-in, refs.bib
//! round trip, rename with manuscript update, Citations health + fixes, reading queue,
//! highlights, paper note, remove/undo.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use library::LibraryService;
use library::health::{CitationFix, IssueKind};
use library::model::{HighlightColor, HighlightKind, Question, Relevance};
use tw_core::{Paths, ProjectId};

use super::*;
use crate::cli::Cli;
use crate::events::{FsChanged, LibraryChangeKind, LibraryChanged, ResearchEvent, VcsStatus, WriteEvent};
use crate::services::library_index;
use crate::state::Notifier;

#[derive(Default)]
struct Events {
    library: Mutex<Vec<LibraryChanged>>,
    patched: Mutex<Vec<String>>,
}

impl Notifier for Events {
    fn projects_changed(&self) {}
    fn fs_changed(&self, _: FsChanged) {}
    fn vcs_status(&self, _: VcsStatus) {}
    fn write_event(&self, e: WriteEvent) {
        if let WriteEvent::DocPatched(p) = e {
            self.patched.lock().unwrap().push(p.path);
        }
    }
    fn research_event(&self, e: ResearchEvent) {
        if let ResearchEvent::LibraryChanged(c) = e {
            self.library.lock().unwrap().push(c);
        }
    }
}

struct Demo {
    _tmp: tempfile::TempDir,
    state: AppState,
    id: ProjectId,
    root: PathBuf,
    events: Arc<Events>,
}

async fn demo() -> Demo {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::under(tmp.path());
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    let report = tw_demo::seed(&paths, &store).unwrap();
    let id: ProjectId = tw_demo::MASTERS_THESIS_ID.parse().unwrap();
    let root = report.projects.iter().find(|(p, _)| *p == id).unwrap().1.clone();
    let state = AppState::new(Cli::default(), paths, store).unwrap();
    let events = Arc::new(Events::default());
    state.set_notifier(events.clone());
    Demo { _tmp: tmp, state, id, root, events }
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

/// Wait for the debounced refs.bib write (and any in flight), then sync once more.
async fn flush_bib(d: &Demo) {
    library_index::flush_bib(&library_index::Ctx::from_state(&d.state), d.id, d.root.clone()).await.unwrap();
}

#[tokio::test]
async fn list_search_cited_in_and_all_papers() {
    let d = demo().await;
    let t = Instant::now();
    let page = list(&d.state, Some(d.id), LibraryQuery::default()).await.unwrap();
    eprintln!("first library_list (index build, 128 papers): {:?}", t.elapsed());
    assert_eq!(page.total, 128);
    assert_eq!(page.highlight_count, 1412);
    assert_eq!(page.counts.cited, 64);
    let lewis = page.rows.iter().find(|r| r.citekey == "abernathy2020selecting").unwrap();
    assert!(!lewis.is_new);
    assert!(lewis.cited_in.iter().any(|c| c.label == "Ch 2"), "{:?}", lewis.cited_in);
    let cited =
        list(&d.state, Some(d.id), LibraryQuery { filter: LibraryFilter::Cited, ..Default::default() }).await.unwrap();
    assert_eq!(cited.rows.len(), 64);
    let t = Instant::now();
    let s = list(&d.state, Some(d.id), LibraryQuery { search: Some("selecting".into()), ..Default::default() })
        .await
        .unwrap();
    eprintln!("library search 'retrieval' (128 papers, warm): {:?}, {} rows", t.elapsed(), s.rows.len());
    assert!(!s.rows.is_empty());
    assert!(s.rows[0].search_match.as_ref().is_some_and(|m| !m.title.is_empty()));
    // Collections from thesis.toml with live counts (34/21/52/17).
    let cols = collections(&d.state, d.id).await.unwrap();
    let mut counts: Vec<u32> = cols.iter().map(|c| c.count).collect();
    counts.sort();
    assert_eq!(counts, [17, 21, 34, 52]);
    assert!(cols.iter().any(|c| c.queue && c.color.is_none()));
    // All Papers across projects.
    let all = list(&d.state, None, LibraryQuery::default()).await.unwrap();
    assert_eq!(all.total, tw_demo::ALL_PAPERS, "00G: 312 unique papers");
    assert_eq!(all.rows.len() as u32, all.total);
    assert!(all.rows.iter().all(|r| r.project_title.is_some()));
    assert_eq!(d.state.store.library_count_all().unwrap(), all.total);
    // Detail + candidates.
    let p = paper(&d.state, d.id, "abernathy2020selecting".into()).await.unwrap();
    assert!(!p.fresh);
    assert!(p.bibtex.starts_with("@inproceedings{abernathy2020selecting,"));
    assert!(p.used_in.iter().any(|u| u.label.starts_with("Ch 2 · §2.3")), "{:?}", p.used_in);
    let c = cite_candidates(&d.state, d.id).await.unwrap();
    assert_eq!(c.len(), 128);
    // A newly added paper is NEW.
    let mut fresh = library::PaperFile::new("", tw_demo::seed_now());
    fresh.title = "Gadget 2: Even More Tools".into();
    fresh.authors = vec![library::Author { family: "Dunsmore".into(), given: Some("Xenia".into()) }];
    fresh.year = Some(2026);
    fresh.added = tw_demo::seed_now() + chrono::Duration::days(1);
    let library::service::Added::Added { citekey } = LibraryService::new(&d.root).add_paper(fresh, None).unwrap()
    else {
        panic!()
    };
    assert_eq!(citekey, "dunsmore2026gadget2");
    papers_added(&d.state, d.id, vec![citekey.clone()]).await.unwrap();
    let page = list(&d.state, Some(d.id), LibraryQuery::default()).await.unwrap();
    assert_eq!(page.rows[0].citekey, citekey);
    assert!(page.rows[0].is_new);
    assert!(paper(&d.state, d.id, citekey).await.unwrap().fresh);
}

#[tokio::test]
async fn refs_bib_round_trip_through_services() {
    let d = demo().await;
    list(&d.state, Some(d.id), LibraryQuery::default()).await.unwrap();
    flush_bib(&d).await;
    let bib = read(&d.root, "refs.bib");
    assert!(bib.starts_with(library::bib::HEADER));
    // Foreign entries from the seed survive below the marker.
    let (_, foreign) = library::bib::split_refs_bib(&bib);
    assert!(foreign.unwrap().contains("@inproceedings{hollister2023tutorial,"));
    // Library edit → refs.bib.
    update_paper(
        &d.state,
        d.id,
        "abernathy2020selecting".into(),
        PaperPatch { pages: Some("1--99".into()), ..Default::default() },
    )
    .await
    .unwrap();
    flush_bib(&d).await;
    assert!(read(&d.root, "refs.bib").contains("{1--99}"));
    // Manual refs.bib edit → library (what the watcher triggers).
    let edited = read(&d.root, "refs.bib").replace("{1--99}", "{5--6}");
    std::fs::write(d.root.join("refs.bib"), edited).unwrap();
    let ctx = library_index::Ctx::from_state(&d.state);
    let out = library_index::sync_bib_now(&ctx, d.id, d.root.clone()).await.unwrap();
    assert_eq!(out.changed, ["abernathy2020selecting"]);
    assert_eq!(LibraryService::new(&d.root).paper("abernathy2020selecting").unwrap().pages.as_deref(), Some("5--6"));
    // A hand-written entry is kept byte-for-byte and listed as "Not in library".
    let foreign = "@misc{handwritten,\n   title = {Kept   as {IS}}}\n";
    let text = read(&d.root, "refs.bib") + foreign;
    std::fs::write(d.root.join("refs.bib"), &text).unwrap();
    library_index::sync_bib_now(&ctx, d.id, d.root.clone()).await.unwrap();
    assert!(read(&d.root, "refs.bib").contains(foreign));
    let page = citations(&d.state, d.id, CitationFilter::All, None).await.unwrap();
    let row = page.rows.iter().find(|r| r.citekey == "handwritten").unwrap();
    assert!(!row.in_library);
    assert!(row.issues.iter().any(|i| i.kind == IssueKind::NotInLibrary));
    // "Add" moves it into the library.
    citation_fix(&d.state, d.id, "handwritten".into(), CitationFix::AddToLibrary).await.unwrap();
    assert!(LibraryService::new(&d.root).key_taken("handwritten"));
    let bib_now = read(&d.root, "refs.bib");
    let (_, f) = library::bib::split_refs_bib(&bib_now);
    assert!(!f.unwrap_or("").contains("handwritten"));
}

#[tokio::test]
async fn rename_updates_manuscript() {
    let d = demo().await;
    // A note mentioning the key in its body (the seeded Quarry paper note is about it).
    let note = crate::services::notes::create(
        &d.state,
        d.id,
        notes::view::NewNote {
            title: "Quarry vs RAG".into(),
            kind: notes::NoteKind::Idea,
            paper: None,
            page: None,
            highlight: None,
            body: "See @bellweather2020hidden, not @bellweather2020hiddenx.".into(),
            link: None,
        },
    )
    .await
    .unwrap();
    let check = check_citekey(&d.state, d.id, "bellweather2020hidden".into(), "bellweather2020".into()).await.unwrap();
    assert!(check.valid);
    assert!(check.usages >= 1, "{}", check.usages);
    let taken =
        check_citekey(&d.state, d.id, "bellweather2020hidden".into(), "abernathy2020selecting".into()).await.unwrap();
    assert!(!taken.valid);
    let bad = check_citekey(&d.state, d.id, "bellweather2020hidden".into(), "a b".into()).await.unwrap();
    assert_eq!(bad.message.as_deref(), Some("Only letters, digits and _ : - ."));
    let r =
        rename_citekey(&d.state, d.id, "bellweather2020hidden".into(), "bellweather2020".into(), true).await.unwrap();
    assert_eq!(r.updated_citations, check.usages);
    d.state.write.get(&d.state, d.id).unwrap().save(None).await.unwrap();
    let all: String = crate::services::library_cites::doc_files(&d.root).iter().map(|f| read(&d.root, f)).collect();
    assert!(!all.contains("@bellweather2020hidden"));
    assert!(all.contains("@bellweather2020"));
    assert!(!d.events.patched.lock().unwrap().is_empty());
    let page = list(&d.state, Some(d.id), LibraryQuery::default()).await.unwrap();
    let row = page.rows.iter().find(|r| r.citekey == "bellweather2020").unwrap();
    assert!(!row.cited_in.is_empty());
    assert!(!page.rows.iter().any(|r| r.citekey == "bellweather2020hidden"));
    // Notes follow the rename: body mentions on key boundaries, and the paper note's paper.
    let body = crate::services::notes::get(&d.state, d.id, note.item.id.clone()).await.unwrap().body;
    assert_eq!(body, "See @bellweather2020, not @bellweather2020hiddenx.");
    let rows = d.state.store.notes_list(Some(&d.id.to_string())).unwrap();
    assert!(rows.iter().any(|r| r.paper.as_deref() == Some("bellweather2020")));
    assert!(
        !rows
            .iter()
            .any(|r| r.paper.as_deref() == Some("bellweather2020hidden") || r.body.contains("@bellweather2020hidden,"))
    );
    flush_bib(&d).await;
    let out =
        library_index::sync_bib_now(&library_index::Ctx::from_state(&d.state), d.id, d.root.clone()).await.unwrap();
    let bib = read(&d.root, "refs.bib");
    assert!(bib.contains("{bellweather2020,") && !bib.contains("{bellweather2020hidden,"), "{out:?}");
}

#[tokio::test]
async fn citations_health_and_did_you_mean() {
    let d = demo().await;
    let t = Instant::now();
    let page = citations(&d.state, d.id, CitationFilter::All, None).await.unwrap();
    eprintln!("citations_list (cold): {:?}", t.elapsed());
    // 08A: "64 cited of 128"; the 26-line working chapter no longer contains the
    // historical broken key, so two cited entries need a fix (DOI / pages).
    assert_eq!((page.counts.cited, page.counts.needs_fix), (64, 2));
    assert_eq!(page.counts.all, 64, "All = the compiled bibliography");
    assert_eq!(page.library_total, 128);
    // Numbers follow first use: strictly increasing in the listing, 1..=64.
    let nums: Vec<u32> = page.rows.iter().filter_map(|r| r.number).collect();
    assert_eq!(nums, (1..=64).collect::<Vec<_>>());
    let needs = citations(&d.state, d.id, CitationFilter::NeedsFix, None).await.unwrap();
    let keys: Vec<&str> = needs.rows.iter().map(|r| r.citekey.as_str()).collect();
    assert_eq!(keys, ["ashcombe2017layered", "cresswell2022conditioning"]);
    let s = citations(&d.state, d.id, CitationFilter::All, Some("Selecting".into())).await.unwrap();
    assert!(s.rows.iter().any(|r| r.citekey == "abernathy2020selecting"));
    // Detail: the document's real style (demo: IEEE) with an italic venue; USED IN with section labels.
    let detail = citation_detail(&d.state, d.id, "abernathy2020selecting".into()).await.unwrap();
    assert_eq!((detail.style.as_str(), detail.style_name.as_str()), ("ieee", "IEEE"));
    assert!(detail.formatted.iter().any(|r| r.italic));
    assert!(detail.used_in.iter().any(|u| u.label.starts_with("2.3 ")), "{:?}", detail.used_in);
    assert!(detail.bibtex.starts_with("@inproceedings{abernathy2020selecting"));
    let n = page.rows.iter().find(|r| r.citekey == "abernathy2020selecting").unwrap().number.unwrap();
    assert!(detail.formatted[0].text.starts_with(&format!("[{n}]")));
    // One click fixes the manuscript.
    citation_fix(&d.state, d.id, "dagnino2023fewshots".into(), CitationFix::FixKey { to: "dagnino2023fewshot".into() })
        .await
        .unwrap();
    let after = citations(&d.state, d.id, CitationFilter::NeedsFix, None).await.unwrap();
    assert!(!after.rows.iter().any(|r| r.citekey == "dagnino2023fewshots"));
    // Edit Entry: form fields with health hints, save fields, raw validation.
    let form = entry_get(&d.state, d.id, "cresswell2022conditioning".into()).await.unwrap();
    let pages = form.fields.iter().find(|f| f.name == "pages").unwrap();
    assert!(pages.issue.is_some());
    let mut fields: Vec<(String, String)> = form.fields.iter().map(|f| (f.name.clone(), f.value.clone())).collect();
    fields.retain(|(n, _)| n != "pages");
    fields.push(("pages".into(), "2206--2240".into()));
    let saved = entry_save(
        &d.state,
        d.id,
        "cresswell2022conditioning".into(),
        EntrySave::Fields { entry_type: form.entry_type.clone(), fields },
    )
    .await
    .unwrap();
    let pages = saved.fields.iter().find(|f| f.name == "pages").unwrap();
    assert_eq!(pages.value, "2206--2240");
    assert!(pages.issue.is_none());
    let bad = entry_save(
        &d.state,
        d.id,
        "cresswell2022conditioning".into(),
        EntrySave::Raw { bibtex: "@misc{x, title={".into() },
    )
    .await;
    assert!(bad.is_err());
}

#[tokio::test]
async fn reading_queue_highlights_and_notes() {
    let d = demo().await;
    let t = Instant::now();
    let queue = reading_queue(&d.state, d.id).await.unwrap();
    eprintln!("reading_queue (cold): {:?}", t.elapsed());
    assert_eq!(queue.in_progress.len(), 3);
    assert_eq!(queue.to_read_total, 17);
    let order: Vec<&str> = queue.up_next.iter().map(|r| r.paper.citekey.as_str()).collect();
    assert_eq!(order, tw_demo::research::masters::QUEUE);
    // Reorder + progress.
    let mut keys: Vec<String> = order.iter().map(|k| k.to_string()).collect();
    keys.swap(0, 1);
    reading_reorder(&d.state, d.id, keys.clone()).await.unwrap();
    reading_progress(&d.state, d.id, keys[0].clone(), 3, 120).await.unwrap();
    let queue = reading_queue(&d.state, d.id).await.unwrap();
    assert_eq!(queue.in_progress[0].paper.citekey, keys[0]);
    assert_eq!(queue.in_progress[0].reading.seconds_read, 120);
    assert_eq!(queue.up_next[0].paper.citekey, keys[1]);
    assert_eq!(queue.to_read_total, 16);

    // Highlights CRUD.
    let before = highlights(&d.state, d.id, "abernathy2020selecting".into()).await.unwrap().len();
    let h = highlight_create(
        &d.state,
        d.id,
        "abernathy2020selecting".into(),
        NewHighlight {
            page: 3,
            color: HighlightColor::Yellow,
            kind: HighlightKind::Text,
            text: "a granularity  pη(z|x)".into(),
            rects: vec![pdf::Rect { x0: 72.0, y0: 340.0, x1: 510.0, y1: 352.0 }],
            prefix: "two components: ".into(),
            suffix: " given".into(),
            section: Some("§2 Methods".into()),
            note: Some("cf. @ballard2020twotower".into()),
        },
    )
    .await
    .unwrap();
    assert_eq!(h.text, "a granularity pη(z|x)");
    assert_eq!(h.note_cites, ["ballard2020twotower"]);
    let anchor = library::model::ManuscriptAnchor {
        file: "chapters/02-background.typ".into(),
        quote: library::model::TextQuote {
            exact: "@abernathy2020selecting".into(),
            prefix: String::new(),
            suffix: String::new(),
        },
        line_hint: 18,
    };
    let h2 = highlight_update(
        &d.state,
        d.id,
        "abernathy2020selecting".into(),
        h.id.clone(),
        HighlightPatch { color: Some(HighlightColor::Green), note: Some(String::new()), add_used_in: Some(anchor) },
    )
    .await
    .unwrap();
    assert_eq!(h2.color, HighlightColor::Green);
    assert_eq!(h2.note, None);
    assert!(!h2.used_in[0].lost && h2.used_in[0].label.starts_with("Ch 2"), "{:?}", h2.used_in);
    assert_eq!(highlights(&d.state, d.id, "abernathy2020selecting".into()).await.unwrap().len(), before + 1);
    let snapshot = highlight_delete(&d.state, d.id, "abernathy2020selecting".into(), h.id.clone()).await.unwrap();
    assert_eq!(highlights(&d.state, d.id, "abernathy2020selecting".into()).await.unwrap().len(), before);

    // Undo: the snapshot brings the same highlight back (id, note, color, "Used in"); twice is a no-op.
    let back = highlight_restore(&d.state, d.id, "abernathy2020selecting".into(), snapshot.clone()).await.unwrap();
    assert_eq!(
        (back.id.as_str(), back.color, back.text.as_str()),
        (h.id.as_str(), HighlightColor::Green, h.text.as_str())
    );
    assert_eq!(back.used_in.len(), 1);
    highlight_restore(&d.state, d.id, "abernathy2020selecting".into(), snapshot).await.unwrap();
    let list = highlights(&d.state, d.id, "abernathy2020selecting".into()).await.unwrap();
    assert_eq!(list.iter().filter(|x| x.id == h.id).count(), 1);
    assert_eq!(list.len(), before + 1);
    highlight_delete(&d.state, d.id, "abernathy2020selecting".into(), h.id).await.unwrap();
    assert!(highlight_restore(&d.state, d.id, "abernathy2020selecting".into(), "not toml [".into()).await.is_err());

    // Paper note.
    let n = paper_note_update(
        &d.state,
        d.id,
        "abernathy2020selecting".into(),
        PaperNotePatch {
            headline: Some("RAG — what I take from it".into()),
            relevance: Some(Relevance::Core),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(n.relevance, Relevance::Core);
    assert!(n.edited.is_some());

    // 4b #6: every body section (Summary + Open questions) round-trips exactly,
    // including markdown structure, unicode and quotes.
    let summary = "Line one.\n\n## Why it matters\n\"Quoted\" — with ünïcode and a \\ slash.\n";
    let questions = vec![
        Question { text: "Does Lattice-Token help on multi-hop QA?".into(), done: false },
        Question { text: "Compare against Tessera’s critique step".into(), done: true },
    ];
    let n = paper_note_update(
        &d.state,
        d.id,
        "abernathy2020selecting".into(),
        PaperNotePatch { summary: Some(summary.into()), questions: Some(questions.clone()), ..Default::default() },
    )
    .await
    .unwrap();
    assert_eq!(n.summary.as_deref(), Some(summary));
    assert_eq!(n.questions, questions);
    // Issue 4c: the paper note is its own Notes-area file, not part of the paper TOML.
    let note_file = read(&d.root, "notes/papers/abernathy2020selecting.md");
    assert!(note_file.contains("paper = \"abernathy2020selecting\""), "{note_file}");
    assert!(!read(&d.root, "library/papers/abernathy2020selecting.toml").contains("[note]"));
    let round = crate::services::notes::paper_note(&d.state, d.id, "abernathy2020selecting".into()).await.unwrap();
    assert_eq!(round.summary.as_deref(), Some(summary));
    assert_eq!(round.questions, questions);

    // Remove + undo.
    let removed = remove(&d.state, d.id, vec!["ferraro2020selecting".into()]).await.unwrap();
    assert!(!LibraryService::new(&d.root).key_taken("ferraro2020selecting"));
    undo_remove(&d.state, d.id, removed.token).await.unwrap();
    assert!(LibraryService::new(&d.root).key_taken("ferraro2020selecting"));
    let kinds: Vec<_> = d.events.library.lock().unwrap().iter().map(|e| e.kind).collect();
    assert!(kinds.contains(&LibraryChangeKind::Highlights));
    assert!(kinds.contains(&LibraryChangeKind::Removed));
}

#[tokio::test]
async fn missing_pdf_status_comes_from_disk() {
    let d = demo().await;
    let page = list(
        &d.state,
        Some(d.id),
        library::view::LibraryQuery { sort: library::view::LibrarySort::Added, ..Default::default() },
    )
    .await
    .unwrap();
    let orion = page.rows.iter().find(|r| r.citekey == "dagnino2023fewshot").expect("orion");
    assert_eq!(orion.attachment_status, library::view::AttachmentStatus::Missing);
    assert!(!orion.has_pdf);
    assert_eq!(page.missing_pdfs, 12);
    let lewis = page.rows.iter().find(|r| r.citekey == "abernathy2020selecting").expect("lewis");
    assert_eq!(lewis.attachment_status, library::view::AttachmentStatus::Present);
    assert!(lewis.has_pdf);

    let detail = paper(&d.state, d.id, "dagnino2023fewshot".into()).await.unwrap();
    assert_eq!(detail.row.attachment_status, library::view::AttachmentStatus::Missing);
    assert_eq!(detail.attachments[0].status, library::view::AttachmentStatus::Missing);
    assert_eq!(detail.attachments[0].source_url.as_deref(), Some("https://arxiv.org/pdf/9912.10959"));

    let retro = paper(&d.state, d.id, "everhart2023lookahead".into()).await.unwrap();
    assert!(retro.version_changed);
    assert!(retro.highlights.iter().any(|h| h.not_found));

    // 02E's OK button: the notice stays dismissed (cleared in the paper file).
    dismiss_version_notice(&d.state, d.id, "everhart2023lookahead".into()).await.unwrap();
    let after = paper(&d.state, d.id, "everhart2023lookahead".into()).await.unwrap();
    assert!(!after.version_changed);
    let file = LibraryService::new(&d.root).paper("everhart2023lookahead").unwrap();
    assert!(file.attachments.iter().all(|a| !a.version_changed));
}

#[tokio::test]
async fn add_to_project_key_returns_the_existing_duplicate_key() {
    let d = demo().await;
    let target: ProjectId = tw_demo::SEMINAR_PAPER_ID.parse().unwrap();
    let first = add_to_project_key(&d.state, d.id, "abernathy2020selecting".into(), target).await.unwrap();
    assert_eq!(first, "abernathy2020selecting");
    // Second call finds the same paper: same key, no duplicate entry.
    let again = add_to_project_key(&d.state, d.id, "abernathy2020selecting".into(), target).await.unwrap();
    assert_eq!(again, first);
    let page = list(&d.state, Some(target), LibraryQuery::default()).await.unwrap();
    assert_eq!(page.rows.iter().filter(|r| r.citekey == first).count(), 1);
    assert_eq!(
        paper(&d.state, target, first).await.unwrap().row.title,
        "Selecting Evidence before Writing Grounded Answers"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn paper_note_edits_are_notes_history() {
    use crate::commands::history::HistoryArea;
    use crate::services::vcs::{Ctx, autosave_area};

    let d = demo().await;
    // The demo seed writes the Abernathy paper note as a Notes-area file.
    assert!(d.root.join("notes/papers/abernathy2020selecting.md").is_file());
    // The owner's finding: an edit through the 02A panel must reach History → Notes.
    paper_note_update(
        &d.state,
        d.id,
        "abernathy2020selecting".into(),
        PaperNotePatch { summary: Some("Edited in the reader, not lost.".into()), ..Default::default() },
    )
    .await
    .unwrap();
    let ctx = Ctx::from_state(&d.state, d.id).unwrap();
    let pv = d.state.vcs.project(d.id);
    autosave_area(&ctx, &pv, vcs::Area::Notes, true).unwrap();

    let notes = crate::services::vcs::list(&d.state, d.id, HistoryArea::Notes, None, None).await.unwrap();
    let top = &notes.entries[0];
    assert_eq!(top.title, "Edited paper note: Abernathy et al. 2020");
    assert_eq!(top.kind, crate::commands::history::HistoryKind::Autosave);
    // The paper's own history no longer lists paper-note edits.
    let papers = crate::services::vcs::list(&d.state, d.id, HistoryArea::Papers, None, None).await.unwrap();
    assert!(papers.entries.iter().all(|e| !e.title.to_lowercase().contains("paper note")));
    let paper_toml = read(&d.root, "library/papers/abernathy2020selecting.toml");
    assert!(!paper_toml.contains("[note]"));
}
