//! Linux keyring states on the lead's KeychainStore, through its injectable backend:
//! no keyring -> memory only; keyring appears -> Try again saves; locked at start
//! -> account remembered, access denied, Try again reads; sign out with a locked
//! keyring reports an error and clears the memory copy; calls have a time limit.

mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use github::{
    Endpoints, GithubConfig, GithubService, KEYCHAIN_DENIED, KeychainAccess, KeychainStore, KeyringBackend, RepoWait,
    TokenStore,
};

#[derive(Clone, Default)]
struct FakeKeyring {
    inner: Arc<Mutex<Inner>>,
}

#[derive(Default)]
struct Inner {
    present: bool,
    locked: bool,
    entries: HashMap<String, String>,
    delay: Option<Duration>,
    /// How often a call reached the locked keyring (the desktop shows its unlock dialog).
    dialogs: u32,
}

fn missing_error() -> keyring::Error {
    keyring::Error::PlatformFailure(Box::new(std::io::Error::new(std::io::ErrorKind::NotFound, "no keyring")))
}
fn locked_error() -> keyring::Error {
    keyring::Error::NoStorageAccess(Box::new(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "keyring is locked",
    )))
}

impl FakeKeyring {
    fn missing() -> Self {
        Self::default()
    }
    fn locked_with(login: &str, token: &str) -> Self {
        let fake = Self::default();
        {
            let mut i = fake.inner.lock().unwrap();
            i.present = true;
            i.locked = true;
            i.entries.insert(login.into(), token.into());
        }
        fake
    }
    fn appear(&self) {
        let mut i = self.inner.lock().unwrap();
        i.present = true;
        i.locked = false;
    }
    fn unlock(&self) {
        self.inner.lock().unwrap().locked = false;
    }
    fn stored(&self, login: &str) -> Option<String> {
        self.inner.lock().unwrap().entries.get(login).cloned()
    }
    fn slow(&self, delay: Duration) {
        self.inner.lock().unwrap().delay = Some(delay);
    }
    fn check(&self) -> Result<(), keyring::Error> {
        let (present, locked, delay) = {
            let i = self.inner.lock().unwrap();
            (i.present, i.locked, i.delay)
        };
        if let Some(d) = delay {
            std::thread::sleep(d);
        }
        if !present {
            return Err(missing_error());
        }
        if locked {
            self.inner.lock().unwrap().dialogs += 1;
            return Err(locked_error());
        }
        Ok(())
    }
}

impl KeyringBackend for FakeKeyring {
    fn locked(&self) -> Result<bool, keyring::Error> {
        let i = self.inner.lock().unwrap();
        if i.present { Ok(i.locked) } else { Err(missing_error()) }
    }
    fn get(&self, login: &str) -> Result<Option<String>, keyring::Error> {
        self.check()?;
        Ok(self.inner.lock().unwrap().entries.get(login).cloned())
    }
    fn set(&self, login: &str, token: &str) -> Result<(), keyring::Error> {
        self.check()?;
        self.inner.lock().unwrap().entries.insert(login.into(), token.into());
        Ok(())
    }
    fn delete(&self, login: &str) -> Result<(), keyring::Error> {
        self.check()?;
        self.inner.lock().unwrap().entries.remove(login);
        Ok(())
    }
}

fn config(tokens: Arc<dyn TokenStore>, dir: &std::path::Path) -> GithubConfig {
    GithubConfig {
        endpoints: Endpoints::single("http://127.0.0.1:1"),
        client_id: None,
        app_slug: Some("paper-writer".into()),
        tokens,
        data_dir: dir.to_path_buf(),
        tick: Duration::from_millis(10),
        repo_wait: RepoWait { interval: Duration::from_millis(30), timeout: Duration::from_secs(1) },
        demo: false,
    }
}

fn account_file(dir: &std::path::Path) -> std::path::PathBuf {
    dir.join("github.toml")
}

fn remember(dir: &std::path::Path) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(account_file(dir), "login = \"lena\"\nname = \"Lena Hoffmann\"\n").unwrap();
}

#[test]
fn missing_keyring_keeps_the_token_in_memory_until_try_again_saves_it() {
    let tmp = tempfile::tempdir().unwrap();
    let fake = FakeKeyring::missing();
    let store = KeychainStore::with_backend(tmp.path(), Arc::new(fake.clone()));

    store.set("lena", "tok-1").unwrap();
    assert_eq!(store.access("lena"), KeychainAccess::SessionMissing);
    assert_eq!(store.get("lena").unwrap().as_deref(), Some("tok-1"));
    assert_eq!(fake.stored("lena"), None, "nothing reached the keyring");

    // A keyring appears; Try again saves the token the app already has.
    fake.appear();
    assert_eq!(store.get_now("lena").unwrap().as_deref(), Some("tok-1"));
    assert_eq!(fake.stored("lena").as_deref(), Some("tok-1"));
    assert_eq!(store.access("lena"), KeychainAccess::Ready);
    assert_eq!(KeychainStore::with_backend(tmp.path(), Arc::new(fake)).get("lena").unwrap().as_deref(), Some("tok-1"));
}

#[test]
fn locked_keyring_set_keeps_the_session_and_the_next_backup_saves_it() {
    let tmp = tempfile::tempdir().unwrap();
    let fake = FakeKeyring::locked_with("other", "x");
    let store = KeychainStore::with_backend(tmp.path(), Arc::new(fake.clone()));

    store.set("lena", "tok-2").unwrap();
    assert_eq!(store.access("lena"), KeychainAccess::SessionLocked);
    assert_eq!(fake.stored("lena"), None);

    fake.unlock();
    // The app also tries by itself at the next backup (a normal get).
    assert_eq!(store.get("lena").unwrap().as_deref(), Some("tok-2"));
    assert_eq!(fake.stored("lena").as_deref(), Some("tok-2"));
    assert_eq!(store.access("lena"), KeychainAccess::Ready);
}

#[tokio::test]
async fn locked_keyring_at_start_keeps_the_account_and_try_again_reads_it() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    remember(&data);
    let fake = FakeKeyring::locked_with("lena", "tok-3");
    let store = KeychainStore::with_backend(&data, Arc::new(fake.clone()));
    let service = GithubService::new(config(Arc::new(store), &data));

    let account = service.account().expect("account stays remembered");
    assert_eq!(account.login, "lena");
    assert_eq!(account.keychain, Some(KeychainAccess::Denied));
    assert!(account_file(&data).is_file(), "github.toml is never forgotten because of a locked keyring");

    // Background work never opens the unlock dialog; Try again does.
    assert!(service.access_token().await.is_err());
    assert_eq!(fake.inner.lock().unwrap().dialogs, 0);
    assert!(service.allow_keychain().is_err());
    assert_eq!(fake.inner.lock().unwrap().dialogs, 1);

    fake.unlock();
    let account = service.allow_keychain().unwrap().expect("account after Try again");
    assert_eq!(account.keychain, None);
    assert_eq!(service.access_token().await.unwrap(), "tok-3");
    assert!(account_file(&data).is_file());
}

#[test]
fn no_keyring_and_no_token_at_start_is_not_remembered() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    remember(&data);
    let fake = FakeKeyring::missing();
    let store = KeychainStore::with_backend(&data, Arc::new(fake));
    let service = GithubService::new(config(Arc::new(store), &data));
    let account = service.account().expect("account stays remembered");
    assert_eq!(account.keychain, Some(KeychainAccess::NotRemembered));
    assert!(account_file(&data).is_file());
}

#[test]
fn sign_out_with_a_locked_keyring_reports_an_error_and_clears_memory() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    remember(&data);
    let fake = FakeKeyring::locked_with("lena", "tok-5");
    let store = Arc::new(KeychainStore::with_backend(&data, Arc::new(fake.clone())));
    let service = GithubService::new(config(store.clone(), &data));
    assert_eq!(service.account().unwrap().keychain, Some(KeychainAccess::Denied));

    let err = service.sign_out().unwrap_err();
    assert!(err.message.contains("error") || err.detail.is_some(), "{err:?}");
    assert_eq!(fake.stored("lena").as_deref(), Some("tok-5"), "still in the locked keyring");
    // Memory copy was cleared: a background read now hits the locked keyring and fails.
    assert_eq!(store.get("lena").unwrap_err().message, KEYCHAIN_DENIED);
    assert_eq!(store.access("lena"), KeychainAccess::Denied);

    // The same is true for a session token that never reached the locked keyring.
    let tmp2 = tempfile::tempdir().unwrap();
    let fake2 = FakeKeyring::locked_with("other", "x");
    let store2 = KeychainStore::with_backend(tmp2.path(), Arc::new(fake2));
    store2.set("lena", "memory-only").unwrap();
    assert_eq!(store2.access("lena"), KeychainAccess::SessionLocked);
    assert!(store2.delete("lena").is_err(), "sign out must not claim success while the keyring is locked");
    assert_eq!(store2.get("lena").unwrap_err().message, KEYCHAIN_DENIED);
}

#[test]
fn keyring_calls_have_a_time_limit() {
    let tmp = tempfile::tempdir().unwrap();
    let fake = FakeKeyring::missing();
    fake.appear();
    fake.slow(Duration::from_millis(500));
    let store = KeychainStore::with_backend_timeout(tmp.path(), Arc::new(fake), Duration::from_millis(40));
    let started = Instant::now();
    store.set("lena", "tok-6").unwrap();
    assert!(started.elapsed() < Duration::from_millis(300), "set hung: {:?}", started.elapsed());
    assert_eq!(store.access("lena"), KeychainAccess::SessionLocked);
    assert_eq!(store.get("lena").unwrap().as_deref(), Some("tok-6"));
    assert!(store.delete("lena").is_err(), "sign out must not claim success without an answer");
}

#[test]
fn a_slow_keyring_at_start_is_not_a_forgotten_sign_in() {
    let tmp = tempfile::tempdir().unwrap();
    let fake = FakeKeyring::locked_with("lena", "tok-7");
    fake.unlock();
    fake.slow(Duration::from_millis(200));
    let store = KeychainStore::with_backend_timeout(tmp.path(), Arc::new(fake.clone()), Duration::from_millis(40));
    assert_eq!(store.get("lena").unwrap_err().message, KEYCHAIN_DENIED);
    assert_eq!(store.access("lena"), KeychainAccess::Denied, "the user can try again");

    fake.slow(Duration::ZERO);
    assert_eq!(store.get("lena").unwrap().as_deref(), Some("tok-7"));
    assert_eq!(store.access("lena"), KeychainAccess::Ready);
}
