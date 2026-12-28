//! Real Secret Service proof (run in the Linux box under `dbus-run-session` with
//! `gnome-keyring-daemon --unlock`). Without the env vars these are no-ops so CI
//! machines without a keyring still pass.
#![cfg(target_os = "linux")]

use github::{KeyringAccess, KeyringStore, TokenStore};

#[test]
fn real_secret_service_store_read_delete() {
    if std::env::var_os("TW_KEYRING_TEST").is_none() {
        return;
    }
    let login = format!("tw-keyring-test-{}", std::process::id());
    let store = KeyringStore::default();
    store.set(&login, "s3cret-value").unwrap();
    assert_eq!(store.access(&login), KeyringAccess::Ready);
    assert_eq!(store.get(&login).unwrap().as_deref(), Some("s3cret-value"));
    // A second store instance reads the item back from the keyring, not from memory.
    let other = KeyringStore::default();
    assert_eq!(other.get(&login).unwrap().as_deref(), Some("s3cret-value"));
    other.delete(&login).unwrap();
    let third = KeyringStore::default();
    assert_eq!(third.get(&login).unwrap(), None);
    store.delete(&login).unwrap();
    assert_eq!(store.get(&login).unwrap(), None);
}

/// 0.10.0 saved items with two more attributes; an update must not sign anyone out.
#[test]
fn items_saved_by_0_10_0_are_found_updated_and_removed() {
    use secret_service::{EncryptionType, blocking::SecretService};
    use std::collections::HashMap;

    if std::env::var_os("TW_KEYRING_TEST").is_none() {
        return;
    }
    let (service, account) = ("Paper Writer Test", format!("old-item-{}", std::process::id()));
    let keyring = SecretService::connect(EncryptionType::Plain).unwrap();
    let attributes = HashMap::from([
        ("service", service),
        ("username", account.as_str()),
        ("target", "default"),
        ("application", "rust-keyring"),
    ]);
    let collection = keyring.get_default_collection().unwrap();
    collection.create_item("old", attributes.clone(), b"from-0.10.0", true, "text/plain").unwrap();

    assert_eq!(tw_core::keychain::read(service, &account).unwrap().as_deref(), Some("from-0.10.0"));
    tw_core::keychain::write(service, &account, "renewed").unwrap();
    assert_eq!(tw_core::keychain::read(service, &account).unwrap().as_deref(), Some("renewed"));
    assert_eq!(keyring.search_items(attributes.clone()).unwrap().unlocked.len(), 1, "no second item");
    tw_core::keychain::delete(service, &account).unwrap();
    assert!(keyring.search_items(attributes).unwrap().unlocked.is_empty());
}

#[test]
fn locked_keyring_keeps_the_session_in_memory_only() {
    if std::env::var_os("TW_KEYRING_LOCKED_TEST").is_none() {
        return;
    }
    let login = format!("tw-keyring-locked-{}", std::process::id());
    let store = KeyringStore::default();
    store.set(&login, "s3cret-locked").unwrap();
    assert_eq!(store.access(&login), KeyringAccess::SessionLocked);
    assert_eq!(store.get(&login).unwrap().as_deref(), Some("s3cret-locked"));
    // The locked keyring did not get the token; a fresh store cannot read it.
    let other = KeyringStore::default();
    assert!(other.get(&login).is_err());
    assert_eq!(other.access(&login), KeyringAccess::Denied);
}

/// A keyring service without any keyring: background work can't save, "Try again" lets the
/// desktop make the first one (someone has to answer its password dialog).
#[test]
fn try_again_makes_the_first_keyring() {
    if std::env::var_os("TW_KEYRING_EMPTY_TEST").is_none() {
        return;
    }
    let login = format!("tw-keyring-empty-{}", std::process::id());
    let store = KeyringStore::default();
    store.set(&login, "s3cret-first").unwrap();
    assert_eq!(store.access(&login), KeyringAccess::SessionLocked);
    store.retry(&login).unwrap();
    assert_eq!(store.access(&login), KeyringAccess::Ready);
    let other = KeyringStore::default();
    assert_eq!(other.get(&login).unwrap().as_deref(), Some("s3cret-first"));
}
