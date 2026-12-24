//! Token storage. Production: macOS Keychain via `keyring` (service "Paper Writer",
//! account `github:<login>`). Tests: in memory. Tokens never touch disk or logs.
//!
//! Items written before the rename live under the legacy service; reads fall
//! back to it until the startup migration has copied them.
//!
//! The Keychain item holds a [`StoredToken`] as JSON: GitHub App user access tokens
//! expire after 8 h and come with a refresh token (valid 6 months). A plain-string item
//! (written by the earlier OAuth App build) still reads as a non-expiring token.

use std::collections::HashMap;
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

pub trait TokenStore: Send + Sync {
    fn get(&self, login: &str) -> AppResult<Option<String>>;
    fn set(&self, login: &str, token: &str) -> AppResult<()>;
    fn delete(&self, login: &str) -> AppResult<()>;
}

pub struct KeychainStore;

fn kc_err(e: keyring::Error) -> AppError {
    AppError::internal(format!("{} error", tw_core::words::KEY_STORE)).with_detail(e.to_string())
}

impl TokenStore for KeychainStore {
    fn get(&self, login: &str) -> AppResult<Option<String>> {
        for service in [KEYCHAIN_SERVICE, product::LEGACY_NAME] {
            let entry = keyring::Entry::new(service, &keychain_account(login)).map_err(kc_err)?;
            match entry.get_password() {
                Ok(t) => return Ok(Some(t)),
                Err(keyring::Error::NoEntry) => {}
                Err(e) => return Err(kc_err(e)),
            }
        }
        Ok(None)
    }
    fn set(&self, login: &str, token: &str) -> AppResult<()> {
        keyring::Entry::new(KEYCHAIN_SERVICE, &keychain_account(login))
            .and_then(|e| e.set_password(token))
            .map_err(kc_err)
    }
    fn delete(&self, login: &str) -> AppResult<()> {
        let entry = keyring::Entry::new(KEYCHAIN_SERVICE, &keychain_account(login)).map_err(kc_err)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(kc_err(e)),
        }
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
