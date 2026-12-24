//! Linux keyring states on the lead's KeychainStore, through its injectable backend:
//! no keyring -> memory only; keyring appears -> Try again saves; locked at start
//! -> account remembered, access denied, Try again reads; signing out always works;
//! a slow write never brings an old token back; calls have a time limit.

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
    /// No default collection yet: saving fails until the user lets the app make one.
    empty: bool,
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
    fn prepare(&self) -> Result<(), keyring::Error> {
        self.inner.lock().unwrap().empty = false;
        Ok(())
    }
    fn get(&self, login: &str) -> Result<Option<String>, keyring::Error> {
        self.check()?;
        Ok(self.inner.lock().unwrap().entries.get(login).cloned())
    }
    fn set(&self, login: &str, token: &str) -> Result<(), keyring::Error> {
        self.check()?;
        if self.inner.lock().unwrap().empty {
            return Err(locked_error());
        }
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
fn a_keyring_that_is_late_at_startup_is_asked_again() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    remember(&data);
    let fake = FakeKeyring::missing();
    fake.inner.lock().unwrap().entries.insert("lena".into(), "tok-4".into());
    let service =
        GithubService::new(config(Arc::new(KeychainStore::with_backend(&data, Arc::new(fake.clone()))), &data));
    assert_eq!(service.account().unwrap().keychain, Some(KeychainAccess::NotRemembered));
    assert!(!service.is_connected());

    fake.appear();
    assert_eq!(service.account().unwrap().keychain, None);
    assert!(service.is_connected());
}

#[test]
fn try_again_makes_the_first_keyring_and_background_work_does_not() {
    let tmp = tempfile::tempdir().unwrap();
    let fake = FakeKeyring::missing();
    fake.appear();
    fake.inner.lock().unwrap().empty = true;
    let store = KeychainStore::with_backend(tmp.path(), Arc::new(fake.clone()));
    store.set("lena", "tok-8").unwrap();
    assert_eq!(store.get("lena").unwrap().as_deref(), Some("tok-8"));
    assert_eq!(store.access("lena"), KeychainAccess::SessionLocked);
    assert_eq!(fake.stored("lena"), None);

    store.get_now("lena").unwrap();
    assert_eq!(fake.stored("lena").as_deref(), Some("tok-8"));
    assert_eq!(store.access("lena"), KeychainAccess::Ready);
}

#[test]
fn signing_out_works_with_a_locked_keyring() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    remember(&data);
    let fake = FakeKeyring::locked_with("lena", "tok-5");
    let store = Arc::new(KeychainStore::with_backend(&data, Arc::new(fake.clone())));
    let service = GithubService::new(config(store.clone(), &data));
    assert_eq!(service.account().unwrap().keychain, Some(KeychainAccess::Denied));

    service.sign_out().unwrap();
    assert!(service.account().is_none() && !account_file(&data).exists());
    assert_eq!(fake.inner.lock().unwrap().dialogs, 0, "no unlock dialog");
    assert_eq!(store.get("lena").unwrap(), None, "the item in the locked keyring is not used again");

    // The next write of this session takes the item out.
    fake.unlock();
    store.set("other", "tok-6").unwrap();
    assert_eq!(fake.stored("lena"), None);
    assert_eq!(fake.stored("other").as_deref(), Some("tok-6"));
}

/// Start "Try again" on a slow keyring and run `meanwhile` while it saves the old token.
fn during_a_slow_save(meanwhile: impl FnOnce(&KeychainStore)) -> (Arc<KeychainStore>, FakeKeyring) {
    let tmp = tempfile::tempdir().unwrap();
    let fake = FakeKeyring::missing();
    let store = Arc::new(KeychainStore::with_backend(tmp.path(), Arc::new(fake.clone())));
    store.set("lena", "old").unwrap();
    fake.appear();
    fake.slow(Duration::from_millis(200));
    let saving = std::thread::spawn({
        let store = store.clone();
        move || store.get_now("lena").unwrap()
    });
    std::thread::sleep(Duration::from_millis(60));
    meanwhile(&store);
    saving.join().unwrap();
    (store, fake)
}

#[test]
fn a_slow_save_never_overwrites_a_newer_token() {
    let (store, fake) = during_a_slow_save(|store| store.set("lena", "new").unwrap());
    assert_eq!(fake.stored("lena").as_deref(), Some("new"));
    assert_eq!(store.get("lena").unwrap().as_deref(), Some("new"));
    assert_eq!(store.access("lena"), KeychainAccess::Ready);
}

#[test]
fn a_slow_save_never_brings_a_signed_out_token_back() {
    let (store, fake) = during_a_slow_save(|store| store.delete("lena").unwrap());
    assert_eq!(fake.stored("lena"), None);
    assert_eq!(store.get("lena").unwrap(), None);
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
    store.delete("lena").unwrap();
    assert_eq!(store.get("lena").unwrap(), None);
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
