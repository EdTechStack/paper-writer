//! LaTeX for a project (Issue 6 §3.2). TeX already runs as separate processes,
//! so there is no sidecar binary: [`LatexHost`] answers the same
//! `engine_protocol` requests as `engine_host::EngineHost` in-process and the
//! app's write service treats both alike.
//!
//! Module owners (Issue 6 slices): `host`, `build`, `log`, `shadow` = latex-build;
//! `view`, `synctex`, `ide_bridge` = latex-view; `dist` = texlive.

pub mod build;
pub mod diff;
pub mod dist;
pub mod export;
mod host;
pub mod ide_bridge;
pub mod index;
pub mod log;
pub mod shadow;
pub mod synctex;
pub mod view;

pub use engine_host::{CompileResult, HostError, HostEvent, Request, Response};
pub use host::{InstallMode, LatexConfig, LatexHost};
pub use tw_core::project::{BibTool, LatexCompiler, LatexSpec};

/// Spawn a helper through the process-lifetime anchor thread (Linux `PR_SET_PDEATHSIG`
/// follows the spawning thread; see `tw_core::process::spawn_anchored`).
pub(crate) fn spawn_command(mut cmd: tokio::process::Command) -> std::io::Result<tokio::process::Child> {
    let handle = tokio::runtime::Handle::current();
    tw_core::process::spawn_anchored(move || {
        let _entered = handle.enter();
        cmd.spawn()
    })
}
