use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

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
        fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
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
    let s = toml::to_string_pretty(value)?;
    write_atomic(path, s.as_bytes())?;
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
}
