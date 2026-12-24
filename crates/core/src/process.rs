//! Helper programs (Typst engine, TeX, Perl scripts). Every spawn in the app goes
//! through here so that it opens no console window, sees a minimal environment
//! (overview §11: no inherited secrets) and can be stopped with everything it started.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Variables every helper needs to find the user's folders, temp space and system libraries.
#[cfg(not(windows))]
const BASE_ENV: &[&str] = &["HOME", "TMPDIR", "LANG", "LC_ALL"];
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
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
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
/// last clone is dropped, so nothing outlives the app.
#[derive(Debug, Clone)]
pub struct ProcessTree {
    pid: u32,
    #[cfg(windows)]
    job: Option<std::sync::Arc<std::os::windows::io::OwnedHandle>>,
}

impl ProcessTree {
    /// Take charge of a child spawned from an [`isolate`]d command.
    pub fn adopt(pid: u32) -> Self {
        Self {
            pid,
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
}
