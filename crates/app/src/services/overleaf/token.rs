//! Overleaf personal token. Production: macOS Keychain / Windows Credential
//! Manager / Linux Secret Service (service "Paper Writer", account `overleaf`).
//! Tests: in memory. Tokens never touch disk or logs.
//!
//! Items written before the rename live under the legacy service; reads fall
//! back to it until the startup migration has copied them.
//!
//! Linux follows the GitHub rule: when no keyring is there (or it is locked) the
//! token is kept in memory for this session only, and the UI says "Kept until you
//! quit" instead of "Saved in keyring".

#[cfg(any(test, target_os = "linux"))]
use std::sync::Mutex;

#[cfg(target_os = "linux")]
use github::token::KeyringProblem;
use serde::{Deserialize, Serialize};
use tw_core::{AppError, AppResult, product};

pub const KEYCHAIN_SERVICE: &str = product::NAME;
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

/// The production store: the platform keyring, with a Linux session fallback.
pub fn keychain() -> Box<dyn TokenStore> {
    Box::new(Keychain)
}

struct Keychain;

#[cfg(target_os = "linux")]
#[derive(Default)]
struct Live {
    /// Linux: token kept for this session only (never written to disk).
    session: Option<String>,
}

#[cfg(target_os = "linux")]
fn live() -> &'static Mutex<Live> {
    static LIVE: std::sync::OnceLock<Mutex<Live>> = std::sync::OnceLock::new();
    LIVE.get_or_init(|| Mutex::new(Live::default()))
}

#[cfg(not(target_os = "linux"))]
fn kc_err(e: keyring::Error) -> AppError {
    AppError::internal(format!("{} error", tw_core::words::KEY_STORE)).with_detail(e.to_string())
}

#[cfg(target_os = "linux")]
fn kc_err_detail(detail: &str) -> AppError {
    AppError::internal(format!("{} error", tw_core::words::KEY_STORE)).with_detail(detail.to_string())
}

/// Mac and Windows: the lead's direct keyring calls (no behaviour change).
#[cfg(not(target_os = "linux"))]
fn read_keyring() -> AppResult<Option<String>> {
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

#[cfg(not(target_os = "linux"))]
fn write_keyring(token: &str) -> AppResult<()> {
    keyring::Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT).and_then(|e| e.set_password(token)).map_err(kc_err)
}

#[cfg(not(target_os = "linux"))]
fn delete_keyring() -> AppResult<()> {
    let entry = keyring::Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT).map_err(kc_err)?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(kc_err(e)),
    }
}

#[cfg(target_os = "linux")]
const KEYRING_LOCKED: &str = "Your keyring is locked. Unlock it, then try again.";

#[cfg(target_os = "linux")]
fn find_saved() -> Result<Option<String>, keyring::Error> {
    for service in [KEYCHAIN_SERVICE, product::LEGACY_NAME] {
        match keyring::Entry::new(service, KEYCHAIN_ACCOUNT)?.get_password() {
            Ok(t) => return Ok(Some(t)),
            Err(keyring::Error::NoEntry) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

/// The user asked for the saved token: the desktop may show its unlock dialog.
pub fn unlock() -> AppResult<()> {
    #[cfg(target_os = "linux")]
    find_saved().map_err(|e| AppError::auth(KEYRING_LOCKED).with_detail(e.to_string()))?;
    Ok(())
}

/// Linux: bounded Secret Service calls, session-only when no keyring answers.
#[cfg(target_os = "linux")]
fn read_keyring() -> AppResult<Option<String>> {
    if let Some(tok) = live().lock().expect("overleaf token").session.clone() {
        return Ok(Some(tok));
    }
    match github::token::keyring_quiet(find_saved) {
        Ok(found) => Ok(found),
        Err(f) if f.problem == KeyringProblem::Locked => Err(AppError::auth(KEYRING_LOCKED).with_detail(f.detail)),
        Err(f) => {
            tracing::debug!(error = %f.detail, "Overleaf keyring unavailable");
            Ok(None)
        }
    }
}

#[cfg(target_os = "linux")]
fn write_keyring(token: &str) -> AppResult<()> {
    let owned = token.to_string();
    let res = github::token::keyring_quiet(move || {
        keyring::Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT).and_then(|e| e.set_password(&owned))
    });
    let mut live = live().lock().expect("overleaf token");
    match res {
        Ok(()) => {
            live.session = None;
            Ok(())
        }
        Err(f) => {
            tracing::warn!(error = %f.detail, "Overleaf token kept until you quit; no keyring");
            live.session = Some(token.to_string());
            Ok(())
        }
    }
}

#[cfg(target_os = "linux")]
fn delete_keyring() -> AppResult<()> {
    {
        let mut live = live().lock().expect("overleaf token");
        live.session = None;
    }
    let res = github::token::keyring_quiet(|| {
        let entry = keyring::Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e),
        }
    });
    match res {
        Ok(()) => Ok(()),
        Err(f) if f.problem == KeyringProblem::Missing => Ok(()),
        Err(f) => Err(kc_err_detail(&f.detail)),
    }
}

impl TokenStore for Keychain {
    fn get(&self) -> AppResult<Option<String>> {
        read_keyring()
    }

    fn set(&self, token: &str) -> AppResult<()> {
        write_keyring(token)
    }

    fn forget(&self) -> AppResult<()> {
        delete_keyring()
    }

    fn state(&self) -> AppResult<OverleafTokenState> {
        #[cfg(target_os = "linux")]
        if live().lock().expect("overleaf token").session.is_some() {
            return Ok(OverleafTokenState::Session);
        }
        match self.get() {
            #[cfg(target_os = "linux")]
            Err(e) if e.message == KEYRING_LOCKED => Ok(OverleafTokenState::Locked),
            Err(e) => Err(e),
            Ok(Some(t)) if !t.trim().is_empty() => Ok(OverleafTokenState::Saved),
            Ok(_) => Ok(OverleafTokenState::None),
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
