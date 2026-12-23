#![allow(dead_code)] // helpers are used by the xtask commands added in this slice
//! Shared helpers for the xtask commands (downloads, hashing, URLs, packing).

use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Download `url` to `dest` with curl (present on macOS, Linux and the Windows runners).
/// Writes to a sibling `.part` file first so a failed download never looks complete.
pub fn download(url: &str, dest: &Path) -> Result<()> {
    if dest.is_file() {
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let part = dest.with_extension("part");
    let _ = std::fs::remove_file(&part);
    println!("download {url}");
    let status = std::process::Command::new("curl")
        .args(["-fsSL", "--retry", "3", "-o"])
        .arg(&part)
        .arg(url)
        .status()
        .with_context(|| format!("run curl for {url}"))?;
    if !status.success() {
        let _ = std::fs::remove_file(&part);
        bail!("download failed: {url}");
    }
    std::fs::rename(&part, dest)?;
    Ok(())
}

/// `file://` URL of a directory, with a trailing slash.
pub fn dir_file_url(dir: &Path) -> Result<String> {
    let abs = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    let text = abs.to_string_lossy().replace('\\', "/");
    if text.starts_with('/') {
        Ok(format!("file://{}/", text.trim_end_matches('/')))
    } else {
        // Windows drive path: C:/…
        Ok(format!("file:///{}/", text.trim_end_matches('/')))
    }
}

/// Recursive directory size (bytes of file contents).
pub fn dir_size(dir: &Path) -> Result<u64> {
    let mut total = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d)? {
            let entry = entry?;
            let meta = entry.metadata()?;
            if meta.is_dir() {
                stack.push(entry.path());
            } else if meta.is_file() {
                total += meta.len();
            }
        }
    }
    Ok(total)
}

pub fn copy_dir_all(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_all(&entry.path(), &dest)?;
        } else {
            std::fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
}

/// Pack a directory as `<out>` tar.zst (entries rooted at `.`, like `tar -cf - .`)
/// and write the `.installed` size sidecar.
pub fn pack_tar_zst(src: &Path, out: &Path) -> Result<()> {
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = File::create(out)?;
    let encoder = zstd::stream::write::Encoder::new(file, 19)?;
    let mut builder = tar::Builder::new(encoder);
    builder.follow_symlinks(false);
    builder.append_dir_all(".", src)?;
    let encoder = builder.into_inner()?;
    encoder.finish()?;
    let installed = dir_size(src)?;
    std::fs::write(format!("{}.installed", out.display()), format!("{installed}\n"))?;
    println!(
        "packed {} ({:.1} MB)",
        out.file_name().unwrap().to_string_lossy(),
        out.metadata()?.len() as f64 / 1_048_576.0
    );
    Ok(())
}

pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut f = File::create(path)?;
    f.write_all(bytes)?;
    Ok(())
}

pub fn repo_root() -> Result<PathBuf> {
    Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize()?)
}

pub fn target_dir(root: &Path) -> Result<PathBuf> {
    match std::env::var_os("CARGO_TARGET_DIR").filter(|v| !v.is_empty()) {
        Some(dir) => {
            let p = PathBuf::from(dir);
            Ok(if p.is_absolute() { p } else { root.join(p) })
        }
        None => Ok(root.join("target")),
    }
}

pub fn exe_name(name: &str) -> String {
    if cfg!(windows) { format!("{name}.exe") } else { name.to_string() }
}
