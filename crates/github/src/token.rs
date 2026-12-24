//! Token storage. Production: macOS Keychain via `keyring` (service "Paper Writer",
//! account `github:<login>`). Tests: in memory. Tokens never touch disk or logs.
//!
//! macOS asks before an app it doesn't recognize reads the item. An ad-hoc signed
//! build is a new app to the Keychain after every update, so [`KeychainStore`]
//! reads at most once per launch (cached), never reads in the background right
//! after an update until the user has seen the in-app note ([`KeychainAccess::Confirm`]),
//! and stops asking after a Deny ([`KeychainAccess::Denied`]) until the user retries.
//!
//! Items written before the rename live under the legacy service; reads fall
//! back to it until the startup migration has copied them.
//!
//! The Keychain item holds a [`StoredToken`] as JSON: GitHub App user access tokens
//! expire after 8 h and come with a refresh token (valid 6 months). A plain-string item
//! (written by the earlier OAuth App build) still reads as a non-expiring token.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tw_core::{AppError, AppResult, product};

pub const KEYCHAIN_SERVICE: &str = product::NAME;

pub fn keychain_account(login: &str) -> String {
    format!("github:{login}")
}

/// Seconds since the Unix epoch.
pub fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// What the token endpoint returns on success (device flow or refresh).
#[derive(Clone, PartialEq, Eq, Deserialize)]
pub struct TokenGrant {
    pub access_token: String,
    /// Seconds; absent when the app opted out of token expiry.
    #[serde(default)]
    pub expires_in: Option<i64>,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub refresh_token_expires_in: Option<i64>,
}

impl std::fmt::Debug for TokenGrant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokenGrant")
            .field("expires_in", &self.expires_in)
            .field("refresh_token_expires_in", &self.refresh_token_expires_in)
            .finish_non_exhaustive()
    }
}

impl TokenGrant {
    pub fn into_stored(self, now: i64) -> StoredToken {
        StoredToken {
            access_token: self.access_token,
            refresh_token: self.refresh_token.filter(|t| !t.is_empty()),
            expires_at: self.expires_in.map(|s| now + s),
            refresh_expires_at: self.refresh_token_expires_in.map(|s| now + s),
        }
    }
}

/// The Keychain payload. Times are Unix seconds; `None` = doesn't expire.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredToken {
    pub access_token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_expires_at: Option<i64>,
}

impl std::fmt::Debug for StoredToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredToken")
            .field("has_refresh_token", &self.refresh_token.is_some())
            .field("expires_at", &self.expires_at)
            .field("refresh_expires_at", &self.refresh_expires_at)
            .finish_non_exhaustive()
    }
}

/// Refresh when less than this is left on the access token.
pub const REFRESH_MARGIN_SECS: i64 = 5 * 60;

impl StoredToken {
    /// JSON payload, or a bare token string (non-expiring, earlier builds).
    pub fn decode(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        if raw.is_empty() {
            return None;
        }
        if raw.starts_with('{') {
            return serde_json::from_str(raw).ok();
        }
        Some(Self { access_token: raw.to_string(), refresh_token: None, expires_at: None, refresh_expires_at: None })
    }

    pub fn encode(&self) -> String {
        serde_json::to_string(self).expect("token serializes")
    }

    /// The access token is (nearly) expired and should be refreshed before use.
    pub fn needs_refresh(&self, now: i64) -> bool {
        self.expires_at.is_some_and(|t| t - now < REFRESH_MARGIN_SECS)
    }

    /// The access token can still be used as is (not past its expiry).
    pub fn access_valid(&self, now: i64) -> bool {
        self.expires_at.is_none_or(|t| t > now)
    }

    /// A refresh could still work (a refresh token exists and hasn't expired).
    pub fn can_refresh(&self, now: i64) -> bool {
        self.refresh_token.is_some() && self.refresh_expires_at.is_none_or(|t| t > now)
    }

    /// Neither the access token nor a refresh can work any more: the user must reconnect.
    pub fn is_dead(&self, now: i64) -> bool {
        !self.access_valid(now) && !self.can_refresh(now)
    }
}

/// Can background work read the sign-in without a surprise macOS prompt?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum KeychainAccess {
    /// Read this launch, or nothing stands in the way of a background read.
    Ready,
    /// The app changed since the Keychain last let it in: macOS will ask once.
    /// Backups wait until the user continues past the in-app note.
    Confirm,
    /// macOS refused this launch (Deny, wrong password): backups wait for a retry.
    Denied,
}

pub trait TokenStore: Send + Sync {
    /// Background read: never shows a macOS prompt the user wasn't told about.
    fn get(&self, login: &str) -> AppResult<Option<String>>;
    fn set(&self, login: &str, token: &str) -> AppResult<()>;
    fn delete(&self, login: &str) -> AppResult<()>;
    /// The user asked for it: read even if macOS asks (also after a Deny).
    fn get_now(&self, login: &str) -> AppResult<Option<String>> {
        self.get(login)
    }
    fn access(&self, _login: &str) -> KeychainAccess {
        KeychainAccess::Ready
    }
}

pub const KEYCHAIN_CONFIRM: &str = "Allow Paper Writer to use your GitHub sign-in to resume backups";
pub const KEYCHAIN_DENIED: &str = if cfg!(target_os = "macos") {
    "macOS didn't allow Paper Writer to use your GitHub sign-in"
} else {
    "Paper Writer couldn't read your GitHub sign-in"
};

pub struct KeychainStore {
    /// Holds the app version the Keychain last let in (`<data>/keychain-version`).
    marker: PathBuf,
    state: Mutex<KeychainState>,
}

#[derive(Default)]
struct KeychainState {
    /// Read or written this launch (`None` = no item).
    tokens: HashMap<String, Option<String>>,
    denied: HashSet<String>,
    /// This version was let in before, or the user continued past the note.
    confirmed: bool,
}

fn kc_err(e: keyring::Error) -> AppError {
    AppError::internal(format!("{} error", tw_core::words::KEY_STORE)).with_detail(e.to_string())
}

const VERSION: &str = env!("CARGO_PKG_VERSION");

impl KeychainStore {
    pub fn new(data_dir: &std::path::Path) -> Self {
        Self { marker: data_dir.join("keychain-version"), state: Mutex::default() }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, KeychainState> {
        self.state.lock().expect("keychain state")
    }

    /// Only macOS asks again after an update; other systems let every version in.
    fn confirmed(&self, st: &mut KeychainState) -> bool {
        if !cfg!(target_os = "macos") {
            return true;
        }
        if !st.confirmed {
            st.confirmed = std::fs::read_to_string(&self.marker).is_ok_and(|v| v.trim() == VERSION);
        }
        st.confirmed
    }

    fn let_in(&self, st: &mut KeychainState) {
        st.confirmed = true;
        if let Err(e) = tw_core::fsutil::write_atomic(&self.marker, VERSION.as_bytes()) {
            tracing::warn!(error = %e, "could not record the Keychain version");
        }
    }

    /// Read the item (may show the macOS prompt) and remember the outcome.
    fn read(&self, login: &str) -> AppResult<Option<String>> {
        let result = (|| {
            for service in [KEYCHAIN_SERVICE, product::LEGACY_NAME] {
                let entry = keyring::Entry::new(service, &keychain_account(login))?;
                match entry.get_password() {
                    Ok(t) => return Ok(Some(t)),
                    Err(keyring::Error::NoEntry) => {}
                    Err(e) => return Err(e),
                }
            }
            Ok(None)
        })();
        let mut st = self.state();
        match result {
            Ok(token) => {
                if token.is_some() {
                    self.let_in(&mut st);
                }
                st.tokens.insert(login.to_string(), token.clone());
                Ok(token)
            }
            Err(e) => {
                tracing::warn!(error = %e, "Keychain refused the GitHub sign-in; backups wait for a retry");
                st.denied.insert(login.to_string());
                Err(AppError::auth(KEYCHAIN_DENIED).with_detail(e.to_string()))
            }
        }
    }
}

impl TokenStore for KeychainStore {
    fn get(&self, login: &str) -> AppResult<Option<String>> {
        {
            let mut st = self.state();
            if let Some(token) = st.tokens.get(login) {
                return Ok(token.clone());
            }
            if st.denied.contains(login) {
                return Err(AppError::auth(KEYCHAIN_DENIED));
            }
            if !self.confirmed(&mut st) {
                return Err(AppError::auth(KEYCHAIN_CONFIRM));
            }
        }
        self.read(login)
    }

    fn get_now(&self, login: &str) -> AppResult<Option<String>> {
        {
            let mut st = self.state();
            if let Some(token) = st.tokens.get(login) {
                return Ok(token.clone());
            }
            st.confirmed = true;
            st.denied.remove(login);
        }
        self.read(login)
    }

    fn access(&self, login: &str) -> KeychainAccess {
        let mut st = self.state();
        if st.tokens.contains_key(login) {
            KeychainAccess::Ready
        } else if st.denied.contains(login) {
            KeychainAccess::Denied
        } else if !self.confirmed(&mut st) {
            KeychainAccess::Confirm
        } else {
            KeychainAccess::Ready
        }
    }

    fn set(&self, login: &str, token: &str) -> AppResult<()> {
        keyring::Entry::new(KEYCHAIN_SERVICE, &keychain_account(login))
            .and_then(|e| e.set_password(token))
            .map_err(kc_err)?;
        let mut st = self.state();
        st.denied.remove(login);
        st.tokens.insert(login.to_string(), Some(token.to_string()));
        self.let_in(&mut st);
        Ok(())
    }

    fn delete(&self, login: &str) -> AppResult<()> {
        let entry = keyring::Entry::new(KEYCHAIN_SERVICE, &keychain_account(login)).map_err(kc_err)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(e) => return Err(kc_err(e)),
        }
        let mut st = self.state();
        st.denied.remove(login);
        st.tokens.insert(login.to_string(), None);
        Ok(())
    }
}

#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<String, String>>);

impl TokenStore for MemoryStore {
    fn get(&self, login: &str) -> AppResult<Option<String>> {
        Ok(self.0.lock().expect("token store").get(login).cloned())
    }
    fn set(&self, login: &str, token: &str) -> AppResult<()> {
        self.0.lock().expect("token store").insert(login.to_string(), token.to_string());
        Ok(())
    }
    fn delete(&self, login: &str) -> AppResult<()> {
        self.0.lock().expect("token store").remove(login);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows' Credential Manager stores 2560 bytes, as UTF-16.
    #[test]
    fn fits_the_windows_credential_manager() {
        let token = StoredToken {
            access_token: "a".repeat(520),
            refresh_token: Some("r".repeat(520)),
            expires_at: Some(i64::from(i32::MAX)),
            refresh_expires_at: Some(i64::from(i32::MAX)),
        };
        assert!(token.encode().encode_utf16().count() * 2 <= 2560);
    }

    // None of these reach the real Keychain: every path returns before `read`.
    #[cfg(target_os = "macos")]
    #[test]
    fn keychain_waits_after_an_update_and_after_a_deny() {
        let tmp = tempfile::tempdir().unwrap();
        let store = KeychainStore::new(tmp.path());

        // No record of this version: background reads wait for the user.
        assert_eq!(store.access("me"), KeychainAccess::Confirm);
        assert_eq!(store.get("me").unwrap_err().message, KEYCHAIN_CONFIRM);

        // An older version was let in: still waits (the update changed the signature).
        std::fs::write(tmp.path().join("keychain-version"), "0.0.1").unwrap();
        assert_eq!(store.access("me"), KeychainAccess::Confirm);

        // This version was let in before: no note.
        std::fs::write(tmp.path().join("keychain-version"), VERSION).unwrap();
        assert_eq!(store.access("me"), KeychainAccess::Ready);

        // A Deny this launch: no more background reads (no prompt loop).
        store.state().denied.insert("me".into());
        assert_eq!(store.access("me"), KeychainAccess::Denied);
        assert_eq!(store.get("me").unwrap_err().message, KEYCHAIN_DENIED);

        // A token read once is served from memory, whatever the gate says.
        let fresh = KeychainStore::new(tmp.path().join("other").as_path());
        fresh.state().tokens.insert("me".into(), Some("tok".into()));
        assert_eq!(fresh.access("me"), KeychainAccess::Ready);
        assert_eq!(fresh.get("me").unwrap().as_deref(), Some("tok"));
        assert_eq!(fresh.get_now("me").unwrap().as_deref(), Some("tok"));
    }

    #[test]
    fn decodes_json_and_plain_tokens() {
        let plain = StoredToken::decode("gho_abc").unwrap();
        assert_eq!(plain.access_token, "gho_abc");
        assert!(!plain.needs_refresh(0) && !plain.is_dead(i64::MAX - 1));
        let t = StoredToken {
            access_token: "ghu_a".into(),
            refresh_token: Some("ghr_b".into()),
            expires_at: Some(1_000),
            refresh_expires_at: Some(5_000),
        };
        assert_eq!(StoredToken::decode(&t.encode()), Some(t.clone()));
        assert!(!t.needs_refresh(600));
        assert!(t.needs_refresh(800), "less than 5 min left");
        assert!(!t.is_dead(2_000), "refresh still possible");
        assert!(t.is_dead(6_000));
        assert_eq!(StoredToken::decode(""), None);
    }

    #[test]
    fn debug_never_prints_secrets() {
        let t = StoredToken {
            access_token: "ghu_secret".into(),
            refresh_token: Some("ghr_secret".into()),
            expires_at: None,
            refresh_expires_at: None,
        };
        let s = format!("{t:?}");
        assert!(!s.contains("secret"), "{s}");
        let g = TokenGrant {
            access_token: "ghu_secret".into(),
            expires_in: Some(1),
            refresh_token: Some("ghr_secret".into()),
            refresh_token_expires_in: None,
        };
        assert!(!format!("{g:?}").contains("secret"));
    }
}
