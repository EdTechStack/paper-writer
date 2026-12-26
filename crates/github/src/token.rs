//! Token storage. Production: the system's key store ([`tw_core::keychain`]: no prompts
//! after updates), service "Paper Writer GitHub", account `github:<login>`. Linux may have
//! no keyring, or a locked one: see [`crate::linux_keyring`]. Tests: in memory. Tokens never
//! touch disk or logs.
//!
//! The Keychain item holds a [`StoredToken`] as JSON: GitHub App user access tokens
//! expire after 8 h and come with a refresh token (valid 6 months). A plain-string item
//! (written by the earlier OAuth App build) still reads as a non-expiring token.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tw_core::{AppError, AppResult};

use crate::linux_keyring::{KeyringAccess, KeyringStore};

pub const KEYCHAIN_SERVICE: &str = "Paper Writer GitHub";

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

pub trait TokenStore: Send + Sync {
    fn get(&self, login: &str) -> AppResult<Option<String>>;
    /// A failed write still keeps `token` for this launch: GitHub rotates the refresh
    /// token, so dropping the fresh one would sign the user out.
    fn set(&self, login: &str, token: &str) -> AppResult<()>;
    fn delete(&self, login: &str) -> AppResult<()>;
    /// The user asked to try the keyring again (Linux): it may show its unlock dialog.
    fn retry(&self, login: &str) -> AppResult<Option<String>> {
        self.get(login)
    }
    /// Whether the sign-in is really saved; only Linux can answer anything but `Ready`.
    fn access(&self, _login: &str) -> KeyringAccess {
        KeyringAccess::Ready
    }
}

/// The store of this system.
pub fn system_store() -> Arc<dyn TokenStore> {
    if cfg!(target_os = "linux") { Arc::new(KeyringStore::default()) } else { Arc::new(KeychainStore::default()) }
}

/// The Keychain, read at most once per launch per login (status checks, backups and
/// projects all ask). A failed read isn't retried until the next launch or sign-in.
#[derive(Default)]
pub struct KeychainStore(Mutex<KeychainState>);

#[derive(Default)]
struct KeychainState {
    /// `None` = no item.
    tokens: HashMap<String, Option<String>>,
    failed: HashSet<String>,
}

pub const KEYCHAIN_UNREADABLE: &str = if cfg!(target_os = "macos") {
    "Paper Writer couldn't read your GitHub sign-in from the Keychain"
} else if cfg!(windows) {
    "Paper Writer couldn't read your GitHub sign-in from Credential Manager"
} else {
    "Paper Writer couldn't read your GitHub sign-in from the keyring"
};

impl KeychainStore {
    fn state(&self) -> std::sync::MutexGuard<'_, KeychainState> {
        self.0.lock().expect("keychain state")
    }
}

impl TokenStore for KeychainStore {
    fn get(&self, login: &str) -> AppResult<Option<String>> {
        {
            let st = self.state();
            if let Some(token) = st.tokens.get(login) {
                return Ok(token.clone());
            }
            if st.failed.contains(login) {
                return Err(AppError::auth(KEYCHAIN_UNREADABLE));
            }
        }
        let read = tw_core::keychain::read(KEYCHAIN_SERVICE, &keychain_account(login));
        let mut st = self.state();
        match read {
            Ok(token) => {
                st.tokens.insert(login.to_string(), token.clone());
                Ok(token)
            }
            Err(e) => {
                tracing::warn!(detail = ?e.detail, "could not read the GitHub sign-in from the Keychain");
                st.failed.insert(login.to_string());
                Err(AppError::auth(KEYCHAIN_UNREADABLE))
            }
        }
    }

    fn set(&self, login: &str, token: &str) -> AppResult<()> {
        {
            let mut st = self.state();
            st.failed.remove(login);
            st.tokens.insert(login.to_string(), Some(token.to_string()));
        }
        tw_core::keychain::write(KEYCHAIN_SERVICE, &keychain_account(login), token)
    }

    fn delete(&self, login: &str) -> AppResult<()> {
        tw_core::keychain::delete(KEYCHAIN_SERVICE, &keychain_account(login))?;
        let mut st = self.state();
        st.failed.remove(login);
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

    // Never reaches the real Keychain: every path returns before the tool runs.
    #[test]
    fn keychain_is_read_once_per_launch() {
        let store = KeychainStore::default();
        store.state().tokens.insert("me".into(), Some("tok".into()));
        assert_eq!(store.get("me").unwrap().as_deref(), Some("tok"));
        store.state().failed.insert("you".into());
        assert_eq!(store.get("you").unwrap_err().message, KEYCHAIN_UNREADABLE);
        assert!(KEYCHAIN_SERVICE.starts_with(tw_core::product::NAME));

        // A failed save (here: a name the tool can't take, so it never runs) still keeps
        // the fresh token for this launch; GitHub has already rotated the old one.
        assert!(store.set("bad\"login", "fresh").is_err());
        assert_eq!(store.get("bad\"login").unwrap().as_deref(), Some("fresh"));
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
