//! Overleaf personal token. Production: the system's key store ([`tw_core::keychain`]:
//! no prompts after updates), service "Paper Writer Overleaf", account `overleaf`.
//! Tests: in memory. Tokens never touch disk or logs.
//!
//! Linux follows the GitHub rule ([`github::linux_keyring`]): when no keyring is there (or it
//! is locked) the token is kept in memory for this session only, and the UI says "Kept until
//! you quit" instead of "Saved in keyring".

#[cfg(any(test, target_os = "linux"))]
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tw_core::AppResult;

pub const KEYCHAIN_SERVICE: &str = "Paper Writer Overleaf";
pub const KEYCHAIN_ACCOUNT: &str = "overleaf";

/// Where the Overleaf token lives right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum OverleafTokenState {
    None,
    /// Saved in the platform keyring.
    Saved,
    /// Kept in memory for this session only (Linux, no usable keyring).
    Session,
    /// The Linux keyring is locked: a token may be saved in it.
    Locked,
}

impl OverleafTokenState {
    pub fn has_token(self) -> bool {
        matches!(self, OverleafTokenState::Saved | OverleafTokenState::Session)
    }
}

/// The one saved token (set, read, forget). No usernames: Overleaf uses one token.
pub trait TokenStore: Send + Sync {
    fn get(&self) -> AppResult<Option<String>>;
    fn set(&self, token: &str) -> AppResult<()>;
    fn forget(&self) -> AppResult<()>;
    /// Whether the token is saved in the keyring or kept in memory only.
    fn state(&self) -> AppResult<OverleafTokenState> {
        Ok(if self.get()?.is_some_and(|t| !t.trim().is_empty()) {
            OverleafTokenState::Saved
        } else {
            OverleafTokenState::None
        })
    }
}

/// The production store.
pub fn keychain() -> Box<dyn TokenStore> {
    Box::new(Keychain)
}

struct Keychain;

#[cfg(not(target_os = "linux"))]
impl TokenStore for Keychain {
    fn get(&self) -> AppResult<Option<String>> {
        tw_core::keychain::read(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
    }

    fn set(&self, token: &str) -> AppResult<()> {
        tw_core::keychain::write(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT, token)
    }

    fn forget(&self) -> AppResult<()> {
        tw_core::keychain::delete(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
    }
}

/// The user asked for the saved token (Linux): the desktop may show its unlock dialog.
pub fn unlock() -> AppResult<()> {
    #[cfg(target_os = "linux")]
    linux::unlock()?;
    Ok(())
}

#[cfg(target_os = "linux")]
mod linux {
    use github::linux_keyring::{KeyringProblem, delete_item, keyring_quiet, read_item, write_item};
    use tw_core::AppError;

    use super::*;

    const KEYRING_LOCKED: &str = "Your keyring is locked. Unlock it, then try again.";

    /// The token the keyring didn't take: kept until the app quits, never written to disk.
    static SESSION: Mutex<Option<String>> = Mutex::new(None);

    fn session() -> std::sync::MutexGuard<'static, Option<String>> {
        SESSION.lock().expect("overleaf token")
    }

    pub fn unlock() -> AppResult<()> {
        read_item(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
            .map(drop)
            .map_err(|e| AppError::auth(KEYRING_LOCKED).with_detail(e.to_string()))
    }

    impl TokenStore for Keychain {
        fn get(&self) -> AppResult<Option<String>> {
            if let Some(token) = session().clone() {
                return Ok(Some(token));
            }
            match keyring_quiet(|| read_item(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)) {
                Ok(found) => Ok(found),
                Err(f) if f.problem == KeyringProblem::Locked => {
                    Err(AppError::auth(KEYRING_LOCKED).with_detail(f.detail))
                }
                Err(f) => {
                    tracing::debug!(error = %f.detail, "Overleaf keyring unavailable");
                    Ok(None)
                }
            }
        }

        fn set(&self, token: &str) -> AppResult<()> {
            let owned = token.to_string();
            let saved = keyring_quiet(move || write_item(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT, &owned));
            *session() = saved.is_err().then(|| token.to_string());
            if let Err(f) = saved {
                tracing::warn!(error = %f.detail, "Overleaf token kept until you quit; no keyring");
            }
            Ok(())
        }

        fn forget(&self) -> AppResult<()> {
            *session() = None;
            match keyring_quiet(|| delete_item(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)) {
                Err(f) if f.problem == KeyringProblem::Locked => {
                    Err(AppError::internal(format!("{} error", tw_core::words::KEY_STORE)).with_detail(f.detail))
                }
                _ => Ok(()),
            }
        }

        fn state(&self) -> AppResult<OverleafTokenState> {
            if session().is_some() {
                return Ok(OverleafTokenState::Session);
            }
            match self.get() {
                Err(e) if e.message == KEYRING_LOCKED => Ok(OverleafTokenState::Locked),
                Err(e) => Err(e),
                Ok(Some(t)) if !t.trim().is_empty() => Ok(OverleafTokenState::Saved),
                Ok(_) => Ok(OverleafTokenState::None),
            }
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

#[cfg(all(test, target_os = "linux"))]
mod linux_tests {
    use super::*;

    #[test]
    fn real_secret_service_saves_and_forgets_the_overleaf_token() {
        if std::env::var_os("TW_KEYRING_TEST").is_none() {
            return;
        }
        let store = keychain();
        let _ = store.forget();
        assert_eq!(store.state().unwrap(), OverleafTokenState::None);
        store.set("ov_saved_token").unwrap();
        assert_eq!(store.state().unwrap(), OverleafTokenState::Saved);
        assert_eq!(store.get().unwrap().as_deref(), Some("ov_saved_token"));
        store.forget().unwrap();
        assert_eq!(store.state().unwrap(), OverleafTokenState::None);
        assert_eq!(store.get().unwrap(), None);
    }

    #[test]
    fn locked_keyring_keeps_the_overleaf_token_for_this_session() {
        if std::env::var_os("TW_KEYRING_LOCKED_TEST").is_none() {
            return;
        }
        let store = keychain();
        assert_eq!(store.state().unwrap(), OverleafTokenState::Locked, "a saved token may be in it");
        store.set("ov_session_token").unwrap();
        assert_eq!(store.state().unwrap(), OverleafTokenState::Session);
        assert_eq!(store.get().unwrap().as_deref(), Some("ov_session_token"));
    }
}
