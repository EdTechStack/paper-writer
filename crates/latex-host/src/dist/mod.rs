//! TeX distributions (Issue 6 §3.1): managed TeX Live component, the user's own
//! installation, `TW_TEX_ROOT` for dev/tests; package installs via `tlmgr`.
//!
//! Discovery order for a pinned project (`tex-2026` or `system`):
//! `TW_TEX_ROOT` → managed `<components>/tex/<year>` → the user's own
//! installation (only for `system`).

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::Deserialize;
use tw_core::process::{self, ProcessTree};

/// Component id of the managed distribution (`tex:2026` in the manifest).
pub const COMPONENT_ID: &str = "tex";
/// TeX Live year this app ships (`thesis.toml [engine] version = "tex-2026"`).
pub const TEXLIVE_YEAR: &str = "2026";
/// Env var: absolute TeX Live root with `bin/<arch>/` (dev and tests).
pub const ENV_TEX_ROOT: &str = "TW_TEX_ROOT";
/// Pinned HTTPS package source for on-demand `tlmgr install` (never user input).
pub const CTAN_MIRROR: &str = "https://mirror.ctan.org/systems/texlive/tlnet";

/// Where a distribution comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistKind {
    /// `<components>/tex/<year>/` (component `tex`).
    Managed,
    /// MacTeX / TeX Live / MiKTeX found on the system or picked by the user.
    System,
    /// `TW_TEX_ROOT` (dev/tests).
    Env,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Distribution {
    pub kind: DistKind,
    /// Directory holding `pdflatex`, `lualatex`, `biber`, `tlmgr`, ….
    pub bin_dir: PathBuf,
    /// "TeX Live 2026".
    pub label: String,
}

impl Distribution {
    /// Absolute path of a tool in `bin_dir`.
    pub fn tool(&self, name: &str) -> PathBuf {
        process::tool(&self.bin_dir, name)
    }

    /// TeX Live root (`bin_dir` is `<root>/bin/<arch>`).
    pub fn root(&self) -> &Path {
        self.bin_dir.parent().and_then(Path::parent).unwrap_or(&self.bin_dir)
    }

    /// A usable TeX distribution has `pdflatex`.
    pub fn is_valid(&self) -> bool {
        has_tex(&self.bin_dir)
    }

    /// `tlpdb-files.json`, generated into the component at pack time.
    pub fn package_index(&self) -> PathBuf {
        self.root().join("tlpdb-files.json")
    }

    /// Linux distributions ship TeX Live as system packages and disable `tlmgr`;
    /// missing packages are installed with apt/dnf instead.
    pub fn is_distro(&self) -> bool {
        cfg!(target_os = "linux") && is_distro_bin_dir(&self.bin_dir)
    }
}

fn is_distro_bin_dir(bin_dir: &Path) -> bool {
    let canonical = dunce::canonicalize(bin_dir).unwrap_or_else(|_| bin_dir.to_path_buf());
    canonical == Path::new("/usr/bin") || canonical == Path::new("/bin")
}

/// The distribution for a project pinned to `version` (`tex-2026` or `system`):
/// `TW_TEX_ROOT` first, then the managed component, then (for `system`) the
/// user's own installation.
pub fn find(components_dir: &Path, version: &str) -> Option<Distribution> {
    from_env().or_else(|| find_with(components_dir, version, None, &system_candidates()))
}

/// The distribution `TW_TEX_ROOT` points at.
pub fn from_env() -> Option<Distribution> {
    let root = std::env::var_os(ENV_TEX_ROOT).filter(|v| !v.is_empty())?;
    distribution_at_kind(Path::new(&root), DistKind::Env)
}

/// Testable form of [`find`]: explicit env root and system candidates.
pub fn find_with(
    components_dir: &Path,
    version: &str,
    env_root: Option<&Path>,
    system: &[Distribution],
) -> Option<Distribution> {
    if let Some(root) = env_root.and_then(|p| distribution_at_kind(p, DistKind::Env)) {
        return Some(root);
    }
    if version == "system" {
        return system.iter().find(|d| d.is_valid()).cloned();
    }
    let year = version.strip_prefix("tex-").unwrap_or(version);
    let managed = components_dir.join(COMPONENT_ID).join(year);
    if let Some(d) = distribution_at_kind(&managed, DistKind::Managed) {
        return Some(d);
    }
    // Older installs used the generic layout (`other/tex/<year>`).
    distribution_at_kind(&components_dir.join("other").join(COMPONENT_ID).join(year), DistKind::Managed)
}

/// Managed TeX Live only (ignores `TW_TEX_ROOT` and the user's installation).
pub fn find_managed(components_dir: &Path, version: &str) -> Option<Distribution> {
    let year = version.strip_prefix("tex-").unwrap_or(version);
    distribution_at_kind(&components_dir.join(COMPONENT_ID).join(year), DistKind::Managed).or_else(|| {
        distribution_at_kind(&components_dir.join("other").join(COMPONENT_ID).join(year), DistKind::Managed)
    })
}

/// A user-picked folder: either a TeX Live root or its `bin/<arch>` directory.
pub fn distribution_at(path: &Path) -> Option<Distribution> {
    distribution_at_kind(path, DistKind::System)
}

fn distribution_at_kind(path: &Path, kind: DistKind) -> Option<Distribution> {
    let bin_dir = find_bin_dir(path)?;
    let label = label_for(&bin_dir, kind);
    Some(Distribution { kind, bin_dir, label })
}

/// Resolve a root (`<root>/bin/<arch>`) or a bin dir to the dir with `pdflatex`.
fn find_bin_dir(path: &Path) -> Option<PathBuf> {
    if has_tex(path) {
        return Some(path.to_path_buf());
    }
    // Prefer the universal macOS binary, then the host arch. MiKTeX on Windows has its own layout.
    let preferred = [
        "bin/universal-darwin",
        "bin/aarch64-apple-darwin",
        "bin/x86_64-apple-darwin",
        "bin/windows",
        "bin/x86_64-linux",
        "bin/aarch64-linux",
        "miktex/bin/x64",
    ];
    if let Some(dir) = preferred.iter().map(|dir| path.join(dir)).find(|dir| has_tex(dir)) {
        return Some(dir);
    }
    let mut found: Vec<PathBuf> =
        std::fs::read_dir(path.join("bin")).ok()?.flatten().map(|e| e.path()).filter(|p| has_tex(p)).collect();
    found.sort();
    found.into_iter().next()
}

fn has_tex(bin_dir: &Path) -> bool {
    process::tool(bin_dir, "pdflatex").is_file()
}

/// "TeX Live 2026" (or "MacTeX 2025", "MiKTeX 2025") from the install path and
/// `release-texlive.txt`.
fn label_for(bin_dir: &Path, _kind: DistKind) -> String {
    if is_distro_bin_dir(bin_dir) {
        return "System TeX Live".into();
    }
    let canonical = dunce::canonicalize(bin_dir).unwrap_or_else(|_| bin_dir.to_path_buf());
    let year = canonical
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .find(|s| s.len() == 4 && s.starts_with("20") && s.parse::<u16>().is_ok())
        .map(str::to_string)
        .or_else(|| release_year(bin_dir));
    let year = year.unwrap_or_else(|| TEXLIVE_YEAR.to_string());
    let lower = canonical.to_string_lossy().to_ascii_lowercase();
    if lower.contains("miktex") {
        format!("MiKTeX {year}")
    } else if lower.contains("/library/tex/") {
        format!("MacTeX {year}")
    } else {
        format!("TeX Live {year}")
    }
}

fn release_year(bin_dir: &Path) -> Option<String> {
    let root = bin_dir.parent().and_then(Path::parent)?;
    let text = std::fs::read_to_string(root.join("release-texlive.txt")).ok()?;
    let idx = text.find("version ")? + "version ".len();
    let year: String = text[idx..].chars().take_while(char::is_ascii_digit).collect();
    (year.len() == 4).then_some(year)
}

/// Own TeX installations found in known locations (Mac GUI apps don't inherit `PATH`).
#[cfg(not(windows))]
pub fn system_candidates() -> Vec<Distribution> {
    let mut out: Vec<Distribution> = Vec::new();
    let home = std::env::var_os("HOME").map(PathBuf::from);

    // MacTeX / TeX Live's stable `texbin` symlink.
    let texbin = PathBuf::from("/Library/TeX/texbin");
    if let Some(d) = distribution_at_kind(&texbin, DistKind::System) {
        out.push(d);
    }
    // Every `/usr/local/texlive/<year>/bin/<arch>`.
    out.extend(scan_texlive_base(Path::new("/usr/local/texlive")));
    // Distribution TeX Live on Linux (`pdflatex` in `/usr/bin`).
    #[cfg(target_os = "linux")]
    if let Some(d) = distribution_at_kind(Path::new("/usr/bin"), DistKind::System) {
        out.push(d);
    }
    // MiKTeX (user install locations).
    let mut miktex = vec![
        PathBuf::from("/Applications/MiKTeX.app/Contents/Resources/MiKTeX/texmfs/install"),
        PathBuf::from("/usr/local/share/miktex/texmfs/install"),
    ];
    if let Some(home) = &home {
        miktex.push(home.join("Library/Application Support/MiKTeX/texmfs/install"));
        miktex.push(home.join(".miktex/texmfs/install"));
    }
    out.extend(miktex.iter().filter_map(|p| distribution_at_kind(p, DistKind::System)));

    dedupe(out)
}

/// Own TeX installations: TeX Live, TinyTeX and MiKTeX in their default folders, then `PATH`
/// (the installers add themselves there, also from a folder the user picked).
#[cfg(windows)]
pub fn system_candidates() -> Vec<Distribution> {
    let var = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from);
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    // Newest TeX Live first.
    let mut out = scan_texlive_base(Path::new(&format!("{drive}\\texlive")));
    out.reverse();
    let mut dirs: Vec<PathBuf> = Vec::new();
    dirs.extend(var("APPDATA").map(|d| d.join("TinyTeX")));
    dirs.extend(var("LOCALAPPDATA").map(|d| d.join(r"Programs\MiKTeX")));
    dirs.extend(var("ProgramFiles").map(|d| d.join("MiKTeX")));
    dirs.extend(std::env::var_os("PATH").iter().flat_map(std::env::split_paths).filter(|p| has_tex(p)));
    out.extend(dirs.iter().filter_map(|p| distribution_at_kind(p, DistKind::System)));
    dedupe(out)
}

/// `texlive/<year>/bin/<arch>` trees under `base` (`/usr/local/texlive`).
pub fn scan_texlive_base(base: &Path) -> Vec<Distribution> {
    let Ok(years) = std::fs::read_dir(base) else {
        return Vec::new();
    };
    let mut found: Vec<Distribution> = years
        .flatten()
        .filter(|e| e.path().is_dir())
        .flat_map(|year| {
            std::fs::read_dir(year.path().join("bin"))
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|arch| distribution_at_kind(&arch.path(), DistKind::System))
        })
        .collect();
    found.sort_by(|a, b| a.bin_dir.cmp(&b.bin_dir));
    found
}

fn dedupe(items: Vec<Distribution>) -> Vec<Distribution> {
    let mut seen = std::collections::BTreeSet::new();
    items
        .into_iter()
        .filter(|d| {
            let key = dunce::canonicalize(&d.bin_dir).unwrap_or_else(|_| d.bin_dir.clone());
            seen.insert(key)
        })
        .collect()
}

#[derive(Debug, thiserror::Error)]
pub enum DistError {
    #[error("TeX Live is not installed")]
    Missing,
    #[error("tlmgr is not available in {0}")]
    NoTlmgr(PathBuf),
    #[error("tlmgr install {package} failed: {detail}")]
    Tlmgr { package: String, detail: String },
    #[error("tlmgr timed out after {0:?}")]
    Timeout(Duration),
    #[error("could not run tlmgr: {0}")]
    Io(String),
    #[error(
        "tlmgr needs Perl, which is not installed. Install it with sudo apt install perl (Ubuntu/Debian) or sudo dnf install perl (Fedora)."
    )]
    PerlMissing,
    #[error("This TeX Live comes from the system packages; its tlmgr cannot install packages. {hint}")]
    Distro { hint: String },
}

/// TeX Live package that provides `file` (`siunitx.sty` → `siunitx`), from the
/// component's `tlpdb-files.json`.
pub fn package_for_file(dist: &Distribution, file: &str) -> Option<String> {
    let bytes = std::fs::read(dist.package_index()).ok()?;
    package_for_file_in(&bytes, file)
}

/// Index parsing without touching the disk (tests).
pub fn package_for_file_in(index: &[u8], file: &str) -> Option<String> {
    let files = serde_json::from_slice::<PackageIndex>(index).ok()?.files;
    let normalized = file.replace('\\', "/");
    let name = normalized.rsplit('/').next().unwrap_or(&normalized);
    files.get(name).cloned().or_else(|| {
        // The shipped index uses bare file names; accept path keys too.
        let suffix = format!("/{name}");
        files.iter().find(|(path, _)| path.ends_with(&suffix)).map(|(_, pkg)| pkg.clone())
    })
}

#[derive(Debug, Deserialize)]
struct PackageIndex {
    files: std::collections::BTreeMap<String, String>,
}

/// Package names available in `dist` for `\usepackage{` completion: the
/// `tlpdb-files.json` file→package index (component) or, when a TeX Live tree
/// does not ship it, the `.sty` names found under its `texmf-dist/tex`.
pub fn available_packages(dist: &Distribution) -> Vec<String> {
    if let Ok(bytes) = std::fs::read(dist.package_index())
        && let Ok(index) = serde_json::from_slice::<PackageIndex>(&bytes)
    {
        let mut names: Vec<String> = index.files.into_values().collect();
        names.sort();
        names.dedup();
        return names;
    }
    package_names_from_tree(&dist.root().join("texmf-dist").join("tex"))
}

/// Testable fallback: package names from `.sty` file stems under `dir`.
pub fn package_names_from_tree(dir: &Path) -> Vec<String> {
    let mut names = Vec::new();
    collect_sty(dir, &mut names);
    names.sort();
    names.dedup();
    names
}

fn collect_sty(dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_sty(&path, out);
        } else if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("sty"))
            && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
        {
            out.push(stem.to_string());
        }
    }
}

/// Plain copy when `tlmgr` cannot start because Linux has no system Perl.
pub const PERL_MISSING: &str = "tlmgr needs Perl, which is not installed. Install it with sudo apt install perl (Ubuntu/Debian) or sudo dnf install perl (Fedora).";

/// System Perl for the Linux `tlmgr` script (`#!/usr/bin/env perl`).
#[cfg(target_os = "linux")]
pub fn perl_path() -> Option<PathBuf> {
    perl_in(&["/usr/bin", "/bin"])
}

#[cfg(not(target_os = "linux"))]
pub fn perl_path() -> Option<PathBuf> {
    None
}

/// Testable lookup in explicit directories.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn perl_in(dirs: &[&str]) -> Option<PathBuf> {
    dirs.iter().map(|dir| Path::new(dir).join("perl")).find(|path| path.is_file())
}

/// How to get `tex_package` from the system's package manager. Fedora has one package per
/// TeX package; Debian and Ubuntu ship them in groups, most of them in `texlive-latex-extra`.
pub fn distro_hint(tex_package: &str) -> String {
    let [debian, fedora] = distro_commands(tex_package);
    format!("Ubuntu or Debian: {debian}. Fedora: {fedora}.")
}

/// The one command for this computer's distribution, when it uses apt or dnf.
pub fn distro_command(tex_package: &str) -> Option<String> {
    let [debian, fedora] = distro_commands(tex_package);
    if Path::new("/usr/bin/apt").exists() {
        Some(debian)
    } else if Path::new("/usr/bin/dnf").exists() {
        Some(fedora)
    } else {
        None
    }
}

fn distro_commands(tex_package: &str) -> [String; 2] {
    let debian = match tex_package {
        "algorithm2e" | "algorithmicx" | "algorithms" | "algpseudocode" | "siunitx" | "physics" | "mhchem" => {
            "texlive-science"
        }
        "pgf" | "tikz" | "tikz-cd" | "pgfplots" | "circuitikz" | "chemfig" => "texlive-pictures",
        "biber" => "biber",
        name if name.starts_with("biblatex") => "texlive-bibtex-extra",
        "amsmath" | "graphics" | "hyperref" | "geometry" => "texlive-latex-base",
        "booktabs" | "caption" | "koma-script" | "microtype" | "xcolor" => "texlive-latex-recommended",
        "libertine" | "newpx" | "newtx" | "xcharter" | "ebgaramond" => "texlive-fonts-extra",
        _ => "texlive-latex-extra",
    };
    let fedora = if tex_package == "tikz" { "pgf" } else { tex_package };
    [format!("sudo apt install {debian}"), format!("sudo dnf install texlive-{fedora}")]
}

/// Install `packages` into `dist` with `tlmgr` against the pinned HTTPS mirror.
/// Used by the build loop for missing `.sty`/`.cls` files.
pub async fn tlmgr_install(dist: &Distribution, packages: &[String]) -> Result<(), DistError> {
    if packages.is_empty() {
        return Ok(());
    }
    if dist.kind == DistKind::System {
        if dist.is_distro() {
            return Err(DistError::Distro {
                hint: distro_hint(packages.first().map(String::as_str).unwrap_or("texlive")),
            });
        }
        // The user's own TeX (often MiKTeX) manages packages itself.
        return Err(DistError::Tlmgr {
            package: packages.join(", "),
            detail: "this is the user's own TeX installation".into(),
        });
    }
    #[cfg(target_os = "linux")]
    if perl_path().is_none() {
        return Err(DistError::PerlMissing);
    }
    let tlmgr = dist.tool("tlmgr");
    if !tlmgr.is_file() && !tlmgr.is_symlink() {
        return Err(DistError::NoTlmgr(dist.bin_dir.clone()));
    }
    let mut cmd = tokio::process::Command::new(&tlmgr);
    cmd.arg("--repository").arg(CTAN_MIRROR).arg("install").args(packages);
    cmd.env("TEXLIVE_INSTALL_NO_CONTEXT_CACHE", "1");
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    process::clean_env(cmd.as_std_mut(), process::PROXY_ENV);
    process::isolate(cmd.as_std_mut());
    cmd.env("PATH", process::search_path(&dist.bin_dir));
    let child = crate::spawn_command(cmd).map_err(|e| DistError::Io(e.to_string()))?;
    let tree = ProcessTree::adopt(child.id().unwrap_or(0));
    let output = match tokio::time::timeout(Duration::from_secs(600), child.wait_with_output()).await {
        Ok(Ok(output)) => output,
        Ok(Err(e)) => return Err(DistError::Io(e.to_string())),
        Err(_) => {
            tree.kill();
            return Err(DistError::Timeout(Duration::from_secs(600)));
        }
    };
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        Err(DistError::Tlmgr { package: packages.join(", "), detail: format!("{stderr}\n{stdout}").trim().to_string() })
    }
}

/// The TeX files that prove `package` is installed when `tlmgr` does not
/// know the user's own installation (MiKTeX, Debian/Ubuntu TeX Live).
fn package_files(package: &str) -> Vec<String> {
    let mut files: Vec<String> = if package.starts_with("biblatex-") {
        tw_core::citation::styles()
            .into_iter()
            .filter_map(|s| s.biblatex)
            .filter(|b| b.package.as_deref() == Some(package))
            .map(|b| format!("{}.bbx", b.style))
            .collect()
    } else {
        Vec::new()
    };
    if files.is_empty() {
        if let Some(style) = package.strip_prefix("biblatex-") {
            files.push(format!("{style}.bbx"));
        } else {
            files.push(format!("{package}.sty"));
        }
    }
    files.sort();
    files.dedup();
    files
}

async fn kpsewhich_has(dist: &Distribution, file: &str) -> bool {
    let kpsewhich = dist.tool("kpsewhich");
    if !kpsewhich.is_file() && !kpsewhich.is_symlink() {
        return false;
    }
    let mut cmd = tokio::process::Command::new(&kpsewhich);
    cmd.arg(file).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
    process::clean_env(cmd.as_std_mut(), &[]);
    process::isolate(cmd.as_std_mut());
    cmd.env("PATH", process::search_path(&dist.bin_dir));
    let Ok(child) = crate::spawn_command(cmd) else { return false };
    let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(10), child.wait_with_output()).await else {
        return false;
    };
    out.status.success() && !String::from_utf8_lossy(&out.stdout).trim().is_empty()
}

/// Is the TeX Live package `package` installed in `dist`?
pub async fn package_installed(dist: &Distribution, package: &str) -> bool {
    let tlmgr = dist.tool("tlmgr");
    if tlmgr.is_file() || tlmgr.is_symlink() {
        let mut cmd = tokio::process::Command::new(&tlmgr);
        cmd.args(["info", "--only-installed", "--data", "name", package])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        process::clean_env(cmd.as_std_mut(), &[]);
        process::isolate(cmd.as_std_mut());
        cmd.env("PATH", process::search_path(&dist.bin_dir));
        if let Ok(child) = crate::spawn_command(cmd)
            && let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(10), child.wait_with_output()).await
            && out.status.success()
            && String::from_utf8_lossy(&out.stdout).split_whitespace().any(|n| n == package)
        {
            return true;
        }
    }
    for file in package_files(package) {
        if kpsewhich_has(dist, &file).await {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_dist(root: &Path, year: &str) {
        let bin = root.join("bin").join("universal-darwin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(process::tool(&bin, "pdflatex"), b"#!/bin/sh\n").unwrap();
        std::fs::write(root.join("release-texlive.txt"), format!("TeX Live version {year}\n")).unwrap();
    }

    #[test]
    fn managed_distribution_is_found_in_the_component_layout() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("components/tex/2026");
        fake_dist(&root, "2026");
        let d = find_with(&t.path().join("components"), "tex-2026", None, &[]).unwrap();
        assert_eq!(d.kind, DistKind::Managed);
        assert_eq!(d.bin_dir, root.join("bin/universal-darwin"));
        assert_eq!(d.label, "TeX Live 2026");
        assert!(d.is_valid());
        assert!(d.tool("pdflatex").is_file());
    }

    #[test]
    fn env_root_wins_over_managed_and_system() {
        let t = tempfile::tempdir().unwrap();
        let env = t.path().join("env/TinyTeX");
        fake_dist(&env, "2026");
        let managed = t.path().join("components/tex/2026");
        fake_dist(&managed, "2026");
        let d = find_with(&t.path().join("components"), "tex-2026", Some(&env), &[]).unwrap();
        assert_eq!(d.kind, DistKind::Env);
        assert_eq!(d.bin_dir, env.join("bin/universal-darwin"));
    }

    #[test]
    fn system_version_uses_a_detected_installation() {
        let t = tempfile::tempdir().unwrap();
        let system = t.path().join("texlive/2025");
        fake_dist(&system, "2025");
        let candidate = distribution_at(&system).unwrap();
        let d = find_with(&t.path().join("components"), "system", None, &[candidate]).unwrap();
        assert_eq!(d.kind, DistKind::System);
        assert_eq!(d.label, "TeX Live 2025");
    }

    #[test]
    fn missing_distribution_is_none() {
        let t = tempfile::tempdir().unwrap();
        assert!(find_with(t.path(), "tex-2026", None, &[]).is_none());
        assert!(find_with(t.path(), "system", None, &[]).is_none());
    }

    #[test]
    fn scans_texlive_year_trees() {
        let t = tempfile::tempdir().unwrap();
        fake_dist(&t.path().join("texlive/2024"), "2024");
        fake_dist(&t.path().join("texlive/2026"), "2026");
        let found = scan_texlive_base(&t.path().join("texlive"));
        let names: Vec<_> = found.iter().map(|d| d.label.as_str()).collect();
        assert_eq!(names, ["TeX Live 2024", "TeX Live 2026"]);
    }

    #[test]
    fn user_picked_bin_dir_resolves() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("custom");
        fake_dist(&root, "2026");
        let d = distribution_at(&root.join("bin/universal-darwin")).unwrap();
        assert_eq!(d.bin_dir, root.join("bin/universal-darwin"));
    }

    #[test]
    fn package_index_maps_file_names_to_packages() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("tex");
        fake_dist(&root, "2026");
        std::fs::write(
            root.join("tlpdb-files.json"),
            r#"{"files":{"siunitx.sty":"siunitx","tex/latex/booktabs/booktabs.sty":"booktabs"}}"#,
        )
        .unwrap();
        let d = distribution_at(&root).unwrap();
        assert_eq!(package_for_file(&d, "siunitx.sty").as_deref(), Some("siunitx"));
        assert_eq!(package_for_file(&d, "booktabs.sty").as_deref(), Some("booktabs"));
        assert_eq!(package_for_file(&d, "unknown.sty"), None);
    }

    #[test]
    fn package_index_handles_broken_json() {
        assert_eq!(package_for_file_in(b"not json", "x.sty"), None);
    }

    #[test]
    fn available_packages_reads_the_shipped_index() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("tex");
        fake_dist(&root, "2026");
        std::fs::write(
            root.join("tlpdb-files.json"),
            r#"{"files":{"siunitx.sty":"siunitx","booktabs.sty":"booktabs","more/booktabs.sty":"booktabs"}}"#,
        )
        .unwrap();
        let d = distribution_at(&root).unwrap();
        assert_eq!(available_packages(&d), ["booktabs", "siunitx"]);
    }

    #[test]
    fn available_packages_falls_back_to_the_tex_tree() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("tex");
        fake_dist(&root, "2026");
        std::fs::create_dir_all(root.join("texmf-dist/tex/latex/algorithm2e")).unwrap();
        std::fs::write(root.join("texmf-dist/tex/latex/algorithm2e/algorithm2e.sty"), b"").unwrap();
        let d = distribution_at(&root).unwrap();
        assert!(available_packages(&d).iter().any(|p| p == "algorithm2e"));
    }

    #[test]
    fn linux_tex_bin_directories_are_preferred() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("texlive/2026");
        let bin = root.join("bin/aarch64-linux");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(process::tool(&bin, "pdflatex"), b"#!/bin/sh\n").unwrap();
        let d = distribution_at(&root).unwrap();
        assert_eq!(d.bin_dir, bin);
        assert_eq!(d.root(), root);
        let found = scan_texlive_base(&t.path().join("texlive"));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].bin_dir, bin);
    }

    #[test]
    fn perl_lookup_and_distro_package_names() {
        let t = tempfile::tempdir().unwrap();
        assert!(perl_in(&[t.path().to_str().unwrap()]).is_none());
        std::fs::write(t.path().join("perl"), b"").unwrap();
        assert_eq!(perl_in(&[t.path().to_str().unwrap()]), Some(t.path().join("perl")));
        assert!(distro_hint("algorithm2e").contains("apt install texlive-science."));
        assert!(distro_hint("algorithm2e").contains("dnf install texlive-algorithm2e."));
        assert!(
            distro_hint("booktabs").contains("apt install texlive-latex-recommended."),
            "Debian has no texlive-booktabs"
        );
        assert!(distro_hint("todonotes").contains("apt install texlive-latex-extra."));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn package_installed_finds_biblatex_style_with_kpsewhich() {
        use std::os::unix::fs::PermissionsExt;
        let t = tempfile::tempdir().unwrap();
        let bin = t.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(
            bin.join("kpsewhich"),
            b"#!/bin/sh\nif [ \"$1\" = \"apa.bbx\" ]; then echo /tex/apa.bbx; exit 0; fi\nexit 1\n",
        )
        .unwrap();
        std::fs::set_permissions(bin.join("kpsewhich"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let dist = Distribution { kind: DistKind::System, bin_dir: bin, label: "own TeX".into() };
        assert!(package_installed(&dist, "biblatex-apa").await);
        assert!(!package_installed(&dist, "biblatex-unknown").await);
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn distro_tlmgr_refuses_with_apt_and_dnf_names() {
        let dist = Distribution {
            kind: DistKind::System,
            bin_dir: PathBuf::from("/usr/bin"),
            label: "System TeX Live".into(),
        };
        assert!(dist.is_distro());
        let err = tlmgr_install(&dist, &["algorithm2e".into()]).await.unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("texlive-science"), "{msg}");
        assert!(msg.contains("apt install texlive-science"), "{msg}");
        assert!(msg.contains("dnf install texlive-algorithm2e"), "{msg}");
    }

    /// Network test (run once, ignored by default): install a small missing
    /// package into a copy of the dev TeX root.
    #[tokio::test]
    #[ignore = "downloads from CTAN; run once with TW_TEX_ROOT set"]
    async fn tlmgr_installs_a_small_package_into_a_copy() {
        let Some(env) = std::env::var_os(ENV_TEX_ROOT).map(PathBuf::from) else {
            eprintln!("skipping: TW_TEX_ROOT is not set");
            return;
        };
        if !env.join("bin").is_dir() {
            eprintln!("skipping: TW_TEX_ROOT has no bin dir");
            return;
        }
        let t = tempfile::tempdir().unwrap();
        let copy = t.path().join("TinyTeX");
        let status = std::process::Command::new("cp").arg("-R").arg(&env).arg(&copy).status().unwrap();
        assert!(status.success());
        let dist = distribution_at_kind(&copy, DistKind::Env).expect("copied TeX root is valid");
        assert!(
            std::process::Command::new(dist.tool("kpsewhich")).arg("titlesec.sty").output().unwrap().stdout.is_empty(),
            "titlesec must not be installed yet"
        );
        tlmgr_install(&dist, &["titlesec".into()]).await.unwrap();
        let found = std::process::Command::new(dist.tool("kpsewhich")).arg("titlesec.sty").output().unwrap();
        assert!(found.status.success());
        assert!(!found.stdout.is_empty(), "kpsewhich finds titlesec.sty after tlmgr install");
    }
}
