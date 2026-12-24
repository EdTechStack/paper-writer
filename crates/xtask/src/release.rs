//! `cargo xtask release <version> [--push] [--dry-run]` (Issue 7 §2).
//!
//! Bumps the version in the three places the app reads it, moves the CHANGELOG
//! "Unreleased" section under the new version with today's date, commits and
//! tags `v<version>`. `--push` also pushes the commit and the tag; without it
//! everything stays local. `--dry-run` prints the exact edits and the tag
//! without touching the repository.

use anyhow::{Context, Result, bail};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Paths the release edits, relative to the repo root.
const CARGO_TOML: &str = "Cargo.toml";
const TAURI_CONF: &str = "crates/app/tauri.conf.json";
const UI_PACKAGE: &str = "ui/package.json";
const CHANGELOG: &str = "CHANGELOG.md";
const CARGO_LOCK: &str = "Cargo.lock";
/// Holds the compiled-in components key (`COMPONENTS_PUBLIC_KEY`).
const COMPONENTS_PUBKEY: &str = "crates/components/src/pubkey.rs";
/// AppStream metainfo: the newest `<release>` entry matches the app version.
const METAINFO: &str = "crates/app/linux/io.github.edtechstack.paperwriter.metainfo.xml";

pub fn run(root: &Path, version: &str, push: bool, dry_run: bool) -> Result<()> {
    let version = version.trim().trim_start_matches('v');
    validate_version(version)?;

    let plan = plan(root, version)?;
    println!("Release {}", plan.tag);
    for edit in &plan.edits {
        let path = edit.path.strip_prefix(root).unwrap_or(&edit.path);
        println!("  {:<28} {} -> {}", path.display(), edit.old_label, edit.new_label);
    }
    println!("  CHANGELOG.md                 add [{}] - {}", version, plan.date);
    println!("  commit                        {}", plan.commit_message);
    println!("  tag                           {}", plan.tag);
    if push {
        println!("  push                          HEAD + {}", plan.tag);
    }

    if dry_run {
        println!("Dry run: nothing changed.");
        return Ok(());
    }

    ensure_clean(root)?;
    ensure_tag_free(root, &plan.tag)?;

    for edit in &plan.edits {
        let text = fs::read_to_string(&edit.path).with_context(|| format!("read {}", edit.path.display()))?;
        let next = text.replacen(&edit.old, &edit.new, 1);
        if next == text {
            bail!("{} is already up to date", edit.path.display());
        }
        fs::write(&edit.path, next).with_context(|| format!("write {}", edit.path.display()))?;
    }

    let changelog = fs::read_to_string(root.join(CHANGELOG)).context("read CHANGELOG.md")?;
    let next = insert_changelog(&changelog, version, &plan.date)?;
    fs::write(root.join(CHANGELOG), next).context("write CHANGELOG.md")?;

    // The lockfile pins every workspace crate's version; refresh only those
    // (offline) so the tagged commit builds with `--locked`.
    let status = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["update", "--workspace", "--offline"])
        .current_dir(root)
        .status()
        .context("run cargo update --workspace")?;
    if !status.success() {
        bail!("cargo update --workspace --offline failed");
    }

    git(root, &["add", CARGO_TOML, CARGO_LOCK, TAURI_CONF, UI_PACKAGE, CHANGELOG, METAINFO])?;
    git(root, &["-c", "commit.gpgsign=false", "commit", "-m", &plan.commit_message])?;
    git(root, &["-c", "tag.gpgsign=false", "tag", "-a", &plan.tag, "-m", &format!("Paper Writer {}", plan.tag)])?;

    if push {
        git(root, &["push", "origin", "HEAD"])?;
        git(root, &["push", "origin", &format!("refs/tags/{}", plan.tag)])?;
    }

    println!("Released {}.", plan.tag);
    Ok(())
}

struct Edit {
    path: PathBuf,
    old: String,
    new: String,
    old_label: String,
    new_label: String,
}

struct Plan {
    date: String,
    tag: String,
    commit_message: String,
    edits: Vec<Edit>,
}

fn plan(root: &Path, version: &str) -> Result<Plan> {
    let cargo_path = root.join(CARGO_TOML);
    let cargo = fs::read_to_string(&cargo_path).context("read Cargo.toml")?;
    let (cargo_new, cargo_old) = replace_workspace_version(&cargo, version)?;

    let tauri_path = root.join(TAURI_CONF);
    let tauri = fs::read_to_string(&tauri_path).context("read crates/app/tauri.conf.json")?;
    let (tauri_new, tauri_old) = replace_json_version(&tauri, version).context("tauri.conf.json")?;

    let ui_path = root.join(UI_PACKAGE);
    let ui = fs::read_to_string(&ui_path).context("read ui/package.json")?;
    let (ui_new, ui_old) = replace_json_version(&ui, version).context("ui/package.json")?;

    ensure_signing_keys(root, &tauri)?;

    let changelog = fs::read_to_string(root.join(CHANGELOG)).context("read CHANGELOG.md")?;
    if changelog.contains(&format!("## [{version}]")) {
        bail!("CHANGELOG.md already has a [{version}] section");
    }
    if !changelog.contains("## [Unreleased]") {
        bail!("CHANGELOG.md has no [Unreleased] section");
    }

    let date = chrono::Local::now().format("%Y-%m-%d").to_string();
    let metainfo_path = root.join(METAINFO);
    let metainfo = fs::read_to_string(&metainfo_path).with_context(|| format!("read {METAINFO}"))?;
    let (metainfo_new, metainfo_old) = replace_metainfo_release(&metainfo, version, &date).context(METAINFO)?;

    Ok(Plan {
        date,
        tag: format!("v{version}"),
        commit_message: format!("Release v{version}"),
        edits: vec![
            Edit { path: cargo_path, old: cargo, new: cargo_new, old_label: cargo_old, new_label: version.to_string() },
            Edit { path: tauri_path, old: tauri, new: tauri_new, old_label: tauri_old, new_label: version.to_string() },
            Edit { path: ui_path, old: ui, new: ui_new, old_label: ui_old, new_label: version.to_string() },
            Edit {
                path: metainfo_path,
                old: metainfo,
                new: metainfo_new,
                old_label: metainfo_old,
                new_label: version.to_string(),
            },
        ],
    })
}

/// Both public keys are compiled into the app. A release without them can never
/// update itself or install components, and its `v*` tag cannot be moved or
/// deleted afterwards (tag ruleset), so refuse before anything is committed.
fn ensure_signing_keys(root: &Path, tauri_conf: &str) -> Result<()> {
    let conf: serde_json::Value = serde_json::from_str(tauri_conf).context("parse crates/app/tauri.conf.json")?;
    let updater = conf.pointer("/plugins/updater/pubkey").and_then(|v| v.as_str()).unwrap_or("");
    if updater.trim().is_empty() || updater.contains("REPLACE_WITH") {
        bail!(
            "the updater public key is still a placeholder: set plugins.updater.pubkey in {TAURI_CONF} \
             (docs/plan/07-launch-checklist.md step 1)"
        );
    }
    let components =
        fs::read_to_string(root.join(COMPONENTS_PUBKEY)).with_context(|| format!("read {COMPONENTS_PUBKEY}"))?;
    // An Ed25519 minisign public key is a base64 line starting with "RW". Comments
    // (the placeholder note itself shows `Some("RW…")`) do not count.
    let has_key = components.lines().any(|l| !l.trim_start().starts_with("//") && l.contains("Some(\"RW"));
    if !has_key {
        bail!(
            "the components public key is still a placeholder: set COMPONENTS_PUBLIC_KEY in {COMPONENTS_PUBKEY} \
             (docs/plan/07-launch-checklist.md step 1)"
        );
    }
    Ok(())
}

fn validate_version(version: &str) -> Result<()> {
    let (core, pre) = match version.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (version, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit())) {
        bail!("version must be SemVer (for example 0.9.0-rc.1), got '{version}'");
    }
    if let Some(pre) = pre
        && (pre.is_empty() || !pre.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'))
    {
        bail!("invalid pre-release suffix in '{version}'");
    }
    Ok(())
}

/// Replace the `version = "…"` line inside `[workspace.package]`.
fn replace_workspace_version(text: &str, version: &str) -> Result<(String, String)> {
    let start = text.find("[workspace.package]").context("no [workspace.package]")?;
    let rest = &text[start..];
    let end = rest.find("\n[").map(|i| i + 1).unwrap_or(rest.len());
    let section = &rest[..end];
    let value_at = section.find("version = \"").context("no version in [workspace.package]")?;
    let old_start = start + value_at + "version = \"".len();
    let old_end = text[old_start..].find('"').context("unterminated version")? + old_start;
    let old_version = &text[old_start..old_end];
    let new = text.replacen(&format!("version = \"{old_version}\""), &format!("version = \"{version}\""), 1);
    Ok((new, old_version.to_string()))
}

/// Replace the newest `<release version="…" date="…"/>` entry in the AppStream metainfo.
fn replace_metainfo_release(text: &str, version: &str, date: &str) -> Result<(String, String)> {
    let key = "<release version=\"";
    let at = text.find(key).context("no <release> entry")?;
    let old_start = at + key.len();
    let old_end = text[old_start..].find('"').context("unterminated release version")? + old_start;
    let old_version = &text[old_start..old_end];
    let date_key = "date=\"";
    let date_at = text[old_end..].find(date_key).context("no release date")? + old_end + date_key.len();
    let date_end = text[date_at..].find('"').context("unterminated release date")? + date_at;
    let old_date = &text[date_at..date_end];
    let old = format!("<release version=\"{old_version}\" date=\"{old_date}\"/>");
    let new = format!("<release version=\"{version}\" date=\"{date}\"/>");
    let next = text.replacen(&old, &new, 1);
    Ok((next, old_version.to_string()))
}

/// Replace the first top-level `"version": "…"` value in a JSON file.
fn replace_json_version(text: &str, version: &str) -> Result<(String, String)> {
    let key = "\"version\": \"";
    let at = text.find(key).context("no version field")?;
    let old_start = at + key.len();
    let old_end = text[old_start..].find('"').context("unterminated version")? + old_start;
    let old_version = &text[old_start..old_end];
    let new = text.replacen(&format!("\"version\": \"{old_version}\""), &format!("\"version\": \"{version}\""), 1);
    Ok((new, old_version.to_string()))
}

fn insert_changelog(text: &str, version: &str, date: &str) -> Result<String> {
    let marker = "## [Unreleased]";
    let at = text.find(marker).context("no [Unreleased]")? + marker.len();
    let line_end = text[at..].find('\n').map(|i| at + i + 1).unwrap_or(text.len());
    let mut out = String::with_capacity(text.len() + 64);
    out.push_str(&text[..line_end]);
    out.push('\n');
    out.push_str(&format!("## [{version}] - {date}\n"));
    out.push_str(&text[line_end..]);
    Ok(out)
}

fn ensure_clean(root: &Path) -> Result<()> {
    let out = git(root, &["status", "--porcelain"])?;
    if !out.trim().is_empty() {
        bail!("working tree is not clean; commit or stash before cutting a release");
    }
    Ok(())
}

fn ensure_tag_free(root: &Path, tag: &str) -> Result<()> {
    let status = Command::new("git")
        .args(["rev-parse", "-q", "--verify", &format!("refs/tags/{tag}")])
        .current_dir(root)
        .status()
        .context("run git")?;
    if status.success() {
        bail!("tag {tag} already exists");
    }
    Ok(())
}

fn git(root: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .with_context(|| format!("run git {}", args.join(" ")))?;
    if !out.status.success() {
        bail!("git {} failed: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(CARGO_TOML),
            "[workspace]\nmembers = [\"crates/app\"]\nresolver = \"3\"\n\n[workspace.package]\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        )
        .unwrap();
        // One member crate on the workspace version, so the lockfile pins it.
        fs::create_dir_all(dir.path().join("crates/app/src")).unwrap();
        fs::write(
            dir.path().join("crates/app/Cargo.toml"),
            "[package]\nname = \"app\"\nversion.workspace = true\nedition.workspace = true\n",
        )
        .unwrap();
        fs::write(dir.path().join("crates/app/src/lib.rs"), "").unwrap();
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        let lock = Command::new(cargo).args(["generate-lockfile", "--offline"]).current_dir(dir.path()).status();
        assert!(lock.unwrap().success(), "cargo generate-lockfile");
        fs::write(
            dir.path().join(TAURI_CONF),
            "{\n  \"productName\": \"Paper Writer\",\n  \"version\": \"0.1.0\",\n  \"plugins\": { \"updater\": { \"pubkey\": \"dW50cnVzdGVk\" } }\n}\n",
        )
        .unwrap();
        fs::create_dir_all(dir.path().join("crates/components/src")).unwrap();
        fs::write(
            dir.path().join(COMPONENTS_PUBKEY),
            "pub const COMPONENTS_PUBLIC_KEY: Option<&str> = match option_env!(\"TW_COMPONENTS_PUBKEY\") {\n    Some(k) => Some(k),\n    // PLACEHOLDER: replace `None` with `Some(\"RW…\")`.\n    None => Some(\"RWQtest\"),\n};\n",
        )
        .unwrap();
        fs::create_dir_all(dir.path().join("ui")).unwrap();
        fs::write(dir.path().join(UI_PACKAGE), "{\n  \"name\": \"paper-writer-ui\",\n  \"version\": \"0.1.0\"\n}\n")
            .unwrap();
        fs::write(dir.path().join(CHANGELOG), "# Changelog\n\n## [Unreleased]\n\n### Added\n\n- A thing.\n").unwrap();
        fs::create_dir_all(dir.path().join("crates/app/linux")).unwrap();
        fs::write(
            dir.path().join(METAINFO),
            "<component>\n  <releases>\n    <release version=\"0.1.0\" date=\"2026-01-01\"/>\n  </releases>\n</component>\n",
        )
        .unwrap();
        git(dir.path(), &["init", "-q", "-b", "main"]).unwrap();
        git(dir.path(), &["config", "user.name", "Test"]).unwrap();
        git(dir.path(), &["config", "user.email", "test@example.com"]).unwrap();
        git(dir.path(), &["add", "-A"]).unwrap();
        git(dir.path(), &["commit", "-q", "-m", "Initial"]).unwrap();
        dir
    }

    #[test]
    fn dry_run_changes_nothing() {
        let dir = repo();
        let before = fs::read_to_string(dir.path().join(CARGO_TOML)).unwrap();
        run(dir.path(), "0.9.0-rc.1", false, true).unwrap();
        assert_eq!(fs::read_to_string(dir.path().join(CARGO_TOML)).unwrap(), before);
        assert!(!git(dir.path(), &["tag", "-l"]).unwrap().contains("v0.9.0-rc.1"));
    }

    #[test]
    fn real_run_bumps_files_commits_and_tags() {
        let dir = repo();
        run(dir.path(), "0.9.0-rc.1", false, false).unwrap();
        assert!(fs::read_to_string(dir.path().join(CARGO_TOML)).unwrap().contains("version = \"0.9.0-rc.1\""));
        assert!(fs::read_to_string(dir.path().join(CARGO_LOCK)).unwrap().contains("version = \"0.9.0-rc.1\""));
        assert!(fs::read_to_string(dir.path().join(TAURI_CONF)).unwrap().contains("\"version\": \"0.9.0-rc.1\""));
        assert!(fs::read_to_string(dir.path().join(UI_PACKAGE)).unwrap().contains("\"version\": \"0.9.0-rc.1\""));
        let metainfo = fs::read_to_string(dir.path().join(METAINFO)).unwrap();
        assert!(metainfo.contains("<release version=\"0.9.0-rc.1\" date=\""), "{metainfo}");
        let changelog = fs::read_to_string(dir.path().join(CHANGELOG)).unwrap();
        assert!(changelog.contains("## [Unreleased]\n\n## [0.9.0-rc.1] - "));
        assert_eq!(git(dir.path(), &["tag", "-l", "v0.9.0-rc.1"]).unwrap().trim(), "v0.9.0-rc.1");
        assert_eq!(git(dir.path(), &["log", "-1", "--pretty=%s"]).unwrap().trim(), "Release v0.9.0-rc.1");
        assert!(git(dir.path(), &["status", "--porcelain"]).unwrap().trim().is_empty());
    }

    #[test]
    fn placeholder_keys_block_the_release_before_anything_changes() {
        let dir = repo();
        let conf = dir.path().join(TAURI_CONF);
        let good = fs::read_to_string(&conf).unwrap();
        fs::write(&conf, good.replace("dW50cnVzdGVk", "REPLACE_WITH_UPDATER_PUBKEY")).unwrap();
        let err = run(dir.path(), "0.9.0-rc.1", false, true).unwrap_err().to_string();
        assert!(err.contains("updater public key"), "{err}");

        fs::write(&conf, good).unwrap();
        let key = dir.path().join(COMPONENTS_PUBKEY);
        fs::write(&key, fs::read_to_string(&key).unwrap().replace("Some(\"RWQtest\")", "None")).unwrap();
        let err = run(dir.path(), "0.9.0-rc.1", false, false).unwrap_err().to_string();
        assert!(err.contains("components public key"), "{err}");
        assert!(git(dir.path(), &["tag", "-l"]).unwrap().trim().is_empty());
    }

    #[test]
    fn rejects_bad_versions() {
        assert!(validate_version("0.9").is_err());
        assert!(validate_version("v0.9.0").is_err());
        assert!(validate_version("0.9.0-rc.1").is_ok());
        assert!(validate_version("0.9.0-").is_err());
    }
}
