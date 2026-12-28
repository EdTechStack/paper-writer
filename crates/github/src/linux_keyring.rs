//! The sign-in on Linux, where the keyring (Secret Service) may be missing or locked.
//!
//! Then the token is kept in memory for this session only ([`KeyringAccess::SessionMissing`] /
//! [`KeyringAccess::SessionLocked`]), never in a plain file. [`TokenStore::retry`] ("Try
//! again") looks for the keyring anew and saves the token the app already has; the next
//! backup also retries by itself. Using a locked keyring makes the desktop show its unlock
//! dialog, so only "Try again" does that: every other call first asks whether the keyring is
//! locked ([`KeyringBackend::locked`]) and has a short time limit.
//!
//! A keyring write never carries a token of its own: it saves what memory holds when it runs
//! ([`Shared::flush`]), so a slow one can't bring an old or signed-out token back.
//!
//! The store takes its keyring as a [`KeyringBackend`], so the tests and the demo world run
//! on every system.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tw_core::{AppError, AppResult};

use crate::token::{KEYCHAIN_SERVICE, KEYCHAIN_UNREADABLE, TokenStore, keychain_account};

/// Is the sign-in saved, and if not, why?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum KeyringAccess {
    /// Saved, or nothing known that stands in the way.
    Ready,
    /// The keyring was locked when the app wanted to read the sign-in. Backups wait for a retry.
    Denied,
    /// The token is kept in memory for this session only; no keyring is there.
    SessionMissing,
    /// The token is kept in memory for this session only; the keyring is locked.
    SessionLocked,
    /// The account is remembered, but no token was found (the computer did not remember
    /// the sign-in).
    NotRemembered,
}

/// Time limit for one background keyring D-Bus call on Linux.
pub const KEYRING_TIMEOUT: Duration = Duration::from_secs(3);

/// Why there is no saved token right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyringProblem {
    /// There is no Secret Service.
    Missing,
    /// The keyring is locked, refused access or did not answer in time. It is there, so a
    /// saved sign-in may be in it: never treat this as "nothing saved".
    Locked,
}

impl KeyringProblem {
    fn access(self) -> KeyringAccess {
        match self {
            KeyringProblem::Missing => KeyringAccess::SessionMissing,
            KeyringProblem::Locked => KeyringAccess::SessionLocked,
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
    fn locked(&self) -> Result<bool, keyring_core::Error> {
        Ok(false)
    }
    /// The user asked to save: make a keyring there is nothing in yet ready for it. May
    /// open the desktop's dialog.
    fn prepare(&self) -> Result<(), keyring_core::Error> {
        Ok(())
    }
    fn get(&self, login: &str) -> Result<Option<String>, keyring_core::Error>;
    fn set(&self, login: &str, token: &str) -> Result<(), keyring_core::Error>;
    fn delete(&self, login: &str) -> Result<(), keyring_core::Error>;
}

/// The real keyring (`tw_core::keychain::entry`).
pub struct SystemKeyring;

impl KeyringBackend for SystemKeyring {
    fn locked(&self) -> Result<bool, keyring_core::Error> {
        system_keyring_locked()
    }

    #[cfg(target_os = "linux")]
    fn prepare(&self) -> Result<(), keyring_core::Error> {
        create_default_collection()
    }

    fn get(&self, login: &str) -> Result<Option<String>, keyring_core::Error> {
        read_item(KEYCHAIN_SERVICE, &keychain_account(login))
    }

    fn set(&self, login: &str, token: &str) -> Result<(), keyring_core::Error> {
        write_item(KEYCHAIN_SERVICE, &keychain_account(login), token)
    }

    fn delete(&self, login: &str) -> Result<(), keyring_core::Error> {
        delete_item(KEYCHAIN_SERVICE, &keychain_account(login))
    }
}

// `tw_core::keychain` has these too, but not why a call failed (no keyring or a locked one).

/// The secret, or `None` when there is no such item. Shows the unlock dialog of a locked keyring.
pub fn read_item(service: &str, account: &str) -> Result<Option<String>, keyring_core::Error> {
    match tw_core::keychain::entry(service, account)?.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(keyring_core::Error::NoEntry) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn write_item(service: &str, account: &str, secret: &str) -> Result<(), keyring_core::Error> {
    tw_core::keychain::entry(service, account)?.set_password(secret)
}

/// Remove the item; a missing item is fine.
pub fn delete_item(service: &str, account: &str) -> Result<(), keyring_core::Error> {
    match tw_core::keychain::entry(service, account)?.delete_credential() {
        Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
        Err(e) => Err(e),
    }
}

/// Asks the Secret Service without unlocking anything (no dialog).
#[cfg(target_os = "linux")]
fn system_keyring_locked() -> Result<bool, keyring_core::Error> {
    // No default collection yet: nothing is locked, a read finds nothing and a save is
    // refused until `create_default_collection`.
    Ok(secret_service()?.get_default_collection().and_then(|c| c.is_locked()).unwrap_or(false))
}

/// A desktop without a login keyring (minimal desktops, automatic login) has no default
/// collection, and the keyring store can't save without one. The desktop asks for its password.
#[cfg(target_os = "linux")]
fn create_default_collection() -> Result<(), keyring_core::Error> {
    let service = secret_service()?;
    match service.get_default_collection() {
        Err(secret_service::Error::NoResult) => service.create_collection("Login", "default").map(drop),
        found => found.map(drop),
    }
    .map_err(|e| match e {
        secret_service::Error::Prompt | secret_service::Error::Locked => {
            keyring_core::Error::NoStorageAccess(Box::new(e))
        }
        e => keyring_core::Error::PlatformFailure(Box::new(e)),
    })
}

#[cfg(target_os = "linux")]
fn secret_service() -> Result<secret_service::blocking::SecretService<'static>, keyring_core::Error> {
    secret_service::blocking::SecretService::connect(secret_service::EncryptionType::Plain)
        .map_err(|e| keyring_core::Error::PlatformFailure(Box::new(e)))
}

#[cfg(not(target_os = "linux"))]
fn system_keyring_locked() -> Result<bool, keyring_core::Error> {
    Ok(false)
}

fn locked_error() -> keyring_core::Error {
    keyring_core::Error::NoStorageAccess("the keyring is locked".into())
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
    fn error(&self) -> keyring_core::Error {
        if self.locked {
            locked_error()
        } else {
            keyring_core::Error::PlatformFailure(Box::new(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no keyring",
            )))
        }
    }
}

impl KeyringBackend for RefusingKeyring {
    fn get(&self, _login: &str) -> Result<Option<String>, keyring_core::Error> {
        Err(self.error())
    }
    fn set(&self, _login: &str, _token: &str) -> Result<(), keyring_core::Error> {
        Err(self.error())
    }
    fn delete(&self, _login: &str) -> Result<(), keyring_core::Error> {
        Err(self.error())
    }
}

fn problem_of(e: &keyring_core::Error) -> KeyringProblem {
    match e {
        keyring_core::Error::NoStorageAccess(_) => KeyringProblem::Locked,
        _ => KeyringProblem::Missing,
    }
}

fn failure_of(e: keyring_core::Error) -> KeyringFailure {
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

/// Run one call on the system keyring with the standard time limit and without
/// the desktop's unlock dialog (used by Overleaf too).
pub fn keyring_quiet<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, keyring_core::Error> + Send + 'static,
) -> Result<T, KeyringFailure> {
    bounded(KEYRING_TIMEOUT, move || {
        if system_keyring_locked().map_err(failure_of)? { Err(locked_error()) } else { f() }.map_err(failure_of)
    })
}

pub struct KeyringStore {
    shared: Arc<Shared>,
    timeout: Duration,
}

/// What a keyring call that outlives its time limit still needs.
struct Shared {
    state: Mutex<KeyringState>,
    backend: Arc<dyn KeyringBackend>,
}

#[derive(Default)]
struct KeyringState {
    /// Read or written this launch (`None` = no item).
    tokens: HashMap<String, Option<String>>,
    denied: HashSet<String>,
    /// the token in `tokens` is not saved, with the reason.
    unsaved: HashMap<String, KeyringProblem>,
    /// signed out, the item is still to be removed from the keyring.
    forget: HashSet<String>,
    /// no keyring answered the last read. It may only be late, so reads try again.
    missing: HashSet<String>,
    /// a write is running and takes changes made meanwhile with it.
    flushing: bool,
    /// Counts sign-ins, refreshes and sign-outs: a read that began before one is out of date.
    changes: u64,
}

impl KeyringState {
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
    fn state(&self) -> std::sync::MutexGuard<'_, KeyringState> {
        self.state.lock().expect("keyring state")
    }

    /// bring the keyring in line with memory. Only one runs at a time; it goes on until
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

    fn write_pending(&self, ask: bool) -> Result<(), keyring_core::Error> {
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

impl Default for KeyringStore {
    fn default() -> Self {
        Self::new(Arc::new(SystemKeyring))
    }
}

impl KeyringStore {
    pub fn new(backend: Arc<dyn KeyringBackend>) -> Self {
        Self::with_timeout(backend, KEYRING_TIMEOUT)
    }

    /// Test seam with a custom time limit (so timeout tests stay fast).
    pub fn with_timeout(backend: Arc<dyn KeyringBackend>, timeout: Duration) -> Self {
        Self { shared: Arc::new(Shared { state: Mutex::default(), backend }), timeout }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, KeyringState> {
        self.shared.state()
    }

    /// Save what memory holds, without the desktop's dialog and within the time limit.
    fn flush_quietly(&self) -> Result<(), KeyringFailure> {
        let shared = self.shared.clone();
        bounded(self.timeout, move || shared.flush(false))
    }

    /// Read the item from the keyring. `ask` = the user started it: the desktop may show its
    /// unlock dialog, so there is no time limit.
    fn read(&self, login: &str, ask: bool) -> AppResult<Option<String>> {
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
                Err(AppError::auth(KEYCHAIN_UNREADABLE).with_detail(f.detail))
            }
        }
    }
}

impl TokenStore for KeyringStore {
    fn get(&self, login: &str) -> AppResult<Option<String>> {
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
        self.read(login, false)
    }

    fn retry(&self, login: &str) -> AppResult<Option<String>> {
        let token = self.state().token(login);
        if token.is_none() {
            // No token in memory: read the keyring anew (may show the unlock dialog).
            return self.read(login, true);
        }
        if self.state().unsaved.contains_key(login)
            && let Err(f) = self.shared.flush(true)
        {
            tracing::warn!(error = %f.detail, "Try again: keyring still unavailable; keeping the session sign-in");
        }
        Ok(self.state().token(login))
    }

    fn access(&self, login: &str) -> KeyringAccess {
        let st = self.state();
        match st.tokens.get(login) {
            Some(Some(_)) => st.unsaved.get(login).map(|p| p.access()).unwrap_or(KeyringAccess::Ready),
            Some(None) => KeyringAccess::NotRemembered,
            None if st.missing.contains(login) => KeyringAccess::NotRemembered,
            None if st.denied.contains(login) => KeyringAccess::Denied,
            None => KeyringAccess::Ready,
        }
    }

    fn set(&self, login: &str, token: &str) -> AppResult<()> {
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
        Ok(())
    }

    /// Signing out always works. An item the keyring keeps back (locked) is removed by the next
    /// write of this session; after that it stays there, encrypted, and the app never reads it.
    fn delete(&self, login: &str) -> AppResult<()> {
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
        Ok(())
    }
}
