//! Overleaf personal token. Production: the macOS Keychain through Apple's
//! `security` tool ([`tw_core::keychain`]: no prompts after updates), service
//! "Paper Writer Overleaf", account `overleaf`. Tests: in memory. Tokens never touch
//! disk or logs.

#[cfg(test)]
use std::sync::Mutex;

use tw_core::{AppResult, keychain};

pub const KEYCHAIN_SERVICE: &str = "Paper Writer Overleaf";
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

impl TokenStore for Keychain {
    fn get(&self) -> AppResult<Option<String>> {
        keychain::read(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
    }

    fn set(&self, token: &str) -> AppResult<()> {
        keychain::write(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT, token)
    }

    fn forget(&self) -> AppResult<()> {
        keychain::delete(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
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
