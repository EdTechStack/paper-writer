//! Secrets (GitHub and Overleaf tokens) in the macOS login Keychain, stored and
//! read through Apple's `/usr/bin/security` tool.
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

use crate::{AppError, AppResult};

const TOOL: &str = "/usr/bin/security";
/// `security` exit code for errSecItemNotFound.
const NOT_FOUND: i32 = 44;

fn failed(stderr: &[u8]) -> AppError {
    AppError::internal("Keychain error").with_detail(String::from_utf8_lossy(stderr).trim().to_string())
}

fn spawn_err(e: std::io::Error) -> AppError {
    AppError::internal("Keychain error").with_detail(format!("{TOOL}: {e}"))
}

/// Service and account names go inside double quotes on the `security -i` line.
fn check_name(name: &str) -> AppResult<()> {
    if name.is_empty() || name.chars().any(|c| c == '"' || c == '\\' || c.is_control()) {
        return Err(AppError::internal("Keychain error").with_detail(format!("unsupported item name {name:?}")));
    }
    Ok(())
}

/// The secret, or `None` when there is no such item.
pub fn read(service: &str, account: &str) -> AppResult<Option<String>> {
    let out = Command::new(TOOL)
        .args(["find-generic-password", "-s", service, "-a", account, "-w"])
        .stdin(Stdio::null())
        .output()
        .map_err(spawn_err)?;
    match out.status.code() {
        Some(0) => {
            let text = String::from_utf8(out.stdout).map_err(|_| AppError::internal("Keychain error"))?;
            Ok(Some(text.trim_end_matches('\n').to_string()))
        }
        Some(NOT_FOUND) => Ok(None),
        _ => Err(failed(&out.stderr)),
    }
}

/// Create or replace the item. Only printable ASCII: `find-generic-password -w`
/// prints anything else as hex.
pub fn write(service: &str, account: &str, secret: &str) -> AppResult<()> {
    check_name(service)?;
    check_name(account)?;
    if secret.is_empty() || !secret.bytes().all(|b| (0x20..0x7f).contains(&b)) {
        return Err(AppError::internal("Keychain error").with_detail("the secret must be printable ASCII"));
    }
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

/// Remove the item; a missing item is fine.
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
    fn the_secret_goes_as_hex_and_names_are_checked() {
        assert_eq!(
            add_command("Paper Writer GitHub", "github:lena", "{\"a\":1}"),
            "add-generic-password -U -s \"Paper Writer GitHub\" -a \"github:lena\" -X 7b2261223a317d\n"
        );
        assert!(check_name("github:lena-hoffmann").is_ok());
        assert!(check_name("bad\"name").is_err());
        assert!(check_name("").is_err());
        assert!(write("Paper Writer Test", "x", "ümlaut").is_err(), "non-ASCII never reaches the tool");
    }

    /// Touches the real login Keychain (a throwaway item), so it only runs on request:
    /// `cargo test -p tw-core keychain -- --ignored`.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn round_trip_through_the_security_tool() {
        let (service, account) = ("Paper Writer Test", "round-trip");
        delete(service, account).unwrap();
        assert_eq!(read(service, account).unwrap(), None);
        write(service, account, "{\"access_token\":\"a b\"}").unwrap();
        assert_eq!(read(service, account).unwrap().as_deref(), Some("{\"access_token\":\"a b\"}"));
        write(service, account, "second").unwrap();
        assert_eq!(read(service, account).unwrap().as_deref(), Some("second"));
        delete(service, account).unwrap();
        delete(service, account).unwrap();
        assert_eq!(read(service, account).unwrap(), None);
    }
}
