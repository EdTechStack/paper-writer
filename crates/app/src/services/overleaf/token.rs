//! Overleaf personal token. Production: macOS Keychain (service "Paper Writer",
//! account `overleaf`). Tests: in memory. Tokens never touch disk or logs.
//!
//! Items written before the rename live under the legacy service; reads fall
//! back to it until the startup migration has copied them.

#[cfg(test)]
use std::sync::Mutex;

use tw_core::{AppError, AppResult, product};

pub const KEYCHAIN_SERVICE: &str = product::NAME;
pub const KEYCHAIN_ACCOUNT: &str = "overleaf";

/// The one saved token (set, read, forget). No usernames: Overleaf uses one token.
pub trait TokenStore: Send + Sync {
    fn get(&self) -> AppResult<Option<String>>;
    fn set(&self, token: &str) -> AppResult<()>;
    fn forget(&self) -> AppResult<()>;
}

/// The production store: the macOS Keychain.
pub fn keychain() -> Box<dyn TokenStore> {
    Box::new(Keychain)
}

struct Keychain;

fn kc_err(e: keyring::Error) -> AppError {
    AppError::internal(format!("{} error", tw_core::words::KEY_STORE)).with_detail(e.to_string())
}

impl TokenStore for Keychain {
    fn get(&self) -> AppResult<Option<String>> {
        for service in [KEYCHAIN_SERVICE, product::LEGACY_NAME] {
            let entry = keyring::Entry::new(service, KEYCHAIN_ACCOUNT).map_err(kc_err)?;
            match entry.get_password() {
                Ok(t) => return Ok(Some(t)),
                Err(keyring::Error::NoEntry) => {}
                Err(e) => return Err(kc_err(e)),
            }
        }
        Ok(None)
    }

    fn set(&self, token: &str) -> AppResult<()> {
        keyring::Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT).and_then(|e| e.set_password(token)).map_err(kc_err)
    }

    fn forget(&self) -> AppResult<()> {
        let entry = keyring::Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT).map_err(kc_err)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(kc_err(e)),
        }
    }
}

/// The test store (never touches the Keychain).
#[cfg(test)]
#[derive(Default)]
pub struct MemoryStore(Mutex<Option<String>>);

#[cfg(test)]
impl TokenStore for MemoryStore {
    fn get(&self) -> AppResult<Option<String>> {
        Ok(self.0.lock().expect("overleaf token").clone())
    }

    fn set(&self, token: &str) -> AppResult<()> {
        *self.0.lock().expect("overleaf token") = Some(token.to_string());
        Ok(())
    }

    fn forget(&self) -> AppResult<()> {
        *self.0.lock().expect("overleaf token") = None;
        Ok(())
    }
}
