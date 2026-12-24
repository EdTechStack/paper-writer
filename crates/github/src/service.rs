//! `GithubService`: the stateful facade the app uses (sign-in, account, repos).
//! The signed-in account (login, name; not secret) is remembered in
//! `<data>/github.toml`, the avatar in `<data>/avatars/<login>.png`, the tokens in
//! the [`TokenStore`] (Keychain, as a [`StoredToken`]).
//!
//! Every API/git use goes through [`GithubService::access_token`], which refreshes the
//! 8 h GitHub App user token transparently when less than 5 minutes are left.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tw_core::{AppError, AppResult, ErrorKind, fsutil, product};

use crate::api::{Api, Created, GhInstallation, MANIFEST, REPO_DESCRIPTION, SIGN_IN_EXPIRED, validate_repo_name};
use crate::config::{self, Endpoints};
use crate::device::{self, CancelToken, DeviceFlow, PollOutcome};
use crate::model::{
    DeviceCode, DeviceFlowEvent, GithubAccount, NameCheck, RepoAccessEvent, RepoInfo, RepoList, RepoSetup,
};
use crate::token::{KeychainAccess, KeychainStore, StoredToken, TokenStore, unix_now};

const ACCOUNT_FILE: &str = "github.toml";

/// How a sign-in attempt ended when it didn't produce an account.
enum SignInEnd {
    Expired,
    Denied,
    Error(AppError),
}

impl From<AppError> for SignInEnd {
    fn from(e: AppError) -> Self {
        SignInEnd::Error(e)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredAccount {
    pub login: String,
    pub name: Option<String>,
    /// GitHub user id (Issue 4: noreply commit email `<id>+<login>@users.noreply.github.com`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
}

/// How `wait_repo_access` polls (production: every 3 s for up to 15 min).
#[derive(Debug, Clone, Copy)]
pub struct RepoWait {
    pub interval: Duration,
    pub timeout: Duration,
}

impl Default for RepoWait {
    fn default() -> Self {
        Self { interval: Duration::from_secs(3), timeout: Duration::from_secs(15 * 60) }
    }
}

pub fn repo_wait_timeout() -> String {
    format!("GitHub hasn't given {} access yet", product::NAME)
}

pub struct GithubConfig {
    pub endpoints: Endpoints,
    /// GitHub App Client ID. `None` → sign-in fails with "GitHub isn't configured yet".
    pub client_id: Option<String>,
    /// GitHub App slug (install page). `None` → sign-in fails with "GitHub isn't configured yet".
    pub app_slug: Option<String>,
    pub tokens: Arc<dyn TokenStore>,
    /// App data dir (`github.toml`, `avatars/`).
    pub data_dir: PathBuf,
    /// Length of one device-flow "second" (tests shrink it).
    pub tick: Duration,
    pub repo_wait: RepoWait,
    /// Demo world: a remembered account counts as connected (there is no token and
    /// the demo remote is a local folder).
    pub demo: bool,
}

impl GithubConfig {
    /// Production: github.com, Keychain, client id from [`config::client_id`].
    pub fn production(data_dir: &Path) -> Self {
        Self {
            endpoints: Endpoints::default(),
            client_id: config::client_id(),
            app_slug: config::app_slug(),
            tokens: Arc::new(KeychainStore::new(data_dir)),
            data_dir: data_dir.to_path_buf(),
            tick: Duration::from_secs(1),
            repo_wait: RepoWait::default(),
            demo: false,
        }
    }
}

pub struct GithubService {
    http: reqwest::Client,
    cfg: GithubConfig,
    account: RwLock<Option<StoredAccount>>,
    sign_in: Mutex<Option<CancelToken>>,
    /// The running `wait_repo_access` (11F browser steps).
    wait: Mutex<Option<CancelToken>>,
    /// Refresh tokens are single-use: one refresh at a time.
    refresh_lock: tokio::sync::Mutex<()>,
    /// GitHub refused the sign-in (401 or refused refresh) since the last sign-in.
    expired: AtomicBool,
}

impl GithubService {
    pub fn new(cfg: GithubConfig) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(config::user_agent())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .expect("http client");
        let account = fsutil::read_toml::<StoredAccount>(&cfg.data_dir.join(ACCOUNT_FILE)).ok();
        Self {
            http,
            cfg,
            account: RwLock::new(account),
            sign_in: Mutex::new(None),
            wait: Mutex::new(None),
            refresh_lock: tokio::sync::Mutex::new(()),
            expired: AtomicBool::new(false),
        }
    }

    pub fn avatar_path(&self, login: &str) -> PathBuf {
        let safe: String = login.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        self.cfg.data_dir.join("avatars").join(format!("{safe}.png"))
    }

    fn public(&self, a: &StoredAccount) -> GithubAccount {
        // A remembered account without any token (demo world) isn't "expired". While the
        // Keychain waits for the user, don't read it (that would show the macOS prompt).
        let mut keychain = self.cfg.tokens.access(&a.login);
        let dead = if self.cfg.tokens.linux_session() {
            // Linux reads the keyring (bounded) so a locked/missing keyring shows its
            // state; the account stays remembered either way. A keyring that was late at
            // startup is asked again.
            if matches!(keychain, KeychainAccess::Ready | KeychainAccess::NotRemembered) {
                let dead = matches!(self.load(&a.login), Ok(Some(t)) if t.is_dead(unix_now()));
                keychain = self.cfg.tokens.access(&a.login);
                dead
            } else {
                false
            }
        } else {
            keychain == KeychainAccess::Ready && matches!(self.load(&a.login), Ok(Some(t)) if t.is_dead(unix_now()))
        };
        GithubAccount {
            login: a.login.clone(),
            name: a.name.clone(),
            avatar_url: self.avatar_path(&a.login).is_file().then(|| format!("twthumb://avatar/{}", a.login)),
            needs_reconnect: dead || self.expired.load(Ordering::Relaxed),
            id: a.id,
            keychain: (keychain != KeychainAccess::Ready).then_some(keychain),
        }
    }

    fn load(&self, login: &str) -> AppResult<Option<StoredToken>> {
        Ok(self.cfg.tokens.get(login)?.as_deref().and_then(StoredToken::decode))
    }

    fn not_configured() -> AppError {
        AppError::auth(config::NOT_CONFIGURED)
            .with_detail("Set TW_GITHUB_CLIENT_ID and TW_GITHUB_APP_SLUG (see docs/plan/owner-setup.md §2).")
    }

    fn sign_in_expired(&self) -> AppError {
        self.expired.store(true, Ordering::Relaxed);
        AppError::auth(SIGN_IN_EXPIRED)
    }

    /// Remember that GitHub refused the sign-in (UI shows "Reconnect").
    pub(crate) fn note<T>(&self, r: AppResult<T>) -> AppResult<T> {
        if let Err(e) = &r
            && e.kind == ErrorKind::Auth
            && e.message == SIGN_IN_EXPIRED
        {
            self.expired.store(true, Ordering::Relaxed);
        }
        r
    }

    pub(crate) fn api<'a>(&'a self, token: &'a str) -> Api<'a> {
        Api { http: &self.http, base: &self.cfg.endpoints.api, token }
    }

    /// The remembered account (no network). May exist without a token (e.g. demo world).
    pub fn account(&self) -> Option<GithubAccount> {
        self.account.read().expect("account lock").as_ref().map(|a| self.public(a))
    }

    /// Signed in with a stored token (projects get a GitHub backup). An expired sign-in
    /// still counts: the backup then reports "reconnect" instead of silently skipping.
    pub fn is_connected(&self) -> bool {
        let login = self.account.read().expect("account lock").as_ref().map(|a| a.login.clone());
        if self.cfg.demo && login.is_some() {
            return true; // the demo remembers the account but has no token
        }
        login.is_some_and(|l| matches!(self.load(&l), Ok(Some(_))))
    }

    /// The user continued past the Keychain note (or retried after a Deny): read the
    /// sign-in now. Blocks while macOS shows its prompt.
    pub fn allow_keychain(&self) -> AppResult<Option<GithubAccount>> {
        let login = self.account.read().expect("account lock").as_ref().map(|a| a.login.clone());
        if let Some(login) = login {
            self.cfg.tokens.get_now(&login)?;
        }
        Ok(self.account())
    }

    /// A usable access token for the signed-in account (API calls and `git push` as
    /// `x-access-token`). Refreshes first when less than 5 minutes are left.
    pub async fn access_token(&self) -> AppResult<String> {
        self.require().await.map(|(_, t)| t)
    }

    async fn require(&self) -> AppResult<(String, String)> {
        let login = self
            .account
            .read()
            .expect("account lock")
            .as_ref()
            .map(|a| a.login.clone())
            .ok_or_else(|| AppError::auth("Not signed in to GitHub"))?;
        let not_signed_in = || AppError::auth("Not signed in to GitHub");
        let stored = self.load(&login)?.ok_or_else(not_signed_in)?;
        if !stored.needs_refresh(unix_now()) {
            return Ok((login, stored.access_token));
        }
        let _guard = self.refresh_lock.lock().await;
        // Another task may have refreshed while we waited for the lock.
        let stored = self.load(&login)?.ok_or_else(not_signed_in)?;
        let now = unix_now();
        if !stored.needs_refresh(now) {
            return Ok((login, stored.access_token));
        }
        if !stored.can_refresh(now) {
            return if stored.access_valid(now) {
                Ok((login, stored.access_token))
            } else {
                Err(self.sign_in_expired())
            };
        }
        let client_id = self.cfg.client_id.clone().ok_or_else(Self::not_configured)?;
        let refresh_token = stored.refresh_token.clone().unwrap_or_default();
        match device::refresh(&self.http, &self.cfg.endpoints, &client_id, &refresh_token).await {
            Ok(grant) => {
                let mut fresh = grant.into_stored(unix_now());
                if fresh.refresh_token.is_none() && fresh.expires_at.is_some() {
                    // Keep the old refresh token if GitHub didn't rotate it.
                    fresh.refresh_token = stored.refresh_token.clone();
                    fresh.refresh_expires_at = stored.refresh_expires_at;
                }
                self.cfg.tokens.set(&login, &fresh.encode())?;
                self.expired.store(false, Ordering::Relaxed);
                tracing::info!("refreshed the GitHub access token");
                Ok((login, fresh.access_token))
            }
            Err(e) if e.kind == ErrorKind::Auth => {
                tracing::warn!(detail = ?e.detail, "GitHub refused the token refresh");
                Err(self.sign_in_expired())
            }
            // Offline: keep using the old token while it lasts.
            Err(e) if stored.access_valid(now) => {
                tracing::warn!(error = %e, "token refresh failed; using the current token");
                Ok((login, stored.access_token))
            }
            Err(e) => Err(e),
        }
    }

    /// Remember an account without a token (demo world).
    pub fn remember_account(&self, account: StoredAccount) -> AppResult<()> {
        fsutil::write_toml_atomic(&self.cfg.data_dir.join(ACCOUNT_FILE), &account)?;
        *self.account.write().expect("account lock") = Some(account);
        Ok(())
    }

    /// Device flow. `on_code` runs once the code is known (copy to clipboard + open the
    /// browser; returns whether the code was copied). Every state change goes to `on_event`.
    pub async fn sign_in(
        &self,
        on_code: impl FnOnce(&DeviceCode) -> bool + Send,
        on_event: impl Fn(DeviceFlowEvent) + Send + Sync,
    ) -> AppResult<GithubAccount> {
        let result = self.sign_in_inner(on_code, &on_event).await;
        self.sign_in.lock().expect("sign-in lock").take();
        match result {
            Ok(account) => {
                on_event(DeviceFlowEvent::Success { account: account.clone() });
                Ok(account)
            }
            Err(SignInEnd::Expired) => {
                on_event(DeviceFlowEvent::Expired);
                Err(AppError::auth("The code expired. Please try again."))
            }
            Err(SignInEnd::Denied) => {
                on_event(DeviceFlowEvent::Denied);
                Err(AppError::auth("Access was denied on GitHub."))
            }
            Err(SignInEnd::Error(e)) => {
                if e.kind != tw_core::ErrorKind::Cancelled {
                    on_event(DeviceFlowEvent::Failed { message: e.message.clone() });
                }
                Err(e)
            }
        }
    }

    async fn sign_in_inner(
        &self,
        on_code: impl FnOnce(&DeviceCode) -> bool + Send,
        on_event: &(impl Fn(DeviceFlowEvent) + Send + Sync),
    ) -> Result<GithubAccount, SignInEnd> {
        let client_id = self.cfg.client_id.clone().ok_or_else(Self::not_configured)?;
        if self.cfg.app_slug.is_none() {
            return Err(Self::not_configured().into());
        }
        let cancel = CancelToken::default();
        if let Some(prev) = self.sign_in.lock().expect("sign-in lock").replace(cancel.clone()) {
            prev.cancel();
        }
        let flow =
            DeviceFlow { http: &self.http, endpoints: &self.cfg.endpoints, client_id: &client_id, tick: self.cfg.tick };
        let code = flow.request_code().await?;
        if cancel.is_cancelled() {
            return Err(AppError::cancelled().into());
        }
        let public = code.public();
        let copied = on_code(&public);
        on_event(DeviceFlowEvent::Code { code: public, copied });
        on_event(DeviceFlowEvent::Waiting);
        let grant = match flow.poll(&code, &cancel).await? {
            PollOutcome::Token(t) => t,
            PollOutcome::Expired => return Err(SignInEnd::Expired),
            PollOutcome::Denied => return Err(SignInEnd::Denied),
            PollOutcome::Cancelled => return Err(AppError::cancelled().into()),
        };
        let token = grant.into_stored(unix_now());
        let user = self.api(&token.access_token).user().await?;
        // Switching accounts: forget the previous token.
        let previous = self.account.read().expect("account lock").clone();
        if let Some(prev) = previous.filter(|p| p.login != user.login) {
            let _ = self.cfg.tokens.delete(&prev.login);
        }
        self.cfg.tokens.set(&user.login, &token.encode())?;
        self.expired.store(false, Ordering::Relaxed);
        let stored =
            StoredAccount { login: user.login.clone(), name: user.name.clone().filter(|n| !n.is_empty()), id: user.id };
        self.remember_account(stored.clone())?;
        if let Some(url) = &user.avatar_url {
            let sized = if url.contains('?') { format!("{url}&s=96") } else { format!("{url}?s=96") };
            match Api::download(&self.http, &sized).await {
                Ok(bytes) => {
                    let path = self.avatar_path(&user.login);
                    if let Err(e) = fsutil::write_atomic(&path, &bytes) {
                        tracing::warn!("could not cache avatar: {e}");
                    }
                }
                Err(e) => tracing::warn!("could not download avatar: {e}"),
            }
        }
        let account = self.public(&stored);
        tracing::info!(login = %account.login, "signed in to GitHub");
        Ok(account)
    }

    pub fn cancel_sign_in(&self) {
        if let Some(c) = self.sign_in.lock().expect("sign-in lock").take() {
            c.cancel();
        }
    }

    /// Delete the token from the Keychain and forget the account.
    pub fn sign_out(&self) -> AppResult<()> {
        self.cancel_wait();
        self.expired.store(false, Ordering::Relaxed);
        let prev = self.account.write().expect("account lock").take();
        if let Some(a) = prev {
            self.cfg.tokens.delete(&a.login)?;
            let _ = std::fs::remove_file(self.avatar_path(&a.login));
        }
        match std::fs::remove_file(self.cfg.data_dir.join(ACCOUNT_FILE)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        Ok(())
    }

    /// 11F availability check. With a GitHub App token a private repository the app
    /// can't access answers 404 too, so "available" may be wrong; `create_repo` then
    /// reports the conflict.
    pub async fn check_name(&self, name: &str) -> AppResult<NameCheck> {
        if let Err(reason) = validate_repo_name(name) {
            return Ok(NameCheck::Invalid { reason });
        }
        let (login, token) = self.require().await?;
        self.note(self.api(&token).check_name(&login, name).await)
    }

    fn install_url(&self) -> AppResult<String> {
        let slug = self.cfg.app_slug.as_deref().ok_or_else(Self::not_configured)?;
        Ok(self.cfg.endpoints.install_url(slug))
    }

    /// Installations of *our* app the token can see (GitHub only lists those anyway).
    async fn installations(&self, api: &Api<'_>) -> AppResult<Vec<GhInstallation>> {
        let all = self.note(api.installations().await)?;
        let slug = self.cfg.app_slug.as_deref();
        Ok(all.into_iter().filter(|i| i.app_slug.as_deref().is_none_or(|s| Some(s) == slug)).collect())
    }

    fn own<'i>(installs: &'i [GhInstallation], login: &str) -> Option<&'i GhInstallation> {
        installs.iter().find(|i| i.account.as_ref().is_some_and(|a| a.login.eq_ignore_ascii_case(login)))
    }

    /// Where to give the app access to (another) repository: the installation's settings
    /// page when installed on the user's account, else the install page.
    fn access_url_for(&self, installs: &[GhInstallation], login: &str) -> AppResult<String> {
        match Self::own(installs, login) {
            Some(i) => Ok(self.cfg.endpoints.installation_settings_url(i.id)),
            None => self.install_url(),
        }
    }

    /// Settings › Account "Repository access": the page to manage the app's access.
    pub async fn access_url(&self) -> AppResult<String> {
        let (login, token) = self.require().await?;
        let installs = self.installations(&self.api(&token)).await?;
        self.access_url_for(&installs, &login)
    }

    /// Create the thesis repository when the app may (installed on the user's account,
    /// Administration: write), else describe the browser steps (create it on github.com,
    /// give the app access to it). Name taken → `Conflict`.
    pub async fn create_repo(&self, name: &str, private: bool) -> AppResult<RepoSetup> {
        if let Err(reason) = validate_repo_name(name) {
            return Err(AppError::invalid(reason));
        }
        let (login, token) = self.require().await?;
        let api = self.api(&token);
        let installs = self.installations(&api).await?;
        let needs = |access_url: String, installed: bool, repo_exists: bool| RepoSetup::NeedsBrowser {
            owner: login.clone(),
            name: name.to_string(),
            new_repo_url: self.cfg.endpoints.new_repo_url(name, private, REPO_DESCRIPTION),
            access_url,
            installed,
            repo_exists,
        };
        let Some(inst) = Self::own(&installs, &login) else {
            return Ok(needs(self.install_url()?, false, false));
        };
        let manage = self.cfg.endpoints.installation_settings_url(inst.id);
        let created = match self.note(api.create_repo(name, private).await)? {
            Created::NotAllowed => return Ok(needs(manage, true, false)),
            Created::Repo(r) => r,
        };
        // GitHub says apps get access to repos they create; verify, as this is a user token.
        for attempt in 0..3 {
            if attempt > 0 {
                tokio::time::sleep(self.cfg.tick).await;
            }
            if let Some(repo) = self.note(api.get_repo(&created.owner, &created.name).await)? {
                api.set_topic(&repo.owner, &repo.name).await;
                return Ok(RepoSetup::Ready { repo });
            }
        }
        Ok(needs(manage, true, true))
    }

    /// Poll `GET /repos/{login}/{name}` until the token can access the repository (the
    /// user finished the browser steps), `cancel_wait`, or the timeout.
    pub async fn wait_repo_access(&self, name: &str, on_event: impl Fn(RepoAccessEvent)) -> AppResult<RepoInfo> {
        let cancel = CancelToken::default();
        if let Some(prev) = self.wait.lock().expect("wait lock").replace(cancel.clone()) {
            prev.cancel();
        }
        on_event(RepoAccessEvent::Waiting);
        let result = self.wait_inner(name, &cancel).await;
        {
            let mut current = self.wait.lock().expect("wait lock");
            if current.as_ref().is_some_and(|c| c.same(&cancel)) {
                *current = None;
            }
        }
        match &result {
            Ok(repo) => on_event(RepoAccessEvent::Ready { repo: repo.clone() }),
            Err(e) if e.kind == ErrorKind::Cancelled => {}
            Err(e) if e.message == repo_wait_timeout() => on_event(RepoAccessEvent::Timeout),
            Err(e) => on_event(RepoAccessEvent::Failed { message: e.message.clone() }),
        }
        result
    }

    async fn wait_inner(&self, name: &str, cancel: &CancelToken) -> AppResult<RepoInfo> {
        if let Err(reason) = validate_repo_name(name) {
            return Err(AppError::invalid(reason));
        }
        let RepoWait { interval, timeout } = self.cfg.repo_wait;
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            if cancel.is_cancelled() {
                return Err(AppError::cancelled());
            }
            let (login, token) = self.require().await?;
            match self.note(self.api(&token).get_repo(&login, name).await) {
                Ok(Some(repo)) => return Ok(repo),
                Ok(None) => {}
                // Flaky network / rate limit: keep waiting until the deadline.
                Err(e) if e.kind == ErrorKind::Network => tracing::debug!(error = %e, "repo access check failed"),
                Err(e) => return Err(e),
            }
            tokio::select! {
                _ = tokio::time::sleep(interval) => {}
                _ = cancel.cancelled() => return Err(AppError::cancelled()),
            }
            if tokio::time::Instant::now() >= deadline {
                return Err(AppError::network(repo_wait_timeout()));
            }
        }
    }

    pub fn cancel_wait(&self) {
        if let Some(c) = self.wait.lock().expect("wait lock").take() {
            c.cancel();
        }
    }

    /// Repositories Paper Writer can access (all installations the user can see), most
    /// recently updated first, plus where to grant access to another one.
    pub async fn list_repos(&self) -> AppResult<RepoList> {
        let (login, token) = self.require().await?;
        let api = self.api(&token);
        let installs = self.installations(&api).await?;
        let mut repos: Vec<RepoInfo> = Vec::new();
        for inst in &installs {
            for r in self.note(api.installation_repos(inst.id).await)? {
                if !repos.iter().any(|x| x.owner == r.owner && x.name == r.name) {
                    repos.push(r);
                }
            }
        }
        // ISO-8601 timestamps sort lexicographically; unknown last.
        repos.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(RepoList { repos, access_url: self.access_url_for(&installs, &login)? })
    }

    /// The user's own thesis repositories (app-accessible repos + topic search, then a
    /// `thesis.toml` content check), with the manifest text.
    pub async fn own_theses(&self) -> AppResult<Vec<(RepoInfo, String)>> {
        let token = self.access_token().await?;
        let login = self.account().map(|a| a.login).unwrap_or_default();
        let api = self.api(&token);
        let mut candidates = self.list_repos().await?.repos;
        if let Ok(found) = api.topic_repos(&login).await {
            for r in found {
                if !candidates.iter().any(|c| c.owner == r.owner && c.name == r.name) {
                    candidates.push(r);
                }
            }
        }
        let mut out = Vec::new();
        for r in candidates.into_iter().filter(|r| r.owner.eq_ignore_ascii_case(&login)).take(100) {
            let text = api.file_text(&r.owner, &r.name, MANIFEST).await.ok().flatten();
            // Repos without `thesis.toml` still count when GitHub sees a LaTeX project:
            // the app clones them as "needs setup" (Issue 6b).
            let latex = r.language.as_deref().is_some_and(|l| l.eq_ignore_ascii_case("TeX"));
            if text.is_some() || latex {
                out.push((r, text.unwrap_or_default()));
            }
        }
        out.sort_by(|a, b| b.0.updated_at.cmp(&a.0.updated_at));
        Ok(out)
    }

    /// One repository (relink / clone), `None` = not reachable with this sign-in.
    pub async fn repo(&self, owner: &str, name: &str) -> AppResult<Option<RepoInfo>> {
        let token = self.access_token().await?;
        self.note(self.api(&token).get_repo(owner, name).await)
    }
}
