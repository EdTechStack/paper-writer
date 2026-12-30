//! Crash journal (Issue 2 §1.3): `.thesis/journal/<file>.log` holds the edits
//! applied to a buffer since its last successful write. Line 1 is a header with
//! the hash of the disk content the edits apply to; every further line is one
//! change batch (JSON). The journal is deleted after the buffer is written; if
//! the app dies before that, the next `doc_open` replays it.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::store::{ByteEdit, content_hash};

#[derive(Serialize, Deserialize)]
struct Header {
    v: u32,
    base: String,
    len: usize,
}

#[derive(Serialize, Deserialize)]
struct Op {
    s: usize,
    e: usize,
    t: String,
}

pub struct Journal {
    path: PathBuf,
    file: File,
}

pub fn journal_path(root: &Path, rel: &str) -> PathBuf {
    root.join(".thesis").join("journal").join(format!("{rel}.log"))
}

impl Journal {
    /// Start a journal for edits on top of `base` (the disk content).
    pub fn create(root: &Path, rel: &str, base: &str) -> std::io::Result<Journal> {
        let path = journal_path(root, rel);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut file = OpenOptions::new().create(true).write(true).truncate(true).open(&path)?;
        let header = Header { v: 1, base: format!("{:016x}", content_hash(base)), len: base.len() };
        writeln!(file, "{}", serde_json::to_string(&header).map_err(std::io::Error::other)?)?;
        Ok(Journal { path, file })
    }

    /// Append one batch (byte edits in pre-batch coordinates).
    pub fn append(&mut self, edits: &[ByteEdit]) -> std::io::Result<()> {
        let ops: Vec<Op> = edits.iter().map(|e| Op { s: e.range.start, e: e.range.end, t: e.text.clone() }).collect();
        let mut line = serde_json::to_string(&ops).map_err(std::io::Error::other)?;
        line.push('\n');
        // One write per batch: a crash can only tear the last line, which replay skips.
        self.file.write_all(line.as_bytes())
    }

    /// The buffer was written: forget the journal.
    pub fn remove(self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

pub fn remove(root: &Path, rel: &str) {
    let _ = std::fs::remove_file(journal_path(root, rel));
}

#[derive(Debug, PartialEq, Eq)]
pub enum Recovery {
    /// No journal, or it matches the disk already.
    Clean,
    /// Unsaved edits recovered: open the buffer dirty with this text.
    Replayed(String),
}

/// Replay a leftover journal on top of `disk`. A journal whose base doesn't
/// match the disk (file changed elsewhere since) is set aside as `.stale`.
pub fn recover(root: &Path, rel: &str, disk: &str) -> Recovery {
    let path = journal_path(root, rel);
    let Ok(raw) = std::fs::read_to_string(&path) else { return Recovery::Clean };
    let mut lines = raw.lines();
    let header: Option<Header> = lines.next().and_then(|l| serde_json::from_str(l).ok());
    let Some(header) = header else {
        let _ = std::fs::remove_file(&path);
        return Recovery::Clean;
    };
    if header.base != format!("{:016x}", content_hash(disk)) || header.len != disk.len() {
        tracing::warn!(file = rel, "journal does not match the file on disk; keeping it aside");
        let _ = tw_core::fsutil::rename(&path, path.with_extension("log.stale"));
        return Recovery::Clean;
    }
    let mut text = disk.to_string();
    for line in lines {
        let Ok(ops) = serde_json::from_str::<Vec<Op>>(line) else { break };
        let edits: Vec<ByteEdit> = ops.into_iter().map(|o| ByteEdit { range: o.s..o.e, text: o.t }).collect();
        let valid = edits.iter().all(|e| {
            e.range.start <= e.range.end
                && e.range.end <= text.len()
                && text.is_char_boundary(e.range.start)
                && text.is_char_boundary(e.range.end)
        });
        if !valid {
            break;
        }
        text = doc_tools::apply_edits(&text, &edits);
    }
    if text == disk {
        let _ = std::fs::remove_file(&path);
        return Recovery::Clean;
    }
    tracing::info!(file = rel, "recovered unsaved edits from the journal");
    Recovery::Replayed(text)
}

/// `--demo --scenario=compile-error` (03E) / `--scenario=compile-error-tex`
/// (03E-tex): put a typo into the open chapter as an unsaved edit (journal on
/// top of the correct file), so the first build succeeds and the error then
/// shows over "Showing last successful build". Idempotent; a typo already saved
/// to disk is reverted first.
pub fn apply_demo_scenario(paths: &tw_core::Paths, scenario: &str) -> tw_core::AppResult<()> {
    if scenario == tw_demo::SCENARIO_UNFILLED_FIELDS {
        // Already seeded by `tw_demo::blocks::apply_certificate_state` before the registry is verified.
        return Ok(());
    }
    if matches!(scenario, tw_demo::SCENARIO_INSTALL_PACKAGE_TEX | tw_demo::SCENARIO_OFFLINE_PACKAGE_TEX) {
        return apply_package_scenario(paths);
    }
    if scenario == tw_demo::SCENARIO_MISSING_LETTERS {
        journal_replace(&tw_demo::masters_thesis_root(paths), tw_demo::missing_letters_typst_edit())?;
        journal_replace(&tw_demo::seminar_paper_root(paths), tw_demo::missing_letters_tex_edit())?;
        tracing::info!(scenario, "demo scenario: missing letters in Typst and LaTeX chapters");
        return Ok(());
    }
    let (root, edit) = match scenario {
        tw_demo::SCENARIO_COMPILE_ERROR => (tw_demo::masters_thesis_root(paths), tw_demo::compile_error_typo()),
        tw_demo::SCENARIO_COMPILE_ERROR_TEX => (tw_demo::seminar_paper_root(paths), tw_demo::compile_error_tex_typo()),
        _ => return Err(tw_core::AppError::invalid(format!("Unknown demo scenario {scenario}"))),
    };
    journal_replace(&root, edit)?;
    tracing::info!(scenario, file = edit.0, "demo scenario: unsaved edit in {}", edit.0);
    Ok(())
}

/// Journal `broken` in place of `good` in `rel` (unsaved edit); a previously
/// saved broken variant is reverted first so the scenario stays idempotent.
fn journal_replace(root: &Path, (rel, good, broken): (&str, &str, &str)) -> tw_core::AppResult<()> {
    let path = root.join(rel);
    let mut disk = std::fs::read_to_string(&path)?;
    if !disk.contains(good) && disk.contains(broken) {
        disk = disk.replacen(broken, good, 1);
        tw_core::fsutil::write_atomic(&path, disk.as_bytes())?;
    }
    let at = disk
        .find(good)
        .ok_or_else(|| tw_core::AppError::invalid("The open chapter does not contain the scenario line".to_string()))?;
    let mut j = Journal::create(root, rel, &disk)?;
    j.append(&[ByteEdit { range: at..at + good.len(), text: broken.to_string() }])?;
    Ok(())
}

/// 03M: journal the `algorithm2e` use into `main.tex` and chapter 3 as unsaved
/// edits, so the first disk build succeeds and the missing package installs
/// (or fails offline) over "Showing last successful build". Idempotent.
fn apply_package_scenario(paths: &tw_core::Paths) -> tw_core::AppResult<()> {
    let root = tw_demo::seminar_paper_root(paths);
    for (rel, anchor, insert, before) in tw_demo::package_install_tex_edits() {
        let path = root.join(rel);
        let mut disk = std::fs::read_to_string(&path)?;
        // A previously saved variant would make the baseline build fail.
        if disk.contains(insert) {
            disk = disk.replacen(insert, "", 1);
            tw_core::fsutil::write_atomic(&path, disk.as_bytes())?;
        }
        let at = disk
            .find(anchor)
            .ok_or_else(|| tw_core::AppError::invalid(format!("{rel} does not contain the scenario anchor")))?;
        let at = if before { at } else { at + anchor.len() };
        let mut journal = Journal::create(&root, rel, &disk)?;
        journal.append(&[ByteEdit { range: at..at, text: insert.to_string() }])?;
    }
    tracing::info!("demo scenario: algorithm2e installed on demand (03M)");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compile_error_scenario_journals_the_typo_on_line_24() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = tw_core::Paths::under(tmp.path());
        let root = tw_demo::masters_thesis_root(&paths);
        for (rel, text) in tw_demo::MASTERS_THESIS_FILES {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        apply_demo_scenario(&paths, "compile-error").unwrap();
        let (rel, _, _) = tw_demo::compile_error_typo();
        let disk = std::fs::read_to_string(root.join(rel)).unwrap();
        let Recovery::Replayed(text) = recover(&root, rel, &disk) else { panic!("no journal") };
        let line24 = text.lines().nth(23).unwrap();
        assert!(line24.ends_with("Tessera @corrigan2024sirg"), "{line24}");
        // refs.bib has the intended key and every key chapter 3 cites.
        let bib = tw_demo::MASTERS_THESIS_FILES.iter().find(|(p, _)| *p == "refs.bib").unwrap().1;
        let keys = crate::services::diagnostics::bib_keys(bib);
        for r in doc_tools::references(doc_tools::Lang::Typst, &disk) {
            // The 08A typo sits in an unplaced `#let` draft (never compiled).
            if !r.key.contains(':') && r.key != tw_demo::BROKEN_CITE_KEY {
                assert!(keys.contains(&r.key), "refs.bib lacks {}", r.key);
            }
        }
        assert!(keys.iter().any(|k| k == "corrigan2024segmentlevel"));
        assert!(apply_demo_scenario(&paths, "nope").is_err());
    }

    #[test]
    fn compile_error_tex_scenario_journals_the_command_typo_on_line_20() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = tw_core::Paths::under(tmp.path());
        let root = tw_demo::seminar_paper_root(&paths);
        for (rel, text) in tw_demo::SEMINAR_PAPER_FILES {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        apply_demo_scenario(&paths, tw_demo::SCENARIO_COMPILE_ERROR_TEX).unwrap();
        let (rel, _, _) = tw_demo::compile_error_tex_typo();
        let disk = std::fs::read_to_string(root.join(rel)).unwrap();
        let Recovery::Replayed(text) = recover(&root, rel, &disk) else { panic!("no journal") };
        let line20 = text.lines().nth(19).unwrap();
        assert!(line20.ends_with("\\autocitee{ballard2020twotower}."), "{line20}");
        // Idempotent: applying again leaves one journal edit, not two.
        apply_demo_scenario(&paths, tw_demo::SCENARIO_COMPILE_ERROR_TEX).unwrap();
        let Recovery::Replayed(text) = recover(&root, rel, &disk) else { panic!("no journal") };
        assert_eq!(text.matches("\\autocitee").count(), 1);
    }

    #[test]
    fn missing_letters_scenario_journals_the_author_in_typst_and_latex() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = tw_core::Paths::under(tmp.path());
        let typst_root = tw_demo::masters_thesis_root(&paths);
        for (rel, text) in tw_demo::MASTERS_THESIS_FILES {
            let p = typst_root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let tex_root = tw_demo::seminar_paper_root(&paths);
        for (rel, text) in tw_demo::SEMINAR_PAPER_FILES {
            let p = tex_root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        apply_demo_scenario(&paths, tw_demo::SCENARIO_MISSING_LETTERS).unwrap();
        let (rel, good, _) = tw_demo::missing_letters_typst_edit();
        let disk = std::fs::read_to_string(typst_root.join(rel)).unwrap();
        assert!(disk.contains(good), "disk stays clean");
        let Recovery::Replayed(text) = recover(&typst_root, rel, &disk) else { panic!("no typst journal") };
        let line9 = text.lines().nth(8).unwrap();
        assert!(line9.contains("王小明"), "{line9}");
        let (rel, good, _) = tw_demo::missing_letters_tex_edit();
        let disk = std::fs::read_to_string(tex_root.join(rel)).unwrap();
        assert!(disk.contains(good), "disk stays clean");
        let Recovery::Replayed(text) = recover(&tex_root, rel, &disk) else { panic!("no latex journal") };
        let line20 = text.lines().nth(19).unwrap();
        assert!(line20.contains("王小明"), "{line20}");
        // Idempotent: a second run leaves one journal edit, not two.
        apply_demo_scenario(&paths, tw_demo::SCENARIO_MISSING_LETTERS).unwrap();
        let Recovery::Replayed(text) = recover(&tex_root, rel, &disk) else { panic!("no latex journal") };
        assert_eq!(text.matches("王小明").count(), 1);
    }

    #[test]
    fn package_scenario_journals_algorithm2e_into_main_and_chapter_three() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = tw_core::Paths::under(tmp.path());
        let root = tw_demo::seminar_paper_root(&paths);
        for (rel, text) in tw_demo::SEMINAR_PAPER_FILES {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        apply_demo_scenario(&paths, tw_demo::SCENARIO_INSTALL_PACKAGE_TEX).unwrap();
        let (file, anchor, insert, _) = tw_demo::package_install_tex_edits()[0];
        let disk = std::fs::read_to_string(root.join(file)).unwrap();
        let Recovery::Replayed(main) = recover(&root, file, &disk) else { panic!("no main journal") };
        assert!(main.contains(insert), "{main}");
        assert!(main.contains(anchor), "anchor stays");
        let (file, anchor, insert, _) = tw_demo::package_install_tex_edits()[1];
        let disk = std::fs::read_to_string(root.join(file)).unwrap();
        let Recovery::Replayed(chapter) = recover(&root, file, &disk) else { panic!("no chapter journal") };
        assert!(chapter.contains(insert), "{chapter}");
        assert!(chapter.find(insert).unwrap() < chapter.find(anchor).unwrap());
        // Idempotent, and the disk is untouched (unsaved overlay only).
        apply_demo_scenario(&paths, tw_demo::SCENARIO_OFFLINE_PACKAGE_TEX).unwrap();
        let Recovery::Replayed(again) = recover(&root, file, &disk) else { panic!("no chapter journal") };
        assert_eq!(again.matches(insert).count(), 1);
    }

    fn e(r: std::ops::Range<usize>, t: &str) -> ByteEdit {
        ByteEdit { range: r, text: t.into() }
    }

    #[test]
    fn replays_unsaved_edits_and_skips_a_torn_line() {
        let tmp = tempfile::tempdir().unwrap();
        let disk = "Hello world\n";
        let mut j = Journal::create(tmp.path(), "chapters/a.typ", disk).unwrap();
        j.append(&[e(0..5, "Hi")]).unwrap();
        j.append(&[e(3..8, "there"), e(8..8, "!")]).unwrap();
        drop(j);
        // Simulate a crash mid-write of the next batch.
        let p = journal_path(tmp.path(), "chapters/a.typ");
        let mut f = OpenOptions::new().append(true).open(&p).unwrap();
        f.write_all(b"[{\"s\":0,\"e\":").unwrap();
        assert_eq!(recover(tmp.path(), "chapters/a.typ", disk), Recovery::Replayed("Hi there!\n".into()));
    }

    #[test]
    fn mismatching_base_is_set_aside() {
        let tmp = tempfile::tempdir().unwrap();
        let mut j = Journal::create(tmp.path(), "a.typ", "old").unwrap();
        j.append(&[e(0..3, "new")]).unwrap();
        assert_eq!(recover(tmp.path(), "a.typ", "changed elsewhere"), Recovery::Clean);
        assert!(!journal_path(tmp.path(), "a.typ").exists());
        assert!(journal_path(tmp.path(), "a.typ").with_extension("log.stale").exists());
    }

    /// `kill -9` while "typing": a child process appends one journal batch and then
    /// records it as applied. The parent SIGKILLs it and replays: every acknowledged
    /// character must come back. `TW_KILL_ITERATIONS=50` runs the release script.
    #[test]
    fn kill_loop_no_data_loss() {
        let Ok(dir) = std::env::var("TW_KILL_CHILD_DIR") else {
            let iterations: usize = std::env::var("TW_KILL_ITERATIONS").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
            for i in 0..iterations {
                kill_iteration(i);
            }
            return;
        };
        kill_child(std::path::Path::new(&dir));
    }

    fn kill_iteration(i: usize) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join(format!("iter-{i}"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("chapter.typ"), "").unwrap();
        let exe = std::env::current_exe().expect("test binary");
        let mut child = std::process::Command::new(exe)
            .args(["kill_loop_no_data_loss", "--nocapture"])
            .env("TW_KILL_CHILD_DIR", &root)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("spawn the typing child");
        let applied_path = root.join("applied.txt");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let mut applied = String::new();
        while applied.len() < 64 {
            assert!(std::time::Instant::now() < deadline, "child never journaled anything");
            std::thread::sleep(std::time::Duration::from_millis(5));
            applied = std::fs::read_to_string(&applied_path).unwrap_or_default();
        }
        child.kill().expect("SIGKILL the typing child");
        let _ = child.wait();
        let applied = std::fs::read_to_string(&applied_path).unwrap();
        assert!(!applied.is_empty());
        assert!(journal_path(&root, "chapter.typ").is_file(), "journal survived the kill");
        let Recovery::Replayed(text) = recover(&root, "chapter.typ", "") else {
            panic!("iteration {i}: no journal replay after SIGKILL");
        };
        assert!(
            text.starts_with(&applied),
            "iteration {i}: lost data: applied {} chars, recovered {}",
            applied.len(),
            text.len()
        );
    }

    fn kill_child(root: &std::path::Path) -> ! {
        const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
        let mut journal = Journal::create(root, "chapter.typ", "").expect("journal");
        let mut applied =
            std::fs::OpenOptions::new().create(true).append(true).open(root.join("applied.txt")).expect("applied");
        let mut text = String::new();
        let mut n: usize = 0;
        loop {
            let ch = ALPHABET[n % ALPHABET.len()] as char;
            journal.append(&[ByteEdit { range: text.len()..text.len(), text: ch.to_string() }]).expect("append");
            text.push(ch);
            std::io::Write::write_all(&mut applied, ch.to_string().as_bytes()).expect("applied");
            std::io::Write::flush(&mut applied).expect("flush applied");
            n += 1;
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    #[test]
    fn removed_after_save() {
        let tmp = tempfile::tempdir().unwrap();
        let j = Journal::create(tmp.path(), "a.typ", "x").unwrap();
        j.remove();
        assert_eq!(recover(tmp.path(), "a.typ", "x"), Recovery::Clean);
    }
}
