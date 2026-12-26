//! Helper programs (Typst engine, TeX, Perl scripts). Every spawn in the app goes
//! through here so that it opens no console window, sees a minimal environment
//! (overview §11: no inherited secrets) and can be stopped with everything it started.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Variables every helper needs to find the user's folders, temp space and system libraries.
/// Linux adds what desktop launchers and locale-aware tools use, but never the
/// AppImage runtime's own library/plugin variables (`LD_LIBRARY_PATH`, `APPDIR`,
/// `GTK_*`, `GIO_*`, `PERLLIB`, `PYTHONPATH`).
#[cfg(not(any(windows, target_os = "linux")))]
const BASE_ENV: &[&str] = &["HOME", "TMPDIR", "LANG", "LC_ALL"];
#[cfg(target_os = "linux")]
const BASE_ENV: &[&str] = &[
    "HOME",
    "TMPDIR",
    "LANG",
    "LC_ALL",
    "LANGUAGE",
    "USER",
    "LOGNAME",
    "SHELL",
    "DISPLAY",
    "WAYLAND_DISPLAY",
    "XDG_RUNTIME_DIR",
    "DBUS_SESSION_BUS_ADDRESS",
    "XDG_CURRENT_DESKTOP",
    "XDG_SESSION_TYPE",
    "XDG_SESSION_DESKTOP",
    "DESKTOP_SESSION",
    "XDG_CONFIG_HOME",
];
/// Without `SystemRoot` a Windows program cannot open sockets or load system DLLs.
#[cfg(windows)]
const BASE_ENV: &[&str] = &[
    "SystemRoot",
    "SystemDrive",
    "windir",
    "ComSpec",
    "PATHEXT",
    "TEMP",
    "TMP",
    "USERPROFILE",
    "HOMEDRIVE",
    "HOMEPATH",
    "APPDATA",
    "LOCALAPPDATA",
    "ProgramData",
    "NUMBER_OF_PROCESSORS",
    "PROCESSOR_ARCHITECTURE",
];

/// Proxy settings, for helpers that download.
pub const PROXY_ENV: &[&str] = &["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "NO_PROXY", "no_proxy"];

/// Own process group and no console window. Call before `spawn`, then [`ProcessTree::adopt`].
pub fn isolate(cmd: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
        #[cfg(target_os = "linux")]
        {
            // `PR_SET_PDEATHSIG` fires when the *spawning thread* ends, not when the
            // process ends. Async helpers therefore spawn through [`spawn_anchored`]:
            // the kernel parent is the process-lifetime anchor thread, so a tokio
            // worker that goes away cannot kill a healthy engine. When the process
            // itself ends, every thread goes and the engine gets SIGKILL (the guard
            // in this module kills the process groups of helpers and their children).
            // SAFETY: runs after fork before exec; prctl and io::Error are safe there.
            unsafe {
                cmd.pre_exec(|| {
                    if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) == -1 {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
}

/// Spawn a detached process that must outlive the calling thread and the app
/// (for example the file manager opened by `xdg-open`). On Linux it gets its own
/// process group but **no** `PR_SET_PDEATHSIG` (the signal follows the spawning
/// thread); the child is waited for on a background thread so no zombie stays.
pub fn launch_detached(cmd: &mut Command) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn()?;
    let _ = std::thread::Builder::new().name("tw-reaper".into()).spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Run a spawn closure on the process-lifetime anchor thread on Linux.
///
/// `PR_SET_PDEATHSIG` follows the **thread** that called `fork`. Spawning from a
/// tokio worker would tie a healthy engine to that worker's lifetime. This one
/// thread stays alive until the process exits; the kernel parent of every helper
/// is therefore the app process itself.
pub fn spawn_anchored<T: Send + 'static>(spawn: impl FnOnce() -> T + Send + 'static) -> T {
    #[cfg(target_os = "linux")]
    {
        use std::sync::{Mutex, OnceLock, mpsc};

        type Job = Box<dyn FnOnce() + Send>;
        static SPAWNER: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();

        let tx = SPAWNER.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<Job>();
            std::thread::Builder::new()
                .name("tw-spawner".into())
                .spawn(move || {
                    for job in rx {
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                    }
                })
                .expect("spawn process anchor thread");
            Mutex::new(tx)
        });
        let (done_tx, done_rx) = mpsc::sync_channel(1);
        let job: Job = Box::new(move || {
            let _ = done_tx.send(spawn());
        });
        tx.lock().unwrap_or_else(|e| e.into_inner()).send(job).expect("process anchor thread stopped");
        done_rx.recv().expect("spawn closure did not finish")
    }
    #[cfg(not(target_os = "linux"))]
    {
        spawn()
    }
}

/// Drop the inherited environment except the base variables and `extra`.
pub fn clean_env(cmd: &mut Command, extra: &[&str]) {
    cmd.env_clear();
    for key in BASE_ENV.iter().chain(extra) {
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
}

/// How to change `env` so that nothing in it leads into the AppImage at `appdir`: `None` removes
/// the variable. Lists (`XDG_DATA_DIRS`, `LD_LIBRARY_PATH`) keep the entries of the system and
/// of the user.
#[cfg(target_os = "linux")]
fn without_appimage(
    appdir: &str,
    env: impl Iterator<Item = (OsString, OsString)>,
) -> Vec<(OsString, Option<OsString>)> {
    let inside = |entry: &str| entry.strip_prefix(appdir).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    env.filter_map(|(key, value)| {
        // The start script sets its own theme and `/usr/share` on top of what it got.
        if key == "GTK_THEME" {
            return Some((key, None));
        }
        let value = value.to_str()?;
        if !value.split(':').any(inside) {
            return None;
        }
        let rest: Vec<&str> = value.split(':').filter(|entry| !entry.is_empty() && !inside(entry)).collect();
        let default = rest.is_empty() || (key == "XDG_DATA_DIRS" && rest == ["/usr/share"]);
        Some((key, (!default).then(|| rest.join(":").into())))
    })
    .collect()
}

/// Take the AppImage out of this process's environment so launchers that inherit it
/// (`tauri-plugin-opener` -> `xdg-open`/browser) never see the AppImage's private libraries,
/// settings schemas and image loaders. Does nothing outside an AppImage. Call after the
/// webview exists (WebKit and GTK need them while starting) and before helpers run.
#[cfg(target_os = "linux")]
pub fn scrub_appimage_env() {
    let Some(appdir) = std::env::var("APPDIR").ok().filter(|dir| !dir.is_empty()) else { return };
    for (key, value) in without_appimage(&appdir, std::env::vars_os()) {
        // SAFETY: called once during app setup, before background helper work starts.
        match value {
            Some(value) => unsafe { std::env::set_var(key, value) },
            None => unsafe { std::env::remove_var(key) },
        }
    }
}

/// `PATH` for a tool that calls its siblings in `bin_dir`: that folder, then the system's own.
pub fn search_path(bin_dir: &Path) -> OsString {
    let mut dirs = vec![bin_dir.to_path_buf()];
    if cfg!(windows) {
        let root = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()));
        dirs.extend([root.join("System32"), root]);
    } else {
        dirs.extend(["/usr/bin".into(), "/bin".into()]);
    }
    std::env::join_paths(dirs).unwrap_or_else(|_| bin_dir.as_os_str().to_owned())
}

/// Path of the program `name` in `dir`: as is, or on Windows `name.exe` / `name.bat`.
/// The result may not exist.
pub fn tool(dir: &Path, name: &str) -> PathBuf {
    if cfg!(windows) {
        let batch = dir.join(format!("{name}.bat"));
        if batch.is_file() && !dir.join(format!("{name}.exe")).is_file() {
            return batch;
        }
    }
    dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
}

/// A running helper and everything it started. On Windows the tree also ends when the
/// last clone is dropped, so nothing outlives the app. On Linux a process-lifetime
/// guard kills the helper's process group when the app process ends (SIGKILL
/// included); `PR_SET_PDEATHSIG` on the direct child is the fast path.
#[derive(Debug, Clone)]
pub struct ProcessTree {
    pid: u32,
    #[cfg(target_os = "linux")]
    _group: Option<std::sync::Arc<GroupTrack>>,
    #[cfg(windows)]
    job: Option<std::sync::Arc<std::os::windows::io::OwnedHandle>>,
}

#[cfg(target_os = "linux")]
#[derive(Debug)]
struct GroupTrack {
    pid: u32,
}

#[cfg(target_os = "linux")]
impl Drop for GroupTrack {
    fn drop(&mut self) {
        guard::untrack(self.pid);
    }
}

impl ProcessTree {
    /// Take charge of a child spawned from an [`isolate`]d command.
    pub fn adopt(pid: u32) -> Self {
        Self {
            pid,
            #[cfg(target_os = "linux")]
            _group: (pid > 0).then(|| {
                guard::track(pid);
                std::sync::Arc::new(GroupTrack { pid })
            }),
            #[cfg(windows)]
            job: job_for(pid)
                .map(std::sync::Arc::new)
                .inspect_err(|e| tracing::warn!(pid, "helper is not in a job object: {e}"))
                .ok(),
        }
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Stop the helper and its children now.
    pub fn kill(&self) {
        #[cfg(unix)]
        if self.pid > 0 {
            // SAFETY: plain syscall; a negative pid addresses the process group.
            unsafe { libc::kill(-(self.pid as i32), libc::SIGKILL) };
        }
        #[cfg(windows)]
        if let Some(job) = &self.job {
            use std::os::windows::io::AsRawHandle;
            // SAFETY: `job` is a valid job handle owned by `self`.
            unsafe { windows_sys::Win32::System::JobObjects::TerminateJobObject(job.as_raw_handle(), 1) };
        }
    }
}

/// Process group guard: a tiny shell process that lives with the app, receives
/// `+<pgid>`/`-<pgid>` on its stdin, and on EOF (the app process ended, even by
/// SIGKILL) kills every still-tracked process group including TeX's grandchildren.
#[cfg(target_os = "linux")]
mod guard {
    use std::io::Write;
    use std::process::{ChildStdin, Command, Stdio};
    use std::sync::{Mutex, OnceLock};

    const SCRIPT: &str = r#"
list=""
while IFS= read -r line; do
  case "$line" in
    +*)
      g=${line#+}
      case " $list " in *" $g "*) ;; *) list="$list $g" ;; esac
      ;;
    -*)
      g=${line#-}
      new=""
      for x in $list; do [ "$x" = "$g" ] || new="$new $x"; done
      list="$new"
      ;;
  esac
done
for g in $list; do kill -9 "-$g" 2>/dev/null; done
"#;

    fn pipe() -> &'static Mutex<Option<ChildStdin>> {
        static GUARD: OnceLock<Mutex<Option<ChildStdin>>> = OnceLock::new();
        GUARD.get_or_init(|| Mutex::new(None))
    }

    fn ensure(stdin: &mut Option<ChildStdin>) {
        if stdin.is_some() {
            return;
        }
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", SCRIPT]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).env_clear();
        cmd.env("PATH", "/usr/bin:/bin");
        {
            use std::os::unix::process::CommandExt;
            // Keep the guard out of the app's terminal/session group; its lifetime is
            // tied only to the stdin pipe, not to a spawning thread.
            cmd.process_group(0);
        }
        match cmd.spawn() {
            Ok(mut child) => *stdin = child.stdin.take(),
            Err(e) => tracing::warn!(error = %e, "process group guard did not start"),
        }
    }

    fn write_line(line: String) {
        let mut guard = pipe().lock().unwrap_or_else(|e| e.into_inner());
        ensure(&mut guard);
        if let Some(stdin) = guard.as_mut()
            && writeln!(stdin, "{line}").and_then(|_| stdin.flush()).is_err()
        {
            *guard = None;
            ensure(&mut guard);
            if let Some(stdin) = guard.as_mut() {
                let _ = writeln!(stdin, "{line}").and_then(|_| stdin.flush());
            }
        }
    }

    pub fn track(pid: u32) {
        write_line(format!("+{pid}"));
    }

    pub fn untrack(pid: u32) {
        write_line(format!("-{pid}"));
    }
}

/// A job object that holds `pid` and kills its processes when the handle closes.
#[cfg(windows)]
fn job_for(pid: u32) -> std::io::Result<std::os::windows::io::OwnedHandle> {
    use std::io::Error;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE};

    // SAFETY: both handles are checked before they are owned, `limits` is a plain C struct
    // that outlives the call, and its size is passed along.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return Err(Error::last_os_error());
        }
        let job = OwnedHandle::from_raw_handle(job);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size = std::mem::size_of_val(&limits) as u32;
        let info = std::ptr::from_ref(&limits).cast();
        if SetInformationJobObject(job.as_raw_handle(), JobObjectExtendedLimitInformation, info, size) == 0 {
            return Err(Error::last_os_error());
        }
        let process = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid);
        if process.is_null() {
            return Err(Error::last_os_error());
        }
        let process = OwnedHandle::from_raw_handle(process);
        if AssignProcessToJobObject(job.as_raw_handle(), process.as_raw_handle()) == 0 {
            return Err(Error::last_os_error());
        }
        Ok(job)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    /// Shell whose child sleeps for a minute while holding the output pipe.
    fn sleeper() -> Command {
        let mut cmd;
        if cfg!(windows) {
            cmd = Command::new("cmd");
            cmd.args(["/C", "echo started & ping -n 60 127.0.0.1"]);
        } else {
            cmd = Command::new("/bin/sh");
            cmd.args(["-c", "echo started; sleep 60 & sleep 60"]);
        }
        cmd.stdin(Stdio::null()).stdout(Stdio::piped());
        cmd
    }

    /// The pipe reaches its end only when every process that holds it is gone.
    #[test]
    fn kill_ends_the_children_too() {
        use std::io::{BufRead, BufReader, Read};
        let mut cmd = sleeper();
        clean_env(&mut cmd, &["PATH"]);
        isolate(&mut cmd);
        let mut child = cmd.spawn().unwrap();
        let tree = ProcessTree::adopt(child.id());
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut first = String::new();
        out.read_line(&mut first).unwrap();
        assert!(first.starts_with("started"), "{first:?}");
        std::thread::sleep(Duration::from_millis(300));

        let killed = Instant::now();
        tree.kill();
        let mut rest = Vec::new();
        out.read_to_end(&mut rest).unwrap();
        assert!(!child.wait().unwrap().success());
        assert!(killed.elapsed() < Duration::from_secs(10), "a child survived: {:?}", killed.elapsed());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn launch_detached_outlives_the_calling_thread() {
        let tmp = tempfile::tempdir().unwrap();
        let marker = tmp.path().join("opened");
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", &format!("sleep 0.2; touch {}", marker.display())]);
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        std::thread::scope(|s| {
            s.spawn(|| launch_detached(&mut cmd).unwrap()).join().unwrap();
        });
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline && !marker.exists() {
            std::thread::sleep(Duration::from_millis(30));
        }
        assert!(marker.exists(), "detached child was killed when its spawning thread ended");
    }

    #[test]
    fn environment_keeps_no_other_variables() {
        let mut cmd = Command::new("x");
        clean_env(&mut cmd, &["PATH"]);
        let known = |k: &str| BASE_ENV.contains(&k) || k == "PATH";
        let keys: Vec<String> = cmd.get_envs().map(|(k, _)| k.to_string_lossy().into_owned()).collect();
        assert!(keys.iter().any(|k| k == "PATH"), "{keys:?}");
        assert!(keys.iter().all(|k| known(k)), "{keys:?}");
    }

    #[test]
    fn tools_have_the_platform_file_name() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join(format!("tlmgr{}", std::env::consts::EXE_SUFFIX));
        assert_eq!(tool(dir.path(), "tlmgr"), exe);
        std::fs::write(dir.path().join("tlmgr.bat"), "").unwrap();
        assert_eq!(tool(dir.path(), "tlmgr") == exe, !cfg!(windows), "a batch file is used on Windows only");
        std::fs::write(&exe, "").unwrap();
        assert_eq!(tool(dir.path(), "tlmgr"), exe, "the .exe wins");
        assert!(std::env::split_paths(&search_path(dir.path())).next().unwrap() == dir.path());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn clean_env_drops_appimage_variables() {
        let mut cmd = Command::new("/usr/bin/env");
        cmd.env("LD_LIBRARY_PATH", "/tmp/appimage/lib");
        cmd.env("APPDIR", "/tmp/appimage");
        cmd.env("GTK_DATA_PREFIX", "/tmp/appimage");
        cmd.env("GIO_EXTRA_MODULES", "/tmp/appimage/gio");
        cmd.env("PERLLIB", "/tmp/appimage/perl");
        cmd.env("PYTHONPATH", "/tmp/appimage/python");
        clean_env(&mut cmd, &[]);
        let out = cmd.output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        for key in ["LD_LIBRARY_PATH", "APPDIR", "GTK_DATA_PREFIX", "GIO_EXTRA_MODULES", "PERLLIB", "PYTHONPATH"] {
            assert!(!text.contains(&format!("{key}=")), "{key} reached a helper:\n{text}");
        }
    }

    /// A tokio worker thread may go away after spawning; the child must stay alive.
    #[cfg(target_os = "linux")]
    #[test]
    fn anchored_spawn_survives_the_spawning_thread() {
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "sleep 60"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        clean_env(&mut cmd, &["PATH"]);
        isolate(&mut cmd);
        let mut child = std::thread::spawn(move || spawn_anchored(move || cmd.spawn().expect("spawn"))).join().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert!(child.try_wait().unwrap().is_none(), "child died with its spawning thread");
        let _ = child.kill();
        let _ = child.wait();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn nothing_leads_into_the_appimage_any_more() {
        let env = [
            ("APPDIR", "/tmp/.mount_Paper1"),
            ("LD_LIBRARY_PATH", "/tmp/.mount_Paper1/usr/lib:/opt/x"),
            ("GTK_PATH", "/tmp/.mount_Paper1//usr/lib/gtk-3.0"),
            ("GSETTINGS_SCHEMA_DIR", "/tmp/.mount_Paper1//usr/share/glib-2.0/schemas"),
            ("GDK_PIXBUF_MODULE_FILE", "/tmp/.mount_Paper1//usr/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache"),
            ("XDG_DATA_DIRS", "/tmp/.mount_Paper1/usr/share:/usr/share:/usr/local/share:/var/lib/snapd/desktop"),
            ("GTK_THEME", "Adwaita:light"),
            ("GTK_IM_MODULE", "ibus"),
            ("PYTHONPATH", "/home/lena/python"),
            ("APPIMAGE", "/home/lena/PaperWriter.AppImage"),
            ("OTHER", "/tmp/.mount_Paper12/usr"),
        ];
        let os = |s: &str| OsString::from(s);
        let changes = without_appimage("/tmp/.mount_Paper1", env.iter().map(|(k, v)| (os(k), os(v))));
        let expected = [
            ("APPDIR", None),
            ("LD_LIBRARY_PATH", Some("/opt/x")),
            ("GTK_PATH", None),
            ("GSETTINGS_SCHEMA_DIR", None),
            ("GDK_PIXBUF_MODULE_FILE", None),
            ("XDG_DATA_DIRS", Some("/usr/share:/usr/local/share:/var/lib/snapd/desktop")),
            ("GTK_THEME", None),
        ];
        assert_eq!(changes, expected.map(|(k, v)| (os(k), v.map(os))));

        // Nothing was set before the start script: back to the system's default.
        let only = [(os("XDG_DATA_DIRS"), os("/tmp/.mount_Paper1/usr/share:/usr/share:"))];
        assert_eq!(without_appimage("/tmp/.mount_Paper1", only.into_iter()), [(os("XDG_DATA_DIRS"), None)]);
    }
}
