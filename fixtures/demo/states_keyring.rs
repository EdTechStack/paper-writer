//! Keyring demo states for the 17B deep links. The backend seeds the account
//! state; the UI never hard-codes it.

use github::KeyringAccess;

/// The keyring state a `--screen` code seeds, if it is a 17B screen.
pub fn keyring_access(screen: Option<&str>) -> Option<KeyringAccess> {
    match screen? {
        "17B" | "17B-backup" | "17B-onboarding" => Some(KeyringAccess::SessionMissing),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_keyring_screens_seed_a_session_state() {
        for code in ["17B", "17B-backup", "17B-onboarding"] {
            assert_eq!(keyring_access(Some(code)), Some(KeyringAccess::SessionMissing), "{code}");
        }
        assert_eq!(keyring_access(Some("10A-account")), None);
        assert_eq!(keyring_access(None), None);
    }
}
