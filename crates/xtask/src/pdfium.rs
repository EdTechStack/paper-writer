//! `cargo xtask fetch-pdfium [--target <id> | --universal]` (Issue 8 §1, §7):
//! the pinned PDFium binaries, one archive per target, sha256-checked. Same
//! version as the original `scripts/fetch-pdfium.sh` (chromium/8125).
//!
//! Destinations: `vendor/pdfium/` (gitignored):
//! - macOS: `lib/libpdfium.dylib` with `@rpath` install name, local symbols
//!   stripped and ad-hoc signed (unchanged from the shell script).
//! - Windows: `lib/pdfium.dll` (loaded next to the exe in bundles, or from
//!   `vendor/pdfium/lib` in dev/tests).
//! - Linux: `lib/libpdfium.so`.

use anyhow::{Context, Result, bail};
use std::path::Path;

use crate::util::{download, sha256_file};

const VERSION: &str = "8125";

struct Pinned {
    id: &'static str,
    archive: &'static str,
    sha256: &'static str,
    lib_from: &'static str,
    lib_name: &'static str,
}

const TARGETS: [Pinned; 7] = [
    Pinned {
        id: "mac-arm64",
        archive: "pdfium-mac-arm64.tgz",
        sha256: "4939bd935ac83ddc09a3a4f038bc43a19cea1660316a3667f26cb07a070e139d",
        lib_from: "lib/libpdfium.dylib",
        lib_name: "libpdfium.dylib",
    },
    Pinned {
        id: "mac-x64",
        archive: "pdfium-mac-x64.tgz",
        sha256: "8a5193535b80c7215d8932f6647ae5097465b6dba2811602c21e120c2af112b0",
        lib_from: "lib/libpdfium.dylib",
        lib_name: "libpdfium.dylib",
    },
    Pinned {
        id: "mac-univ",
        archive: "pdfium-mac-univ.tgz",
        sha256: "0cf06803b9a4acc489fc967a1b05990622ca1cf41fa027ff9cc89eeab9b19279",
        lib_from: "lib/libpdfium.dylib",
        lib_name: "libpdfium.dylib",
    },
    Pinned {
        id: "win-x64",
        archive: "pdfium-win-x64.tgz",
        sha256: "9a964261760cff52570aabf038ab346d3a5034dd8b30d0d5fe8861235d356b8b",
        lib_from: "bin/pdfium.dll",
        lib_name: "pdfium.dll",
    },
    Pinned {
        id: "win-arm64",
        archive: "pdfium-win-arm64.tgz",
        sha256: "d394ba61991fb53f4d87f70988035f337d9e73f2bd2c3c1b966df8c43fcabb05",
        lib_from: "bin/pdfium.dll",
        lib_name: "pdfium.dll",
    },
    Pinned {
        id: "linux-x64",
        archive: "pdfium-linux-x64.tgz",
        sha256: "e1c3ce6e270cb5e0c20816b379ad9f2c1309972697c505f508de92bf5e7d6659",
        lib_from: "lib/libpdfium.so",
        lib_name: "libpdfium.so",
    },
    Pinned {
        id: "linux-arm64",
        archive: "pdfium-linux-arm64.tgz",
        sha256: "8b8818f2ec57d1b213d952ca6d7f0ffeca9d0110487d0e20ad83ba918bc92efa",
        lib_from: "lib/libpdfium.so",
        lib_name: "libpdfium.so",
    },
];

fn host_target() -> &'static str {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "mac-arm64"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        "mac-x64"
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        "win-x64"
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        "win-arm64"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "linux-x64"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "linux-arm64"
    } else {
        "unknown"
    }
}

fn find(id: &str) -> Result<&'static Pinned> {
    TARGETS.iter().find(|t| t.id == id).with_context(|| {
        format!(
            "unknown PDFium target {id:?}; expected one of: {}",
            TARGETS.iter().map(|t| t.id).collect::<Vec<_>>().join(", ")
        )
    })
}

pub fn run(root: &Path, args: &[String]) -> Result<()> {
    let mut requested: Option<String> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--target" => {
                let v = it.next().context("--target needs a value")?;
                requested = Some(v.clone());
            }
            "--universal" => requested = Some("mac-univ".into()),
            s if s.starts_with("--target=") => requested = Some(s["--target=".len()..].to_string()),
            other => bail!("fetch-pdfium: unknown option {other}; usage: cargo xtask fetch-pdfium [--target <id>]"),
        }
    }
    let id = requested.unwrap_or_else(|| host_target().to_string());
    let pin = find(&id)?;
    fetch(root, pin)
}

fn fetch(root: &Path, pin: &Pinned) -> Result<()> {
    let dest = root.join("vendor/pdfium");
    let stamp = dest.join(".version");
    let want_stamp = format!("{VERSION}-{}", pin.id);
    if stamp.is_file()
        && std::fs::read_to_string(&stamp).map(|s| s.trim() == want_stamp).unwrap_or(false)
        && dest.join("lib").join(pin.lib_name).is_file()
    {
        println!("pdfium {VERSION} ({}) already in {}", pin.id, dest.display());
        return Ok(());
    }

    let tmp = std::env::temp_dir().join(format!("tw-pdfium-{}-{}", std::process::id(), pin.id));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    let result = (|| -> Result<()> {
        let archive = tmp.join(pin.archive);
        let url = format!(
            "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F{VERSION}/{}",
            pin.archive
        );
        download(&url, &archive)?;
        let got = sha256_file(&archive)?;
        if got != pin.sha256 {
            bail!("sha256 mismatch for {}: got {got}, expected {}", pin.archive, pin.sha256);
        }
        let x = tmp.join("x");
        std::fs::create_dir_all(&x)?;
        let file = std::fs::File::open(&archive)?;
        let gz = flate2::read::GzDecoder::new(file);
        let mut tar = tar::Archive::new(gz);
        tar.unpack(&x).with_context(|| format!("unpack {}", pin.archive))?;

        // Swap the destination directory atomically-ish: build next to it, then rename.
        let next = dest.with_file_name(format!(".pdfium-next-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&next);
        std::fs::create_dir_all(next.join("lib"))?;
        let lib_src = x.join(pin.lib_from);
        if !lib_src.is_file() {
            bail!("{} not found in {}", pin.lib_from, pin.archive);
        }
        let lib_dst = next.join("lib").join(pin.lib_name);
        std::fs::copy(&lib_src, &lib_dst)?;
        let lib_size = std::fs::metadata(&lib_dst).map(|m| m.len()).unwrap_or(0);
        if x.join("LICENSE").is_file() {
            std::fs::copy(x.join("LICENSE"), next.join("LICENSE"))?;
        }
        if x.join("licenses").is_dir() {
            crate::util::copy_dir_all(&x.join("licenses"), &next.join("licenses"))?;
        }

        if cfg!(target_os = "macos") && pin.id.starts_with("mac-") {
            // Loaded from Contents/Frameworks next to the executable's @rpath.
            run_tool("install_name_tool", &["-id", "@rpath/libpdfium.dylib", &lib_dst.to_string_lossy()], false)?;
            // Drop local symbols (7.0 → 5.7 MB; overview §9 budget ≤ 6 MB), then re-sign ad hoc.
            let _ = run_tool("strip", &["-x", &lib_dst.to_string_lossy()], true);
            let _ = run_tool("codesign", &["--force", "--sign", "-", &lib_dst.to_string_lossy()], true);
        }
        std::fs::write(next.join(".version"), format!("{want_stamp}\n"))?;

        let _ = std::fs::remove_dir_all(&dest);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        tw_core::fsutil::rename(&next, &dest)?;
        println!(
            "pdfium {VERSION} ({}) → {} ({:.1} MB)",
            pin.id,
            dest.join("lib").join(pin.lib_name).display(),
            lib_size as f64 / 1_048_576.0
        );
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

fn run_tool(tool: &str, args: &[&str], ignore_failure: bool) -> Result<()> {
    let status = std::process::Command::new(tool).args(args).status().with_context(|| format!("run {tool}"))?;
    if !status.success() && !ignore_failure {
        bail!("{tool} failed ({status})");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_target_is_pinned_by_sha256() {
        let mut ids = Vec::new();
        for t in &TARGETS {
            assert_eq!(t.sha256.len(), 64, "{} sha256 length", t.id);
            assert!(t.sha256.chars().all(|c| c.is_ascii_hexdigit()), "{} sha256 hex", t.id);
            assert!(!ids.contains(&t.id), "duplicate target {}", t.id);
            ids.push(t.id);
        }
        assert_eq!(ids, ["mac-arm64", "mac-x64", "mac-univ", "win-x64", "win-arm64", "linux-x64", "linux-arm64"]);
    }
}
