//! Minimal GitHub REST client: `/user`, repos, topics, name checks, app installations.
//!
//! All calls use a GitHub App *user access token*: it can only reach what both the user
//! and the app installation can reach (the repositories the user selected).

use reqwest::{Method, RequestBuilder, Response, StatusCode};
use serde::Deserialize;
use serde_json::json;
use tw_core::{AppError, AppResult, product};
use url::Url;

use crate::model::{NameCheck, RepoInfo};

pub const REPO_DESCRIPTION: &str = "Thesis — created with Paper Writer";
/// Topics that mark our repositories: the current one, and the pre-rename one
/// that existing backups still carry.
pub const TOPICS: [&str; 2] = [product::GITHUB_TOPIC, product::LEGACY_GITHUB_TOPIC];
/// The file that marks a Paper Writer project.
pub const MANIFEST: &str = "thesis.toml";
/// Message of every `Auth` error caused by an expired or revoked sign-in.
pub const SIGN_IN_EXPIRED: &str = "Your GitHub sign-in expired — reconnect";
/// GitHub's 403 body when the app (installation) lacks access or permission.
const NOT_ACCESSIBLE: &str = "Resource not accessible by integration";

#[derive(Debug, Clone, Deserialize)]
pub struct GhUser {
    #[serde(default)]
    pub id: Option<u64>,
    pub login: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GhOwner {
    pub login: String,
}

/// An installation of the Paper Writer app the user can see (`GET /user/installations`).
#[derive(Debug, Clone, Deserialize)]
pub struct GhInstallation {
    pub id: u64,
    #[serde(default)]
    pub app_slug: Option<String>,
    #[serde(default)]
    pub account: Option<GhOwner>,
    /// `all` | `selected`
    #[serde(default)]
    pub repository_selection: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GhInstallations {
    installations: Vec<GhInstallation>,
}

#[derive(Debug, Deserialize)]
struct GhInstallationRepos {
    repositories: Vec<GhRepo>,
}

#[derive(Debug, Deserialize)]
struct GhSearch {
    items: Vec<GhRepo>,
}

/// `POST /user/repos` result.
#[derive(Debug, Clone, PartialEq)]
pub enum Created {
    Repo(RepoInfo),
    /// 403 "Resource not accessible by integration": the installation may not create repos.
    NotAllowed,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GhRepo {
    name: String,
    owner: GhOwner,
    private: bool,
    clone_url: String,
    html_url: String,
    updated_at: Option<String>,
    #[serde(default)]
    language: Option<String>,
}

impl From<GhRepo> for RepoInfo {
    fn from(r: GhRepo) -> Self {
        RepoInfo {
            owner: r.owner.login,
            name: r.name,
            private: r.private,
            clone_url: r.clone_url,
            html_url: r.html_url,
            updated_at: r.updated_at,
            language: r.language,
        }
    }
}

pub struct Api<'a> {
    pub http: &'a reqwest::Client,
    pub base: &'a Url,
    pub token: &'a str,
}

/// GitHub repository naming rules: 1–100 chars of `A–Z a–z 0–9 . _ -`, not `.`/`..`,
/// not ending in `.git`.
pub fn validate_repo_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Enter a repository name".into());
    }
    if name.len() > 100 {
        return Err("Use at most 100 characters".into());
    }
    if let Some(c) = name.chars().find(|c| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))) {
        return Err(format!("“{c}” isn't allowed. Use letters, numbers, - _ and ."));
    }
    if name == "." || name == ".." {
        return Err("This name is reserved".into());
    }
    if name.to_ascii_lowercase().ends_with(".git") {
        return Err("Names can't end in .git".into());
    }
    Ok(())
}

impl Api<'_> {
    pub(crate) fn req(&self, method: Method, path: &str) -> AppResult<RequestBuilder> {
        let url = self.base.join(path).map_err(|e| AppError::internal(e.to_string()))?;
        Ok(self
            .http
            .request(method, url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .bearer_auth(self.token))
    }

    pub(crate) async fn send(rb: RequestBuilder) -> AppResult<Response> {
        rb.send().await.map_err(|e| AppError::network("Couldn't reach GitHub").with_detail(e.to_string()))
    }

    pub(crate) async fn ok(resp: Response) -> AppResult<Response> {
        let status = resp.status();
        if status.is_success() {
            return Ok(resp);
        }
        let body = resp.text().await.unwrap_or_default();
        Err(match status {
            StatusCode::UNAUTHORIZED => AppError::auth(SIGN_IN_EXPIRED).with_detail(body),
            StatusCode::FORBIDDEN if body.contains(NOT_ACCESSIBLE) => {
                AppError::invalid("Paper Writer doesn't have access to this on GitHub").with_detail(body)
            }
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
                AppError::network("GitHub is limiting requests right now. Try again in a minute.").with_detail(body)
            }
            StatusCode::NOT_FOUND => AppError::not_found("Not found on GitHub").with_detail(body),
            StatusCode::UNPROCESSABLE_ENTITY if body.contains("already exists") => {
                AppError::conflict("Name already taken").with_detail(body)
            }
            StatusCode::UNPROCESSABLE_ENTITY => AppError::invalid("GitHub rejected the request").with_detail(body),
            _ => AppError::network(format!("GitHub error ({status})")).with_detail(body),
        })
    }

    pub(crate) async fn json<T: serde::de::DeserializeOwned>(resp: Response) -> AppResult<T> {
        resp.json()
            .await
            .map_err(|e| AppError::network("GitHub sent an unexpected response").with_detail(e.to_string()))
    }

    pub(crate) async fn get_json<T: serde::de::DeserializeOwned>(&self, path: &str) -> AppResult<T> {
        Self::json(Self::ok(Self::send(self.req(Method::GET, path)?).await?).await?).await
    }

    pub async fn user(&self) -> AppResult<GhUser> {
        Self::json(Self::ok(Self::send(self.req(Method::GET, "user")?).await?).await?).await
    }

    /// `GET /repos/{owner}/{name}`: 404 = available.
    ///
    /// Caveat (GitHub App tokens): a private repository the app can't access also answers
    /// 404, so "available" can be wrong. Creating the repository then reports the conflict.
    pub async fn check_name(&self, owner: &str, name: &str) -> AppResult<NameCheck> {
        if let Err(reason) = validate_repo_name(name) {
            return Ok(NameCheck::Invalid { reason });
        }
        let resp = Self::send(self.req(Method::GET, &format!("repos/{owner}/{name}"))?).await?;
        match resp.status() {
            StatusCode::NOT_FOUND => Ok(NameCheck::Available),
            s if s.is_success() => Ok(NameCheck::Taken),
            _ => Self::ok(resp).await.map(|_| NameCheck::Taken),
        }
    }

    /// `GET /repos/{owner}/{name}` with this token: `None` = not found *or* not accessible.
    pub async fn get_repo(&self, owner: &str, name: &str) -> AppResult<Option<RepoInfo>> {
        let resp = Self::send(self.req(Method::GET, &format!("repos/{owner}/{name}"))?).await?;
        if resp.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        Ok(Some(Self::json::<GhRepo>(Self::ok(resp).await?).await?.into()))
    }

    /// `POST /user/repos` (`auto_init: false`, our description). Name taken → `Conflict`.
    pub async fn create_repo(&self, name: &str, private: bool) -> AppResult<Created> {
        if let Err(reason) = validate_repo_name(name) {
            return Err(AppError::invalid(reason));
        }
        let body = json!({
            "name": name,
            "private": private,
            "auto_init": false,
            "description": REPO_DESCRIPTION,
        });
        let resp = Self::send(self.req(Method::POST, "user/repos")?.json(&body)).await?;
        if resp.status() == StatusCode::FORBIDDEN {
            let text = resp.text().await.unwrap_or_default();
            if text.contains(NOT_ACCESSIBLE) {
                return Ok(Created::NotAllowed);
            }
            return Err(
                AppError::network("GitHub is limiting requests right now. Try again in a minute.").with_detail(text)
            );
        }
        Ok(Created::Repo(Self::json::<GhRepo>(Self::ok(resp).await?).await?.into()))
    }

    /// Topic `paper-writer` (best effort; failures are only logged).
    pub async fn set_topic(&self, owner: &str, name: &str) {
        let Ok(rb) = self.req(Method::PUT, &format!("repos/{owner}/{name}/topics")) else { return };
        match Self::send(rb.json(&json!({ "names": [product::GITHUB_TOPIC] }))).await.map(|r| r.status()) {
            Ok(s) if s.is_success() => {}
            other => tracing::warn!(?other, "could not set repository topic"),
        }
    }

    /// Installations of the Paper Writer app this user can see (`GET /user/installations`).
    pub async fn installations(&self) -> AppResult<Vec<GhInstallation>> {
        let resp = Self::send(self.req(Method::GET, "user/installations?per_page=100")?).await?;
        Ok(Self::json::<GhInstallations>(Self::ok(resp).await?).await?.installations)
    }

    /// Repositories of one installation the user can access (max 500).
    pub async fn installation_repos(&self, installation_id: u64) -> AppResult<Vec<RepoInfo>> {
        let mut out = Vec::new();
        for page in 1..=5 {
            let path = format!("user/installations/{installation_id}/repositories?per_page=100&page={page}");
            let batch: GhInstallationRepos =
                Self::json(Self::ok(Self::send(self.req(Method::GET, &path)?).await?).await?).await?;
            let n = batch.repositories.len();
            out.extend(batch.repositories.into_iter().map(RepoInfo::from));
            if n < 100 {
                break;
            }
        }
        Ok(out)
    }

    /// Repositories of `login` with the current or the pre-rename topic (search
    /// API; best effort, duplicates by repository merged).
    pub async fn topic_repos(&self, login: &str) -> AppResult<Vec<RepoInfo>> {
        let mut out: Vec<RepoInfo> = Vec::new();
        for topic in TOPICS {
            let path = format!("search/repositories?q=topic:{topic}+user:{login}&per_page=100");
            let res: GhSearch = self.get_json(&path).await?;
            for repo in res.items {
                let repo = RepoInfo::from(repo);
                if !out
                    .iter()
                    .any(|r| r.owner.eq_ignore_ascii_case(&repo.owner) && r.name.eq_ignore_ascii_case(&repo.name))
                {
                    out.push(repo);
                }
            }
        }
        Ok(out)
    }

    /// Raw text of a file on the default branch; `None` = no such file (or no access).
    pub async fn file_text(&self, owner: &str, name: &str, path: &str) -> AppResult<Option<String>> {
        let url = self
            .base
            .join(&format!("repos/{owner}/{name}/contents/{path}"))
            .map_err(|e| AppError::internal(e.to_string()))?;
        let rb = self
            .http
            .get(url)
            .header("Accept", "application/vnd.github.raw+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .bearer_auth(self.token);
        let resp = Self::send(rb).await?;
        if resp.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let resp = Self::ok(resp).await?;
        resp.text()
            .await
            .map(Some)
            .map_err(|e| AppError::network("GitHub sent an unexpected response").with_detail(e.to_string()))
    }

    /// Download an avatar image (no auth header needed, but harmless for github hosts).
    pub async fn download(http: &reqwest::Client, url: &str) -> AppResult<Vec<u8>> {
        let resp = http.get(url).send().await.map_err(|e| AppError::network(e.to_string()))?;
        let resp = Self::ok(resp).await?;
        Ok(resp.bytes().await.map_err(|e| AppError::network(e.to_string()))?.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repo_language_flows_through_for_latex_listing() {
        let repo: GhRepo = serde_json::from_value(serde_json::json!({
            "name": "seminar-thesis",
            "owner": { "login": "lena" },
            "private": false,
            "clone_url": "https://github.com/lena/seminar-thesis.git",
            "html_url": "https://github.com/lena/seminar-thesis",
            "language": "TeX",
        }))
        .unwrap();
        assert_eq!(RepoInfo::from(repo).language.as_deref(), Some("TeX"));
    }

    #[test]
    fn repo_name_rules() {
        assert!(validate_repo_name("masters-thesis").is_ok());
        assert!(validate_repo_name("Thesis_2027.v2").is_ok());
        assert!(validate_repo_name("").is_err());
        assert!(validate_repo_name("my thesis").is_err());
        assert!(validate_repo_name("thesis/branch").is_err());
        assert!(validate_repo_name("münster").is_err());
        assert!(validate_repo_name(".").is_err());
        assert!(validate_repo_name("..").is_err());
        assert!(validate_repo_name("x.git").is_err());
        assert!(validate_repo_name(&"a".repeat(101)).is_err());
    }

    #[test]
    fn topic_search_finds_old_and_new_backups() {
        assert!(TOPICS.contains(&product::GITHUB_TOPIC));
        assert!(TOPICS.contains(&product::LEGACY_GITHUB_TOPIC));
        assert_eq!(REPO_DESCRIPTION, "Thesis — created with Paper Writer");
    }
}
