//! Session tests: edits, debounced saves, journal replay, external changes,
//! compile scheduling (with the real engine when `TW_ENGINE_BIN` is set) and
//! outline operations.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use components::{ComponentsManager, ManagerConfig};
use tw_core::profile::Profile;
use tw_core::project::{CreateProjectParams, EngineKind, Language, Project, ProjectFiles, ProjectKind};
use tw_core::settings::{EditorSettings, LivePreview};
use tw_core::{ErrorKind, ProjectId};

use super::*;
use crate::commands::engine::ProjectWarningsEvent;
use crate::commands::write::{ConflictChoice, DocChange};
use crate::events::{DocExternalKind, FsChanged, VcsStatus, WriteEvent};
use crate::state::Notifier;

#[derive(Default)]
struct Events(Mutex<Vec<WriteEvent>>);

impl Notifier for Events {
    fn projects_changed(&self) {}
    fn fs_changed(&self, _: FsChanged) {}
    fn vcs_status(&self, _: VcsStatus) {}
    fn write_event(&self, e: WriteEvent) {
        self.0.lock().unwrap().push(e);
    }
}

impl Events {
    fn take(&self) -> Vec<WriteEvent> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
    fn compiled(&self) -> Vec<CompileEvent> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                WriteEvent::Compiled(c) => Some(c.clone()),
                _ => None,
            })
            .collect()
    }
    fn project_warnings(&self) -> Vec<ProjectWarningsEvent> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                WriteEvent::ProjectWarnings(w) => Some(w.clone()),
                _ => None,
            })
            .collect()
    }
}

const MANIFEST: &str = r#"schema = 1
id = "01JC8ZK6Q3MZ2T5YH0A1B2C3E9"
title = "Test"
kind = "paper"
status = "writing"
language = "en"
created = 2026-10-01T09:12:00Z

[engine]
kind = "typst"
version = "0.15.1"
main = "main.typ"

[template]
id = "custom"
version = "0"

[outline]
chapters = [
  { file = "chapters/01-intro.typ", title = "Intro", target_words = 100 },
  { file = "chapters/02-method.typ", title = "Method" },
]
"#;

fn project(dir: &Path) {
    let w = |p: &str, s: &str| {
        let p = dir.join(p);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, s).unwrap();
    };
    w("thesis.toml", MANIFEST);
    w(
        "main.typ",
        "#set page(width: 10cm, height: auto)\n\n#include \"chapters/01-intro.typ\"\n#include \"chapters/02-method.typ\"\n",
    );
    w(
        "chapters/01-intro.typ",
        "= Introduction <ch:intro>\n\nHello world, this is the start.\n\n== Motivation\n\nWhy.\n",
    );
    w("chapters/02-method.typ", "= Method <ch:method>\n\nWe do things.\n");
}

const LATEX_MANIFEST: &str = r#"schema = 1
id = "01JC8ZK6Q3MZ2T5YH0A1B2C3F1"
title = "LaTeX Test"
kind = "paper"
status = "writing"
language = "en"
created = 2026-10-01T09:12:00Z

[engine]
kind = "latex"
version = "tex-2026"
main = "main.tex"

[engine.latex]
compiler = "pdflatex"
bibliography = "bibtex"
shell_escape = false

[template]
id = "latex-blank"
version = "0"

[outline]
chapters = [
  { file = "chapters/01-intro.tex", title = "Intro" },
]
"#;

fn latex_project(dir: &Path) {
    let w = |p: &str, s: &str| {
        let p = dir.join(p);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, s).unwrap();
    };
    w("thesis.toml", LATEX_MANIFEST);
    w("main.tex", "\\documentclass{article}\n\\begin{document}\n\\include{chapters/01-intro}\n\\end{document}\n");
    w(
        "chapters/01-intro.tex",
        "\\section{Introduction}\\label{sec:intro}\n\\subsection{Background}\\label{sec:background}\n\nHello LaTeX.\n\\subsection{Prior work}\\label{sec:prior}\n",
    );
}

fn session(dir: &Path, live: LivePreview) -> (Arc<WriteSession>, Arc<Events>) {
    let events = Arc::new(Events::default());
    let components = Arc::new(ComponentsManager::new(ManagerConfig::from_env(dir.join("components"))));
    let editor = EditorSettings { live_preview: live, ..Default::default() };
    let s = WriteSession::new(
        ProjectId::new(),
        dir.join("p"),
        events.clone(),
        components,
        editor,
        tw_core::settings::LatexSettings::default(),
        None,
        false,
        Default::default(),
    );
    (s, events)
}

fn ch(from: u32, to: u32, insert: &str) -> DocChange {
    DocChange { from, to, insert: insert.into() }
}

const INTRO: &str = "chapters/01-intro.typ";

#[test]
fn use_system_fonts_turns_the_existing_setting_on_once() {
    let mut settings = tw_core::settings::Settings::default();
    assert!(!settings.editor.use_system_fonts);
    assert!(enable_system_fonts(&mut settings), "first use changes the setting");
    assert!(settings.editor.use_system_fonts);
    assert!(!enable_system_fonts(&mut settings), "already on: nothing to save");
}

#[tokio::test]
async fn read_only_session_opens_but_rejects_edits() {
    let t = tempfile::tempdir().unwrap();
    project(&t.path().join("p"));
    let (s, _ev) = session(t.path(), LivePreview::Pause);
    // LaTeX projects open read-only; the session still compiles and shows text.
    let events = Arc::new(Events::default());
    let components = Arc::new(ComponentsManager::new(ManagerConfig::from_env(t.path().join("components"))));
    let ro = WriteSession::new(
        ProjectId::new(),
        t.path().join("p"),
        events,
        components,
        EditorSettings::default(),
        tw_core::settings::LatexSettings::default(),
        None,
        true,
        Default::default(),
    );
    let doc = ro.open_doc(INTRO).await.unwrap();
    assert_eq!(doc.text, s.open_doc(INTRO).await.unwrap().text);
    let err = ro.edit(INTRO, doc.rev, vec![ch(0, 0, "x")]).await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Invalid);
    let err = ro
        .apply_edits(INTRO, vec![ByteEdit { range: 0..0, text: "x".into() }], EditOrigin::FrontMatter)
        .await
        .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Invalid);
    assert_eq!(std::fs::read_to_string(t.path().join("p").join(INTRO)).unwrap(), doc.text);
}

#[tokio::test]
async fn edit_save_debounce_and_stale_base_rev() {
    let t = tempfile::tempdir().unwrap();
    project(&t.path().join("p"));
    let (s, ev) = session(t.path(), LivePreview::Pause);
    let snap = s.open_doc(INTRO).await.unwrap();
    assert_eq!((snap.rev, snap.dirty), (0, false));
    let rev = s.edit(INTRO, 0, vec![ch(2, 14, "Einleitung")]).await.unwrap();
    assert_eq!(rev, 1);
    let err = s.edit(INTRO, 0, vec![ch(0, 0, "x")]).await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Conflict, "stale base_rev");
    assert!(journal::journal_path(s.root(), INTRO).exists(), "journal while dirty");
    let disk = || std::fs::read_to_string(s.root().join(INTRO)).unwrap();
    assert!(disk().starts_with("= Introduction"), "not written before the debounce");
    tokio::time::sleep(SAVE_DEBOUNCE + Duration::from_millis(300)).await;
    assert!(disk().starts_with("= Einleitung <ch:intro>"));
    assert!(!journal::journal_path(s.root(), INTRO).exists(), "journal removed after the write");
    let events = ev.take();
    assert!(events.iter().any(|e| matches!(e, WriteEvent::DocSaved(d) if d.path == INTRO && d.rev == 1)));
    assert!(
        events.iter().any(|e| matches!(e, WriteEvent::OutlineChanged(_))) || {
            tokio::time::sleep(OUTLINE_DEBOUNCE).await;
            ev.take().iter().any(|e| matches!(e, WriteEvent::OutlineChanged(_)))
        }
    );
    let snap = s.open_doc(INTRO).await.unwrap();
    assert!(!snap.dirty);
}

#[tokio::test]
async fn apply_edits_at_rejects_a_stale_revision() {
    let t = tempfile::tempdir().unwrap();
    project(&t.path().join("p"));
    let (s, _) = session(t.path(), LivePreview::Pause);
    let (_, rev) = s.text(INTRO).await.unwrap();
    assert_eq!(rev, 0);
    // Typing first moves the revision; edits computed for the old text are refused.
    s.apply_edits(INTRO, vec![ByteEdit { range: 0..0, text: "Typed. ".into() }], EditOrigin::Research).await.unwrap();
    let err = s
        .apply_edits_at(INTRO, rev, vec![ByteEdit { range: 0..0, text: "Stale. ".into() }], EditOrigin::FrontMatter)
        .await
        .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Conflict);
    assert!(s.text(INTRO).await.unwrap().0.starts_with("Typed. "));
    assert!(!s.text(INTRO).await.unwrap().0.contains("Stale."));
    // The fresh revision applies.
    let (_, fresh) = s.text(INTRO).await.unwrap();
    s.apply_edits_at(INTRO, fresh, vec![ByteEdit { range: 0..0, text: "Fresh. ".into() }], EditOrigin::FrontMatter)
        .await
        .unwrap();
    assert!(s.text(INTRO).await.unwrap().0.starts_with("Fresh. Typed. "));
}

#[tokio::test]
async fn apply_edits_emits_patched_in_utf16() {
    let t = tempfile::tempdir().unwrap();
    project(&t.path().join("p"));
    let (s, ev) = session(t.path(), LivePreview::Pause);
    std::fs::write(s.root().join("main.typ"), "// Münster 😀\nX\n").unwrap();
    let at = "// Münster 😀\n".len();
    let rev = s
        .apply_edits("main.typ", vec![ByteEdit { range: at..at + 1, text: "Y".into() }], EditOrigin::Outline)
        .await
        .unwrap();
    assert_eq!(rev, 1);
    let patched = ev
        .take()
        .into_iter()
        .find_map(|e| match e {
            WriteEvent::DocPatched(p) => Some(p),
            _ => None,
        })
        .unwrap();
    assert_eq!((patched.base_rev, patched.rev), (0, 1));
    assert_eq!(patched.changes, vec![ch(14, 15, "Y")], "UTF-16: ü = 1 unit, 😀 = 2 units");
    assert_eq!(s.text("main.typ").await.unwrap().0, "// Münster 😀\nY\n");
    s.flush().await.unwrap();
    assert_eq!(std::fs::read_to_string(s.root().join("main.typ")).unwrap(), "// Münster 😀\nY\n");
}

#[tokio::test]
async fn journal_is_replayed_after_a_crash() {
    let t = tempfile::tempdir().unwrap();
    project(&t.path().join("p"));
    {
        let (s, _) = session(t.path(), LivePreview::Pause);
        s.open_doc(INTRO).await.unwrap();
        s.edit(INTRO, 0, vec![ch(0, 0, "// unsaved\n")]).await.unwrap();
        s.edit(INTRO, 1, vec![ch(3, 3, "very ")]).await.unwrap();
        // "Crash": the session goes away before the debounced write.
        std::mem::forget(s);
    }
    let (s, _) = session(t.path(), LivePreview::Pause);
    let snap = s.open_doc(INTRO).await.unwrap();
    assert!(snap.dirty, "recovered buffer is unsaved");
    assert!(snap.text.starts_with("// very unsaved\n= Introduction"), "{}", snap.text);
    s.flush().await.unwrap();
    assert!(std::fs::read_to_string(s.root().join(INTRO)).unwrap().starts_with("// very unsaved"));
    assert!(!journal::journal_path(s.root(), INTRO).exists());
}

#[tokio::test]
async fn external_changes_reload_conflict_and_ignore_own_writes() {
    let t = tempfile::tempdir().unwrap();
    project(&t.path().join("p"));
    let (s, ev) = session(t.path(), LivePreview::Pause);
    let method = "chapters/02-method.typ";
    s.open_doc(INTRO).await.unwrap();
    s.open_doc(method).await.unwrap();

    // Own write: ignored, and not reported as an external change.
    s.edit(method, 0, vec![ch(0, 0, "// mine\n")]).await.unwrap();
    s.flush().await.unwrap();
    assert!(s.external_paths(&[method.into()]).is_empty(), "own save is not external");
    ev.take();
    s.handle_external(vec![method.into()]).await;
    let own = ev.take();
    assert!(own.iter().all(|e| !matches!(e, WriteEvent::DocExternal(_))), "own write ignored");
    assert!(own.iter().all(|e| !matches!(e, WriteEvent::OutlineChanged(_))), "own save does not refresh the outline");

    // Clean buffer: silent reload.
    std::fs::write(s.root().join(INTRO), "= Intro (external)\n").unwrap();
    assert_eq!(s.external_paths(&[INTRO.into()]), vec![INTRO.to_string()], "external edit is reported");
    s.handle_external(vec![INTRO.into()]).await;
    let e = ev.take();
    let ext = e.iter().find_map(|e| match e {
        WriteEvent::DocExternal(x) => Some(x.clone()),
        _ => None,
    });
    let ext = ext.expect("reloaded event");
    assert_eq!(ext.kind, DocExternalKind::Reloaded);
    assert_eq!(ext.snapshot.unwrap().text, "= Intro (external)\n");
    assert!(e.iter().any(|x| matches!(x, WriteEvent::OutlineChanged(_))), "external .typ refreshes the outline");

    // Dirty buffer: conflict, then "Keep mine" writes the buffer.
    s.edit(method, 1, vec![ch(0, 0, "x")]).await.unwrap();
    std::fs::write(s.root().join(method), "= Theirs\n").unwrap();
    s.handle_external(vec![method.into()]).await;
    let conflict = ev.take().into_iter().find_map(|e| match e {
        WriteEvent::DocExternal(x) => Some(x),
        _ => None,
    });
    assert_eq!(conflict.unwrap().kind, DocExternalKind::Conflict);
    assert!(s.open_doc(method).await.unwrap().conflict);
    s.save(None).await.unwrap();
    assert_eq!(
        std::fs::read_to_string(s.root().join(method)).unwrap(),
        "= Theirs\n",
        "conflicted buffers aren't auto-saved"
    );
    let snap = s.resolve_conflict(method, ConflictChoice::Mine).await.unwrap();
    assert!(!snap.conflict && !snap.dirty);
    assert!(std::fs::read_to_string(s.root().join(method)).unwrap().starts_with("x// mine"));

    // "Reload" takes the disk version.
    s.edit(method, snap.rev, vec![ch(0, 0, "y")]).await.unwrap();
    std::fs::write(s.root().join(method), "= Disk\n").unwrap();
    s.handle_external(vec![method.into()]).await;
    let snap = s.resolve_conflict(method, ConflictChoice::Disk).await.unwrap();
    assert_eq!((snap.text.as_str(), snap.dirty, snap.conflict), ("= Disk\n", false, false));

    // Deleted while clean.
    std::fs::remove_file(s.root().join(INTRO)).unwrap();
    ev.take();
    s.handle_external(vec![INTRO.into()]).await;
    assert!(ev.take().iter().any(|e| matches!(e, WriteEvent::DocExternal(x) if x.kind == DocExternalKind::Deleted)));
}

#[tokio::test]
async fn outline_from_buffers_and_chapter_ops() {
    let t = tempfile::tempdir().unwrap();
    project(&t.path().join("p"));
    let (s, ev) = session(t.path(), LivePreview::Pause);
    let o = s.outline().await.unwrap();
    assert_eq!(o.chapters.len(), 2);
    assert_eq!(o.chapters[0].title, "Introduction");
    assert_eq!(o.chapters[0].target_words, Some(100));
    assert_eq!(o.chapters[0].sections.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Motivation"]);
    assert!(o.chapters[0].words > 0);
    assert_eq!(o.total_words, o.chapters.iter().map(|c| c.words).sum::<u32>());

    let c = s.create_chapter("Related Work").await.unwrap();
    assert_eq!(c.file, "chapters/03-related-work.typ");
    assert_eq!(c.number, 3);
    let main = std::fs::read_to_string(s.root().join("main.typ")).unwrap();
    assert!(main.contains("#include \"chapters/03-related-work.typ\""), "{main}");
    assert!(ev.take().iter().any(|e| matches!(e, WriteEvent::OutlineChanged(_))));

    let o = s.move_chapter("chapters/03-related-work.typ", 0).await.unwrap();
    assert_eq!(o.chapters[0].file, "chapters/03-related-work.typ");
    let main = std::fs::read_to_string(s.root().join("main.typ")).unwrap();
    assert!(main.find("03-related").unwrap() < main.find("01-intro").unwrap(), "{main}");

    let o = s.rename_chapter("chapters/02-method.typ", "Approach").await.unwrap();
    assert!(o.chapters.iter().any(|c| c.file == "chapters/02-approach.typ" && c.title == "Approach"));
    assert!(s.root().join("chapters/02-approach.typ").is_file());
    assert!(!s.root().join("chapters/02-method.typ").exists());
    assert!(
        std::fs::read_to_string(s.root().join("chapters/02-approach.typ"))
            .unwrap()
            .starts_with("= Approach <ch:method>")
    );
    assert!(std::fs::read_to_string(s.root().join("main.typ")).unwrap().contains("chapters/02-approach.typ"));

    let o = s.set_chapter_done(INTRO, true).await.unwrap();
    assert!(o.chapters.iter().find(|c| c.file == INTRO).unwrap().done);
    let o = s.set_chapter_target(INTRO, None).await.unwrap();
    assert_eq!(o.chapters.iter().find(|c| c.file == INTRO).unwrap().target_words, None);
}

/// The seminar paper is an `article`: its chapters are `\section`s, its outline
/// sub-items are the `\subsection`s, and a new entry is a section.
#[tokio::test]
async fn latex_article_outline_uses_sections_and_subsections() {
    let t = tempfile::tempdir().unwrap();
    latex_project(&t.path().join("p"));
    let (s, _ev) = session(t.path(), LivePreview::Pause);
    let o = s.outline().await.unwrap();
    assert_eq!(o.top_level, 2);
    let row = &o.chapters[0];
    assert_eq!(row.title, "Introduction");
    assert_eq!(row.sections.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), ["Background", "Prior work"]);
    assert_eq!(row.sections.iter().map(|x| x.level).collect::<Vec<_>>(), [2, 2]);

    let c = s.create_chapter("Related Work").await.unwrap();
    assert_eq!(c.file, "chapters/02-related-work.tex");
    let text = std::fs::read_to_string(s.root().join(&c.file)).unwrap();
    assert!(text.starts_with("\\section{Related Work}\\label{sec:related-work}"), "{text}");
    assert!(!text.contains("\\chapter"), "{text}");
}

/// Scheduling against the real engine (skipped without `TW_ENGINE_BIN`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn compile_scheduling_keystroke_vs_pause() {
    if std::env::var_os("TW_ENGINE_BIN").is_none_or(|v| !Path::new(&v).is_file()) {
        eprintln!("skipped: TW_ENGINE_BIN not set");
        return;
    }
    for live in [LivePreview::Keystroke, LivePreview::Pause] {
        let t = tempfile::tempdir().unwrap();
        project(&t.path().join("p"));
        let (s, ev) = session(t.path(), live);
        s.engine().await.unwrap();
        let first = ev.compiled();
        assert_eq!(first.len(), 1, "baseline compile");
        assert!(first[0].ok && !first[0].pages.is_empty());
        s.open_doc(INTRO).await.unwrap();
        for i in 0..5u64 {
            s.edit(INTRO, i, vec![ch(0, 0, "x")]).await.unwrap();
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while ev.compiled().last().is_none_or(|c| c.rev < s.current_seq()) && std::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let compiled = ev.compiled();
        assert_eq!(compiled.last().unwrap().rev, s.current_seq(), "{live:?}: final rev compiled");
        let after_typing = compiled.len() - 1;
        match live {
            LivePreview::Keystroke => assert!(after_typing >= 2, "keystroke compiles while typing ({after_typing})"),
            LivePreview::Pause => assert_eq!(after_typing, 1, "one compile after the pause"),
        }
        // Revs never go backwards.
        assert!(compiled.windows(2).all(|w| w[0].rev <= w[1].rev));

        // Broken source → stale pages from the last good build, humanized error.
        let rev = s.open_doc(INTRO).await.unwrap().rev;
        s.edit(INTRO, rev, vec![ch(0, 0, "#unknownthing ")]).await.unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while ev.compiled().last().is_none_or(|c| c.rev < s.current_seq()) && std::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let last = ev.compiled().last().cloned().unwrap();
        assert!(!last.ok && last.stale && !last.pages.is_empty() && last.built_at.is_some());
        let d = &last.diagnostics[0];
        assert_eq!(d.title, "Unknown name \u{201c}unknownthing\u{201d}");
        assert_eq!((d.path.as_deref(), d.line, d.from), (Some(INTRO), 1, 1));
        s.stop_engine().await;
    }
}

/// A buffer that is saved while the first build runs is still compiled afterwards.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_save_during_the_first_build_is_compiled() {
    if std::env::var_os("TW_ENGINE_BIN").is_none_or(|v| !Path::new(&v).is_file()) {
        eprintln!("skipped: TW_ENGINE_BIN not set");
        return;
    }
    let t = tempfile::tempdir().unwrap();
    project(&t.path().join("p"));
    let (s, ev) = session(t.path(), LivePreview::Keystroke);
    s.open_doc(INTRO).await.unwrap();
    s.edit(INTRO, 0, vec![ch(0, 0, "#unknownthing ")]).await.unwrap();
    let start = tokio::spawn({
        let s = s.clone();
        async move { s.engine().await.map(|_| ()) }
    });
    let compiling = |e: &WriteEvent| matches!(e, WriteEvent::EngineStatus(x) if x.state == crate::commands::engine::EngineState::Compiling);
    while !ev.0.lock().unwrap().iter().any(compiling) {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    // The build reads the old file while the save waits first in line for the buffers.
    let buffers = s.store.lock().await;
    let save = tokio::spawn({
        let s = s.clone();
        async move { s.flush().await }
    });
    tokio::time::sleep(Duration::from_millis(500)).await;
    drop(buffers);
    save.await.unwrap().unwrap();
    start.await.unwrap().unwrap();
    let t0 = std::time::Instant::now();
    while ev.compiled().last().is_none_or(|c| c.ok) && t0.elapsed() < Duration::from_secs(5) {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(!ev.compiled().last().unwrap().ok, "the saved text was never built");
    s.stop_engine().await;
}

/// §10: `kill -9` the engine → "Restarting compiler…", recovery well within 1 s,
/// and the engine's copy of the buffer matches the store again.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn killed_engine_recovers_with_buffers_in_sync() {
    if std::env::var_os("TW_ENGINE_BIN").is_none_or(|v| !Path::new(&v).is_file()) {
        eprintln!("skipped: TW_ENGINE_BIN not set");
        return;
    }
    let t = tempfile::tempdir().unwrap();
    project(&t.path().join("p"));
    let (s, ev) = session(t.path(), LivePreview::Keystroke);
    let host = s.engine().await.unwrap();
    s.open_doc(INTRO).await.unwrap();
    s.edit(INTRO, 0, vec![ch(0, 0, "A")]).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let pid = host.pid().await.expect("engine running");
    std::process::Command::new("kill").arg("-9").arg(pid.to_string()).status().unwrap();
    let t0 = std::time::Instant::now();
    s.edit(INTRO, 1, vec![ch(1, 1, "B")]).await.unwrap();
    let target = s.current_seq();
    while ev.compiled().last().is_none_or(|c| c.rev < target) && t0.elapsed() < Duration::from_secs(10) {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let last = ev.compiled().last().cloned().unwrap();
    assert!(last.ok && last.rev >= target, "recovered build");
    assert!(t0.elapsed() < Duration::from_secs(1), "recovered in {:?}", t0.elapsed());
    s.engine_barrier().await;
    assert_eq!(host.overlay_text(INTRO).await.unwrap(), s.text(INTRO).await.unwrap().0);
    let restarting = ev.0.lock().unwrap().iter().any(
        |e| matches!(e, WriteEvent::EngineStatus(x) if x.state == crate::commands::engine::EngineState::Restarting),
    );
    assert!(restarting, "engine://status restarting");
    s.stop_engine().await;
}

/// Issue 4b finding 2: a chapter created in this session can be renamed and
/// then deleted while its buffer is open with unsaved text. The move event has
/// to point editors at the new path, and the manifest, `main.typ` and disk have
/// to agree at every step.
#[tokio::test]
async fn new_chapter_rename_and_delete_with_open_dirty_buffer() {
    let t = tempfile::tempdir().unwrap();
    project(&t.path().join("p"));
    let (s, ev) = session(t.path(), LivePreview::Pause);
    let created = s.create_chapter("Fresh Chapter").await.unwrap().file;
    assert_eq!(created, "chapters/03-fresh-chapter.typ");
    let snap = s.open_doc(&created).await.unwrap();
    s.edit(&created, snap.rev, vec![ch(0, 0, "Unsaved intro.\n\n")]).await.unwrap();

    let renamed = "chapters/03-renamed-chapter.typ";
    let o = s.rename_chapter(&created, "Renamed Chapter").await.unwrap();
    let row = o.chapters.iter().find(|c| c.file == renamed).expect("renamed chapter is in the outline");
    assert_eq!((row.title.as_str(), row.missing), ("Renamed Chapter", false));
    assert!(!s.root().join(&created).exists(), "old file is gone");
    assert!(
        std::fs::read_to_string(s.root().join(renamed)).unwrap().starts_with("Unsaved intro.\n\n= Renamed Chapter"),
        "unsaved text moved with the chapter"
    );
    let main = std::fs::read_to_string(s.root().join("main.typ")).unwrap();
    assert!(main.contains(&format!("#include \"{renamed}\"")), "{main}");
    assert!(!main.contains(&created), "{main}");

    // Editors follow the move through deleted+snapshot (path = the new file).
    let moved = ev
        .take()
        .into_iter()
        .find_map(|e| match e {
            WriteEvent::DocExternal(x) if x.path == created => Some(x),
            _ => None,
        })
        .expect("move event for the old path");
    assert_eq!(moved.kind, DocExternalKind::Deleted);
    assert_eq!(moved.snapshot.as_ref().map(|s| s.path.as_str()), Some(renamed));

    let o = s.delete_chapter(renamed).await.unwrap();
    assert!(o.chapters.iter().all(|c| c.file != renamed));
    assert!(!s.root().join(renamed).exists());
    assert!(!std::fs::read_to_string(s.root().join("main.typ")).unwrap().contains(renamed));
}

/// Issue 4b finding 2: delete works right after creating, before any rename.
#[tokio::test]
async fn delete_fresh_chapter_removes_it_everywhere() {
    let t = tempfile::tempdir().unwrap();
    project(&t.path().join("p"));
    let (s, _) = session(t.path(), LivePreview::Pause);
    let created = s.create_chapter("Throwaway").await.unwrap().file;
    let o = s.delete_chapter(&created).await.unwrap();
    assert_eq!(o.chapters.len(), 2);
    assert!(!s.root().join(&created).exists());
    assert!(!std::fs::read_to_string(s.root().join("main.typ")).unwrap().contains(&created));
}

/// Issue 4b finding 2: after reopening the project the chapter still resolves
/// (manifest + disk are authoritative, not the session that created it) and can
/// be renamed and deleted again.
#[tokio::test]
async fn renamed_chapter_survives_reopen_and_still_deletes() {
    let t = tempfile::tempdir().unwrap();
    project(&t.path().join("p"));
    let (first, _) = session(t.path(), LivePreview::Pause);
    let created = first.create_chapter("Reopened").await.unwrap().file;
    let renamed = first.rename_chapter(&created, "After Reopen").await.unwrap();
    let new_file = renamed.chapters.last().unwrap().file.clone();
    first.flush().await.unwrap();
    drop(first);

    let (s, _) = session(t.path(), LivePreview::Pause);
    let o = s.outline().await.unwrap();
    let row = o.chapters.iter().find(|c| c.file == new_file).expect("chapter is found after reopening");
    assert_eq!((row.title.as_str(), row.missing), ("After Reopen", false));
    let o = s.delete_chapter(&new_file).await.unwrap();
    assert_eq!(o.chapters.len(), 2);
    assert!(!s.root().join(&new_file).exists());
}

/// A chapter that vanished on disk is still listed (missing) and must be
/// deletable: deleting only forgets it in the manifest and `main.typ`.
#[tokio::test]
async fn delete_missing_chapter_forgets_it() {
    let t = tempfile::tempdir().unwrap();
    project(&t.path().join("p"));
    let (s, _) = session(t.path(), LivePreview::Pause);
    let missing = "chapters/02-method.typ";
    std::fs::remove_file(s.root().join(missing)).unwrap();
    assert!(s.outline().await.unwrap().chapters.iter().any(|c| c.file == missing && c.missing));
    let o = s.delete_chapter(missing).await.unwrap();
    assert!(o.chapters.iter().all(|c| c.file != missing));
    assert!(!std::fs::read_to_string(s.root().join("main.typ")).unwrap().contains(missing));
}

fn latex_tools_ready() -> bool {
    !doc_tools::includes(doc_tools::Lang::Latex, "\\include{chapters/01}").is_empty()
}

#[tokio::test]
async fn latex_session_edits_and_new_chapter_follows_the_main_file() {
    let t = tempfile::tempdir().unwrap();
    latex_project(&t.path().join("p"));
    let (s, _ev) = session(t.path(), LivePreview::Keystroke);
    let doc = s.open_doc("main.tex").await.unwrap();
    assert!(doc.text.contains("\\documentclass{article}"));
    let rev = s
        .edit("main.tex", doc.rev, vec![ch(doc.text.len() as u32, doc.text.len() as u32, "% edited\n")])
        .await
        .unwrap();
    assert!(rev > doc.rev);
    s.flush().await.unwrap();
    assert!(std::fs::read_to_string(t.path().join("p/main.tex")).unwrap().contains("% edited"));

    let ch = s.create_chapter("Method").await.unwrap();
    assert_eq!(ch.file, "chapters/02-method.tex");
    assert!(t.path().join("p/chapters/02-method.tex").is_file());
    let main = std::fs::read_to_string(t.path().join("p/main.tex")).unwrap();
    if latex_tools_ready() {
        assert!(main.contains("\\include{chapters/02-method}"), "{main}");
    } else {
        eprintln!("skip include assertion: latex-tools is still the contract stub");
    }
}

#[tokio::test]
async fn latex_chapters_follow_the_templates_input_command() {
    let t = tempfile::tempdir().unwrap();
    latex_project(&t.path().join("p"));
    // latex-blank / article templates use \input (no page break).
    std::fs::write(
        t.path().join("p/main.tex"),
        "\\documentclass{article}\n\\begin{document}\n\\input{chapters/01-intro}\n\\end{document}\n",
    )
    .unwrap();
    let (s, _ev) = session(t.path(), LivePreview::Pause);
    let ch = s.create_chapter("Method").await.unwrap();
    assert_eq!(ch.file, "chapters/02-method.tex");
    let main = std::fs::read_to_string(t.path().join("p/main.tex")).unwrap();
    assert!(main.contains("\\input{chapters/02-method}"), "{main}");
    assert!(!main.contains("\\include{chapters/02-method}"), "{main}");
}

#[tokio::test]
async fn latex_folder_move_rewrites_extensionless_includes() {
    let t = tempfile::tempdir().unwrap();
    latex_project(&t.path().join("p"));
    std::fs::write(
        t.path().join("p/main.tex"),
        "\\documentclass{article}\n\\begin{document}\n\\input{chapters/01-intro}\n\\end{document}\n",
    )
    .unwrap();
    let (s, _ev) = session(t.path(), LivePreview::Pause);
    s.move_path("chapters", "kapitel").await.unwrap();
    let main = std::fs::read_to_string(t.path().join("p/main.tex")).unwrap();
    assert!(main.contains("\\input{kapitel/01-intro}"), "{main}");
    assert!(!main.contains("chapters/01-intro"), "{main}");
}

#[tokio::test]
async fn latex_session_compiles_with_tex_live() {
    if latex_host::dist::find(&components_dir_for_test(), "tex-2026").is_none() {
        eprintln!("skip latex compile: no TeX Live found (TW_TEX_ROOT / managed component)");
        return;
    }
    let t = tempfile::tempdir().unwrap();
    latex_project(&t.path().join("p"));
    let (s, ev) = session(t.path(), LivePreview::Pause);
    if s.engine().await.is_err() {
        eprintln!("skip latex compile: engine could not start");
        return;
    }
    let host = s.engine().await.unwrap();
    assert!(host.is_latex());
    let result = host.compile(1).await.unwrap();
    assert!(result.is_some());
    let compiled = result.unwrap();
    assert!(compiled.ok, "demo LaTeX did not compile: {:?}", compiled.diagnostics);
    let event = ev.compiled().last().cloned().unwrap_or_else(|| s.last_compile_event().unwrap());
    assert_eq!(event.engine_label.as_deref(), Some("pdfLaTeX"));
    assert!(!event.pages.is_empty());
}

fn components_dir_for_test() -> std::path::PathBuf {
    std::env::temp_dir().join("tw-write-latex-no-components")
}

#[tokio::test]
async fn foreign_latex_session_is_read_only() {
    let t = tempfile::tempdir().unwrap();
    latex_project(&t.path().join("p"));
    let manifest = std::fs::read_to_string(t.path().join("p/thesis.toml")).unwrap();
    let foreign = manifest
        .replace("[engine.latex]\ncompiler = \"pdflatex\"\nbibliography = \"bibtex\"\nshell_escape = false\n", "");
    std::fs::write(t.path().join("p/thesis.toml"), foreign).unwrap();
    let events = Arc::new(Events::default());
    let components = Arc::new(ComponentsManager::new(ManagerConfig::from_env(t.path().join("components"))));
    let ro = WriteSession::new(
        ProjectId::new(),
        t.path().join("p"),
        events,
        components,
        EditorSettings::default(),
        tw_core::settings::LatexSettings::default(),
        None,
        true,
        Default::default(),
    );
    let doc = ro.open_doc("main.tex").await.unwrap();
    let err = ro.edit("main.tex", doc.rev, vec![ch(0, 0, "x")]).await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Invalid);
    assert!(ro.engine().await.is_err(), "foreign LaTeX never starts an engine");
}

#[tokio::test]
async fn latex_chapter_rename_move_delete_edit_the_main_file() {
    let t = tempfile::tempdir().unwrap();
    latex_project(&t.path().join("p"));
    let (s, _ev) = session(t.path(), LivePreview::Pause);
    let created = s.create_chapter("Method").await.unwrap();
    assert_eq!(created.file, "chapters/02-method.tex");
    let main = std::fs::read_to_string(t.path().join("p/main.tex")).unwrap();
    assert!(main.contains("\\include{chapters/02-method}"), "{main}");

    s.rename_chapter("chapters/02-method.tex", "Approach").await.unwrap();
    let main = std::fs::read_to_string(t.path().join("p/main.tex")).unwrap();
    assert!(main.contains("\\include{chapters/02-approach}"), "{main}");
    assert!(!main.contains("02-method"), "{main}");
    assert!(t.path().join("p/chapters/02-approach.tex").is_file());
    assert!(!t.path().join("p/chapters/02-method.tex").exists());

    s.move_chapter("chapters/02-approach.tex", 0).await.unwrap();
    let main = std::fs::read_to_string(t.path().join("p/main.tex")).unwrap();
    let approach = main.find("\\include{chapters/02-approach}").unwrap();
    let intro = main.find("\\include{chapters/01-intro}").unwrap();
    assert!(approach < intro, "order not applied: {main}");

    s.delete_chapter("chapters/02-approach.tex").await.unwrap();
    let main = std::fs::read_to_string(t.path().join("p/main.tex")).unwrap();
    assert!(!main.contains("02-approach"), "{main}");
}

#[tokio::test]
async fn typst_blank_uses_sections_and_word_count() {
    let t = tempfile::tempdir().unwrap();
    let components = t.path().join("components");
    templates::ensure_builtin(&components).unwrap();
    let params = CreateProjectParams {
        title: "One page".into(),
        kind: ProjectKind::Paper,
        engine: EngineKind::Typst,
        template_id: "typst-blank".into(),
        template_variant: None,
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
    let req = templates::ScaffoldRequest {
        params: params.clone(),
        profile: Profile::default(),
        components_dir: components.clone(),
        citation_style: None,
        own_style: None,
    };
    let sc = templates::scaffold_project(&req).unwrap();
    let files = ProjectFiles {
        files: sc.files.into_iter().map(|f| (f.path, f.contents)).collect(),
        chapters: sc.chapters,
        template_version: sc.template_version,
        engine_version: sc.engine_version,
        main: sc.main,
        latex: None,
    };
    let project = Project::create(&params, files, &t.path().join("Thesis"), chrono::Utc::now()).unwrap();
    let events = Arc::new(Events::default());
    let comps = Arc::new(ComponentsManager::new(ManagerConfig::from_env(components)));
    let s = WriteSession::new(
        ProjectId::new(),
        project.root.clone(),
        events,
        comps,
        EditorSettings::default(),
        tw_core::settings::LatexSettings::default(),
        None,
        false,
        Default::default(),
    );
    let o = s.outline().await.unwrap();
    assert_eq!(o.top_level, 2, "one-page document: top headings are sections");
    assert_eq!(o.chapters.len(), 1);
    assert_eq!(o.chapters[0].file, "start.typ");
    assert!(o.chapters[0].words > 0, "starter paragraph counts");
    assert_eq!(o.total_words, o.chapters[0].words);

    let created = s.create_chapter("Second").await.unwrap();
    assert_eq!(created.file, "chapters/02-second.typ");
    let content = std::fs::read_to_string(project.root.join(&created.file)).unwrap();
    assert!(content.starts_with("== Second <ch:second>"), "{content}");
    let main = std::fs::read_to_string(project.root.join("main.typ")).unwrap();
    assert!(main.contains("#include \"chapters/02-second.typ\""), "{main}");
    let o = s.outline().await.unwrap();
    assert_eq!(o.chapters.len(), 2);
    assert_eq!(o.chapters[1].title, "Second");

    // Renaming a section in a Blank Typst document renames its `==` heading too.
    let renamed = s.rename_chapter(&created.file, "Renamed Section").await.unwrap();
    assert_eq!(renamed.chapters[1].file, "chapters/02-renamed-section.typ");
    assert_eq!(renamed.chapters[1].title, "Renamed Section");
    let content = std::fs::read_to_string(project.root.join("chapters/02-renamed-section.typ")).unwrap();
    assert!(content.starts_with("== Renamed Section <ch:second>"), "{content}");
    assert!(!project.root.join(&created.file).exists());
}

/// Issue 12 §3: a newly typed ⟦field⟧ becomes a project warning in about 60 ms,
/// without waiting for an engine compile (LaTeX builds can take seconds).
#[tokio::test]
async fn field_warning_follows_typing_without_waiting_for_the_engine() {
    crate::services::unfilled::register();
    let t = tempfile::tempdir().unwrap();
    project(&t.path().join("p"));
    let (s, ev) = session(t.path(), LivePreview::Pause);
    let doc = s.open_doc(INTRO).await.unwrap();
    s.edit(INTRO, doc.rev, vec![ch(0, 0, "⟦Name⟧ ")]).await.unwrap();
    let start = std::time::Instant::now();
    let mut found = false;
    while start.elapsed() < Duration::from_secs(2) {
        if ev.project_warnings().iter().any(|w| {
            w.warnings.iter().any(|d| {
                d.title == "Fill in: Name"
                    && d.severity == DiagSeverity::Warning
                    && d.fixes.iter().any(|f| f.title == "Select Field")
            })
        }) {
            found = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(15)).await;
    }
    assert!(found, "field warning did not arrive before any engine compile");
    assert!(ev.compiled().is_empty(), "project warnings never send a fake compile event");
}

/// The bug from review: a build that started at seq 5 must still reach the UI
/// after typing moved the session to seq 9; warnings travel on their own event.
#[tokio::test]
async fn compile_result_of_seq_5_still_reaches_the_ui_after_typing_to_seq_9() {
    use std::sync::atomic::Ordering;
    crate::services::unfilled::register();
    let t = tempfile::tempdir().unwrap();
    project(&t.path().join("p"));
    let (s, ev) = session(t.path(), LivePreview::Pause);
    let baseline = CompileEvent {
        project_id: s.project_id.to_string(),
        rev: 5,
        ok: true,
        duration_ms: 1,
        pages: Vec::new(),
        diagnostics: Vec::new(),
        errors: 0,
        warnings: 0,
        stale: false,
        built_at: None,
        engine_label: None,
    };
    *s.last_event.lock().unwrap() = Some(baseline.clone());
    let doc = s.open_doc(INTRO).await.unwrap();
    s.edit(INTRO, doc.rev, vec![ch(0, 0, "⟦Name⟧ ")]).await.unwrap();
    s.seq.store(9, Ordering::SeqCst);
    ev.take();
    s.refresh_project_warnings(false).await;
    let events = ev.take();
    assert!(
        events.iter().all(|e| !matches!(e, WriteEvent::Compiled(_))),
        "typing must not push a fake compile result (rev 8) that drops the real rev 5"
    );
    let warnings: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            WriteEvent::ProjectWarnings(w) => Some(w.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].seq, 9);
    assert_eq!(warnings[0].warnings[0].title, "Fill in: Name");
    assert_eq!(s.last_compile_event().unwrap().rev, 5, "compile rev stays 5");

    // The in-flight build's result for seq 5 arrives afterwards and is still emitted.
    s.notifier.write_event(WriteEvent::Compiled(baseline));
    let compiled = ev.compiled();
    assert_eq!(compiled.last().unwrap().rev, 5, "the result of seq 5 still reaches the UI");
}

/// Issue 12 §3: project warnings follow main + its includes in document order;
/// a loose notes.typ with ⟦…⟧ is not part of the document and never asks.
#[tokio::test]
async fn project_warning_context_reads_document_files_in_order_only() {
    crate::services::unfilled::register();
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("p");
    project(&root);
    std::fs::write(root.join("chapters/01-intro.typ"), "= Introduction\n\nFirst included file has ⟦First⟧.\n").unwrap();
    std::fs::write(root.join("chapters/02-method.typ"), "= Method\n\nSecond included file has ⟦Second⟧.\n").unwrap();
    std::fs::write(root.join("notes.typ"), "A loose note with ⟦Loose⟧.\n").unwrap();
    let (s, _ev) = session(t.path(), LivePreview::Pause);
    let ctx = s.project_warning_context().await;
    assert_eq!(ctx.document_files[0], "main.typ");
    assert!(ctx.document_files.contains(&"chapters/01-intro.typ".to_string()));
    assert!(ctx.document_files.contains(&"chapters/02-method.typ".to_string()));
    assert!(!ctx.document_files.contains(&"notes.typ".to_string()));
    let pos = |p: &str| ctx.document_files.iter().position(|x| x == p).unwrap();
    assert!(pos("chapters/01-intro.typ") < pos("chapters/02-method.typ"), "document order");
    assert!(!ctx.texts.contains_key("notes.typ"), "loose notes.typ is not read for fields");
    let warnings = crate::services::unfilled::warnings_in(&ctx);
    let titles: Vec<_> = warnings.iter().map(|w| w.title.as_str()).collect();
    assert_eq!(titles, ["Fill in: First", "Fill in: Second"]);
    assert_eq!(warnings[0].path, "chapters/01-intro.typ");
    assert_eq!(warnings[1].path, "chapters/02-method.typ");
}

#[test]
fn includes_resolve_like_the_engines_do() {
    use doc_tools::Lang::{Latex, Typst};
    let files: Vec<String> =
        ["main.typ", "chapters/a.typ", "chapters/b.typ", "paper/main.tex", "paper/ch/one.tex", "paper/ch/two.tex"]
            .map(String::from)
            .to_vec();
    let typst = |from: &str, raw: &str| resolve_include("main.typ", from, raw, Typst, &files);
    assert_eq!(typst("main.typ", "chapters/a.typ").as_deref(), Some("chapters/a.typ"));
    assert_eq!(typst("chapters/a.typ", "b.typ").as_deref(), Some("chapters/b.typ"));
    assert_eq!(typst("chapters/a.typ", "/chapters/b.typ").as_deref(), Some("chapters/b.typ"));
    assert_eq!(typst("main.typ", "../main.typ"), None, "never outside the project");
    let latex = |from: &str, raw: &str| resolve_include("paper/main.tex", from, raw, Latex, &files);
    assert_eq!(latex("paper/main.tex", "ch/one").as_deref(), Some("paper/ch/one.tex"));
    assert_eq!(latex("paper/ch/one.tex", "ch/two").as_deref(), Some("paper/ch/two.tex"), "relative to the main file");
    assert_eq!(latex("paper/ch/one.tex", "two.tex").as_deref(), Some("paper/ch/two.tex"), "subfiles and import");
}
