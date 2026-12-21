//! Public key that verifies `components.json` and every component archive
//! (minisign, overview §10/§11).
//!
//! The key is the owner's Ed25519 minisign key (`minisign -G -E`, key id
//! 1B494171EC2DCBAC); its secret half lives only in the `release` environment
//! (`MINISIGN_SECRET_KEY`) and the owner's password manager. `TW_COMPONENTS_PUBKEY`
//! at build time overrides it (tests, a rotated key).

use tw_core::product;

/// Base64 minisign public key (`RW…`), compiled into the app.
pub const COMPONENTS_PUBLIC_KEY: Option<&str> = match option_env!("TW_COMPONENTS_PUBKEY") {
    Some(k) => Some(k),
    None => Some("RWSsyy3scUFJG9GaasyAEAjDp469dKMTD8lUBmMO0kTojB398PnQbt8p"),
};

/// Release that always holds the current `components.json` (same repo as the
/// app; replaced in place, never marked "latest").
pub const MANIFEST_RELEASE: &str = "components-current";

/// Production manifest URL on the public repo.
pub fn default_manifest_url() -> Option<String> {
    Some(format!("https://github.com/{}/releases/download/{MANIFEST_RELEASE}/components.json", product::REPO))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_url_is_the_fixed_components_release() {
        assert_eq!(
            default_manifest_url().as_deref(),
            Some("https://github.com/EdTechStack/paper-writer/releases/download/components-current/components.json")
        );
        assert!(default_manifest_url().unwrap().starts_with(product::REPO_URL));
        assert!(!default_manifest_url().unwrap().contains("/latest/"));
    }

    /// A key the verifier cannot read would reject every component download.
    /// minisign 2.0 makes SLH-DSA keys by default; only Ed25519 (`minisign -G -E`) works.
    #[test]
    fn compiled_in_key_is_one_the_verifier_accepts() {
        if let Some(k) = COMPONENTS_PUBLIC_KEY {
            assert!(
                minisign_verify::PublicKey::from_base64(k).is_ok(),
                "COMPONENTS_PUBLIC_KEY is not an Ed25519 minisign key"
            );
        }
        let slh_dsa = "U0z5Xb0cm8LhvVjq4aILZoKdN2uIGdnntj3tn3tHq9R2xcci9sMBQH70";
        assert!(minisign_verify::PublicKey::from_base64(slh_dsa).is_err());
    }
}
