//! Linux: killing the app process hard (SIGKILL) must also stop the Typst engine
//! and TeX with its grandchildren. The parent is a re-executed helper test so
//! the app process itself can be killed without ending the test harness.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use engine_host::{EngineConfig, EngineHost};
use tw_core::process::{self, ProcessTree};

fn alive(pid: u32) -> bool {
    let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return false;
    };
    let Some(end) = stat.rfind(')') else { return false };
    !matches!(stat[end + 2..].chars().next(), Some('Z' | 'X' | 'x'))
}

fn read_pid(dir: &Path, name: &str) -> Option<u32> {
    std::fs::read_to_string(dir.join(name)).ok()?.trim().parse().ok()
}

struct Helper(std::process::Child);

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn killing_the_app_hard_kills_engine_and_tex_with_grandchildren() {
    let dir = tempfile::tempdir().unwrap();
    let log = std::fs::File::create(dir.path().join("helper.log")).unwrap();
    let errlog = log.try_clone().unwrap();
    let exe = std::env::current_exe().unwrap();
    let helper = Command::new(exe)
        .args(["--exact", "parent_process_for_death_test", "--ignored", "--nocapture"])
        .env("TW_DEATH_DIR", dir.path())
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(errlog))
        .spawn()
        .unwrap();
    let mut helper = Helper(helper);

    let deadline = Instant::now() + Duration::from_secs(30);
    let (engine, tex, grandchild) = loop {
        if let (Some(e), Some(t), Some(g)) = (
            read_pid(dir.path(), "engine.pid"),
            read_pid(dir.path(), "tex.pid"),
            read_pid(dir.path(), "grandchild.pid"),
        ) {
            break (e, t, g);
        }
        if let Ok(Some(status)) = helper.0.try_wait() {
            let text = std::fs::read_to_string(dir.path().join("helper.log")).unwrap_or_default();
            panic!("helper exited early ({status}):\n{text}");
        }
        assert!(Instant::now() < deadline, "helper did not write pids");
        std::thread::sleep(Duration::from_millis(25));
    };
    assert!(alive(engine), "engine {engine} not running before kill");
    assert!(alive(tex), "TeX {tex} not running before kill");
    assert!(alive(grandchild), "TeX grandchild {grandchild} not running before kill");

    // Kill the parent app hard: no Rust destructors, no shutdown request.
    let status = Command::new("kill").args(["-9", &helper.0.id().to_string()]).status().unwrap();
    assert!(status.success());
    let _ = helper.0.wait();

    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if !alive(engine) && !alive(tex) && !alive(grandchild) {
            break;
        }
        if Instant::now() >= deadline {
            let text = std::fs::read_to_string(dir.path().join("helper.log")).unwrap_or_default();
            panic!(
                "survived app SIGKILL: engine={} tex={} grandchild={}\n{text}",
                alive(engine),
                alive(tex),
                alive(grandchild)
            );
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// The real engine spawned on a short-lived thread (through the anchor) stays
/// healthy after that thread exits: `PR_SET_PDEATHSIG` follows the thread.
#[test]
fn engine_survives_a_finished_spawning_thread() {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_tw-typst-engine"));
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    process::clean_env(&mut cmd, &[]);
    process::isolate(&mut cmd);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let child = process::spawn_anchored(move || cmd.spawn().expect("engine starts"));
        tx.send(child).unwrap();
    })
    .join()
    .unwrap();
    let mut child = rx.recv().unwrap();
    let pid = child.id();
    std::thread::sleep(Duration::from_millis(250));
    assert!(alive(pid), "engine {pid} died when its spawning thread ended");
    let status = Command::new("kill").args(["-9", &format!("-{pid}")]).status().unwrap();
    assert!(status.success(), "kill engine process group");
    let _ = child.wait();
}

/// Child process: starts a real Typst engine and a stand-in TeX script with a
/// sleeping grandchild, writes their pids, then stays alive until SIGKILLed.
#[test]
#[ignore = "spawned by killing_the_app_hard_kills_engine_and_tex_with_grandchildren"]
fn parent_process_for_death_test() {
    let Ok(dir) = std::env::var("TW_DEATH_DIR").map(PathBuf::from) else { return };
    let script = dir.join("fake-tex.sh");
    std::fs::write(&script, "#!/bin/sh\nsleep 300 &\necho $! > \"$1/grandchild.pid\"\nsleep 300\n").unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
    rt.block_on(async move {
        let engine = EngineHost::new(EngineConfig::new(PathBuf::from(env!("CARGO_BIN_EXE_tw-typst-engine"))));
        engine.start().await.expect("engine starts");
        let engine_pid = engine.pid().await.expect("engine pid");
        std::fs::write(dir.join("engine.pid"), engine_pid.to_string()).unwrap();

        let mut cmd = tokio::process::Command::new("/bin/sh");
        cmd.arg(&script).arg(&dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        process::clean_env(cmd.as_std_mut(), &["PATH"]);
        process::isolate(cmd.as_std_mut());
        let handle = tokio::runtime::Handle::current();
        let child = process::spawn_anchored(move || {
            let _entered = handle.enter();
            cmd.spawn()
        })
        .expect("TeX stand-in starts");
        let tree = ProcessTree::adopt(child.id().unwrap_or(0));
        std::fs::write(dir.join("tex.pid"), tree.pid().to_string()).unwrap();

        let _keep_alive = (engine, child, tree);
        std::future::pending::<()>().await;
    });
}
