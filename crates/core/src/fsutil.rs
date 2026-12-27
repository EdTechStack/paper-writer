use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

/// `fs::rename` that replaces an existing file. On Windows an antivirus scanner, the
/// search indexer or a sync client may hold either file for a moment and the rename is
/// refused; it is tried again for about two seconds before the error is returned.
pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> std::io::Result<()> {
    retry_locked(|| {
        #[allow(clippy::disallowed_methods)]
        fs::rename(from.as_ref(), to.as_ref())
    })
}

/// `fs::remove_dir_all` with the same patience as [`rename`].
pub fn remove_dir_all(dir: impl AsRef<Path>) -> std::io::Result<()> {
    retry_locked(|| fs::remove_dir_all(dir.as_ref()))
}

#[cfg(not(windows))]
fn retry_locked(run: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    run()
}

#[cfg(windows)]
fn retry_locked(run: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION};
    const BUSY: [u32; 3] = [ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION];
    let mut wait = std::time::Duration::from_millis(5);
    loop {
        match run() {
            Err(e) if wait.as_millis() < 1500 && e.raw_os_error().is_some_and(|code| BUSY.contains(&(code as u32))) => {
                std::thread::sleep(wait);
                wait *= 2;
            }
            result => return result,
        }
    }
}

/// Find `rel` under `root` when only capitalization differs from what is on disk
/// (a project moved from macOS/Windows to Linux). Returns the real relative path
/// with each existing path segment's own case, or `None` when `rel` already
/// matches or nothing matches ignoring case. Never resolves `..` or absolute paths.
pub fn actual_case_path(root: &Path, rel: &str) -> Option<String> {
    let rel = rel.replace('\\', "/");
    let wanted: Vec<&str> = rel.split('/').filter(|s| !s.is_empty() && *s != ".").collect();
    if wanted.is_empty() || wanted.contains(&"..") || Path::new(rel.trim_start_matches('/')).is_absolute() {
        return None;
    }
    let mut cur = root.to_path_buf();
    let mut actual: Vec<String> = Vec::with_capacity(wanted.len());
    for seg in &wanted {
        let entries = fs::read_dir(&cur).ok()?;
        let mut names: Vec<String> =
            entries.flatten().filter_map(|e| e.file_name().to_str().map(str::to_string)).collect();
        names.sort();
        let found = names
            .iter()
            .find(|n| n.as_str() == *seg)
            .or_else(|| names.iter().find(|n| n.to_lowercase() == seg.to_lowercase()))?
            .clone();
        cur.push(&found);
        actual.push(found);
    }
    if !cur.exists() {
        return None;
    }
    let out = actual.join("/");
    (out != wanted.join("/")).then_some(out)
}

/// Atomic write: temp file in the same dir + fsync + rename. Never leaves a
/// half-written file behind (settings.toml, thesis.toml, installed.toml …).
/// On failure the old file is untouched and the temp file is removed.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(dir)?;
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = dir.join(format!(".{file_name}.tmp-{}", std::process::id()));
    let result = (|| {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        #[cfg(test)]
        if let Some(e) = injected_write_error() {
            return Err(e);
        }
        f.sync_all()?;
        rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// `file:///Users/…` or `file:///C:/…`, as git and the component downloader read it.
pub fn file_url(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    if path.starts_with('/') { format!("file://{path}") } else { format!("file:///{path}") }
}

/// Text of a source file with `\n` line ends, whatever the file uses. Every offset in the
/// app (editor, engines, search) refers to this text; [`write_text`] is the way back.
pub fn read_text(path: impl AsRef<Path>) -> std::io::Result<String> {
    let text = fs::read_to_string(path)?;
    Ok(if text.contains("\r\n") { text.replace("\r\n", "\n") } else { text })
}

/// [`write_atomic`] for a source file. Lines keep the line ends they have in the file, so
/// saving an adopted project never shows up as a change of every line.
pub fn write_text(path: &Path, text: &str) -> std::io::Result<()> {
    let old = fs::read_to_string(path).unwrap_or_default();
    write_atomic(path, with_line_ends_of(&old, text).as_bytes())
}

/// `text` (with `\n`) with the line ends of `old`: the unchanged lines before and after the
/// edit keep theirs, new lines get what most lines of the file have.
fn with_line_ends_of<'a>(old: &str, text: &'a str) -> std::borrow::Cow<'a, str> {
    let windows = old.matches("\r\n").count();
    let lines = old.matches('\n').count();
    if windows == 0 {
        return text.into();
    }
    if windows == lines {
        return text.replace('\n', "\r\n").into();
    }
    let usual = if windows * 2 > lines { "\r\n" } else { "\n" };
    let was: Vec<&str> = old.split('\n').collect();
    let now: Vec<&str> = text.split('\n').collect();
    let same = |(was, now): (&&str, &&str)| was.strip_suffix('\r').unwrap_or(was) == *now;
    let before = was.iter().zip(&now).take_while(|&(w, n)| same((w, n))).count();
    let rest = was.len().min(now.len()) - before;
    let after = was.iter().rev().zip(now.iter().rev()).take(rest).take_while(|&(w, n)| same((w, n))).count();
    let end = |i: usize| match i {
        i if i < before && i + 1 < was.len() => Some(was[i]),
        i if i >= now.len() - after => Some(was[was.len() - (now.len() - i)]),
        _ => None,
    };
    let mut out = String::with_capacity(old.len().max(text.len()) + windows);
    for (i, line) in now.iter().enumerate() {
        out.push_str(line);
        if i + 1 < now.len() {
            out.push_str(end(i).map_or(usual, |was| if was.ends_with('\r') { "\r\n" } else { "\n" }));
        }
    }
    out.into()
}

/// Like [`write_atomic`], but first keeps the current (valid TOML) file as
/// `<name>.bak`, so a damaged `thesis.toml` / paper TOML can be restored.
/// A file that no longer parses is never copied over the last good backup.
pub fn write_toml_backup(path: &Path, text: &str) -> crate::AppResult<()> {
    if let Ok(current) = fs::read_to_string(path)
        && toml::from_str::<toml::Table>(&current).is_ok()
    {
        let backup = backup_path(path);
        write_atomic(&backup, current.as_bytes())?;
    }
    write_atomic(path, text.as_bytes())?;
    Ok(())
}

pub fn write_toml_atomic<T: serde::Serialize>(path: &Path, value: &T) -> crate::AppResult<()> {
    preserve_broken_settings(path)?;
    let s = toml::to_string_pretty(value)?;
    write_atomic(path, s.as_bytes())?;
    Ok(())
}

/// Before the first write over a lossy `settings.toml`, keep the broken file beside it
/// (`settings.toml.broken`) so nothing the tolerant reader dropped is lost.
fn preserve_broken_settings(path: &Path) -> crate::AppResult<()> {
    if path.file_name() != Some(std::ffi::OsStr::new("settings.toml")) || !path.is_file() {
        return Ok(());
    }
    let (_, dropped) = crate::settings::read_settings(path);
    if dropped.is_empty() {
        return Ok(());
    }
    let broken = path.with_file_name("settings.toml.broken");
    std::fs::copy(path, &broken)?;
    tracing::warn!(file = %broken.display(), dropped = ?dropped, "kept a copy of the broken settings file");
    Ok(())
}

/// [`write_toml_atomic`] plus the `.bak` of the last good copy.
pub fn write_toml_atomic_backup<T: serde::Serialize>(path: &Path, value: &T) -> crate::AppResult<()> {
    let s = toml::to_string_pretty(value)?;
    write_toml_backup(path, &s)
}

/// `<name>.toml` → `<name>.toml.bak` (in the same folder).
pub fn backup_path(path: &Path) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    path.with_file_name(format!("{name}.bak"))
}

/// What was restored from a backup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovered {
    /// The damaged file, kept next to the restored one (`thesis.toml.corrupt`).
    pub damaged: PathBuf,
    /// The backup the content came from (`thesis.toml.bak`).
    pub backup: PathBuf,
}

impl Recovered {
    pub fn damaged_name(&self) -> String {
        self.damaged.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }
    pub fn backup_name(&self) -> String {
        self.backup.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

/// Read a TOML file. If it no longer parses (or is empty / not UTF-8), restore the
/// last good `.bak` (kept by [`write_toml_backup`]) over it, keep the damaged file
/// as `.corrupt` and return what was repaired. Errors when neither recovers.
pub fn read_toml_recovering<T: serde::de::DeserializeOwned>(path: &Path) -> crate::AppResult<(T, Option<Recovered>)> {
    let primary = match fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) if text.trim().is_empty() => crate::AppError::invalid("The project file is empty"),
            Ok(text) => match toml::from_str::<T>(&text) {
                Ok(value) => return Ok((value, None)),
                Err(e) => e.into(),
            },
            Err(e) => crate::AppError::invalid("The project file is not valid UTF-8").with_detail(e.to_string()),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(e.into()),
        Err(e) => return Err(e.into()),
    };
    let backup = backup_path(path);
    let Ok(backup_text) = fs::read_to_string(&backup) else {
        return Err(primary);
    };
    let Ok(value) = toml::from_str::<T>(&backup_text) else {
        return Err(crate::AppError::invalid("The project file is damaged and its backup is unreadable")
            .with_detail(format!("{primary}; backup: {backup:?}")));
    };
    let damaged = path.with_file_name(format!(
        "{}.corrupt",
        path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    ));
    fs::copy(path, &damaged)?;
    write_atomic(path, backup_text.as_bytes())?;
    tracing::warn!(file = %path.display(), backup = %backup.display(), "restored the last good copy");
    Ok((value, Some(Recovered { damaged, backup })))
}

pub fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> crate::AppResult<T> {
    let s = fs::read_to_string(path)?;
    Ok(toml::from_str(&s)?)
}

/// Read a TOML file, or return `T::default()` if it doesn't exist.
pub fn read_toml_or_default<T: serde::de::DeserializeOwned + Default>(path: &Path) -> crate::AppResult<T> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(toml::from_str(&s)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
std::thread_local! {
    /// Simulates an ENOSPC / EACCES write failure in tests (no real full disk needed).
    static WRITE_FAIL: std::cell::Cell<Option<std::io::ErrorKind>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(crate) fn fail_next_write(kind: std::io::ErrorKind) {
    WRITE_FAIL.with(|f| f.set(Some(kind)));
}

#[cfg(test)]
fn injected_write_error() -> Option<std::io::Error> {
    WRITE_FAIL.with(|f| f.take()).map(std::io::Error::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    struct Demo {
        title: String,
        #[serde(default)]
        count: u32,
    }

    #[test]
    fn windows_line_ends_survive_a_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("chapter.typ");
        std::fs::write(&path, "= Einleitung\r\n\r\nMüller 😀\r\n").unwrap();
        let text = read_text(&path).unwrap();
        assert_eq!(text, "= Einleitung\n\nMüller 😀\n");
        write_text(&path, &text.replace("Müller", "Meyer\nand")).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), "= Einleitung\r\n\r\nMeyer\r\nand 😀\r\n".as_bytes());

        // Mixed line ends: only the edited line changes.
        std::fs::write(&path, "a\r\nb\nc\nd\r\ne\n").unwrap();
        write_text(&path, "a\nb\nC\nx\nd\ne\n").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"a\r\nb\nC\nx\nd\r\ne\n");
        write_text(&path, "d\ne\n").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"d\r\ne\n");
        write_text(&path, "").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"");

        let new = dir.path().join("new.typ");
        write_text(&new, "a\nb\n").unwrap();
        write_text(&new, "a\nc\n").unwrap();
        assert_eq!(std::fs::read(&new).unwrap(), b"a\nc\n");
    }

    #[test]
    fn case_only_rename_keeps_the_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Chapter.tex"), "x").unwrap();
        rename(dir.path().join("Chapter.tex"), dir.path().join("chapter.tex")).unwrap();
        let names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["chapter.tex"]);
    }

    /// An antivirus scanner opens a file without sharing it for a moment.
    #[cfg(windows)]
    #[test]
    fn a_save_waits_for_a_locked_file() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("thesis.toml");
        std::fs::write(&path, "old").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            drop(held);
        });
        write_atomic(&path, b"new").unwrap();
        release.join().unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");

        let _held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        assert!(write_atomic(&path, b"never").is_err(), "a file that stays locked is an error, not a hang");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no temp file is left behind");
    }

    #[test]
    fn broken_settings_file_is_copied_before_the_first_write() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.toml");
        let broken = tmp.path().join("settings.toml.broken");
        let text = "[general]\nshow_launch_quote = false\nopen_last_project_on_launch = \"nope\"\n";
        std::fs::write(&path, text).unwrap();
        let (settings, dropped) = crate::settings::read_settings(&path);
        assert!(!settings.general.show_launch_quote);
        assert_eq!(dropped.len(), 1);
        assert!(!broken.exists(), "no copy until the first write");

        let mut keep = settings.clone();
        keep.general.show_launch_quote = true;
        write_toml_atomic(&path, &keep).unwrap();
        assert_eq!(std::fs::read_to_string(&broken).unwrap(), text);
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(!written.contains("nope"), "bad value is gone after the write");

        // A clean file does not replace the broken copy.
        keep.general.show_launch_quote = false;
        write_toml_atomic(&path, &keep).unwrap();
        assert_eq!(std::fs::read_to_string(&broken).unwrap(), text);
    }

    #[test]
    fn backup_keeps_last_good_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("thesis.toml");
        write_toml_backup(&path, "title = \"one\"\n").unwrap();
        assert!(!backup_path(&path).exists(), "nothing to back up on first write");
        write_toml_backup(&path, "title = \"two\"\n").unwrap();
        let bak = std::fs::read_to_string(backup_path(&path)).unwrap();
        assert!(bak.contains("one"), "{bak}");
        assert!(std::fs::read_to_string(&path).unwrap().contains("two"));
    }

    #[test]
    fn damaged_file_is_restored_from_backup_and_kept_as_corrupt() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("thesis.toml");
        write_toml_backup(&path, "title = \"good\"\n").unwrap();
        write_toml_backup(&path, "title = \"new\"\n").unwrap();
        std::fs::write(&path, "title = [broken").unwrap();
        let (demo, repaired) = read_toml_recovering::<Demo>(&path).unwrap();
        assert_eq!(demo, Demo { title: "good".into(), count: 0 });
        let repaired = repaired.expect("reported as repaired");
        assert_eq!(repaired.backup_name(), "thesis.toml.bak");
        assert_eq!(repaired.damaged_name(), "thesis.toml.corrupt");
        assert!(repaired.damaged.is_file());
        assert!(std::fs::read_to_string(&path).unwrap().contains("good"));
        // A damaged file never overwrites the last good backup.
        write_toml_backup(&path, "title = \"next\"\n").unwrap();
        assert!(std::fs::read_to_string(backup_path(&path)).unwrap().contains("good"));
    }

    #[test]
    fn damaged_without_backup_reports_the_parse_error() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("p.toml");
        std::fs::write(&path, "nope = [").unwrap();
        let err = read_toml_recovering::<Demo>(&path).unwrap_err();
        assert_eq!(err.kind, crate::ErrorKind::Invalid);
    }

    #[test]
    fn invalid_utf8_and_empty_files_are_recovered_too() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("thesis.toml");
        write_toml_backup(&path, "title = \"good\"\n").unwrap();
        write_toml_backup(&path, "title = \"new\"\n").unwrap();

        // Not valid UTF-8: read_to_string used to fail before the backup could help.
        std::fs::write(&path, [0xff, 0xfe, 0x00, 0x80]).unwrap();
        let (demo, repaired) = read_toml_recovering::<Demo>(&path).unwrap();
        assert_eq!(demo.title, "good");
        assert_eq!(repaired.expect("invalid UTF-8 is repaired").damaged_name(), "thesis.toml.corrupt");

        // Empty (the atomic write can leave a zero-byte file after a crash).
        std::fs::write(&path, "").unwrap();
        let (demo, repaired) = read_toml_recovering::<Demo>(&path).unwrap();
        assert_eq!(demo.title, "good");
        assert!(repaired.is_some());
        assert!(std::fs::read_to_string(&path).unwrap().contains("good"));
    }

    #[test]
    fn missing_file_is_not_recovered_from_a_backup() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("thesis.toml");
        write_toml_backup(&path, "title = \"x\"\n").unwrap();
        std::fs::remove_file(&path).unwrap();
        let err = read_toml_recovering::<Demo>(&path).unwrap_err();
        assert_eq!(err.kind, crate::ErrorKind::NotFound);
    }

    #[test]
    fn enospc_leaves_the_old_file_and_removes_the_temp_file() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("thesis.toml");
        std::fs::write(&path, "old").unwrap();
        fail_next_write(std::io::ErrorKind::StorageFull);
        let err = write_atomic(&path, b"new").unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::StorageFull);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
        let leftovers: Vec<_> = std::fs::read_dir(tmp.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(leftovers, ["thesis.toml"], "{leftovers:?}");
    }

    #[cfg(unix)]
    #[test]
    fn permission_denied_leaves_the_old_file() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("locked");
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("thesis.toml");
        std::fs::write(&path, "old").unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let err = write_atomic(&path, b"new").unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
    }

    #[test]
    fn actual_case_path_finds_real_capitalization_and_rejects_exact_or_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("Chapters")).unwrap();
        std::fs::write(root.join("Chapters/chapter1.tex"), "x").unwrap();
        std::fs::write(root.join("Refs.bib"), "x").unwrap();
        assert_eq!(actual_case_path(root, "chapters/Chapter1.tex").as_deref(), Some("Chapters/chapter1.tex"));
        assert_eq!(actual_case_path(root, "Chapters/chapter1.tex"), None, "exact match is not a problem");
        assert_eq!(actual_case_path(root, "refs.bib").as_deref(), Some("Refs.bib"));
        assert_eq!(actual_case_path(root, "chapters/missing.tex"), None);
        assert_eq!(actual_case_path(root, "../outside"), None);
        assert_eq!(actual_case_path(root, "/etc/passwd"), None);
    }
}
