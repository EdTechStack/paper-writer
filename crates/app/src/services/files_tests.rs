//! Folder pane + bibliography on the demo world: tree, create/rename/trash/import,
//! chapter renames that keep `thesis.toml` and `main.typ` in sync, `.bib` parsing.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tw_core::{ErrorKind, Paths, ProjectId};

use super::*;
use crate::cli::Cli;
use crate::commands::write::DocChange;
use crate::events::{DocExternalKind, VcsStatus, WriteEvent};
use crate::state::Notifier;

#[derive(Default)]
struct Events {
    write: Mutex<Vec<WriteEvent>>,
    fs: Mutex<Vec<FsChanged>>,
}

impl Notifier for Events {
    fn projects_changed(&self) {}
    fn fs_changed(&self, e: FsChanged) {
        self.fs.lock().unwrap().push(e);
    }
    fn vcs_status(&self, _: VcsStatus) {}
    fn write_event(&self, e: WriteEvent) {
        self.write.lock().unwrap().push(e);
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
    let state = AppState::new(Cli::default(), paths, store).unwrap();
    let events = Arc::new(Events::default());
    state.set_notifier(events.clone());
    Demo { _tmp: tmp, state, id, root, events }
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

fn find<'a>(nodes: &'a [FileNode], path: &str) -> &'a FileNode {
    for n in nodes {
        if n.path == path {
            return n;
        }
        if path.starts_with(&format!("{}/", n.path)) {
            return find(&n.children, path);
        }
    }
    panic!("no node {path}");
}

/// Every `#include` in `main.typ` exists and is a chapter of the outline.
fn assert_build_consistent(root: &Path) {
    let main = read(root, "main.typ");
    let m = tw_core::project::Manifest::parse(&read(root, "thesis.toml")).unwrap();
    let includes: Vec<String> =
        doc_tools::includes(doc_tools::Lang::Typst, &main).into_iter().map(|i| i.path).collect();
    let chapters: Vec<String> = m.outline.chapters.iter().map(|c| c.file.clone()).collect();
    assert_eq!(includes, chapters, "main.typ includes = outline");
    for c in &chapters {
        assert!(root.join(c).is_file(), "{c} exists");
    }
}

#[tokio::test]
async fn tree_lists_the_project_folders_first_with_details() {
    let d = demo();
    std::fs::create_dir_all(d.root.join("figures")).unwrap();
    std::fs::write(d.root.join("figures/Plot.png"), "png").unwrap();
    std::fs::write(d.root.join("figures/arch.svg"), "<svg/>").unwrap();
    std::fs::write(d.root.join("dictionary.txt"), "Typst\n").unwrap();
    std::fs::write(d.root.join(".DS_Store"), "x").unwrap();
    std::fs::create_dir_all(d.root.join("exports")).unwrap();
    std::fs::write(d.root.join("exports/thesis.pdf"), "%PDF").unwrap();
    std::fs::create_dir_all(d.root.join(".thesis")).unwrap();

    let tree = tree(&d.state, d.id).await.unwrap();
    let names: Vec<&str> = tree.iter().map(|n| n.name.as_str()).collect();
    assert!(!names.iter().any(|n| [".git", ".thesis", "exports", ".DS_Store"].contains(n)), "{names:?}");
    let first_file = tree.iter().position(|n| !n.is_dir).unwrap();
    assert!(tree[..first_file].iter().all(|n| n.is_dir) && tree[first_file..].iter().all(|n| !n.is_dir));
    let dirs: Vec<&str> = tree[..first_file].iter().map(|n| n.name.as_str()).collect();
    assert_eq!(dirs, ["chapters", "figures", "library", "notes"]);
    let files: Vec<&str> = tree[first_file..].iter().map(|n| n.name.as_str()).collect();
    let mut sorted = files.clone();
    sorted.sort_by_key(|n| n.to_lowercase());
    assert_eq!(files, sorted, "case-insensitive order");

    let ch = find(&tree, "chapters");
    assert_eq!((ch.kind, ch.detail.as_deref()), (FileNodeKind::Folder, Some("6")));
    let retrieval = find(&tree, "chapters/03-retrieval.typ");
    assert_eq!((retrieval.kind, retrieval.detail.as_deref()), (FileNodeKind::Typ, Some("Retrieval Strategies")));
    assert_eq!(find(&tree, "template.typ").detail.as_deref(), Some("Document Settings"));
    assert_eq!(
        find(&tree, "refs.bib").detail.as_deref(),
        Some("129 references"),
        "128 library papers + hollister2023tutorial"
    );
    assert_eq!(find(&tree, "refs.bib").kind, FileNodeKind::Bib);
    assert_eq!(find(&tree, "dictionary.txt").detail.as_deref(), Some("Spelling"));
    assert_eq!(find(&tree, "thesis.toml").kind, FileNodeKind::Toml);
    assert_eq!(find(&tree, "main.typ").detail, None);
    let figs = find(&tree, "figures");
    assert_eq!(figs.children.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["arch.svg", "Plot.png"]);
    assert_eq!(find(&tree, "figures/Plot.png").kind, FileNodeKind::Image);
}

#[tokio::test]
async fn create_validates_paths() {
    let d = demo();
    assert_eq!(create(&d.state, d.id, "notes/ideas.md", false).await.unwrap(), "notes/ideas.md");
    assert!(d.root.join("notes/ideas.md").is_file());
    create(&d.state, d.id, "figures", true).await.unwrap();
    assert!(d.root.join("figures").is_dir());
    let e = create(&d.state, d.id, "notes/ideas.md", false).await.unwrap_err();
    assert_eq!(e.kind, ErrorKind::Conflict);
    for bad in ["../evil.typ", "/etc/x", ".git/config", ".thesis/ui.json", "exports/x.pdf", "a/../../b", ""] {
        let e = create(&d.state, d.id, bad, false).await.unwrap_err();
        assert_eq!(e.kind, ErrorKind::Invalid, "{bad}");
    }
    // A symlink out of the project is not a way out.
    #[cfg(unix)]
    {
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), d.root.join("link")).unwrap();
        assert_eq!(create(&d.state, d.id, "link/x.typ", false).await.unwrap_err().kind, ErrorKind::Invalid);
    }
    assert!(d.events.fs.lock().unwrap().iter().any(|e| e.paths == ["notes/ideas.md"]), "fs://changed emitted");
}

#[tokio::test]
async fn renaming_a_chapter_keeps_outline_main_and_open_buffer_in_sync() {
    let d = demo();
    let s = d.state.write.get(&d.state, d.id).unwrap();
    let from = "chapters/03-retrieval.typ";
    let to = "chapters/03-retrieval-strategies.typ";
    let snap = s.open_doc(from).await.unwrap();
    s.edit(from, snap.rev, vec![DocChange { from: 0, to: 0, insert: "// unsaved\n".into() }]).await.unwrap();

    assert_eq!(rename(&d.state, d.id, from, to).await.unwrap(), to);
    assert!(!d.root.join(from).exists());
    assert!(read(&d.root, to).starts_with("// unsaved\n"), "dirty buffer written before the move");
    assert!(read(&d.root, "main.typ").contains("#include \"chapters/03-retrieval-strategies.typ\""));
    assert_build_consistent(&d.root);
    let m = tw_core::project::Manifest::parse(&read(&d.root, "thesis.toml")).unwrap();
    assert_eq!(m.outline.chapters[2].title, "Retrieval Strategies");
    // The buffer moved: editing at the new path works, the old one is gone.
    let moved = s.open_doc(to).await.unwrap();
    assert!(moved.text.starts_with("// unsaved\n"));
    assert!(s.edit(to, moved.rev, vec![DocChange { from: 0, to: 0, insert: "x".into() }]).await.is_ok());
    assert!(s.edit(from, 0, vec![]).await.is_err());
    // Editors follow: `doc://external { path: old, kind: deleted, snapshot.path: new }`.
    let ev = std::mem::take(&mut *d.events.write.lock().unwrap());
    assert!(ev.iter().any(|e| matches!(e, WriteEvent::DocExternal(x)
        if x.path == from && x.kind == DocExternalKind::Deleted
            && x.snapshot.as_ref().is_some_and(|s| s.path == to))));
    assert!(ev.iter().any(|e| matches!(e, WriteEvent::OutlineChanged(_))));
    // Existing target → conflict; a folder can't go into itself.
    let e = rename(&d.state, d.id, to, "chapters/01-introduction.typ").await.unwrap_err();
    assert_eq!(e.kind, ErrorKind::Conflict);
    let e = rename(&d.state, d.id, "chapters", "chapters/sub").await.unwrap_err();
    assert_eq!(e.kind, ErrorKind::Invalid);
}

#[tokio::test]
async fn renaming_the_chapters_folder_moves_every_chapter() {
    let d = demo();
    rename(&d.state, d.id, "chapters", "kapitel").await.unwrap();
    assert_build_consistent(&d.root);
    let m = tw_core::project::Manifest::parse(&read(&d.root, "thesis.toml")).unwrap();
    assert!(m.outline.chapters.iter().all(|c| c.file.starts_with("kapitel/")));
    // Plain files: no outline change.
    rename(&d.state, d.id, "refs.bib", "references.bib").await.unwrap();
    assert!(d.root.join("references.bib").is_file());
}

#[tokio::test]
async fn trashing_a_chapter_removes_it_from_outline_and_main() {
    let d = demo();
    let s = d.state.write.get(&d.state, d.id).unwrap();
    let file = "chapters/05-discussion.typ";
    s.open_doc(file).await.unwrap();
    trash(&d.state, d.id, file).await.unwrap();
    assert!(!d.root.join(file).exists());
    assert!(!read(&d.root, "main.typ").contains("05-discussion"));
    assert_build_consistent(&d.root);
    assert_eq!(s.outline().await.unwrap().chapters.len(), 5);
    assert!(d.events.write.lock().unwrap().iter().any(|e| matches!(e, WriteEvent::DocExternal(x)
        if x.path == file && x.kind == DocExternalKind::Deleted && x.snapshot.is_none())));
    assert_eq!(trash(&d.state, d.id, file).await.unwrap_err().kind, ErrorKind::NotFound);
    assert_eq!(trash(&d.state, d.id, ".git").await.unwrap_err().kind, ErrorKind::Invalid);
}

#[tokio::test]
async fn import_copies_with_finder_style_suffixes() {
    let d = demo();
    let src_dir = tempfile::tempdir().unwrap();
    let plot = src_dir.path().join("plot.png");
    let readme = src_dir.path().join("README");
    std::fs::write(&plot, "png").unwrap();
    std::fs::write(&readme, "hi").unwrap();
    let srcs = vec![plot.display().to_string(), readme.display().to_string()];
    assert_eq!(import(&d.state, d.id, srcs.clone(), "figures").await.unwrap(), ["figures/plot.png", "figures/README"]);
    assert_eq!(
        import(&d.state, d.id, srcs.clone(), "figures").await.unwrap(),
        ["figures/plot 2.png", "figures/README 2"]
    );
    assert_eq!(import(&d.state, d.id, srcs[..1].to_vec(), "figures").await.unwrap(), ["figures/plot 3.png"]);
    assert_eq!(read(&d.root, "figures/plot 3.png"), "png");
    let e = import(&d.state, d.id, vec!["relative.png".into()], "figures").await.unwrap_err();
    assert_eq!(e.kind, ErrorKind::NotFound);
    assert_eq!(import(&d.state, d.id, srcs, "../x").await.unwrap_err().kind, ErrorKind::Invalid);
}

#[tokio::test]
async fn bib_entries_of_the_demo() {
    let d = demo();
    let entries = bib_entries(&d.state, d.id).await.unwrap();
    assert_eq!(entries.len(), 129, "128 library papers + hollister2023tutorial");
    let foreign = entries.iter().filter(|e| e.key == "hollister2023tutorial").count();
    assert_eq!(foreign, 1, "the foreign tutorial");
    let selfrag = entries.iter().find(|e| e.key == "corrigan2024segmentlevel").unwrap();
    assert_eq!(selfrag.authors, ["Corrigan", "Vogel", "Costa", "Horvat", "Novak"]);
    assert_eq!(selfrag.year.as_deref(), Some("2024"));
    assert_eq!(selfrag.title, "Segment-Level Checking for Grounded Answer Generation");
    assert_eq!(selfrag.venue.as_deref(), Some("ICLR"));
    assert_eq!((selfrag.entry_type.as_str(), selfrag.file.as_str()), ("inproceedings", "refs.bib"));
    let lewis = entries.iter().find(|e| e.key == "abernathy2020selecting").unwrap();
    assert!(lewis.authors.contains(&"Ravenscroft".to_string()), "{:?}", lewis.authors);
    assert_eq!(lewis.title, "Selecting Evidence before Writing Grounded Answers");
    // Library bibliographies (Issue 3) are not the project's references.
    std::fs::create_dir_all(d.root.join("library")).unwrap();
    std::fs::write(d.root.join("library/lib.bib"), "@misc{libonly, title={X}}").unwrap();
    std::fs::write(d.root.join("extra.bib"), "@book{knuth1984, author={Knuth, Donald E.}, title={The {\\TeX}book}, publisher={Addison-Wesley}, date={1984-01}}").unwrap();
    let entries = bib_entries(&d.state, d.id).await.unwrap();
    assert!(!entries.iter().any(|e| e.key == "libonly"));
    let knuth = entries.iter().find(|e| e.key == "knuth1984").unwrap();
    assert_eq!((knuth.year.as_deref(), knuth.venue.as_deref()), (Some("1984"), Some("Addison-Wesley")));
    assert_eq!(knuth.file, "extra.bib");
}

#[test]
fn bib_parsing_survives_a_broken_entry_and_strips_latex() {
    let text = "@article{good1,\n  author = {van der Berg, Jan and M{\\\"u}ller, Anna},\n  title = {On \\emph{Robust} {RAG} \\& More},\n  journal = {J. of Things},\n  year = 2021\n}\n\n@article{broken,\n  title = {Unclosed\n\n@misc{good2, title={Second}, year={2020}}\n";
    let entries = parse_bib("refs.bib", text);
    let keys: Vec<&str> = entries.iter().map(|e| e.key.as_str()).collect();
    assert!(keys.contains(&"good1"), "{keys:?}");
    let g = &entries[0];
    assert_eq!(g.authors, ["van der Berg", "Müller"]);
    assert_eq!(g.title, "On Robust RAG & More");
    assert_eq!((g.year.as_deref(), g.venue.as_deref()), (Some("2021"), Some("J. of Things")));
    assert_eq!(clean_latex("{SIR-{AG}}~x  y"), "SIR-AG x y");
    // Cached by content: same text → same Arc.
    let a = parse_bib_cached("t.bib", text);
    assert!(Arc::ptr_eq(&a, &parse_bib_cached("t.bib", text)));
    assert!(!Arc::ptr_eq(&a, &parse_bib_cached("t.bib", "@misc{x, title={Y}}")));
}

#[tokio::test]
async fn hints_and_preview_state_share_ui_json_with_the_blob() {
    let d = demo();
    crate::services::write::set_ui_state(&d.state, d.id, r#"{"split":0.5}"#.into()).await.unwrap();
    assert!(hints_seen(&d.state, d.id).await.unwrap().is_empty());
    hint_mark_seen(&d.state, d.id, "preview-select").await.unwrap();
    hint_mark_seen(&d.state, d.id, "preview-select").await.unwrap();
    assert_eq!(hints_seen(&d.state, d.id).await.unwrap(), ["preview-select"]);
    let st = PreviewWindowState { x: Some(10.0), y: Some(20.0), width: 700.0, height: 800.0, zoom: Some(1.25) };
    preview_window_state_set(&d.state, d.id, st.clone()).await.unwrap();
    assert_eq!(preview_window_state_get(&d.state, d.id).await.unwrap(), Some(st));
    // Later sets only change the zoom (the frame is saved by the window itself).
    let other = PreviewWindowState { x: None, y: None, width: 1.0, height: 1.0, zoom: None };
    preview_window_state_set(&d.state, d.id, other).await.unwrap();
    let got = preview_window_state_get(&d.state, d.id).await.unwrap().unwrap();
    assert_eq!((got.width, got.zoom), (700.0, None));
    let session = crate::services::write::open_session(&d.state, d.id).await.unwrap();
    assert_eq!(session.ui_state.as_deref(), Some(r#"{"split":0.5}"#), "blob untouched");
}

#[test]
fn fresh_install_recompiles_on_every_keystroke() {
    // §B2: no settings.toml → `Keystroke` (sessions take the editor settings from the state).
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::under(tmp.path());
    paths.ensure().unwrap();
    assert!(!paths.settings().exists());
    let store = store::Store::open(&paths.db()).unwrap();
    let state = AppState::new(Cli::default(), paths, store).unwrap();
    assert_eq!(state.settings().editor.live_preview, tw_core::settings::LivePreview::Keystroke);
    assert!(!state.settings().editor.live_preview_user_set);
    // The demo world (seeded settings) gets it too.
    assert_eq!(demo().state.settings().editor.live_preview, tw_core::settings::LivePreview::Keystroke);
}
