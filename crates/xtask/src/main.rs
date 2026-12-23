//! Repo tasks: `cargo xtask <task>`.
//!
//! - `icons`: every app icon file from `crates/app/icons/src/glyph.svg` + the artwork table in
//!   `icons.rs`, plus the 14A DMG background (Issue 6c, Issue 7).
//! - `release <version> [--push] [--dry-run]`: bump versions, CHANGELOG, commit and tag.

mod icons;
mod notices;
mod pdfium;
mod release;
mod util;

use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize()?;
    let args: Vec<String> = std::env::args().skip(2).collect();
    match std::env::args().nth(1).as_deref() {
        Some("icons") => icons::run(&root),
        Some("notices") => notices::run(&root),
        Some("fetch-pdfium") => pdfium::run(&root, &args),
        Some("release") => {
            let mut version = None;
            let mut push = false;
            let mut dry_run = false;
            for arg in std::env::args().skip(2) {
                match arg.as_str() {
                    "--push" => push = true,
                    "--dry-run" => dry_run = true,
                    other if other.starts_with('-') => {
                        eprintln!("unknown option: {other}");
                        std::process::exit(2);
                    }
                    other => {
                        if version.replace(other.to_string()).is_some() {
                            eprintln!("usage: cargo xtask release <version> [--push] [--dry-run]");
                            std::process::exit(2);
                        }
                    }
                }
            }
            let Some(version) = version else {
                eprintln!("usage: cargo xtask release <version> [--push] [--dry-run]");
                std::process::exit(2);
            };
            release::run(&root, &version, push, dry_run)
        }
        _ => {
            eprintln!("usage: cargo xtask <icons|release|notices|fetch-pdfium>");
            std::process::exit(2);
        }
    }
}
