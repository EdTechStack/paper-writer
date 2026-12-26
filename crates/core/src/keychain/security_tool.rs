//! The macOS login Keychain, through Apple's `/usr/bin/security` tool.
//!
//! Why the tool: the Keychain lets the program that created an item read it
//! without asking. Paper Writer is signed ad-hoc, so every update is a new
//! program to macOS, and items it created itself asked for the Mac password
//! after each update (and again for every write). Items created through the
//! tool belong to the tool (`identifier "com.apple.security" and anchor apple`,
//! partition `apple-tool:`), which never changes, so no update ever asks. GitHub's
//! `gh` CLI stores its login the same way. Trade-off: any program running as the
//! user can read the item through the tool without a prompt.
//!
//! Secrets travel through stdin as hex (`security -i`, `-X`), never on a command
//! line (visible to other processes) and never in errors or logs.

use std::io::Write;
use std::process::{Command, Stdio};

use super::error;
use crate::{AppError, AppResult};

const TOOL: &str = "/usr/bin/security";
/// `security` exit code for errSecItemNotFound.
const NOT_FOUND: i32 = 44;

fn failed(stderr: &[u8]) -> AppError {
    error(String::from_utf8_lossy(stderr).trim())
}

fn spawn_err(e: std::io::Error) -> AppError {
    error(format!("{TOOL}: {e}"))
}

pub fn read(service: &str, account: &str) -> AppResult<Option<String>> {
    let out = Command::new(TOOL)
        .args(["find-generic-password", "-s", service, "-a", account, "-w"])
        .stdin(Stdio::null())
        .output()
        .map_err(spawn_err)?;
    match out.status.code() {
        Some(0) => {
            let text = String::from_utf8(out.stdout).map_err(|_| error("the secret is not text"))?;
            Ok(Some(text.trim_end_matches('\n').to_string()))
        }
        Some(NOT_FOUND) => Ok(None),
        _ => Err(failed(&out.stderr)),
    }
}

pub fn write(service: &str, account: &str, secret: &str) -> AppResult<()> {
    let mut child = Command::new(TOOL)
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(spawn_err)?;
    let line = add_command(service, account, secret);
    let sent = child.stdin.take().map(|mut stdin| stdin.write_all(line.as_bytes()));
    let out = child.wait_with_output().map_err(spawn_err)?;
    match sent {
        Some(Ok(())) if out.status.success() => Ok(()),
        _ => Err(failed(&out.stderr)),
    }
}

fn add_command(service: &str, account: &str, secret: &str) -> String {
    let hex: String = secret.bytes().map(|b| format!("{b:02x}")).collect();
    format!("add-generic-password -U -s \"{service}\" -a \"{account}\" -X {hex}\n")
}

pub fn delete(service: &str, account: &str) -> AppResult<()> {
    let out = Command::new(TOOL)
        .args(["delete-generic-password", "-s", service, "-a", account])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .output()
        .map_err(spawn_err)?;
    match out.status.code() {
        Some(0) | Some(NOT_FOUND) => Ok(()),
        _ => Err(failed(&out.stderr)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_secret_goes_as_hex() {
        assert_eq!(
            add_command("Paper Writer GitHub", "github:lena", "{\"a\":1}"),
            "add-generic-password -U -s \"Paper Writer GitHub\" -a \"github:lena\" -X 7b2261223a317d\n"
        );
    }
}
