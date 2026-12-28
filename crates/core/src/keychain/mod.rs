//! Secrets (GitHub and Overleaf tokens) in the system's own store: the login
//! Keychain on macOS ([`security_tool`]), Credential Manager on Windows and the
//! keyring on Linux ([`credential_store`]; the sign-ins use `github::linux_keyring`, which
//! copes with a missing or locked keyring). Never on disk, in errors or in logs.

use crate::{AppError, AppResult};

#[cfg(not(target_os = "macos"))]
#[path = "credential_store.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "security_tool.rs"]
mod platform;

fn error(detail: impl Into<String>) -> AppError {
    AppError::internal(format!("{} error", crate::words::KEY_STORE)).with_detail(detail.into())
}

/// The item in the system's store. Each call opens the store anew: on Linux the keyring may
/// start, stop or be replaced while the app runs.
pub fn entry(service: &str, account: &str) -> keyring_core::Result<keyring_core::Entry> {
    use keyring_core::api::CredentialStoreApi;

    #[cfg(target_os = "macos")]
    use apple_native_keyring_store::keychain::Store;
    #[cfg(windows)]
    use windows_native_keyring_store::Store;
    #[cfg(target_os = "linux")]
    use zbus_secret_service_keyring_store::Store;

    Store::new()?.build(service, account, None)
}

/// Service and account names go inside double quotes on the `security -i` line.
fn check_name(name: &str) -> AppResult<()> {
    if name.is_empty() || name.chars().any(|c| c == '"' || c == '\\' || c.is_control()) {
        return Err(error(format!("unsupported item name {name:?}")));
    }
    Ok(())
}

/// The secret, or `None` when there is no such item.
pub fn read(service: &str, account: &str) -> AppResult<Option<String>> {
    platform::read(service, account)
}

/// Create or replace the item. Only printable ASCII: `security` prints anything
/// else as hex.
pub fn write(service: &str, account: &str, secret: &str) -> AppResult<()> {
    check_name(service)?;
    check_name(account)?;
    if secret.is_empty() || !secret.bytes().all(|b| (0x20..0x7f).contains(&b)) {
        return Err(error("the secret must be printable ASCII"));
    }
    platform::write(service, account, secret)
}

/// Remove the item; a missing item is fine.
pub fn delete(service: &str, account: &str) -> AppResult<()> {
    platform::delete(service, account)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_secrets_are_checked() {
        assert!(check_name("github:lena-hoffmann").is_ok());
        assert!(check_name("bad\"name").is_err());
        assert!(check_name("").is_err());
        assert!(write("Paper Writer Test", "x", "ümlaut").is_err(), "non-ASCII never reaches the store");
    }

    /// Touches the real store (a throwaway item). On the Mac it only runs on request:
    /// `cargo test -p tw-core keychain -- --ignored`.
    #[cfg(any(target_os = "macos", windows))]
    #[test]
    #[cfg_attr(target_os = "macos", ignore)]
    fn round_trip_through_the_real_store() {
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
