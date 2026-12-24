//! Token storage. Production: macOS Keychain / Windows Credential Manager /
//! Linux Secret Service via `keyring` (service "Paper Writer", account
//! `github:<login>`). Tests: in memory or an injected backend. Tokens never touch
//! disk or logs.
//!
//! macOS asks before an app it doesn't recognize reads the item. An ad-hoc signed
//! build is a new app to the Keychain after every update, so [`KeychainStore`]
//! reads at most once per launch (cached), never reads in the background right
//! after an update until the user has seen the in-app note ([`KeychainAccess::Confirm`]),
//! and stops asking after a Deny ([`KeychainAccess::Denied`]) until the user retries.
//!
//! Linux has no such prompt. When no keyring is there (or it is locked) a token is
//! kept in memory for this session only ([`KeychainAccess::SessionMissing`] /
//! [`KeychainAccess::SessionLocked`]), never in a plain file. `get_now` ("Try
//! again") looks for the keyring anew and saves the token the app already has; the
//! next backup also retries by itself. Using a locked keyring makes the desktop show
//! its unlock dialog, so only "Try again" does that: every other call first asks
//! whether the keyring is locked ([`KeyringBackend::locked`]) and has a short time limit.
//! A keyring write never carries a token of its own: it saves what memory holds when it
//! runs ([`Shared::flush`]), so a slow one can't bring an old or signed-out token back.
//!
//! Items written before the rename live under the legacy service; reads fall
//! back to it until the startup migration has copied them.
//!
//! The Keychain item holds a [`StoredToken`] as JSON: GitHub App user access tokens
//! expire after 8 h and come with a refresh token (valid 6 months). A plain-string item
//! (written by the earlier OAuth App build) still reads as a non-expiring token.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
    /// macOS refused this launch (Deny, wrong password), or Linux's keyring was
    /// locked when the app started. Backups wait for a retry.
    Denied,
    /// Linux: the token is kept in memory for this session only; no keyring is there.
    SessionMissing,
    /// Linux: the token is kept in memory for this session only; the keyring is locked.
    SessionLocked,
    /// Linux: the account is remembered, but no sign-in token was found (the
    /// computer did not remember the sign-in).
    NotRemembered,
}

pub trait TokenStore: Send + Sync {
    /// Background read: never shows a macOS prompt the user wasn't told about.
    fn get(&self, login: &str) -> AppResult<Option<String>>;
    fn set(&self, login: &str, token: &str) -> AppResult<()>;
    fn delete(&self, login: &str) -> AppResult<()>;
    /// The user asked for it: read even if macOS asks (also after a Deny), or on
    /// Linux look for the keyring anew and save the token in memory.
    fn get_now(&self, login: &str) -> AppResult<Option<String>> {
        self.get(login)
    }
    fn access(&self, _login: &str) -> KeychainAccess {
        KeychainAccess::Ready
    }
    /// True for the Linux session-only store (also the injected test backend).
    fn linux_session(&self) -> bool {
        false
    }
}

pub const KEYCHAIN_CONFIRM: &str = "Allow Paper Writer to use your GitHub sign-in to resume backups";
pub const KEYCHAIN_DENIED: &str = if cfg!(target_os = "macos") {
    "macOS didn't allow Paper Writer to use your GitHub sign-in"
} else {
    "Paper Writer couldn't read your GitHub sign-in"
};

/// Time limit for one background keyring D-Bus call on Linux.
pub const KEYRING_TIMEOUT: Duration = Duration::from_secs(3);

/// Why Linux has no persistent token right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyringProblem {
    /// There is no Secret Service.
    Missing,
    /// The keyring is locked, refused access or did not answer in time. It is there, so a
    /// saved sign-in may be in it: never treat this as "nothing saved".
    Locked,
}

impl KeyringProblem {
    fn access(self) -> KeychainAccess {
        match self {
            KeyringProblem::Missing => KeychainAccess::SessionMissing,
            KeyringProblem::Locked => KeychainAccess::SessionLocked,
        }
    }
}

/// A failed keyring call with its plain reason and detail (for logs/errors).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyringFailure {
    pub problem: KeyringProblem,
    pub detail: String,
}

/// The keyring operations the store needs. Production uses [`SystemKeyring`];
/// tests and the demo world inject their own backend.
pub trait KeyringBackend: Send + Sync {
    /// Would using the keyring now make the desktop show its unlock dialog? An error
    /// means there is no keyring.
    fn locked(&self) -> Result<bool, keyring::Error> {
        Ok(false)
    }
    /// The user asked to save: make a keyring there is nothing in yet ready for it. May
    /// open the desktop's dialog.
    fn prepare(&self) -> Result<(), keyring::Error> {
        Ok(())
    }
    fn get(&self, login: &str) -> Result<Option<String>, keyring::Error>;
    fn set(&self, login: &str, token: &str) -> Result<(), keyring::Error>;
    fn delete(&self, login: &str) -> Result<(), keyring::Error>;
}

/// The real platform keyring (`keyring` crate).
pub struct SystemKeyring;

impl KeyringBackend for SystemKeyring {
    fn locked(&self) -> Result<bool, keyring::Error> {
        system_keyring_locked()
    }

    #[cfg(target_os = "linux")]
    fn prepare(&self) -> Result<(), keyring::Error> {
        create_default_collection()
    }

    fn get(&self, login: &str) -> Result<Option<String>, keyring::Error> {
        for service in [KEYCHAIN_SERVICE, product::LEGACY_NAME] {
            let entry = keyring::Entry::new(service, &keychain_account(login))?;
            match entry.get_password() {
                Ok(t) => return Ok(Some(t)),
                Err(keyring::Error::NoEntry) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }

    fn set(&self, login: &str, token: &str) -> Result<(), keyring::Error> {
        keyring::Entry::new(KEYCHAIN_SERVICE, &keychain_account(login))?.set_password(token)
    }

    fn delete(&self, login: &str) -> Result<(), keyring::Error> {
        let entry = keyring::Entry::new(KEYCHAIN_SERVICE, &keychain_account(login))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e),
        }
    }
}

/// Asks the Secret Service without unlocking anything (no dialog).
#[cfg(target_os = "linux")]
fn system_keyring_locked() -> Result<bool, keyring::Error> {
    // No default collection yet: nothing is locked, a read finds nothing and a save is
    // refused until `create_default_collection`.
    Ok(secret_service()?.get_default_collection().and_then(|c| c.is_locked()).unwrap_or(false))
}

/// A desktop without a login keyring (minimal desktops, automatic login) has no default
/// collection, and the `keyring` crate can't save without one. The desktop asks for its password.
#[cfg(target_os = "linux")]
fn create_default_collection() -> Result<(), keyring::Error> {
    let service = secret_service()?;
    match service.get_default_collection() {
        Err(secret_service::Error::NoResult) => service.create_collection("Login", "default").map(drop),
        found => found.map(drop),
    }
    .map_err(|e| match e {
        secret_service::Error::Prompt | secret_service::Error::Locked => keyring::Error::NoStorageAccess(Box::new(e)),
        e => keyring::Error::PlatformFailure(Box::new(e)),
    })
}

#[cfg(target_os = "linux")]
fn secret_service() -> Result<secret_service::blocking::SecretService<'static>, keyring::Error> {
    secret_service::blocking::SecretService::connect(secret_service::EncryptionType::Plain)
        .map_err(|e| keyring::Error::PlatformFailure(Box::new(e)))
}

#[cfg(not(target_os = "linux"))]
fn system_keyring_locked() -> Result<bool, keyring::Error> {
    Ok(false)
}

fn locked_error() -> keyring::Error {
    keyring::Error::NoStorageAccess("the keyring is locked".into())
}

/// A backend that always refuses: the demo world's "no keyring" state and tests.
#[derive(Debug, Clone, Copy)]
pub struct RefusingKeyring {
    pub locked: bool,
}

impl RefusingKeyring {
    pub fn missing() -> Self {
        Self { locked: false }
    }
    pub fn locked() -> Self {
        Self { locked: true }
    }
    fn error(&self) -> keyring::Error {
        if self.locked {
            locked_error()
        } else {
            keyring::Error::PlatformFailure(Box::new(std::io::Error::new(std::io::ErrorKind::NotFound, "no keyring")))
        }
    }
}

impl KeyringBackend for RefusingKeyring {
    fn get(&self, _login: &str) -> Result<Option<String>, keyring::Error> {
        Err(self.error())
    }
    fn set(&self, _login: &str, _token: &str) -> Result<(), keyring::Error> {
        Err(self.error())
    }
    fn delete(&self, _login: &str) -> Result<(), keyring::Error> {
        Err(self.error())
    }
}

fn problem_of(e: &keyring::Error) -> KeyringProblem {
    match e {
        keyring::Error::NoStorageAccess(_) => KeyringProblem::Locked,
        _ => KeyringProblem::Missing,
    }
}

fn failure_of(e: keyring::Error) -> KeyringFailure {
    KeyringFailure { problem: problem_of(&e), detail: e.to_string() }
}

fn bounded<T: Send + 'static>(
    timeout: Duration,
    f: impl FnOnce() -> Result<T, KeyringFailure> + Send + 'static,
) -> Result<T, KeyringFailure> {
    let (tx, rx) = mpsc::sync_channel(1);
    let spawned = std::thread::Builder::new().name("tw-keyring".into()).spawn(move || {
        let _ = tx.send(f());
    });
    if spawned.is_err() {
        return Err(KeyringFailure { problem: KeyringProblem::Missing, detail: "could not start keyring call".into() });
    }
    match rx.recv_timeout(timeout) {
        Ok(result) => result,
        Err(_) => Err(KeyringFailure {
            problem: KeyringProblem::Locked,
            detail: format!("keyring did not answer within {} s", timeout.as_secs_f32()),
        }),
    }
}

/// Run one call on the system keyring with the standard Linux time limit and without
/// the desktop's unlock dialog (used by Overleaf too).
pub fn keyring_quiet<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, keyring::Error> + Send + 'static,
) -> Result<T, KeyringFailure> {
    bounded(KEYRING_TIMEOUT, move || {
        if system_keyring_locked().map_err(failure_of)? { Err(locked_error()) } else { f() }.map_err(failure_of)
    })
}

pub struct KeychainStore {
    /// Holds the app version the Keychain last let in (`<data>/keychain-version`).
    marker: PathBuf,
    shared: Arc<Shared>,
    /// Linux session-only fallback; Mac/Windows keep the lead's behaviour.
    linux: bool,
    timeout: Duration,
}

/// What a keyring call that outlives its time limit still needs.
struct Shared {
    state: Mutex<KeychainState>,
    backend: Arc<dyn KeyringBackend>,
}

#[derive(Default)]
struct KeychainState {
    /// Read or written this launch (`None` = no item).
    tokens: HashMap<String, Option<String>>,
    denied: HashSet<String>,
    /// This version was let in before, or the user continued past the note.
    confirmed: bool,
    /// Linux: the token in `tokens` is not saved, with the reason.
    unsaved: HashMap<String, KeyringProblem>,
    /// Linux: signed out, the item is still to be removed from the keyring.
    forget: HashSet<String>,
    /// Linux: no keyring answered the last read. It may only be late, so reads try again.
    missing: HashSet<String>,
    /// Linux: a write is running and takes changes made meanwhile with it.
    flushing: bool,
    /// Counts sign-ins, refreshes and sign-outs: a read that began before one is out of date.
    changes: u64,
}

impl KeychainState {
    fn token(&self, login: &str) -> Option<String> {
        self.tokens.get(login).cloned().flatten()
    }

    /// The next login whose keyring item differs from memory, and what it should hold.
    fn next_write(&self) -> Option<(String, Option<String>)> {
        let forget = self.forget.iter().next().map(|login| (login.clone(), None));
        forget.or_else(|| self.unsaved.keys().next().map(|login| (login.clone(), self.token(login))))
    }
}

impl Shared {
    fn state(&self) -> std::sync::MutexGuard<'_, KeychainState> {
        self.state.lock().expect("keychain state")
    }

    /// Linux: bring the keyring in line with memory. Only one runs at a time; it goes on until
    /// nothing is left, so the last change always wins. `ask` = the user started it, the
    /// desktop may show its dialog.
    fn flush(&self, ask: bool) -> Result<(), KeyringFailure> {
        {
            let mut st = self.state();
            if st.flushing {
                let detail = "another keyring call is still running".into();
                return Err(KeyringFailure { problem: KeyringProblem::Locked, detail });
            }
            st.flushing = true;
        }
        self.write_pending(ask).map_err(|e| {
            let failure = failure_of(e);
            let mut st = self.state();
            st.flushing = false;
            st.unsaved.values_mut().for_each(|p| *p = failure.problem);
            failure
        })
    }

    fn write_pending(&self, ask: bool) -> Result<(), keyring::Error> {
        if ask {
            self.backend.prepare()?;
        } else if self.backend.locked()? {
            return Err(locked_error());
        }
        loop {
            let next = {
                let mut st = self.state();
                let next = st.next_write();
                // Decided under the same lock: a later change starts its own write.
                st.flushing = next.is_some();
                next
            };
            let Some((login, token)) = next else { return Ok(()) };
            match &token {
                Some(token) => self.backend.set(&login, token)?,
                None => self.backend.delete(&login)?,
            }
            let mut st = self.state();
            if token.is_none() {
                st.forget.remove(&login);
            }
            if st.token(&login) == token {
                st.unsaved.remove(&login);
            }
        }
    }
}

fn kc_err(e: keyring::Error) -> AppError {
    AppError::internal(format!("{} error", tw_core::words::KEY_STORE)).with_detail(e.to_string())
}

const VERSION: &str = env!("CARGO_PKG_VERSION");

impl KeychainStore {
    pub fn new(data_dir: &std::path::Path) -> Self {
        Self {
            marker: data_dir.join("keychain-version"),
            shared: Arc::new(Shared { state: Mutex::default(), backend: Arc::new(SystemKeyring) }),
            linux: cfg!(target_os = "linux"),
            timeout: KEYRING_TIMEOUT,
        }
    }

    /// Test/demo seam: Linux semantics with an injected keyring backend.
    pub fn with_backend(data_dir: &std::path::Path, backend: Arc<dyn KeyringBackend>) -> Self {
        Self::with_backend_timeout(data_dir, backend, KEYRING_TIMEOUT)
    }

    /// Test seam with a custom time limit (so timeout tests stay fast).
    pub fn with_backend_timeout(
        data_dir: &std::path::Path,
        backend: Arc<dyn KeyringBackend>,
        timeout: Duration,
    ) -> Self {
        let shared = Arc::new(Shared { state: Mutex::default(), backend });
        Self { marker: data_dir.join("keychain-version"), shared, linux: true, timeout }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, KeychainState> {
        self.shared.state()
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
        let result = self.shared.backend.get(login);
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

    fn access_linux(&self, login: &str) -> KeychainAccess {
        let st = self.state();
        match st.tokens.get(login) {
            Some(Some(_)) => st.unsaved.get(login).map(|p| p.access()).unwrap_or(KeychainAccess::Ready),
            Some(None) => KeychainAccess::NotRemembered,
            None if st.missing.contains(login) => KeychainAccess::NotRemembered,
            None if st.denied.contains(login) => KeychainAccess::Denied,
            None => KeychainAccess::Ready,
        }
    }

    /// Save what memory holds, without the desktop's dialog and within the time limit.
    fn flush_quietly(&self) -> Result<(), KeyringFailure> {
        let shared = self.shared.clone();
        bounded(self.timeout, move || shared.flush(false))
    }

    fn get_linux(&self, login: &str) -> AppResult<Option<String>> {
        {
            let st = self.state();
            if st.tokens.contains_key(login) && !st.unsaved.contains_key(login) || st.forget.contains(login) {
                return Ok(st.token(login));
            }
        }
        if self.state().unsaved.contains_key(login) {
            // The app tries by itself at the next backup: the keyring may be back.
            if let Err(f) = self.flush_quietly() {
                tracing::warn!(error = %f.detail, "keyring still unavailable; keeping the sign-in for this session");
            }
            return Ok(self.state().token(login));
        }
        self.read_linux(login, false)
    }

    fn get_now_linux(&self, login: &str) -> AppResult<Option<String>> {
        let token = self.state().token(login);
        if token.is_none() {
            // No token in memory: read the keyring anew (may show the unlock dialog).
            return self.read_linux(login, true);
        }
        if self.state().unsaved.contains_key(login)
            && let Err(f) = self.shared.flush(true)
        {
            tracing::warn!(error = %f.detail, "Try again: keyring still unavailable; keeping the session sign-in");
        }
        Ok(self.state().token(login))
    }

    /// Read the item from the keyring. `ask` = the user started it: the desktop may show its
    /// unlock dialog, so there is no time limit.
    fn read_linux(&self, login: &str, ask: bool) -> AppResult<Option<String>> {
        let before = self.state().changes;
        let (shared, name) = (self.shared.clone(), login.to_string());
        let read = move || {
            if !ask && shared.backend.locked().map_err(failure_of)? {
                return Err(failure_of(locked_error()));
            }
            shared.backend.get(&name).map_err(failure_of)
        };
        let result = if ask { read() } else { bounded(self.timeout, read) };
        let mut st = self.state();
        if st.changes != before {
            return Ok(st.token(login)); // signed in or out meanwhile
        }
        st.denied.remove(login);
        st.missing.remove(login);
        match result {
            Ok(token) => {
                st.tokens.insert(login.to_string(), token.clone());
                Ok(token)
            }
            Err(f) => {
                tracing::warn!(error = %f.detail, problem = ?f.problem, "could not read the GitHub sign-in");
                st.tokens.remove(login);
                match f.problem {
                    KeyringProblem::Locked => st.denied.insert(login.to_string()),
                    KeyringProblem::Missing => st.missing.insert(login.to_string()),
                };
                if f.problem == KeyringProblem::Missing && !ask {
                    return Ok(None);
                }
                Err(AppError::auth(KEYCHAIN_DENIED).with_detail(f.detail))
            }
        }
    }

    fn set_linux(&self, login: &str, token: &str) {
        {
            let mut st = self.state();
            st.changes += 1;
            st.tokens.insert(login.to_string(), Some(token.to_string()));
            st.unsaved.insert(login.to_string(), KeyringProblem::Locked);
            st.forget.remove(login);
            st.denied.remove(login);
            st.missing.remove(login);
        }
        if let Err(f) = self.flush_quietly() {
            tracing::warn!(error = %f.detail, "keyring did not save the sign-in; keeping it for this session only");
        }
    }

    /// Signing out always works. An item the keyring keeps back (locked) is removed by the next
    /// write of this session; after that it stays there, encrypted, and the app never reads it.
    fn delete_linux(&self, login: &str) {
        {
            let mut st = self.state();
            st.changes += 1;
            st.tokens.remove(login);
            st.unsaved.remove(login);
            st.forget.insert(login.to_string());
            st.denied.remove(login);
            st.missing.remove(login);
        }
        if let Err(f) = self.flush_quietly() {
            tracing::warn!(error = %f.detail, "signed out; the keyring did not remove the sign-in");
        }
    }
}

impl TokenStore for KeychainStore {
    fn linux_session(&self) -> bool {
        self.linux
    }

    fn get(&self, login: &str) -> AppResult<Option<String>> {
        if self.linux {
            return self.get_linux(login);
        }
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
        if self.linux {
            return self.get_now_linux(login);
        }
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
        if self.linux {
            return self.access_linux(login);
        }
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
        if self.linux {
            self.set_linux(login, token);
            return Ok(());
        }
        self.shared.backend.set(login, token).map_err(kc_err)?;
        let mut st = self.state();
        st.denied.remove(login);
        st.tokens.insert(login.to_string(), Some(token.to_string()));
        self.let_in(&mut st);
        Ok(())
    }

    fn delete(&self, login: &str) -> AppResult<()> {
        if self.linux {
            self.delete_linux(login);
            return Ok(());
        }
        self.shared.backend.delete(login).map_err(kc_err)?;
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
