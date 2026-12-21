//! Notes service on the demo world: create/save/update/delete/restore/move, the
//! index sync with the folder, backlinks, search, the 03B chapter filter and
//! anchor re-resolution after chapter edits.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tw_core::{Paths, ProjectId};

use super::*;
use crate::cli::Cli;
use crate::events::{FsChanged, VcsStatus};

#[derive(Default)]
struct Events(Mutex<Vec<NotesChanged>>);

impl Notifier for Events {
    fn projects_changed(&self) {}
    fn fs_changed(&self, _: FsChanged) {}
    fn vcs_status(&self, _: VcsStatus) {}
    fn research_event(&self, e: ResearchEvent) {
        if let ResearchEvent::NotesChanged(c) = e {
            self.0.lock().unwrap().push(c);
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

fn demo() -> Demo {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::under(tmp.path());
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    let report = tw_demo::seed(&paths, &store).unwrap();
    let id: ProjectId = tw_demo::MASTERS_THESIS_ID.parse().unwrap();
    let root = report.projects.iter().find(|(p, _)| *p == id).unwrap().1.clone();
    // Start from an empty notes folder (the seed's notes are covered elsewhere).
    let _ = std::fs::remove_dir_all(root.join("notes"));
    store.notes_clear(&id.to_string()).unwrap();
    let state = AppState::new(Cli::default(), paths, store).unwrap();
    let events = Arc::new(Events::default());
    state.set_notifier(events.clone());
    Demo { _tmp: tmp, state, id, root, events }
}

const CH3: &str = "chapters/03-retrieval.typ";

fn new_note(title: &str, body: &str) -> NewNote {
    NewNote {
        title: title.into(),
        kind: NoteKind::General,
        paper: None,
        page: None,
        highlight: None,
        body: body.into(),
        link: None,
    }
}

fn offset_of(root: &Path, file: &str, needle: &str) -> u32 {
    let text = std::fs::read_to_string(root.join(file)).unwrap();
    anchor::utf16_of_byte(&text, text.find(needle).unwrap())
}

async fn all(d: &Demo, q: NotesQuery) -> NotesPage {
    list(&d.state, Some(d.id), q).await.unwrap()
}

#[tokio::test]
async fn create_writes_the_file_and_indexes_it() {
    let d = demo();
    let mut n =
        new_note("Sequence vs. token retrieval", "Lattice-Sequence commits to one passage @abernathy2020selecting.\n");
    n.kind = NoteKind::Paper;
    n.paper = Some("abernathy2020selecting".into());
    n.page = Some(3);
    n.link = Some(NoteLinkInput {
        file: CH3.into(),
        offset: offset_of(&d.root, CH3, "the whole output"),
        exact: "the whole output".into(),
    });
    let det = create(&d.state, d.id, n).await.unwrap();
    assert!(det.path.starts_with(&format!("notes/{}-sequence-vs-token-retrieval", det.item.id)), "{}", det.path);
    let file = NoteFile::parse(&std::fs::read_to_string(d.root.join(&det.path)).unwrap()).unwrap();
    assert_eq!(file.meta.title, "Sequence vs. token retrieval");
    assert_eq!(file.meta.links[0].quote.exact, "the whole output");
    assert_eq!(file.meta.links[0].line_hint, 24);
    // Resolved anchor: "Ch 3 · §3.1", line 24.
    assert_eq!(det.links.len(), 1);
    let u = &det.links[0];
    assert!(!u.lost);
    assert_eq!((u.label.as_str(), u.line), ("Ch 3 · §3.1", 24));
    assert_eq!(det.item.anchor.as_ref().unwrap().line, 24);
    assert_eq!(det.backlinks, vec![Backlink::Manuscript { file: CH3.into(), line: 24, offset: u.offset }]);
    assert_eq!(det.item.paper.as_ref().unwrap().citekey, "abernathy2020selecting");

    let page = all(&d, NotesQuery::default()).await;
    assert_eq!(page.items.len(), 1);
    assert_eq!((page.counts.all, page.counts.on_papers, page.counts.linked_to_papers), (1, 1, 1));
    assert_eq!(d.events.0.lock().unwrap()[0].ids, vec![det.item.id.clone()]);
}

#[tokio::test]
async fn save_update_pin_and_buckets() {
    let d = demo();
    let det = create(&d.state, d.id, new_note("Idea", "first")).await.unwrap();
    let id = det.item.id.clone();
    let saved = save(&d.state, d.id, id.clone(), "second **bold** body".into()).await.unwrap();
    let g = get(&d.state, d.id, id.clone()).await.unwrap();
    assert_eq!(g.body, "second **bold** body");
    assert_eq!(g.item.excerpt, "second bold body");
    assert_eq!(g.item.updated, saved.updated);

    let item = update(
        &d.state,
        d.id,
        id.clone(),
        NoteMetaPatch { pinned: Some(true), kind: Some(NoteKind::Idea), ..Default::default() },
    )
    .await
    .unwrap();
    assert!(item.pinned);
    assert_eq!(item.bucket, NoteBucket::Pinned);
    assert_eq!(item.kind, NoteKind::Idea);
    let page = all(&d, NotesQuery { filter: NotesFilter::Ideas, ..Default::default() }).await;
    assert_eq!((page.items.len(), page.counts.ideas), (1, 1));
    let page = all(&d, NotesQuery { filter: NotesFilter::Supervisor, ..Default::default() }).await;
    assert!(page.items.is_empty());
}

#[tokio::test]
async fn backlinks_and_title_renames() {
    let d = demo();
    let a = create(&d.state, d.id, new_note("Tessera reflection tokens", "about reflection")).await.unwrap();
    let b = create(&d.state, d.id, new_note("Granularity", "see [[Tessera reflection tokens]] and [[Missing]]"))
        .await
        .unwrap();
    let ga = get(&d.state, d.id, a.item.id.clone()).await.unwrap();
    assert_eq!(ga.backlinks, vec![Backlink::Note { id: b.item.id.clone(), title: "Granularity".into() }]);

    // Renaming A rewrites [[links]] in B and the file name.
    update(
        &d.state,
        d.id,
        a.item.id.clone(),
        NoteMetaPatch { title: Some("Reflection tokens".into()), ..Default::default() },
    )
    .await
    .unwrap();
    let gb = get(&d.state, d.id, b.item.id.clone()).await.unwrap();
    assert_eq!(gb.body, "see [[Reflection tokens]] and [[Missing]]");
    let ga = get(&d.state, d.id, a.item.id.clone()).await.unwrap();
    assert!(ga.path.ends_with("-reflection-tokens.md"), "{}", ga.path);
    assert!(!d.root.join(&a.path).exists());
    assert_eq!(ga.backlinks.len(), 1);
    let t = titles(&d.state, d.id).await.unwrap();
    assert_eq!(t.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Granularity", "Reflection tokens"]);
}

#[tokio::test]
async fn search_with_match_ranges() {
    let d = demo();
    create(&d.state, d.id, new_note("Sequence vs. token retrieval", "Granularity matters for latency.")).await.unwrap();
    create(&d.state, d.id, new_note("Supervisor meeting", "Ask Prof. Weber about Table 3.1")).await.unwrap();
    let long = format!("{} and finally the granularity question.", "Lorem ipsum dolor sit amet. ".repeat(20));
    create(&d.state, d.id, new_note("Long note", &long)).await.unwrap();

    let page = all(&d, NotesQuery { search: Some("granul".into()), ..Default::default() }).await;
    assert_eq!(page.items.len(), 2);
    assert_eq!(page.counts.all, 3, "counts ignore the search");
    let first = page.items.iter().find(|i| i.title.starts_with("Sequence")).unwrap();
    assert_eq!(first.excerpt_matches, vec![[0, 6]]);
    assert!(first.title_matches.is_empty());
    let long_item = page.items.iter().find(|i| i.title == "Long note").unwrap();
    assert!(long_item.excerpt.starts_with('…') && long_item.excerpt.contains("granularity"));
    assert_eq!(long_item.excerpt_matches.len(), 1);

    let page = all(&d, NotesQuery { search: Some("token SEQ".into()), ..Default::default() }).await;
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].title_matches, vec![[0, 3], [13, 18]]);
    // FTS index (⌘K) has them too.
    let hits = d.state.store.notes_search(Some(&d.id.to_string()), "weber", 10).unwrap();
    assert_eq!(hits.len(), 1);
}

#[tokio::test]
async fn chapter_filter_includes_notes_about_cited_papers() {
    let d = demo();
    let mut about = new_note("Quarry", "retrieval during pre-training");
    about.paper = Some("bellweather2020hidden".into()); // cited in Ch 3
    create(&d.state, d.id, about).await.unwrap();
    let mut other = new_note("Unrelated paper", "x");
    other.paper = Some("nobody2020".into());
    create(&d.state, d.id, other).await.unwrap();
    let mut linked = new_note("Linked", "y");
    linked.link = Some(NoteLinkInput { file: CH3.into(), offset: 0, exact: "Retrieval Strategies".into() });
    create(&d.state, d.id, linked).await.unwrap();

    let page = all(&d, NotesQuery { chapter: Some(CH3.into()), ..Default::default() }).await;
    let mut titles: Vec<_> = page.items.iter().map(|i| i.title.as_str()).collect();
    titles.sort();
    assert_eq!(titles, ["Linked", "Quarry"]);
    assert_eq!((page.counts.this_chapter, page.counts.all), (2, 3));
    let page = all(&d, NotesQuery { paper: Some("nobody2020".into()), ..Default::default() }).await;
    assert_eq!(page.items.len(), 1);
}

#[tokio::test]
async fn anchors_survive_edits_above_and_drift_is_written_back() {
    let d = demo();
    let mut n = new_note("Anchored", "z");
    n.link = Some(NoteLinkInput {
        file: CH3.into(),
        offset: offset_of(&d.root, CH3, "the whole output"),
        exact: "the whole output".into(),
    });
    let det = create(&d.state, d.id, n).await.unwrap();
    let id = det.item.id.clone();

    // 30 new lines above the anchored line.
    let text = std::fs::read_to_string(d.root.join(CH3)).unwrap();
    let edited =
        text.replacen("Large language models", &format!("{}Large language models", "New line.\n".repeat(30)), 1);
    std::fs::write(d.root.join(CH3), &edited).unwrap();
    let g = get(&d.state, d.id, id.clone()).await.unwrap();
    assert!(!g.links[0].lost);
    assert_eq!(g.links[0].line, 54);

    // The watcher hook rewrites the drifted line hint.
    d.events.0.lock().unwrap().clear();
    on_fs_changed(&d.state.notes, &d.state.store, &*d.state.notifier(), d.id, &d.root, &[CH3.to_string()]);
    let file = NoteFile::parse(&std::fs::read_to_string(d.root.join(&g.path)).unwrap()).unwrap();
    assert_eq!(file.meta.links[0].line_hint, 54);
    assert_eq!(d.events.0.lock().unwrap()[0].ids, vec![id.clone()]);

    // Rewording the quoted text keeps it (fuzzy), deleting the sentence loses it.
    let reworded =
        edited.replace("the whole output @abernathy2020selecting", "the entire output @abernathy2020selecting");
    std::fs::write(d.root.join(CH3), &reworded).unwrap();
    let g = get(&d.state, d.id, id.clone()).await.unwrap();
    assert!(!g.links[0].lost, "{:?}", g.links);
    assert_eq!(g.links[0].line, 54);
    let gone = reworded
        .replace("While Lattice-Sequence commits to one passage for\nthe entire output @abernathy2020selecting, ", "");
    std::fs::write(d.root.join(CH3), &gone).unwrap();
    let g = get(&d.state, d.id, id.clone()).await.unwrap();
    assert!(g.links[0].lost);

    // Relink.
    let off = offset_of(&d.root, CH3, "Retrieval granularity by model");
    let g = relink(&d.state, d.id, id, 0, NoteLinkInput { file: CH3.into(), offset: off, exact: String::new() })
        .await
        .unwrap();
    assert!(!g.links[0].lost);
    assert_eq!(g.links[0].label, "Ch 3 · §3.1");
}

#[tokio::test]
async fn external_files_delete_restore_and_move() {
    let d = demo();
    // A markdown file without frontmatter is adopted; a broken one is skipped.
    std::fs::create_dir_all(d.root.join("notes")).unwrap();
    std::fs::write(d.root.join("notes/meeting-notes.md"), "# Meeting with Prof. Weber\n\n- [ ] Table 3.1\n").unwrap();
    std::fs::write(d.root.join("notes/broken.md"), "+++\ntitle = \n+++\n").unwrap();
    on_fs_changed(
        &d.state.notes,
        &d.state.store,
        &*d.state.notifier(),
        d.id,
        &d.root,
        &["notes/meeting-notes.md".into()],
    );
    let page = all(&d, NotesQuery::default()).await;
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].title, "Meeting with Prof. Weber");
    let adopted = std::fs::read_to_string(d.root.join("notes/meeting-notes.md")).unwrap();
    assert!(adopted.starts_with("+++\n") && adopted.ends_with("# Meeting with Prof. Weber\n\n- [ ] Table 3.1\n"));
    let id = page.items[0].id.clone();
    assert_eq!(d.events.0.lock().unwrap().last().unwrap().ids, vec![id.clone()]);

    // Delete → gone; restore → back with the same id.
    delete(&d.state, d.id, id.clone()).await.unwrap();
    assert!(!d.root.join("notes/meeting-notes.md").exists());
    assert!(all(&d, NotesQuery::default()).await.items.is_empty());
    restore(&d.state, d.id, id.clone()).await.unwrap();
    assert_eq!(all(&d, NotesQuery::default()).await.items[0].id, id);

    // External delete → removed event.
    std::fs::remove_file(d.root.join("notes/meeting-notes.md")).unwrap();
    on_fs_changed(
        &d.state.notes,
        &d.state.store,
        &*d.state.notifier(),
        d.id,
        &d.root,
        &["notes/meeting-notes.md".into()],
    );
    assert_eq!(d.events.0.lock().unwrap().last().unwrap().removed, vec![id]);

    // Move to another project.
    let n = create(&d.state, d.id, new_note("Portable", "body")).await.unwrap();
    let other = d.state.store.all_projects().unwrap().into_iter().find(|p| p.id != d.id && !p.missing).unwrap();
    let new_id = move_to(&d.state, d.id, n.item.id.clone(), other.id).await.unwrap();
    assert!(!d.root.join(&n.path).exists());
    let moved = get(&d.state, other.id, new_id.clone()).await.unwrap();
    assert_eq!(moved.item.title, "Portable");
    // All Notes (00H) lists it with its project's title.
    let all_notes = list(&d.state, None, NotesQuery::default()).await.unwrap();
    let it = all_notes.items.iter().find(|i| i.id == new_id).unwrap();
    assert_eq!(it.project_title.as_deref(), Some(other.title.as_str()));

    // Export as plain markdown.
    let dest = d._tmp.path().join("out.md");
    export(&d.state, other.id, new_id, dest.display().to_string()).await.unwrap();
    assert_eq!(std::fs::read_to_string(dest).unwrap(), "# Portable\n\nbody");
}

#[test]
fn quotes_normalize() {
    assert_eq!(normalize_quote("“a  reﬁned\n quote…”"), "a refined quote");
}

/// Perf probe (numbers for the PR): 200 notes, cold sync vs. warm list vs. search.
#[tokio::test]
async fn list_perf_200_notes() {
    let d = demo();
    std::fs::create_dir_all(d.root.join("notes")).unwrap();
    let ch3 = std::fs::read_to_string(d.root.join(CH3)).unwrap();
    let at = ch3.find("the whole output").unwrap();
    for i in 0..200 {
        let mut n = adopt(&d.root, "x.md", "");
        n.meta.id = ulid::Ulid::new().to_string();
        n.meta.title = format!("Note {i} on retrieval granularity");
        n.meta.paper = (i % 3 == 0).then(|| "abernathy2020selecting".to_string());
        n.meta.links = vec![anchor::anchor_at(CH3, &ch3, at, at + 16)];
        n.body = format!("Body {i} with [[Note {}]] and @abernathy2020selecting.\n\n- [ ] task\n", i + 1).repeat(5);
        std::fs::write(d.root.join(NoteFile::rel_path(&n.meta.id, "n")), n.to_text()).unwrap();
    }
    let t = std::time::Instant::now();
    let p = all(&d, NotesQuery::default()).await;
    let cold = t.elapsed();
    assert_eq!(p.items.len(), 200);
    let t = std::time::Instant::now();
    all(&d, NotesQuery::default()).await;
    let warm = t.elapsed();
    let t = std::time::Instant::now();
    let s = all(&d, NotesQuery { search: Some("granul task".into()), ..Default::default() }).await;
    let search = t.elapsed();
    assert_eq!(s.items.len(), 200);
    eprintln!("notes perf (200 notes): cold {cold:?}, warm {warm:?}, search {search:?}");
    assert!(warm < std::time::Duration::from_secs(2));
}
