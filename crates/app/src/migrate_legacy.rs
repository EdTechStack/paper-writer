//! One-time migration of the pre-rename ("Thesis Writer") data world (Issue 7,
//! slice `rename`). Runs at startup, before the store opens and before any
//! webview exists. Idempotent: a marker file in the data folder ends the work.
//!
//! Old data is only removed after the new copy exists. A failed folder move
//! leaves both sides untouched and no marker, so the next launch retries.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Deserialize;
use tw_core::{AppError, AppResult, Paths, fsutil, product};

/// Marker in the new data folder. Its presence means every step ran.
pub const MARKER: &str = ".migrated-from-thesis-writer";

#[cfg(target_os = "macos")]
const APP_ICON_KEY: &str = "AppIcon";

/// Paths of one migration. Production paths are derived from [`Paths`]; tests
/// build an isolated world with [`Migration::under`].
pub struct Migration {
    pub old_data: PathBuf,
    pub new_data: PathBuf,
    pub old_webkit: PathBuf,
    pub new_webkit: PathBuf,
    pub marker: PathBuf,
}

impl Migration {
    pub fn production(paths: &Paths) -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        let parent = paths.data.parent().map(Path::to_path_buf).unwrap_or_else(|| home.clone());
        let webkit = home.join("Library/WebKit");
        let old_data = parent.join(product::LEGACY_NAME);
        Self {
            new_data: paths.data.clone(),
            marker: old_data_marker(&paths.data),
            old_webkit: webkit.join(product::LEGACY_BUNDLE_ID),
            new_webkit: webkit.join(product::BUNDLE_ID),
            old_data,
        }
    }

    pub fn under(root: &Path) -> Self {
        let new_data = root.join("data/new");
        Self {
            old_data: root.join("data/old"),
            marker: old_data_marker(&new_data),
            old_webkit: root.join("webkit/old"),
            new_webkit: root.join("webkit/new"),
            new_data,
        }
    }
}

fn old_data_marker(new_data: &Path) -> PathBuf {
    new_data.join(MARKER)
}

/// Keychain access for one explicit service. The migration uses the legacy
/// service for reads and the new one for writes; production is the macOS
/// Keychain, tests use [`MemoryKeychain`].
pub trait Keychain: Send + Sync {
    fn get(&self, service: &str, account: &str) -> AppResult<Option<String>>;
    fn set(&self, service: &str, account: &str, value: &str) -> AppResult<()>;
    fn delete(&self, service: &str, account: &str) -> AppResult<()>;
}

struct MacKeychain;

fn kc_err(e: keyring_core::Error) -> AppError {
    AppError::internal("Keychain error").with_detail(e.to_string())
}

/// Old items were created by the app itself and are read in-process (the prompt names
/// Paper Writer); new ones go through Apple's `security` tool like every token now.
impl Keychain for MacKeychain {
    fn get(&self, service: &str, account: &str) -> AppResult<Option<String>> {
        let entry = tw_core::keychain::entry(service, account).map_err(kc_err)?;
        match entry.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(e) => Err(kc_err(e)),
        }
    }
    fn set(&self, service: &str, account: &str, value: &str) -> AppResult<()> {
        tw_core::keychain::write(service, account, value)
    }
    fn delete(&self, service: &str, account: &str) -> AppResult<()> {
        let entry = tw_core::keychain::entry(service, account).map_err(kc_err)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(e) => Err(kc_err(e)),
        }
    }
}

/// In-memory Keychain for tests (never touches the real Keychain).
#[derive(Default)]
pub struct MemoryKeychain(Mutex<HashMap<(String, String), String>>);

impl Keychain for MemoryKeychain {
    fn get(&self, service: &str, account: &str) -> AppResult<Option<String>> {
        Ok(self.0.lock().expect("keychain").get(&(service.to_string(), account.to_string())).cloned())
    }
    fn set(&self, service: &str, account: &str, value: &str) -> AppResult<()> {
        self.0.lock().expect("keychain").insert((service.to_string(), account.to_string()), value.to_string());
        Ok(())
    }
    fn delete(&self, service: &str, account: &str) -> AppResult<()> {
        self.0.lock().expect("keychain").remove(&(service.to_string(), account.to_string()));
        Ok(())
    }
}

#[derive(Deserialize)]
struct RememberedAccount {
    login: String,
}

/// What one run did. Logged by [`run`] and asserted by tests.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub folder_moved: bool,
    pub keychain_moved: usize,
    pub webkit_copied: bool,
    pub already_migrated: bool,
}

/// Production migration. Never fails startup: the caller logs the result and
/// keeps going.
pub fn run(paths: &Paths) -> AppResult<Outcome> {
    let out = run_with(&Migration::production(paths), &MacKeychain)?;
    if !out.already_migrated && cfg!(target_os = "macos") {
        copy_app_icon_default();
    }
    Ok(out)
}

pub fn run_with(m: &Migration, keychain: &dyn Keychain) -> AppResult<Outcome> {
    if m.marker.exists() {
        return Ok(Outcome { already_migrated: true, ..Outcome::default() });
    }
    let mut out = Outcome::default();
    // The folder move is the only step that gates the marker: data must be in
    // place before anything else is marked done.
    let folder_ok = match (m.old_data.is_dir(), m.new_data.is_dir()) {
        (true, false) => move_folder(m, &mut out),
        (true, true) => {
            // No marker yet, so an earlier move failed and that launch created a
            // fresh new folder. Keep it aside (nothing is deleted) and retry.
            let aside = aside_path(&m.new_data);
            match tw_core::fsutil::rename(&m.new_data, &aside) {
                Ok(()) => {
                    tracing::info!(aside = %aside.display(), "both data folders exist; set the new one aside");
                    move_folder(m, &mut out)
                }
                Err(e) => {
                    tracing::warn!(new = %m.new_data.display(), "could not set the new data folder aside: {e}");
                    false
                }
            }
        }
        _ => true,
    };
    out.keychain_moved = move_keychain(m, keychain);
    out.webkit_copied = copy_webkit(m);
    if folder_ok {
        fs::create_dir_all(&m.new_data).map_err(|e| AppError::internal(e.to_string()))?;
        fsutil::write_atomic(&m.marker, b"migrated\n").map_err(|e| AppError::internal(e.to_string()))?;
    }
    Ok(out)
}

fn move_folder(m: &Migration, out: &mut Outcome) -> bool {
    match tw_core::fsutil::rename(&m.old_data, &m.new_data) {
        Ok(()) => {
            out.folder_moved = true;
            true
        }
        Err(e) => {
            tracing::warn!(from = %m.old_data.display(), to = %m.new_data.display(), "could not move the old data folder: {e}");
            false
        }
    }
}

/// `<new> (before migration)`, numbered if that exists too.
fn aside_path(new_data: &Path) -> PathBuf {
    let name = new_data.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let parent = new_data.parent().unwrap_or(Path::new("."));
    let mut candidate = parent.join(format!("{name} (before migration)"));
    let mut n = 2;
    while candidate.exists() {
        candidate = parent.join(format!("{name} (before migration {n})"));
        n += 1;
    }
    candidate
}

/// GitHub token (login remembered in `github.toml`) and the Overleaf token.
/// Both live under the same Keychain service; accounts are known, so no
/// enumeration is needed. A missing old item is fine (already migrated).
/// Best effort: a denied or failed item is logged and the user signs in again;
/// it never blocks the marker (that would prompt on every launch).
fn move_keychain(m: &Migration, keychain: &dyn Keychain) -> usize {
    use crate::services::overleaf::token as overleaf;
    // (account, service the current app reads it from)
    let mut accounts = Vec::new();
    if let Ok(account) = fsutil::read_toml::<RememberedAccount>(&m.new_data.join("github.toml")) {
        accounts.push((github::token::keychain_account(&account.login), github::token::KEYCHAIN_SERVICE));
    }
    accounts.push((overleaf::KEYCHAIN_ACCOUNT.to_string(), overleaf::KEYCHAIN_SERVICE));
    let mut moved = 0;
    for (account, service) in accounts {
        let step = || -> AppResult<bool> {
            let Some(value) = keychain.get(product::LEGACY_NAME, &account)? else { return Ok(false) };
            keychain.set(service, &account, &value)?;
            keychain.delete(product::LEGACY_NAME, &account)?;
            Ok(true)
        };
        match step() {
            Ok(true) => moved += 1,
            Ok(false) => {}
            Err(e) => tracing::warn!(account = %account, "could not move a Keychain item: {e}"),
        }
    }
    moved
}

/// WebKit website data (local storage, caches) is copied, not moved: WebKit may
/// still hold the old folder open. Best effort.
fn copy_webkit(m: &Migration) -> bool {
    if !m.old_webkit.is_dir() || m.new_webkit.exists() {
        return false;
    }
    match copy_dir(&m.old_webkit, &m.new_webkit) {
        Ok(()) => true,
        Err(e) => {
            tracing::warn!(from = %m.old_webkit.display(), "could not copy WebKit storage: {e}");
            false
        }
    }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// The Dock tile plug-in reads the chosen icon from the app's user defaults.
/// Copy it once into the new domain so the Dock stays right before the first
/// `app_icon::apply` (which writes the same key again).
#[cfg(target_os = "macos")]
fn copy_app_icon_default() {
    use objc2_foundation::{NSString, NSUserDefaults};
    let defaults = NSUserDefaults::standardUserDefaults();
    let key = NSString::from_str(APP_ICON_KEY);
    if defaults.objectForKey(&key).is_some() {
        return;
    }
    let old = defaults.persistentDomainForName(&NSString::from_str(product::LEGACY_BUNDLE_ID));
    let Some(value) = old.and_then(|domain| domain.objectForKey(&key)) else { return };
    // SAFETY: the value is a property-list object read from the old domain.
    unsafe { defaults.setObject_forKey(Some(&value), &key) };
}

#[cfg(not(target_os = "macos"))]
fn copy_app_icon_default() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, text).unwrap();
    }

    fn github_toml(data: &Path, login: &str) {
        write(&data.join("github.toml"), &format!("login = \"{login}\"\n"));
    }

    #[test]
    fn fresh_install_moves_folder_and_marks_it() {
        let root = tempfile::tempdir().unwrap();
        let m = Migration::under(root.path());
        write(&m.old_data.join("settings.toml"), "language = \"en\"\n");
        let keys = MemoryKeychain::default();
        let out = run_with(&m, &keys).unwrap();
        assert!(out.folder_moved);
        assert!(!m.old_data.exists());
        assert_eq!(fs::read_to_string(m.new_data.join("settings.toml")).unwrap(), "language = \"en\"\n");
        assert!(m.marker.exists());
        // Second run is a no-op.
        let again = run_with(&m, &keys).unwrap();
        assert!(again.already_migrated);
        assert!(!again.folder_moved);
    }

    #[test]
    fn already_migrated_leaves_everything_alone() {
        let root = tempfile::tempdir().unwrap();
        let m = Migration::under(root.path());
        write(&m.new_data.join("settings.toml"), "new\n");
        write(&m.marker, "migrated\n");
        write(&m.old_data.join("settings.toml"), "old\n");
        let out = run_with(&m, &MemoryKeychain::default()).unwrap();
        assert!(out.already_migrated);
        assert!(m.old_data.exists(), "old folder is left alone");
        assert_eq!(fs::read_to_string(m.new_data.join("settings.toml")).unwrap(), "new\n");
    }

    #[test]
    fn retry_after_a_failed_move_sets_the_fresh_folder_aside() {
        // A failed move left no marker and that launch created a fresh new folder.
        let root = tempfile::tempdir().unwrap();
        let m = Migration::under(root.path());
        write(&m.new_data.join("settings.toml"), "fresh\n");
        write(&m.old_data.join("settings.toml"), "old\n");
        let out = run_with(&m, &MemoryKeychain::default()).unwrap();
        assert!(out.folder_moved);
        assert_eq!(fs::read_to_string(m.new_data.join("settings.toml")).unwrap(), "old\n");
        assert!(!m.old_data.exists());
        let aside = root.path().join("data/new (before migration)");
        assert_eq!(fs::read_to_string(aside.join("settings.toml")).unwrap(), "fresh\n");
        assert!(m.marker.exists());
    }

    struct DenyingKeychain;
    impl Keychain for DenyingKeychain {
        fn get(&self, _: &str, _: &str) -> AppResult<Option<String>> {
            Err(AppError::internal("Keychain error").with_detail("user denied"))
        }
        fn set(&self, _: &str, _: &str, _: &str) -> AppResult<()> {
            unreachable!()
        }
        fn delete(&self, _: &str, _: &str) -> AppResult<()> {
            unreachable!()
        }
    }

    #[test]
    fn a_denied_keychain_item_never_blocks_the_marker() {
        let root = tempfile::tempdir().unwrap();
        let m = Migration::under(root.path());
        write(&m.old_data.join("settings.toml"), "old\n");
        let out = run_with(&m, &DenyingKeychain).unwrap();
        assert!(out.folder_moved);
        assert_eq!(out.keychain_moved, 0);
        assert!(m.marker.exists(), "a denied prompt must not repeat on every launch");
    }

    #[cfg(unix)]
    #[test]
    fn failed_move_leaves_old_data_and_no_marker() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let m = Migration::under(root.path());
        let data_parent = root.path().join("data");
        write(&m.old_data.join("settings.toml"), "old\n");
        // A read-only parent makes the rename fail; restore it before cleanup.
        let mut perms = fs::metadata(&data_parent).unwrap().permissions();
        let original = perms.clone();
        perms.set_mode(0o555);
        fs::set_permissions(&data_parent, perms).unwrap();
        let out = run_with(&m, &MemoryKeychain::default());
        fs::set_permissions(&data_parent, original).unwrap();
        assert!(out.is_ok());
        assert!(!out.unwrap().folder_moved);
        assert!(m.old_data.join("settings.toml").exists());
        assert!(!m.marker.exists());
    }

    #[test]
    fn keychain_items_are_copied_then_removed() {
        let root = tempfile::tempdir().unwrap();
        let m = Migration::under(root.path());
        fs::create_dir_all(&m.new_data).unwrap();
        github_toml(&m.new_data, "lenahoffmann");
        let keys = MemoryKeychain::default();
        keys.set(product::LEGACY_NAME, "github:lenahoffmann", "gh-token").unwrap();
        keys.set(product::LEGACY_NAME, "overleaf", "ol-token").unwrap();
        let out = run_with(&m, &keys).unwrap();
        assert_eq!(out.keychain_moved, 2);
        assert_eq!(
            keys.get(github::token::KEYCHAIN_SERVICE, "github:lenahoffmann").unwrap().as_deref(),
            Some("gh-token")
        );
        assert_eq!(
            keys.get(crate::services::overleaf::token::KEYCHAIN_SERVICE, "overleaf").unwrap().as_deref(),
            Some("ol-token")
        );
        assert_eq!(keys.get(product::LEGACY_NAME, "github:lenahoffmann").unwrap(), None);
        assert_eq!(keys.get(product::LEGACY_NAME, "overleaf").unwrap(), None);
    }

    #[test]
    fn webkit_storage_is_copied_not_moved() {
        let root = tempfile::tempdir().unwrap();
        let m = Migration::under(root.path());
        fs::create_dir_all(&m.new_data).unwrap();
        write(&m.old_webkit.join("LocalStorage/db.sqlite"), "bytes");
        let out = run_with(&m, &MemoryKeychain::default()).unwrap();
        assert!(out.webkit_copied);
        assert_eq!(fs::read_to_string(m.new_webkit.join("LocalStorage/db.sqlite")).unwrap(), "bytes");
        assert!(m.old_webkit.join("LocalStorage/db.sqlite").exists());
    }
}
