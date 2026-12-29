//! Second role of the app's own binary: the browser's native messaging helper.
//!
//! Chrome starts `paper-writer chrome-extension://<id>/`. That path runs here, before single
//! instance, CLI parsing, logging to stdout, the database or any window. It opens no database
//! and writes only under `<data>/browser`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use browser::host::{self, Host};

/// Run the helper when the first argument is a `chrome-extension://` caller. `None`: a normal
/// app start (including arguments that are not UTF-8). `Some(code)`: the helper ran (or refused
/// the caller) and the process should exit.
pub fn run_if_caller() -> Option<i32> {
    let caller = caller_arg(std::env::args_os().nth(1))?;
    Some(run(&caller))
}

fn caller_arg(arg: Option<std::ffi::OsString>) -> Option<String> {
    let arg = arg?;
    let arg = arg.to_str()?;
    arg.starts_with("chrome-extension://").then(|| arg.to_string())
}

fn run(caller: &str) -> i32 {
    let data = data_folder();
    let accepted = accepted_ids(&home_folder(&data), &data);
    if !host::accepts(caller, &accepted) {
        return 1;
    }
    let app_version = env!("CARGO_PKG_VERSION");
    let extension_version = host::extension_version(&data, app_version);
    init_logging();
    let host = Host::new(&data, app_version, extension_version, accepted).with_launch(launch_app);
    let result = host::serve(caller, std::io::stdin().lock(), std::io::stdout(), host);
    match result {
        Ok(()) => 0,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => 1,
        Err(e) => {
            tracing::warn!(error = %e, "browser helper stopped");
            1
        }
    }
}

/// Debug builds follow `TW_DEMO_DIR` like the app's demo mode; release builds never do.
fn data_folder() -> PathBuf {
    #[cfg(debug_assertions)]
    if std::env::var_os("TW_DEMO_DIR").is_some_and(|v| !v.is_empty()) {
        return tw_core::Paths::demo().data;
    }
    tw_core::Paths::system().data
}

/// The extension's fixed id everywhere, plus the ids Search gives it on the Mac.
fn accepted_ids(home: &Path, data: &Path) -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        let folder = browser::browsers::extension_root(data)
            .join(browser::browsers::spec(browser::protocol::BrowserId::Search).folder_name);
        browser::ids::accepted_ids(home, &folder)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (home, data);
        vec![browser::ids::EXTENSION_ID.to_string()]
    }
}

/// The home whose Search list counts: like the app, a demo run looks only into its own world.
fn home_folder(data: &Path) -> PathBuf {
    #[cfg(debug_assertions)]
    if demo_env() {
        return data.parent().unwrap_or(data).to_path_buf();
    }
    let _ = data;
    dirs::home_dir().unwrap_or_default()
}

/// Helper diagnostics go to stderr only. stdout belongs to native messaging frames.
fn init_logging() {
    let filter = std::env::var("RUST_LOG").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "warn".into());
    let env =
        tracing_subscriber::EnvFilter::try_new(&filter).unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn"));
    let _ = tracing_subscriber::fmt().with_writer(std::io::stderr).with_ansi(false).with_env_filter(env).try_init();
}

/// Bring the app to the front, or start it. The child gets no inherited messaging pipes.
fn launch_app(was_running: bool) -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    #[cfg(target_os = "macos")]
    {
        if let Some(bundle) = bundle_of(&exe) {
            let mut cmd = Command::new("/usr/bin/open");
            cmd.arg(&bundle);
            #[cfg(debug_assertions)]
            if demo_env() {
                cmd.arg("--args").arg("--demo");
            }
            let _ = was_running;
            return launch_detached(cmd);
        }
        if was_running {
            // Development build outside a bundle: the running app handles the Show request.
            return Ok(());
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        // The running app gets the Show request through the inbox and brings its window forward.
        if was_running {
            return Ok(());
        }
    }
    let exe = app_path(exe);
    #[cfg_attr(not(debug_assertions), allow(unused_mut))]
    let mut cmd = Command::new(exe);
    #[cfg(debug_assertions)]
    if demo_env() {
        cmd.arg("--demo");
    }
    launch_detached(cmd)
}

#[cfg(target_os = "linux")]
fn app_path(exe: PathBuf) -> PathBuf {
    std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or(exe)
}

#[cfg(not(target_os = "linux"))]
fn app_path(exe: PathBuf) -> PathBuf {
    exe
}

#[cfg(target_os = "macos")]
fn bundle_of(exe: &Path) -> Option<PathBuf> {
    exe.ancestors().skip(1).find(|p| p.extension().is_some_and(|e| e == "app") && p.is_dir()).map(Path::to_path_buf)
}

#[cfg(debug_assertions)]
fn demo_env() -> bool {
    std::env::var_os("TW_DEMO_DIR").is_some_and(|v| !v.is_empty())
}

fn launch_detached(mut cmd: Command) -> std::io::Result<()> {
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    tw_core::process::launch_detached(&mut cmd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepted_ids_have_the_fixed_id_and_on_mac_the_search_folder_id() {
        let dir = tempfile::tempdir().unwrap();
        let ids = accepted_ids(dir.path(), dir.path());
        assert_eq!(ids[0], browser::ids::EXTENSION_ID);
        #[cfg(target_os = "macos")]
        {
            let folder = browser::browsers::extension_root(dir.path())
                .join(browser::browsers::spec(browser::protocol::BrowserId::Search).folder_name);
            assert_eq!(ids.len(), 2);
            assert_eq!(ids[1], browser::ids::id_from_folder(&folder));
        }
        #[cfg(not(target_os = "macos"))]
        assert_eq!(ids.len(), 1);
    }

    #[test]
    fn a_non_utf8_first_argument_is_a_normal_app_start() {
        #[cfg(unix)]
        let bad = {
            use std::os::unix::ffi::OsStringExt;
            std::ffi::OsString::from_vec(vec![b'c', 0xff, 0xfe])
        };
        #[cfg(windows)]
        let bad = {
            use std::os::windows::ffi::OsStringExt;
            std::ffi::OsString::from_wide(&[0xD800])
        };
        assert_eq!(caller_arg(Some(bad)), None);
        assert_eq!(caller_arg(Some("--screen".into())), None);
        let origin = browser::ids::origin(browser::ids::EXTENSION_ID);
        assert_eq!(caller_arg(Some(origin.clone().into())), Some(origin));
    }
}
