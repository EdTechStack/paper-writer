//! Smoke flow part 2 (Issue 2): open the Master's thesis for writing, type in
//! chapter 3, wait for `engine://compiled`, check pages, the preview scheme and
//! the 03E diagnostic + quick fix, and measure `doc_edit` → `engine://compiled`.
//! Issue 2b: Folder pane tree, bibliography, chapter rename round trip.
//! Restores the chapter afterwards.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tw_core::settings::LivePreview;

use crate::commands::engine::CompileEvent;
use crate::commands::write::DocChange;
use crate::events::{FsChanged, VcsStatus, WriteEvent};
use crate::services::write as w;
use crate::state::{AppState, Notifier};

/// Records compile events for the smoke flow (and logs the rest).
#[derive(Default)]
pub struct Recorder {
    compiled: Mutex<Vec<(Instant, CompileEvent)>>,
    notify: tokio::sync::Notify,
}

impl Notifier for Recorder {
    fn projects_changed(&self) {}
    fn fs_changed(&self, event: FsChanged) {
        tracing::debug!(?event, "fs changed");
    }
    fn vcs_status(&self, _event: VcsStatus) {}
    fn write_event(&self, event: WriteEvent) {
        if let WriteEvent::Compiled(c) = event {
            self.compiled.lock().expect("recorder").push((Instant::now(), c));
            self.notify.notify_waiters();
        } else {
            tracing::debug!(?event, "write event");
        }
    }
}

static RECORDER: std::sync::OnceLock<Arc<Recorder>> = std::sync::OnceLock::new();

pub fn recorder() -> Arc<Recorder> {
    RECORDER.get_or_init(Default::default).clone()
}

impl Recorder {
    /// First compile event that arrived after `t`.
    async fn wait_after(&self, t: Instant, timeout: Duration) -> Result<CompileEvent, String> {
        let deadline = Instant::now() + timeout;
        loop {
            let notified = self.notify.notified();
            if let Some((_, c)) = self.compiled.lock().expect("recorder").iter().find(|(at, _)| *at > t).cloned() {
                return Ok(c);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(format!("no engine://compiled within {timeout:?}"));
            }
            let _ = tokio::time::timeout(left.min(Duration::from_millis(50)), notified).await;
        }
    }

    /// First compile of `project` that arrived after `t`.
    pub async fn wait_project(&self, project: &str, t: Instant, timeout: Duration) -> Result<CompileEvent, String> {
        let deadline = Instant::now() + timeout;
        loop {
            let notified = self.notify.notified();
            if let Some((_, c)) = self
                .compiled
                .lock()
                .expect("recorder")
                .iter()
                .find(|(at, c)| *at > t && c.project_id == project)
                .cloned()
            {
                return Ok(c);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(format!("no compile for {project} within {timeout:?}"));
            }
            let _ = tokio::time::timeout(left.min(Duration::from_millis(50)), notified).await;
        }
    }

    /// First compile event with `rev >= rev` (and when it arrived).
    async fn wait(&self, rev: u64, timeout: Duration) -> Result<(Instant, CompileEvent), String> {
        let deadline = Instant::now() + timeout;
        loop {
            let notified = self.notify.notified();
            if let Some(hit) = self.compiled.lock().expect("recorder").iter().find(|(_, c)| c.rev >= rev).cloned() {
                return Ok(hit);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(format!("no engine://compiled with rev ≥ {rev} within {timeout:?}"));
            }
            let _ = tokio::time::timeout(left.min(Duration::from_millis(50)), notified).await;
        }
    }
}

macro_rules! check {
    ($cond:expr, $($msg:tt)+) => {
        if !$cond {
            return Err(format!($($msg)+));
        }
    };
}

const CH3: &str = "chapters/03-retrieval.typ";

pub async fn flow(state: &AppState) -> Result<(), String> {
    let e = |e: tw_core::AppError| e.to_string();
    let rec = RECORDER.get().cloned().ok_or("smoke recorder not installed")?;
    let id: tw_core::ProjectId = tw_demo::MASTERS_THESIS_ID.parse().map_err(|_| "bad id")?;

    // The thesis needs the engine, fonts and the Münster template.
    let missing: Vec<String> = ["typst-engine", "fonts-thesis", "template:uni-ms-thesis"]
        .iter()
        .filter(|c| state.components.installed_version(c).is_none())
        .map(|s| s.to_string())
        .collect();
    if !missing.is_empty() {
        let t = Instant::now();
        let results = state.components.install(&missing, Arc::new(|_| {})).await;
        // A manifest without a build for this system leaves the component out.
        if missing.iter().any(|c| state.components.installed_version(c).is_none()) {
            println!("smoke: skip write flow (components unavailable: {results:?})");
            return Ok(());
        }
        println!("smoke: ok  install {missing:?} ({} ms)", t.elapsed().as_millis());
    }

    let t = Instant::now();
    let opened = w::open_session(state, id).await.map_err(e)?;
    check!(opened.engine_installed, "engine not installed for {}", opened.typst_version);
    check!(opened.files.iter().any(|f| f.path == CH3 && f.chapter), "chapter 3 not listed: {:?}", opened.files);
    let (_, first) = rec.wait(0, Duration::from_secs(120)).await?;
    check!(first.ok, "demo thesis does not compile: {:?}", first.diagnostics.first());
    check!(first.pages.len() >= 5, "only {} pages", first.pages.len());
    println!(
        "smoke: ok  write_open + first compile: {} pages, engine {} ms ({} ms)",
        first.pages.len(),
        first.duration_ms,
        t.elapsed().as_millis()
    );

    let session = state.write.get(state, id).map_err(e)?;
    let opened_ch3 = session.open_doc(CH3).await.map_err(e)?;
    let mut original = opened_ch3.clone();
    if state.cli.scenario.as_deref() == Some(tw_demo::SCENARIO_COMPILE_ERROR) {
        // 03E: the recovered unsaved typo fails over the last successful build.
        check!(opened_ch3.dirty, "scenario typo not recovered");
        let (_, ev) = rec.wait(session.current_seq(), Duration::from_secs(30)).await?;
        let d = ev.diagnostics.first().ok_or("scenario: no diagnostic")?;
        check!(!ev.ok && ev.stale && !ev.pages.is_empty(), "scenario: expected stale pages");
        check!(
            d.title == "Unknown citation key corrigan2024sirg" && d.line == 24 && d.path.as_deref() == Some(CH3),
            "scenario diagnostic {d:?}"
        );
        println!(
            "smoke: ok  scenario compile-error: \"{}\" · line {} · showing last successful build",
            d.title, d.line
        );
        let (_, good, broken) = tw_demo::compile_error_typo();
        original.text = opened_ch3.text.replacen(broken, good, 1);
        let len = opened_ch3.text.encode_utf16().count() as u32;
        let fix = vec![DocChange { from: 0, to: len, insert: original.text.clone() }];
        session.edit(CH3, opened_ch3.rev, fix).await.map_err(e)?;
    }
    let result = match typing(state, &rec, &session, &original.text).await {
        Ok(()) => files(state, &rec, id).await,
        Err(err) => Err(err),
    };

    // Restore chapter 3 (also on failure).
    let snap = session.open_doc(CH3).await.map_err(e)?;
    let len = snap.text.encode_utf16().count() as u32;
    let restore = vec![DocChange { from: 0, to: len, insert: original.text.clone() }];
    session.edit(CH3, snap.rev, restore).await.map_err(e)?;
    session.flush().await.map_err(e)?;
    w::close_session(state, id).await.map_err(e)?;
    let disk = std::fs::read_to_string(session.root().join(CH3)).map_err(|x| x.to_string())?;
    check!(disk == original.text, "chapter 3 not restored");
    result
}

async fn typing(state: &AppState, rec: &Recorder, session: &Arc<w::WriteSession>, text: &str) -> Result<(), String> {
    let e = |e: tw_core::AppError| e.to_string();
    let mut editor = state.settings().editor;
    editor.live_preview = LivePreview::Keystroke;
    session.set_editor_settings(editor);

    // Type 20 characters at the end of line 5, one batch each, and time doc_edit → compiled.
    let at = text.find("implicitly").map(|i| i + "implicitly".len()).ok_or("anchor text missing")?;
    let start = text[..at].encode_utf16().count() as u32;
    let mut latencies = Vec::new();
    for (offset, c) in (start..).zip(" and very quickly!!".chars().chain(std::iter::once('.'))) {
        let snap = session.open_doc(CH3).await.map_err(e)?;
        let t = Instant::now();
        session
            .edit(CH3, snap.rev, vec![DocChange { from: offset, to: offset, insert: c.to_string() }])
            .await
            .map_err(e)?;
        let seq = session.current_seq();
        let (at, ev) = rec.wait(seq, Duration::from_secs(30)).await?;
        check!(ev.ok, "typing broke the build: {:?}", ev.diagnostics.first().map(|d| &d.message));
        latencies.push(at.duration_since(t).as_secs_f64() * 1000.0);
    }
    latencies.sort_by(f64::total_cmp);
    let p = |q: f64| latencies[((latencies.len() as f64 - 1.0) * q).round() as usize];
    println!(
        "smoke: ok  typing: doc_edit → engine://compiled p50 {:.1} ms, p95 {:.1} ms (n={})",
        p(0.5),
        p(0.95),
        latencies.len()
    );

    // Preview page by hash.
    let last = session.last_compile_event().ok_or("no compile event")?;
    let hash = crate::commands::engine::parse_hash_hex(&last.pages[0].hash).map_err(e)?;
    let t = Instant::now();
    let page = session.rendered_page(0, hash, false).await.ok_or("twpreview: page 0 not served")?;
    check!(page.bytes.len() > 100, "empty page");
    println!(
        "smoke: ok  twpreview page 0: {} bytes {} ({} ms)",
        page.bytes.len(),
        if page.png { "png" } else { "svg" },
        t.elapsed().as_millis()
    );
    check!(session.rendered_page(0, hash ^ 1, false).await.is_none(), "served a page for an unknown hash");

    // 03E: typo in a citation key → humanized error with a "Fix".
    let snap = session.open_doc(CH3).await.map_err(e)?;
    let i = snap.text.find("@corrigan2024segmentlevel").ok_or("cite missing")? + "@corrigan2024seg".len();
    let u = snap.text[..i].encode_utf16().count() as u32;
    session.edit(CH3, snap.rev, vec![DocChange { from: u, to: u + 1, insert: String::new() }]).await.map_err(e)?;
    let (_, ev) = rec.wait(session.current_seq(), Duration::from_secs(30)).await?;
    check!(!ev.ok && ev.stale && !ev.pages.is_empty(), "expected a failed build showing the last good pages");
    let d = ev
        .diagnostics
        .iter()
        .find(|d| d.title == "Unknown citation key corrigan2024segentlevel")
        .ok_or_else(|| format!("{:?}", ev.diagnostics))?;
    check!(d.suggestion.as_deref() == Some("@corrigan2024segmentlevel"), "suggestion {:?}", d.suggestion);
    check!(d.path.as_deref() == Some(CH3), "diagnostic path {:?}", d.path);
    let fix = d.fixes.first().filter(|f| f.title == "Fix").ok_or("no Fix")?;
    println!("smoke: ok  diagnostic: \"{}\" at line {} · {} fixes", d.title, d.line, d.fixes.len());
    let snap = session.open_doc(CH3).await.map_err(e)?;
    let changes = fix.edits.iter().map(|f| DocChange { from: f.from, to: f.to, insert: f.insert.clone() }).collect();
    session.edit(CH3, snap.rev, changes).await.map_err(e)?;
    let (_, ev) = rec.wait(session.current_seq(), Duration::from_secs(30)).await?;
    check!(ev.ok && !ev.stale, "fix did not repair the build: {:?}", ev.diagnostics.first());
    println!("smoke: ok  quick fix repaired the build");
    Ok(())
}

/// Issue 2b: Folder pane tree, bibliography and a chapter rename round trip that
/// keeps the build working (outline + `#include` in `main.typ` follow).
async fn files(state: &AppState, rec: &Recorder, id: tw_core::ProjectId) -> Result<(), String> {
    use crate::services::files as f;
    let e = |e: tw_core::AppError| e.to_string();
    let t = Instant::now();
    let tree = f::tree(state, id).await.map_err(e)?;
    let chapters = tree.iter().find(|n| n.path == "chapters").ok_or("files_tree: no chapters/")?;
    let ch3 = chapters.children.iter().find(|n| n.path == CH3).ok_or("files_tree: no chapter 3")?;
    check!(ch3.detail.as_deref() == Some("Retrieval Strategies"), "chapter 3 detail {:?}", ch3.detail);
    let bib = tree.iter().find(|n| n.path == "refs.bib").ok_or("files_tree: no refs.bib")?;
    let entries = f::bib_entries(state, id).await.map_err(e)?;
    check!(
        bib.detail.as_deref() == Some(&*format!("{} references", entries.len())),
        "refs.bib detail {:?}",
        bib.detail
    );
    let foreign = entries.iter().filter(|b| b.key == "hollister2023tutorial").count();
    check!(foreign == 1, "expected the fictional tutorial reference, got {foreign}");
    println!(
        "smoke: ok  files_tree ({} top-level) + bib_entries ({} references) ({} ms)",
        tree.len(),
        entries.len(),
        t.elapsed().as_millis()
    );

    let (from, to) = ("chapters/05-discussion.typ", "chapters/05-discussion-renamed.typ");
    let t = Instant::now();
    f::rename(state, id, from, to).await.map_err(e)?;
    let ev = rec.wait_after(t, Duration::from_secs(30)).await?;
    let renamed_ok = ev.ok;
    let t2 = Instant::now();
    f::rename(state, id, to, from).await.map_err(e)?;
    check!(renamed_ok, "build broke after renaming a chapter: {:?}", ev.diagnostics.first());
    let ev = rec.wait_after(t2, Duration::from_secs(30)).await?;
    check!(ev.ok, "build broke after renaming the chapter back: {:?}", ev.diagnostics.first());
    println!("smoke: ok  chapter rename round trip keeps the build ({} ms)", t.elapsed().as_millis());
    Ok(())
}
