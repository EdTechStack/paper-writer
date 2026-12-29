//! Settings › LaTeX (Issue 6 §3.1): managed TeX Live vs. own installation,
//! auto-install of missing packages, disk use, remove. Owned by the `texlive` slice.

use std::path::Path;

use tw_core::project::EngineKind;
use tw_core::{AppError, AppResult, ProjectId, fsutil};

use crate::commands::latex::{LatexStatus, TexDistributionDto, TexSource};
use crate::state::AppState;

/// The version our projects pin to (`thesis.toml [engine] version = "tex-2026"`).
pub const PINNED_VERSION: &str = "tex-2026";

/// The TeX distribution a project compiles with: the user-picked installation
/// when Settings › LaTeX names one, else the pinned/managed distribution.
/// One helper keeps engine start, session open and thumbnails in agreement.
pub(crate) fn resolve_distribution(
    components_dir: &Path,
    version: &str,
    use_system: Option<&Path>,
) -> Option<latex_host::dist::Distribution> {
    use_system.and_then(latex_host::dist::distribution_at).or_else(|| latex_host::dist::find(components_dir, version))
}

/// Install a TeX package before an edit (for example a biblatex style) with
/// the existing package-progress events. Offline or failed → plain error; the
/// caller must leave the document unchanged.
pub(crate) async fn ensure_package(state: &AppState, project_id: ProjectId, package: &str) -> AppResult<()> {
    let session = state.write.get(state, project_id)?;
    let manifest = crate::services::frontmatter::read_manifest(session.root())?;
    let settings = state.settings();
    let dist = resolve_distribution(
        state.components.components_dir(),
        &manifest.engine.version,
        settings.latex.use_system.as_deref(),
    )
    .ok_or_else(|| AppError::invalid(format!("The TeX package {package} needs LaTeX. Install LaTeX first.")))?;
    if latex_host::dist::package_installed(&dist, package).await {
        return Ok(());
    }
    let notifier = state.notifier();
    let progress = |done: bool| {
        notifier.write_event(crate::events::WriteEvent::PackageProgress(
            crate::commands::engine::PackageProgressEvent {
                project_id: project_id.to_string(),
                spec: package.to_string(),
                downloaded: u64::from(done),
                total: done.then_some(1),
                done,
            },
        ));
    };
    progress(false);
    let result = if matches!(state.cli.scenario.as_deref(), Some(tw_demo::SCENARIO_OFFLINE_PACKAGE_TEX)) {
        Err("offline".to_string())
    } else {
        latex_host::dist::tlmgr_install(&dist, std::slice::from_ref(&package.to_string()))
            .await
            .map_err(|e| e.to_string())
    };
    progress(true);
    let demo_offline = matches!(state.cli.scenario.as_deref(), Some(tw_demo::SCENARIO_OFFLINE_PACKAGE_TEX));
    result.map_err(|detail| {
        let own_tex = dist.kind == latex_host::dist::DistKind::System;
        let offline = tlmgr_error_is_offline(&detail, demo_offline);
        let message = if own_tex {
            own_tex_install_message(package, dist.is_distro())
        } else {
            format!("The TeX package {package} could not be installed. Connect to the internet and try again.")
        };
        let code = if own_tex {
            crate::services::citation_style::code::OWN_TEX
        } else if offline {
            crate::services::citation_style::code::OFFLINE
        } else {
            crate::services::citation_style::code::INSTALL_FAILED
        };
        AppError::network(message).with_detail(code)
    })
}

fn own_tex_install_message(package: &str, distro: bool) -> String {
    if distro {
        let how = latex_host::dist::distro_command(package)
            .map(|command| format!("Install it with: {command}"))
            .unwrap_or_else(|| latex_host::dist::distro_hint(package));
        format!("The TeX package {package} could not be installed. {how}")
    } else {
        format!(
            "The TeX package {package} could not be installed. Install it in your own TeX installation (tlmgr install {package})."
        )
    }
}

fn tlmgr_error_is_offline(detail: &str, demo: bool) -> bool {
    if demo || detail.trim() == "offline" {
        return true;
    }
    let lower = detail.to_ascii_lowercase();
    [
        "could not resolve",
        "unable to resolve",
        "temporary failure in name resolution",
        "failed to connect",
        "could not connect",
        "cannot connect",
        "connection refused",
        "connection timed out",
        "timed out",
        "network is unreachable",
        "network down",
        "network error",
        "no route to host",
        "failed to download",
        "could not download",
        "unable to download",
        "download of",
        "ssl connect error",
        "tls handshake",
        "proxy connect",
    ]
    .iter()
    .any(|pattern| lower.contains(pattern))
}

fn dto(source: TexSource, d: &latex_host::dist::Distribution) -> TexDistributionDto {
    TexDistributionDto { source, label: d.label.clone(), path: d.bin_dir.to_string_lossy().to_string() }
}

/// Projects that pin the managed TeX Live (`Remove LaTeX` is refused while non-empty).
pub fn pinned_by(state: &AppState) -> AppResult<Vec<String>> {
    let mut titles: Vec<String> = state
        .store
        .all_projects()?
        .into_iter()
        .filter(|p| p.engine == EngineKind::Latex && p.engine_version == PINNED_VERSION)
        .map(|p| p.title)
        .collect();
    titles.sort();
    titles.dedup();
    Ok(titles)
}

fn status_now(state: &AppState) -> AppResult<LatexStatus> {
    let settings = state.settings();
    let components_dir = &state.paths.components;

    // `TW_TEX_ROOT` (dev) counts as the managed distribution for the UI.
    let managed_dist = latex_host::dist::find(components_dir, PINNED_VERSION);
    let managed = managed_dist.as_ref().map(|d| dto(TexSource::Managed, d));
    let disk_bytes = managed_dist.as_ref().map(|d| components::unpack::dir_size(d.root())).unwrap_or(0);

    let mut system: Vec<TexDistributionDto> =
        latex_host::dist::system_candidates().iter().map(|d| dto(TexSource::System, d)).collect();
    // A folder picked earlier stays listed even if discovery cannot see it.
    let chosen = settings
        .latex
        .use_system
        .as_deref()
        .and_then(latex_host::dist::distribution_at)
        .map(|d| dto(TexSource::System, &d));
    if let Some(chosen) = &chosen
        && !system.iter().any(|d| d.path == chosen.path)
    {
        system.push(chosen.clone());
    }

    let use_system = chosen.as_ref().map(|d| d.path.clone());
    let download_bytes = if managed.is_none() {
        state.components.download_sizes().get(latex_host::dist::COMPONENT_ID).copied().filter(|s| *s > 0)
    } else {
        None
    };

    Ok(LatexStatus {
        managed,
        system,
        use_system,
        auto_install: settings.latex.auto_install,
        disk_bytes,
        download_bytes,
        pinned_by: pinned_by(state)?,
    })
}

pub async fn status(state: &AppState) -> AppResult<LatexStatus> {
    status_now(state)
}

fn save_latex(state: &AppState, f: impl FnOnce(&mut tw_core::settings::LatexSettings)) -> AppResult<()> {
    let mut settings = state.settings();
    f(&mut settings.latex);
    fsutil::write_toml_atomic(&state.paths.settings(), &settings)?;
    *state.settings.write().expect("settings lock") = settings;
    Ok(())
}

pub async fn use_system(state: &AppState, path: Option<String>) -> AppResult<LatexStatus> {
    match path {
        None => save_latex(state, |latex| latex.use_system = None)?,
        Some(path) => {
            let picked = Path::new(&path);
            let dist = latex_host::dist::distribution_at(picked).ok_or_else(|| {
                AppError::invalid("That folder does not contain a TeX installation").with_detail(path.clone())
            })?;
            save_latex(state, |latex| latex.use_system = Some(dist.bin_dir.clone()))?;
        }
    }
    status_now(state)
}

pub async fn set_auto_install(state: &AppState, on: bool) -> AppResult<LatexStatus> {
    save_latex(state, |latex| latex.auto_install = on)?;
    status_now(state)
}

pub async fn remove(state: &AppState) -> AppResult<LatexStatus> {
    let pinned = pinned_by(state)?;
    if !pinned.is_empty() {
        return Err(AppError::invalid("Remove LaTeX after switching these projects to another TeX Live version.")
            .with_detail(pinned.join(", ")));
    }
    let manager = state.components.clone();
    crate::services::blocking(move || {
        manager
            .remove(latex_host::dist::COMPONENT_ID)
            .map_err(|e| AppError::internal("Could not remove LaTeX").with_detail(e.to_string()))
    })
    .await?;
    status_now(state)
}

pub async fn reveal_log(state: &AppState, project_id: ProjectId) -> AppResult<()> {
    let project = state.store.require_project(project_id)?;
    let log = project.path.join(".thesis").join("build").join("last.log");
    if !log.is_file() {
        return Err(AppError::not_found("No build log yet"));
    }
    tauri_plugin_opener::reveal_item_in_dir(&log)
        .map_err(|e| AppError::internal("Could not reveal the build log").with_detail(e.to_string()))
}

#[cfg(test)]
#[path = "latex_tests.rs"]
pub(crate) mod tests;
