//! GitHub App configuration (owner-setup.md §2).
//!
//! Paper Writer talks to GitHub as the **"Paper Writer" GitHub App**, owned by the
//! GitHub organization `EdTechStack`. Its permissions are deliberately small and only
//! apply to the repositories each user selects when installing it (in practice: their
//! thesis repository):
//!
//! - Repository **Contents: read & write** (back up / restore the thesis files),
//! - Repository **Administration: read & write** (create the thesis repository),
//! - Repository **Metadata: read** (mandatory),
//! - **Device Flow enabled**; no client secret, no private key, no webhook.
//!
//! Neither value below is a secret. Each is resolved in this order:
//! 1. the environment at runtime (`TW_GITHUB_CLIENT_ID`, `TW_GITHUB_APP_SLUG`; handy for testing),
//! 2. the same variables at build time (`option_env!`, set by CI from repo variables),
//! 3. the `BUILT_IN_*` constants below (the owner may paste the values there instead).
//!
//! If an override sets either to a placeholder/blank, "Connect GitHub" fails with a
//! friendly `Auth` error ("GitHub isn't configured yet").

use url::Url;

use tw_core::product;

/// Client ID of the "Paper Writer" GitHub App owned by the `EdTechStack` organization
/// (created 2026-11-09, owner-setup.md §2). Public by design: no client secret exists.
pub const BUILT_IN_CLIENT_ID: &str = "Iv23liKmPpwFCztJKtQN";
pub const CLIENT_ID_PLACEHOLDER: &str = "<github-app-client-id>";

/// URL slug of the GitHub App (`https://github.com/apps/paper-writer`), used for the
/// install page.
pub const BUILT_IN_APP_SLUG: &str = product::BINARY;
pub const APP_SLUG_PLACEHOLDER: &str = "<github-app-slug>";

pub fn user_agent() -> String {
    format!("{}/{}", product::BINARY, env!("CARGO_PKG_VERSION"))
}
pub const NOT_CONFIGURED: &str = "GitHub isn't configured yet";

fn resolve(runtime: Option<String>, build: Option<&str>, built_in: &str, placeholder: &str) -> Option<String> {
    runtime
        .or_else(|| build.map(str::to_string))
        .or_else(|| Some(built_in.to_string()))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s != placeholder)
}

pub fn client_id() -> Option<String> {
    resolve(
        std::env::var("TW_GITHUB_CLIENT_ID").ok(),
        option_env!("TW_GITHUB_CLIENT_ID"),
        BUILT_IN_CLIENT_ID,
        CLIENT_ID_PLACEHOLDER,
    )
}

pub fn app_slug() -> Option<String> {
    resolve(
        std::env::var("TW_GITHUB_APP_SLUG").ok(),
        option_env!("TW_GITHUB_APP_SLUG"),
        BUILT_IN_APP_SLUG,
        APP_SLUG_PLACEHOLDER,
    )
}

/// Base URLs, injectable so tests can point at a mock server.
#[derive(Debug, Clone)]
pub struct Endpoints {
    /// `https://github.com/` (device code + access token)
    pub web: Url,
    /// `https://api.github.com/`
    pub api: Url,
    /// `https://github.com/`: pages opened in the user's browser (new repo, app install).
    /// Always the real github.com in production; tests keep it too (URLs are only built).
    pub browser: Url,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            web: Url::parse("https://github.com/").expect("static url"),
            api: Url::parse("https://api.github.com/").expect("static url"),
            browser: Url::parse("https://github.com/").expect("static url"),
        }
    }
}

impl Endpoints {
    /// Both API bases on one server (tests); browser pages stay on github.com.
    pub fn single(base: &str) -> Self {
        let mut u = Url::parse(base).expect("valid base url");
        if !u.path().ends_with('/') {
            u.set_path(&format!("{}/", u.path()));
        }
        Self { web: u.clone(), api: u, browser: Url::parse("https://github.com/").expect("static url") }
    }

    /// `https://github.com/new?owner=@me&name=…&visibility=…&description=…` (documented params).
    pub fn new_repo_url(&self, name: &str, private: bool, description: &str) -> String {
        let mut u = self.browser.join("new").expect("static path");
        u.query_pairs_mut()
            .append_pair("owner", "@me")
            .append_pair("name", name)
            .append_pair("visibility", if private { "private" } else { "public" })
            .append_pair("description", description);
        u.to_string()
    }

    /// `https://github.com/apps/<slug>/installations/new`: install the app (choose repositories).
    pub fn install_url(&self, slug: &str) -> String {
        self.browser.join(&format!("apps/{slug}/installations/new")).expect("valid slug path").to_string()
    }

    /// `https://github.com/settings/installations/<id>`: change which repositories an
    /// existing installation on the user's account can access.
    pub fn installation_settings_url(&self, installation_id: u64) -> String {
        self.browser.join(&format!("settings/installations/{installation_id}")).expect("static path").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_mean_not_configured() {
        assert_eq!(resolve(None, None, CLIENT_ID_PLACEHOLDER, CLIENT_ID_PLACEHOLDER), None);
        assert_eq!(resolve(Some("  ".into()), None, "x", "<p>"), None, "blank env counts as unset");
        assert_eq!(
            resolve(Some("Iv23liRuntime".into()), Some("Iv23liBuild"), "<p>", "<p>").as_deref(),
            Some("Iv23liRuntime")
        );
        assert_eq!(resolve(None, Some("Iv23liBuild"), "<p>", "<p>").as_deref(), Some("Iv23liBuild"));
        assert_eq!(resolve(None, None, "Iv23liBuiltIn", "<p>").as_deref(), Some("Iv23liBuiltIn"));
        // The retired OAuth App must never come back.
        assert!(!BUILT_IN_CLIENT_ID.starts_with("Ov23li"));
    }

    #[test]
    fn built_in_github_app_is_configured() {
        assert!(BUILT_IN_CLIENT_ID.starts_with("Iv23li"));
        assert_ne!(BUILT_IN_CLIENT_ID, CLIENT_ID_PLACEHOLDER);
        assert_eq!(BUILT_IN_APP_SLUG, "paper-writer");
        assert_eq!(
            Endpoints::default().install_url(BUILT_IN_APP_SLUG),
            "https://github.com/apps/paper-writer/installations/new"
        );
    }

    #[test]
    fn browser_urls_are_query_encoded() {
        let e = Endpoints::default();
        assert_eq!(
            e.new_repo_url("masters-thesis", true, "Thesis — created with Paper Writer"),
            "https://github.com/new?owner=%40me&name=masters-thesis&visibility=private&description=Thesis+%E2%80%94+created+with+Paper+Writer"
        );
        assert_eq!(e.install_url("paper-writer"), "https://github.com/apps/paper-writer/installations/new");
        assert_eq!(e.installation_settings_url(42), "https://github.com/settings/installations/42");
    }
}
