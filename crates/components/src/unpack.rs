//! Atomic unpacking: extract into a sibling staging dir, then `rename` into
//! place. A half-extracted component is never visible at its final path.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use crate::error::{ComponentError, Result};

/// Extract a `.tar.zst` into `dest` atomically (replacing an older copy).
pub fn unpack_tar_zst_atomic(archive: &Path, dest: &Path) -> Result<u64> {
    let file = File::open(archive)?;
    let decoder =
        zstd::stream::read::Decoder::new(BufReader::new(file)).map_err(|e| ComponentError::Archive(e.to_string()))?;
    unpack_atomic(decoder, dest)
}

/// Extract a `.tar.gz` (Typst Universe packages) into `dest` atomically.
pub fn unpack_tar_gz_atomic(bytes: &[u8], dest: &Path) -> Result<u64> {
    unpack_atomic(flate2::read::GzDecoder::new(bytes), dest)
}

fn staging_path(dest: &Path, tag: &str) -> PathBuf {
    let name = dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    dest.with_file_name(format!(".{name}.{tag}-{}", std::process::id()))
}

fn unpack_atomic<R: Read>(reader: R, dest: &Path) -> Result<u64> {
    let parent = dest.parent().ok_or_else(|| ComponentError::Io("install path has no parent".into()))?;
    std::fs::create_dir_all(parent)?;
    let staging = staging_path(dest, "staging");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;

    let result = (|| -> Result<u64> {
        let mut archive = tar::Archive::new(reader);
        archive.set_preserve_permissions(true);
        archive.set_overwrite(true);
        let mut total = 0u64;
        for entry in archive.entries().map_err(|e| ComponentError::Archive(e.to_string()))? {
            let mut entry = entry.map_err(|e| ComponentError::Archive(e.to_string()))?;
            let kind = entry.header().entry_type();
            if !(kind.is_file() || kind.is_dir()) {
                // No symlinks/hardlinks/devices from downloads.
                continue;
            }
            total += entry.header().size().unwrap_or(0);
            // `unpack_in` refuses paths escaping the staging dir (`..`, absolute).
            if !entry.unpack_in(&staging).map_err(|e| ComponentError::Archive(e.to_string()))? {
                return Err(ComponentError::Archive("archive entry escapes the install dir".into()));
            }
        }
        Ok(total)
    })();
    let total = match result {
        Ok(t) => t,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(e);
        }
    };

    // Swap into place: move the old copy aside first so `dest` is either the
    // old or the new complete tree, never a mix.
    let old = staging_path(dest, "old");
    let _ = std::fs::remove_dir_all(&old);
    let had_old = dest.exists();
    if had_old {
        tw_core::fsutil::rename(dest, &old)?;
    }
    if let Err(e) = tw_core::fsutil::rename(&staging, dest) {
        if had_old {
            let _ = tw_core::fsutil::rename(&old, dest);
        }
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e.into());
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(total)
}

/// Disk usage of a directory tree.
pub fn dir_size(path: &Path) -> u64 {
    let mut total = 0;
    if let Ok(rd) = std::fs::read_dir(path) {
        for e in rd.flatten() {
            match e.metadata() {
                Ok(m) if m.is_dir() => total += dir_size(&e.path()),
                Ok(m) => total += m.len(),
                Err(_) => {}
            }
        }
    }
    total
}

/// Build a `.tar.zst` from a directory (tests and the dev tooling helpers).
pub fn pack_dir_tar_zst(src: &Path, out: &Path) -> Result<()> {
    let file = File::create(out)?;
    let enc = zstd::stream::write::Encoder::new(file, 9).map_err(|e| ComponentError::Archive(e.to_string()))?;
    let mut builder = tar::Builder::new(enc);
    builder.follow_symlinks(false);
    builder.append_dir_all(".", src).map_err(|e| ComponentError::Archive(e.to_string()))?;
    let enc = builder.into_inner().map_err(|e| ComponentError::Archive(e.to_string()))?;
    enc.finish().map_err(|e| ComponentError::Archive(e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpack_replaces_atomically() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("src");
        std::fs::create_dir_all(src.join("sub")).unwrap();
        std::fs::write(src.join("a.txt"), b"new").unwrap();
        std::fs::write(src.join("sub/b.txt"), b"nested").unwrap();
        let archive = t.path().join("c.tar.zst");
        pack_dir_tar_zst(&src, &archive).unwrap();

        let dest = t.path().join("components/fonts/thesis-1");
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join("stale.txt"), b"old").unwrap();
        let n = unpack_tar_zst_atomic(&archive, &dest).unwrap();
        assert_eq!(n, 9);
        assert_eq!(std::fs::read(dest.join("a.txt")).unwrap(), b"new");
        assert_eq!(std::fs::read(dest.join("sub/b.txt")).unwrap(), b"nested");
        assert!(!dest.join("stale.txt").exists(), "old tree replaced, not merged");
        let leftovers: Vec<_> = std::fs::read_dir(dest.parent().unwrap())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(leftovers, ["thesis-1"]);
    }

    #[test]
    fn corrupt_archive_leaves_old_copy() {
        let t = tempfile::tempdir().unwrap();
        let archive = t.path().join("bad.tar.zst");
        std::fs::write(&archive, b"definitely not zstd").unwrap();
        let dest = t.path().join("x");
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join("keep.txt"), b"keep").unwrap();
        assert!(matches!(unpack_tar_zst_atomic(&archive, &dest), Err(ComponentError::Archive(_))));
        assert!(dest.join("keep.txt").exists());
    }
}
