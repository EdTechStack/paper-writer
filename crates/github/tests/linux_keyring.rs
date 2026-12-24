//! Real Secret Service proof (run in the Linux box under `dbus-run-session` with
//! `gnome-keyring-daemon --unlock`). Without the env vars these are no-ops so CI
//! machines without a keyring still pass.
#![cfg(target_os = "linux")]

use github::{KeychainAccess, KeychainStore, TokenStore};

#[test]
fn real_secret_service_store_read_delete() {
    if std::env::var_os("TW_KEYRING_TEST").is_none() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let login = format!("tw-keyring-test-{}", std::process::id());
    let store = KeychainStore::new(tmp.path());
    store.set(&login, "s3cret-value").unwrap();
    assert_eq!(store.access(&login), KeychainAccess::Ready);
    assert_eq!(store.get(&login).unwrap().as_deref(), Some("s3cret-value"));
    // A second store instance reads the item back from the keyring, not from memory.
    let other = KeychainStore::new(tmp.path());
    assert_eq!(other.get(&login).unwrap().as_deref(), Some("s3cret-value"));
    other.delete(&login).unwrap();
    let third = KeychainStore::new(tmp.path());
    assert_eq!(third.get(&login).unwrap(), None);
    store.delete(&login).unwrap();
    assert_eq!(store.get(&login).unwrap(), None);
}

#[test]
fn locked_keyring_keeps_the_session_in_memory_only() {
    if std::env::var_os("TW_KEYRING_LOCKED_TEST").is_none() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let login = format!("tw-keyring-locked-{}", std::process::id());
    let store = KeychainStore::new(tmp.path());
    store.set(&login, "s3cret-locked").unwrap();
    assert_eq!(store.access(&login), KeychainAccess::SessionLocked);
    assert_eq!(store.get(&login).unwrap().as_deref(), Some("s3cret-locked"));
    // The locked keyring did not get the token; a fresh store cannot read it.
    let other = KeychainStore::new(tmp.path());
    assert!(other.get(&login).is_err());
    assert_eq!(other.access(&login), KeychainAccess::Denied);
}

/// A keyring service without any keyring: background work can't save, "Try again" lets the
/// desktop make the first one (someone has to answer its password dialog).
#[test]
fn try_again_makes_the_first_keyring() {
    if std::env::var_os("TW_KEYRING_EMPTY_TEST").is_none() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let login = format!("tw-keyring-empty-{}", std::process::id());
    let store = KeychainStore::new(tmp.path());
    store.set(&login, "s3cret-first").unwrap();
    assert_eq!(store.access(&login), KeychainAccess::SessionLocked);
    store.get_now(&login).unwrap();
    assert_eq!(store.access(&login), KeychainAccess::Ready);
    let other = KeychainStore::new(tmp.path());
    assert_eq!(other.get(&login).unwrap().as_deref(), Some("s3cret-first"));
}
