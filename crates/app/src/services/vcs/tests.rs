//! Per-area autosaves, labels, milestone preview/save, history paging, the export
//! hook and the library/notes summaries.

use std::path::Path;
use std::time::Instant;

use super::*;
use crate::commands::export::ExportRecordDto;
use crate::commands::history::{CompareStatus, DiffSpanKind};
use crate::services::export::{ExportHooks, HookCtx};
use crate::services::frontmatter::tests::demo;
use notes::view::NotesQuery;

const CH3: &str = "chapters/03-retrieval.typ";

/// The demo working tree is ahead of v24; reset it so "no changes" is true.
fn clean_working_tree(root: &Path) {
    let repo = git2::Repository::open(root).unwrap();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    repo.reset(&head.into_object(), git2::ResetType::Hard, None).unwrap();
    let mut opts = git2::StatusOptions::new();
    opts.include_untracked(true).recurse_untracked_dirs(true);
    let untracked: Vec<std::path::PathBuf> = repo
        .statuses(Some(&mut opts))
        .unwrap()
        .iter()
        .filter(|e| e.status().contains(git2::Status::WT_NEW))
        .filter_map(|e| e.path().ok().map(|p| root.join(p)))
        .collect();
    for path in untracked {
        std::fs::remove_file(path).unwrap();
    }
}

fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/")
}

fn append(root: &Path, rel: &str, text: &str) {
    let mut s = std::fs::read_to_string(root.join(rel)).unwrap();
    s.push_str(text);
    std::fs::write(root.join(rel), s).unwrap();
}

fn note_path(root: &Path) -> String {
    let mut stack = vec![root.join("notes")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|e| e == "md") {
                return p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            }
        }
    }
    panic!("demo notes missing");
}

fn assert_one_area(root: &Path, id: &str) {
    let e = vcs::entry_of(root, id).unwrap();
    let areas: Vec<_> = e.files.iter().filter_map(|p| vcs::Area::of(p)).collect();
    assert!(!areas.is_empty(), "commit {id} changed no project file");
    assert!(areas.iter().all(|a| *a == areas[0]), "commit {id} mixes areas: {:?}", e.files);
    assert_eq!(e.trailers.area, Some(areas[0]), "commit {id} lacks the area trailer");
    assert!(e.title.starts_with(&format!("{}: ", areas[0].label())), "{}", e.title);
}

#[tokio::test(flavor = "multi_thread")]
async fn scripted_session_commits_each_area_separately() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    clean_working_tree(&root);

    append(&root, CH3, "\nA fresh closing sentence for the scripted session.\n");
    append(&root, &note_path(&root), "\nA new note sentence.\n");
    let papers = root.join("library/papers");
    let citekey = std::fs::read_dir(&papers).unwrap().flatten().next().unwrap().path();
    append(&root, &rel(&root, &citekey), "\n");

    let pv = s.vcs.project(id);
    let ctx = Ctx::from_state(s, id).unwrap();
    let mut ids = Vec::new();
    let t = Instant::now();
    for area in vcs::Area::ALL {
        if let Some(h) = autosave_area(&ctx, &pv, area, true).unwrap() {
            ids.push(h);
        }
    }
    eprintln!("PERF autosave three areas: {} ms", t.elapsed().as_millis());
    assert_eq!(ids.len(), 3, "one commit per changed area");
    for id in &ids {
        assert_one_area(&root, id);
    }
    assert!(vcs::changed_paths(&root, &Scope::All).unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn forced_autosave_commits_areas_the_policy_already_cleared() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    clean_working_tree(&root);
    let pv = s.vcs.project(id);
    let ctx = Ctx::from_state(s, id).unwrap();
    let note = note_path(&root);

    // A notes autosave commits and clears its policy slot (the normal idle path).
    append(&root, &note, "\nA note sentence the policy has already saved.\n");
    autosave_area(&ctx, &pv, vcs::Area::Notes, true).unwrap().unwrap();
    assert!(!pv.policy.lock().expect("vcs policy").pending(vcs::Area::Notes));

    // The file changes again (throttled reading progress) without a new policy note,
    // while another area is pending. Restore/pull/quit must still commit it.
    append(&root, &note, "\nSaved by the forced path only.\n");
    append(&root, CH3, "\nA pending writing sentence.\n");
    pv.policy.lock().expect("vcs policy").note_change(vcs::Area::Writing, Instant::now());

    autosave_now(s, id).await.unwrap();
    assert!(
        vcs::changed_paths(&root, &Scope::All).unwrap().is_empty(),
        "forced autosave left on-disk changes dirty: {:?}",
        vcs::changed_paths(&root, &Scope::All).unwrap()
    );
    let files = vcs::entry_of(&root, &vcs::head_id(&root).unwrap()).unwrap().files;
    assert!(files.iter().any(|p| p == &note), "the cleared area's change is committed: {files:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn files_over_50_mb_never_become_a_commit() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    clean_working_tree(&root);
    let big = root.join("field-data.bin");
    let f = std::fs::File::create(&big).unwrap();
    f.set_len(vcs::sync::LARGE_FILE_LIMIT + 1).unwrap();
    drop(f);

    let pv = s.vcs.project(id);
    let ctx = Ctx::from_state(s, id).unwrap();
    autosave_area(&ctx, &pv, vcs::Area::Writing, true).unwrap();
    let files = vcs::entry_of(&root, &vcs::head_id(&root).unwrap()).unwrap().files;
    assert!(!files.iter().any(|p| p == "field-data.bin"), "{files:?}");
    assert!(std::fs::read_to_string(root.join(".gitignore")).unwrap().contains("/field-data.bin"));
    assert!(!vcs::changed_paths(&root, &Scope::All).unwrap().contains(&"field-data.bin".to_string()));
}

#[tokio::test(flavor = "multi_thread")]
async fn milestone_preview_numbers_and_saves() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    clean_working_tree(&root);
    let last = vcs::latest_version(&root).unwrap().unwrap().0;

    let p = milestone_preview(s, id).await.unwrap();
    assert!(!p.has_changes, "{:?}", p);
    assert_eq!(p.summary, format!("No changes since v{last}"));
    assert_eq!(p.next_label, format!("v{}", last + 1));
    assert_eq!(p.previous_label.as_deref(), Some(format!("v{last}").as_str()));

    append(&root, CH3, "\nEight more words for the milestone preview here.\n");
    let p = milestone_preview(s, id).await.unwrap();
    assert!(p.has_changes);
    assert_eq!(p.next_label, format!("v{}", last + 1));
    assert!(p.summary.starts_with(&format!("v{} · Writing +", last + 1)), "{}", p.summary);
    assert!(p.summary.contains("words"), "{}", p.summary);
    assert_eq!(p.suggested_title, "Revised §3.3 Planning retrieval");

    let t = Instant::now();
    let saved = save_milestone(s, id, SaveMilestoneRequest { title: "Closing line".into(), note: None }).await.unwrap();
    let ms = t.elapsed().as_millis();
    eprintln!("PERF milestone save (flush + autosave + tag): {ms} ms");
    assert!(ms <= 500, "milestone took {ms} ms (budget 150 ms alone)");
    assert_eq!(saved.entry.label.as_deref(), Some(format!("v{}", last + 1).as_str()));
    assert_eq!(saved.entry.kind, HistoryKind::Milestone);
    assert_eq!(saved.entry.title, "Closing line");
    assert_eq!(saved.entry.milestone.as_ref().map(|m| m.tag.clone()), Some(format!("milestone/v{}", last + 1)));
    let msg = vcs::head_message(&root).unwrap();
    assert!(msg.starts_with("Writing: "), "{msg}");
    assert!(msg.contains("Thesis-Area: writing"), "{msg}");
    // 05C's unchanged state quotes the last milestone title.
    let after = milestone_preview(s, id).await.unwrap();
    assert_eq!(after.previous_title.as_deref(), Some("Closing line"));

    let err = save_milestone(s, id, SaveMilestoneRequest { title: "Again".into(), note: None }).await;
    assert!(err.is_err(), "nothing changed");
}

#[tokio::test(flavor = "multi_thread")]
async fn milestone_summary_counts_notes_and_highlights() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    clean_working_tree(&root);
    append(&root, CH3, "\nA sentence.\n");
    append(&root, &note_path(&root), "\nA note sentence.\n");
    let key = "abernathy2020selecting".to_string();
    library::LibraryService::new(&root)
        .update(&key, |p| {
            p.highlights.push(library::model::Highlight {
                id: ulid::Ulid::new().to_string(),
                color: Default::default(),
                kind: Default::default(),
                page: 0,
                created: s.now(),
                edited: None,
                text: "A new highlight from the test.".into(),
                rects: vec![],
                anchor: None,
                section: None,
                note: None,
                used_in: vec![],
                not_found: false,
            });
            Ok(())
        })
        .unwrap();
    let p = milestone_preview(s, id).await.unwrap();
    assert!(p.summary.contains("Writing +"), "{}", p.summary);
    assert!(p.summary.contains("1 note"), "{}", p.summary);
    assert!(p.summary.contains("1 highlight"), "{}", p.summary);
}

#[tokio::test(flavor = "multi_thread")]
async fn reading_progress_only_is_hidden_and_throttled() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    clean_working_tree(&root);
    let pv = s.vcs.project(id);
    let ctx = Ctx::from_state(s, id).unwrap();
    let key = "abernathy2020selecting".to_string();
    library::LibraryService::new(&root)
        .update(&key, |p| {
            p.reading.state = library::model::ReadingState::InProgress;
            Ok(())
        })
        .unwrap();
    autosave_area(&ctx, &pv, vcs::Area::Papers, true).unwrap();
    library::LibraryService::new(&root).reading_progress(&key, 3, 60, s.now()).unwrap();

    let head = autosave_area(&ctx, &pv, vcs::Area::Papers, false).unwrap().unwrap();
    let e = vcs::entry_of(&root, &head).unwrap();
    assert_eq!(e.kind, Kind::Progress);
    assert!(e.title.starts_with("Papers: Reading progress"), "{}", e.title);
    let papers = list(s, id, HistoryArea::Papers, None, None).await.unwrap();
    assert!(!papers.entries.iter().any(|r| r.id == head), "progress is hidden");

    // A second progress-only change within 30 min is not committed.
    library::LibraryService::new(&root).reading_progress(&key, 4, 60, s.now()).unwrap();
    assert!(autosave_area(&ctx, &pv, vcs::Area::Papers, false).unwrap().is_none());
    // On close (forced) it is committed.
    assert!(autosave_area(&ctx, &pv, vcs::Area::Papers, true).unwrap().is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn labels_are_per_area_in_the_history_list() {
    let d = demo();
    let (s, id) = (&d.state, d.thesis);
    let writing = list(s, id, HistoryArea::Writing, None, None).await.unwrap();
    let notes = list(s, id, HistoryArea::Notes, None, None).await.unwrap();
    let v24 = writing.entries.iter().find(|e| e.label.as_deref() == Some("v24")).unwrap();
    assert_eq!(v24.kind, HistoryKind::Milestone);
    assert_eq!(v24.title, "Drafted Table 3.1 and §3.1");
    // Milestones are landmarks in every area.
    assert!(notes.entries.iter().any(|e| e.label.as_deref() == Some("v24")));
    assert!(writing.entries.iter().all(|e| e.area == HistoryArea::Writing));
    assert!(notes.entries.iter().all(|e| e.area == HistoryArea::Notes));
    // Notes have their own sub-labels after a milestone (per area).
    assert!(notes.entries.iter().any(|e| {
        e.kind == HistoryKind::Autosave
            && e.label
                .as_deref()
                .is_some_and(|l| l.starts_with("v21.") || l.starts_with("v22.") || l.starts_with("v23."))
    }));
    // No tab ever shows a commit's area prefix, and the Papers meta no longer appends "Library".
    for page in [&writing, &notes] {
        assert!(
            page.entries.iter().all(|e| !["Writing: ", "Notes: ", "Papers: "].iter().any(|p| e.title.starts_with(p))),
            "area prefix leaked: {:?}",
            page.entries.iter().map(|e| &e.title).collect::<Vec<_>>()
        );
    }
    let papers = list(s, id, HistoryArea::Papers, None, None).await.unwrap();
    assert!(
        papers.entries.iter().all(|e| !e.meta.as_deref().is_some_and(|m| m.ends_with("Library"))),
        "{:?}",
        papers.entries.iter().filter_map(|e| e.meta.clone()).collect::<Vec<_>>()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn history_pages_from_cache_per_area() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    let pv = s.vcs.project(id);
    let ctx = Ctx::from_state(s, id).unwrap();
    clean_working_tree(&root);
    for i in 0..120 {
        append(&root, CH3, &format!("Sentence number {i}.\n"));
        autosave_area(&ctx, &pv, vcs::Area::Writing, true).unwrap();
    }

    *pv.cache.lock().unwrap() = None;
    s.store.history_clear(&id.to_string()).unwrap();
    let t = Instant::now();
    let p1 = list(s, id, HistoryArea::Writing, None, None).await.unwrap();
    let cold = t.elapsed().as_millis();
    *pv.cache.lock().unwrap() = None;
    let t = Instant::now();
    let again = list(s, id, HistoryArea::Writing, None, None).await.unwrap();
    let cached = t.elapsed().as_millis();
    eprintln!("PERF history first page: cold {cold} ms, cached (app.db) {cached} ms");
    assert!(cached <= 500, "cached first page {cached} ms (budget 100 ms alone)");
    assert_eq!(p1, again);
    assert_eq!(p1.entries.len(), PAGE);
    assert_eq!(p1.entries[0].kind, HistoryKind::Autosave);
    assert_eq!(p1.entries[0].day_label, "Today");
    assert_eq!(p1.versions_label, format!("{} milestones", p1.latest_version.unwrap()));
    let p2 = list(s, id, HistoryArea::Writing, p1.next_cursor.clone(), None).await.unwrap();
    assert!(p2.next_cursor.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn export_autosaves_every_area_and_can_save_a_milestone() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    clean_working_tree(&root);
    let h = HookCtx::new(s, id, &root);
    let hooks = export_hooks::VersioningHooks;
    assert!(hooks.milestones_available(&h));

    append(&root, CH3, "\nExport me.\n");
    append(&root, &note_path(&root), "\nAlso export this note.\n");
    let t = Instant::now();
    let built = hooks.before_export(&h, "Supervisor review", false).unwrap();
    eprintln!("PERF autosave before export: {} ms", t.elapsed().as_millis());
    assert!(built.starts_with("built from v"), "{built}");
    assert!(vcs::changed_paths(&root, &Scope::All).unwrap().is_empty(), "all areas autosaved");
    let prepared = vcs::head_id(&root).unwrap();
    // The user keeps typing while the PDF compiles: the milestone still tags the built commit.
    append(&root, CH3, "\nWritten while the PDF compiles.\n");
    let ctx = Ctx::from_state(s, id).unwrap();
    autosave_area(&ctx, &s.vcs.project(id), vcs::Area::Writing, true).unwrap();
    assert_ne!(vcs::head_id(&root).unwrap(), prepared);

    let pdf = root.join("exports/Thesis_review.pdf");
    std::fs::create_dir_all(pdf.parent().unwrap()).unwrap();
    std::fs::write(&pdf, b"%PDF-1.7 demo").unwrap();
    let record = ExportRecordDto {
        id: "x".into(),
        file_name: "x.pdf".into(),
        path: pdf.display().to_string(),
        preset_id: "review".into(),
        preset_name: "Supervisor review".into(),
        pages: Some(38),
        bytes: 13,
        version: Some(built.clone()),
        created_at: String::new(),
        exists: true,
    };
    let before = vcs::latest_version(&root).unwrap().unwrap().0;
    hooks.after_export(&h, &record, Some("Sent to supervisor"));
    let m = vcs::milestones(&root).unwrap().into_iter().find(|m| m.version == Some(before + 1)).unwrap();
    assert_eq!(m.title, "Sent to supervisor");
    assert_eq!(m.commit, prepared, "the milestone tags the commit the PDF was built from");
    assert_eq!(m.export.as_deref(), Some("exports/Thesis_review.pdf"));
    assert_eq!(m.export_pages, Some(38));
    assert_eq!(m.export_sha.as_ref().map(String::len), Some(64));
    assert_eq!(hooks.diff_base(&h, "last-milestone"), Some(format!("v{}", before + 1)));
}

#[tokio::test(flavor = "multi_thread")]
async fn notes_and_papers_subjects_are_area_summaries() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    clean_working_tree(&root);
    let pv = s.vcs.project(id);
    let ctx = Ctx::from_state(s, id).unwrap();

    append(&root, &note_path(&root), "\nA fresh sentence from the test.\n");
    let h = autosave_area(&ctx, &pv, vcs::Area::Notes, true).unwrap().unwrap();
    assert!(vcs::head_message(&root).unwrap().starts_with("Notes: Edited "), "{:?}", vcs::head_message(&root));
    assert_one_area(&root, &h);

    let first = std::fs::read_dir(root.join("library/papers")).unwrap().flatten().next().unwrap().path();
    append(&root, &rel(&root, &first), "\n");
    let h = autosave_area(&ctx, &pv, vcs::Area::Papers, true).unwrap().unwrap();
    let msg = vcs::head_message(&root).unwrap();
    assert!(msg.starts_with("Papers: "), "{msg}");
    assert_one_area(&root, &h);
}

#[tokio::test(flavor = "multi_thread")]
async fn note_edits_become_history_rows() {
    let d = demo();
    let (s, id) = (&d.state, d.thesis);
    let page =
        crate::services::notes::list(s, Some(id), NotesQuery { filter: Default::default(), ..Default::default() })
            .await
            .unwrap();
    let item = page.items.first().expect("seeded notes");
    crate::services::notes::save(
        s,
        id,
        item.id.clone(),
        format!("{}\n\nA fresh sentence from the test.", item.excerpt),
    )
    .await
    .unwrap();
    autosave_now(s, id).await.unwrap();
    let notes = list(s, id, HistoryArea::Notes, None, None).await.unwrap();
    let top = &notes.entries[0];
    assert!(top.title.starts_with("Edited"), "{}", top.title);
    assert!(top.meta.as_deref().is_some_and(|m| m.contains("words")), "{:?}", top.meta);
}

#[tokio::test(flavor = "multi_thread")]
async fn notes_compare_returns_the_three_edited_notes() {
    let d = demo();
    let (s, id) = (&d.state, d.thesis);
    let notes = list(s, id, HistoryArea::Notes, None, None).await.unwrap();
    let autosaves: Vec<_> = notes.entries.iter().filter(|e| e.kind == HistoryKind::Autosave).collect();
    let edited = autosaves.iter().find(|e| e.title == "Edited 3 notes").expect("edited-notes row");
    let base = autosaves.iter().find(|e| e.id != edited.id && e.time < edited.time).expect("previous notes row");
    let c = notes_compare(s, id, base.id.clone(), edited.id.clone()).await.unwrap();
    assert_eq!(c.notes.len(), 3);
    let titles: Vec<&str> = c.notes.iter().map(|n| n.title.as_str()).collect();
    assert!(titles.contains(&"Sequence vs. token retrieval"), "{titles:?}");
    let seq = c.notes.iter().find(|n| n.title == "Sequence vs. token retrieval").unwrap();
    assert_eq!(seq.status, CompareStatus::Modified);
    assert!(seq.spans.iter().any(|s| s.kind == DiffSpanKind::Insert && s.text.contains("That difference")));
    assert!(c.summary.contains("3 notes"));
}

#[tokio::test(flavor = "multi_thread")]
async fn papers_compare_returns_self_rag_new_edited_removed() {
    let d = demo();
    let (s, id) = (&d.state, d.thesis);
    // Resolve the per-area labels through the Papers history page (they are commit ids for the
    // comparison commands, not global revisions).
    let page = list(s, id, HistoryArea::Papers, None, None).await.unwrap();
    let by_label = |label: &str| page.entries.iter().find(|e| e.label.as_deref() == Some(label)).unwrap().id.clone();
    let c = papers_compare(s, id, by_label("v22"), by_label("v22.3")).await.unwrap();
    let selfrag = c.papers.iter().find(|p| p.citekey == "corrigan2024segmentlevel").unwrap();
    assert!(
        selfrag.highlights.iter().any(|h| h.status == CompareStatus::Added && h.quote.contains("adaptively retrieve"))
    );
    assert!(selfrag.highlights.iter().any(|h| h.status == CompareStatus::Removed && h.page == 1));
    assert_eq!(selfrag.margin_notes.len(), 2, "{:?}", selfrag.margin_notes);
    assert_eq!(c.papers_added, 2);
    assert_eq!(c.papers_removed, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn quit_settles_every_area() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    clean_working_tree(&root);
    append(&root, CH3, "\nTyped just before quitting.\n");
    append(&root, &note_path(&root), "\nNote before quitting.\n");
    s.vcs.register(Ctx::from_state(s, id).unwrap());
    on_quit_blocking(&s.vcs, std::time::Duration::from_secs(5));
    assert!(vcs::changed_paths(&root, &Scope::All).unwrap().is_empty());
    let msg = vcs::head_message(&root).unwrap();
    assert!(msg.contains("Thesis-Area: "), "{msg}");
}

// ── Restore per area (Issue 4 §7) ───────────────────────────────────────────

fn snapshot(root: &Path, dirs: &[&str]) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, rel: &str, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        let Ok(entries) = std::fs::read_dir(root.join(rel)) else { return };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let child = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            if e.path().is_dir() {
                walk(root, &child, out);
            } else if let Ok(bytes) = std::fs::read(e.path()) {
                out.insert(child, bytes);
            }
        }
    }
    let mut out = Default::default();
    for d in dirs {
        walk(root, d, &mut out);
    }
    out
}

fn notes_at(root: &Path, rev: &str) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(root.join("notes"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "md"))
        .filter_map(|e| e.file_name().to_str().map(|n| format!("notes/{n}")))
        .filter(|p| vcs::file_at(root, rev, p).ok().flatten().is_some())
        .collect();
    out.sort();
    out
}

fn papers_at(root: &Path, rev: &str) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(root.join("library/papers"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "toml"))
        .filter_map(|e| e.file_name().to_str().map(|n| format!("library/papers/{n}")))
        .filter(|p| vcs::file_at(root, rev, p).ok().flatten().is_some())
        .collect();
    out.sort();
    out
}

fn notes_title(root: &Path, path: &str) -> String {
    std::fs::read_to_string(root.join(path))
        .ok()
        .and_then(|t| notes::NoteFile::parse(&t).ok())
        .map(|n| n.meta.title)
        .unwrap_or_else(|| path.to_string())
}

fn request(target: &str, area: HistoryArea, scope: RestoreScope) -> RestoreRequest {
    RestoreRequest { target: target.into(), area, scope }
}

#[tokio::test(flavor = "multi_thread")]
async fn restore_writing_leaves_notes_and_library_byte_identical_and_undo_is_exact() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    clean_working_tree(&root);
    let chapters_before = snapshot(&root, &["chapters"]);
    let main_before = std::fs::read(root.join("main.typ")).unwrap();
    let thesis_before = std::fs::read(root.join("thesis.toml")).unwrap();
    let others_before = snapshot(&root, &["notes", "library"]);
    let r = restore(s, id, request("v23", HistoryArea::Writing, RestoreScope::All)).await.unwrap();
    assert_eq!(r.entry.kind, HistoryKind::Restore);
    assert_eq!(r.entry.area, HistoryArea::Writing);
    assert_eq!(r.entry.title, "Restored Chapter 3 from v23");
    assert_eq!(r.toast_title, "Writing restored to v23");
    assert_eq!(snapshot(&root, &["notes", "library"]), others_before, "notes and papers stay as they are");

    let u = undo_restore(s, id, r.undo_token).await.unwrap();
    assert_eq!(u.entry.kind, HistoryKind::Restore);
    assert_eq!(snapshot(&root, &["chapters"]), chapters_before, "chapters byte-identical after Undo");
    assert_eq!(std::fs::read(root.join("main.typ")).unwrap(), main_before);
    assert_eq!(std::fs::read(root.join("thesis.toml")).unwrap(), thesis_before, "thesis.toml keeps identity/VCS");
    assert_eq!(snapshot(&root, &["notes", "library"]), others_before);
}

#[tokio::test(flavor = "multi_thread")]
async fn undo_keeps_text_typed_after_the_restore_in_history() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    clean_working_tree(&root);
    let r = restore(s, id, request("v23", HistoryArea::Writing, RestoreScope::All)).await.unwrap();
    append(&root, CH3, "\nTyped after the restore.\n");
    let u = undo_restore(s, id, r.undo_token).await.unwrap();
    assert_eq!(u.entry.kind, HistoryKind::Restore);
    let parent = u.entry.parent.as_deref().expect("undo restore has a parent");
    let text = vcs::file_at(&root, parent, CH3).unwrap().expect("the autosave is in history");
    assert!(text.contains("Typed after the restore"), "the typed text was lost");
    assert_eq!(vcs::entry_of(&root, parent).unwrap().kind, Kind::Autosave);
}

#[tokio::test(flavor = "multi_thread")]
async fn restore_preview_labels_both_scopes_per_area() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    clean_working_tree(&root);

    // Writing: "Only Chapter 3 · Retrieval Strategies" + the whole writing.
    let writing = restore_preview(s, id, request("v23", HistoryArea::Writing, RestoreScope::Paths(vec![CH3.into()])))
        .await
        .unwrap();
    assert_eq!(writing.title, "Restore your writing to v23?");
    let only = writing.only_file.expect("chapter option");
    assert_eq!(only.label, "Only Chapter 3 · Retrieval Strategies");
    assert!(only.default_checked);
    assert_eq!(writing.all_label, "All of my writing · every chapter and the document settings");

    // Notes: the selected note becomes the default scope and names the title.
    let note = notes_at(&root, "v23").into_iter().next().expect("a note at v23");
    let notes = restore_preview(s, id, request("v23", HistoryArea::Notes, RestoreScope::Paths(vec![note.clone()])))
        .await
        .unwrap();
    assert_eq!(notes.title, "Restore this note to v23?");
    assert_eq!(
        notes.only_file.as_ref().expect("note option").label,
        format!("Only this note · {}", notes_title(&root, &note))
    );
    assert!(notes.all_label.starts_with("All notes · "), "{}", notes.all_label);
    assert!(notes.all_label.contains("change"), "{}", notes.all_label);
    assert!(notes.compared_with_now.label.contains("word"), "{}", notes.compared_with_now.label);

    // Papers: the whole-list label counts the changed paper files.
    let papers = restore_preview(s, id, request("v22.3", HistoryArea::Papers, RestoreScope::All)).await.unwrap();
    assert_eq!(papers.title, "Restore your papers to v22.3?");
    assert!(papers.all_label.starts_with("The whole paper list · "), "{}", papers.all_label);
}

#[tokio::test(flavor = "multi_thread")]
async fn restore_notes_one_all_and_a_deleted_note_comes_back() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    clean_working_tree(&root);
    let notes: Vec<String> = vcs::area_restore_paths(&root, "v23", vcs::Area::Notes, None)
        .unwrap()
        .into_iter()
        .filter(|p| vcs::file_at(&root, "v23", p).ok().flatten().is_some())
        .collect();
    assert!(notes.len() >= 2, "{notes:?}");
    let (one, two) = (notes[0].clone(), notes[1].clone());
    let one_target = vcs::file_at(&root, "v23", &one).unwrap().unwrap();
    let two_before = std::fs::read(root.join(&two)).unwrap();
    let others = snapshot(&root, &["chapters", "library"]);
    let r = restore(s, id, request("v23", HistoryArea::Notes, RestoreScope::Paths(vec![one.clone()]))).await.unwrap();
    assert_eq!(r.entry.title, format!("Restored {} from v23", notes_title(&root, &one)));
    assert_eq!(std::fs::read(root.join(&one)).unwrap(), one_target.as_bytes());
    assert_eq!(std::fs::read(root.join(&two)).unwrap(), two_before, "only the chosen note");
    assert_eq!(snapshot(&root, &["chapters", "library"]), others);

    std::fs::remove_file(root.join(&two)).unwrap();
    let two_target = vcs::file_at(&root, "v23", &two).unwrap().unwrap();
    let r = restore(s, id, request("v23", HistoryArea::Notes, RestoreScope::Paths(vec![two.clone()]))).await.unwrap();
    assert_eq!(std::fs::read(root.join(&two)).unwrap(), two_target.as_bytes(), "deleted note comes back");
    assert_eq!(r.toast_title, "Notes restored to v23");

    let others = snapshot(&root, &["chapters", "library"]);
    let r = restore(s, id, request("v23", HistoryArea::Notes, RestoreScope::All)).await.unwrap();
    assert!(r.entry.title.starts_with("Restored ") && r.entry.title.ends_with("from v23"), "{}", r.entry.title);
    for p in notes_at(&root, "v23") {
        assert_eq!(
            std::fs::read(root.join(&p)).unwrap(),
            vcs::file_at(&root, "v23", &p).unwrap().unwrap().as_bytes(),
            "{p}"
        );
    }
    assert_eq!(snapshot(&root, &["chapters", "library"]), others);
}

#[tokio::test(flavor = "multi_thread")]
async fn restore_papers_one_and_all_regenerates_refs_bib() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    clean_working_tree(&root);
    let papers = papers_at(&root, "v22.3");
    assert!(papers.len() >= 2, "{papers:?}");
    let (one, two) = (papers[0].clone(), papers[1].clone());
    let one_target = vcs::file_at(&root, "v22.3", &one).unwrap().unwrap();
    let two_before = std::fs::read(root.join(&two)).unwrap();
    let others = snapshot(&root, &["chapters", "notes"]);
    let r =
        restore(s, id, request("v22.3", HistoryArea::Papers, RestoreScope::Paths(vec![one.clone()]))).await.unwrap();
    assert!(r.entry.title.starts_with("Restored "), "{}", r.entry.title);
    assert_eq!(std::fs::read(root.join(&one)).unwrap(), one_target.as_bytes());
    assert_eq!(std::fs::read(root.join(&two)).unwrap(), two_before, "only the chosen paper");
    assert_eq!(snapshot(&root, &["chapters", "notes"]), others);
    assert!(!library::LibraryService::new(&root).regenerate_bib().unwrap(), "refs.bib already regenerated");

    let r = restore(s, id, request("v22.3", HistoryArea::Papers, RestoreScope::All)).await.unwrap();
    assert_eq!(r.entry.title, "Restored the paper list from v22.3");
    assert!(root.join("library/collections.toml").is_file());
    let bib = std::fs::read_to_string(root.join("refs.bib")).unwrap();
    let last = papers_at(&root, "v22.3").into_iter().last().unwrap();
    let key = last.rsplit('/').next().unwrap().trim_end_matches(".toml");
    assert!(bib.contains(key), "refs.bib mentions {key}:\n{bib}");
    assert!(!library::LibraryService::new(&root).regenerate_bib().unwrap());
    assert_eq!(snapshot(&root, &["chapters", "notes"]), others);
}

#[tokio::test(flavor = "multi_thread")]
async fn changed_files_lists_modified_paths() {
    let d = demo();
    clean_working_tree(&d.thesis_root);
    assert!(changed_files(&d.state, d.thesis).await.unwrap().is_empty());
    append(&d.thesis_root, CH3, "\nA sentence that exists only on disk.\n");
    let files = changed_files(&d.state, d.thesis).await.unwrap();
    assert!(files.contains(&CH3.to_string()), "{files:?}");
}
