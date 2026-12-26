use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct GithubAccount {
    pub login: String,
    pub name: Option<String>,
    /// Local cached avatar (`twthumb://avatar/<login>`), falls back to initials.
    pub avatar_url: Option<String>,
    /// The sign-in expired (refresh token expired or refused) or is missing from the
    /// Keychain: show "Reconnect".
    pub needs_reconnect: bool,
    /// GitHub user id (known after sign-in; older sign-ins learn it on the next refresh).
    #[serde(default)]
    #[specta(optional)]
    pub id: Option<u64>,
    /// Linux: the sign-in is not (or can't be) kept in the keyring; absent = all is well.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub keyring: Option<crate::KeyringAccess>,
}

impl GithubAccount {
    /// Commit email (Issue 4 §1): `<id>+<login>@users.noreply.github.com`, or
    /// `<login>@users.noreply.github.com` while the id is unknown.
    pub fn noreply_email(&self) -> String {
        match self.id {
            Some(id) => format!("{id}+{}@users.noreply.github.com", self.login),
            None => format!("{}@users.noreply.github.com", self.login),
        }
    }
}

/// Shown in the device-code sheet on 11E.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct DeviceCode {
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u32,
    pub interval: u32,
}

/// Streamed while waiting for the user to authorize in the browser.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum DeviceFlowEvent {
    Code { code: DeviceCode, copied: bool },
    Waiting,
    Success { account: GithubAccount },
    Expired,
    Denied,
    Failed { message: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct RepoInfo {
    pub owner: String,
    pub name: String,
    pub private: bool,
    pub clone_url: String,
    pub html_url: String,
    pub updated_at: Option<String>,
    /// GitHub's primary language (`TeX` for LaTeX repositories); `None` when unknown.
    #[serde(default)]
    pub language: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum NameCheck {
    Available,
    Taken,
    Invalid { reason: String },
}

/// Result of `github_create_repo` (11F, new projects).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum RepoSetup {
    /// The repository exists and Paper Writer can push to it.
    Ready { repo: RepoInfo },
    /// GitHub needs the user in the browser: create the repository (step 1) and/or give
    /// the Paper Writer app access to it (step 2). Then `github_wait_repo_access`.
    NeedsBrowser {
        owner: String,
        name: String,
        /// `https://github.com/new?owner=@me&name=…&visibility=…&description=…`
        new_repo_url: String,
        /// Install page (`/apps/<slug>/installations/new`) or, when the app is already
        /// installed, the installation's settings page (choose repositories).
        access_url: String,
        /// The app is installed on the user's account.
        installed: bool,
        /// The repository already exists on GitHub (created by us, but not accessible yet).
        repo_exists: bool,
    },
}

/// Streamed while `github_wait_repo_access` waits for the browser steps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum RepoAccessEvent {
    Waiting,
    Ready { repo: RepoInfo },
    Timeout,
    Failed { message: String },
}

/// "Use an existing repository…": what the app can access, plus where to grant more.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct RepoList {
    pub repos: Vec<RepoInfo>,
    /// Opens GitHub to give Paper Writer access to another repository.
    pub access_url: String,
}
