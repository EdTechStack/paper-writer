//! Shared wiremock harness for the GitHub integration tests.
#![allow(dead_code)]

use std::sync::Arc;
use std::time::Duration;

use github::{Endpoints, GithubConfig, GithubService, MemoryStore, RepoWait, StoredAccount, StoredToken, TokenStore};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

pub const TICK: Duration = Duration::from_millis(10);
pub const SLUG: &str = "paper-writer";
pub const LOGIN: &str = "lenahoffmann";

pub struct Harness {
    pub server: MockServer,
    pub service: Arc<GithubService>,
    pub tokens: Arc<MemoryStore>,
    pub tmp: tempfile::TempDir,
}

pub fn config(
    server: &MockServer,
    tokens: Arc<MemoryStore>,
    dir: &std::path::Path,
    client_id: Option<&str>,
) -> GithubConfig {
    GithubConfig {
        endpoints: Endpoints::single(&server.uri()),
        client_id: client_id.map(str::to_string),
        app_slug: Some(SLUG.into()),
        tokens,
        data_dir: dir.to_path_buf(),
        tick: TICK,
        repo_wait: RepoWait { interval: TICK * 3, timeout: Duration::from_secs(5) },
        demo: false,
    }
}

pub async fn harness(client_id: Option<&str>) -> Harness {
    harness_with(client_id, |_| {}).await
}

pub async fn harness_with(client_id: Option<&str>, tweak: impl FnOnce(&mut GithubConfig)) -> Harness {
    let server = MockServer::start().await;
    let tmp = tempfile::tempdir().unwrap();
    let tokens = Arc::new(MemoryStore::default());
    let mut cfg = config(&server, tokens.clone(), tmp.path(), client_id);
    tweak(&mut cfg);
    let service = Arc::new(GithubService::new(cfg));
    Harness { server, service, tokens, tmp }
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

/// Signed in with a plain (non-expiring) token, as written by earlier builds.
pub async fn signed_in(h: &Harness) {
    h.tokens.set(LOGIN, "gho_token").unwrap();
    h.service.remember_account(StoredAccount { login: LOGIN.into(), name: None, id: None }).unwrap();
}

/// Signed in with an expiring GitHub App token.
pub fn signed_in_with(h: &Harness, token: StoredToken) {
    h.tokens.set(LOGIN, &token.encode()).unwrap();
    h.service.remember_account(StoredAccount { login: LOGIN.into(), name: None, id: None }).unwrap();
}

pub fn stored(h: &Harness) -> Option<StoredToken> {
    h.tokens.get(LOGIN).unwrap().as_deref().and_then(StoredToken::decode)
}

pub fn repo_json(name: &str, private: bool, updated: &str) -> serde_json::Value {
    json!({
        "name": name, "owner": {"login": LOGIN}, "private": private,
        "clone_url": format!("https://github.com/{LOGIN}/{name}.git"),
        "html_url": format!("https://github.com/{LOGIN}/{name}"), "updated_at": updated,
    })
}

/// `GET /user/installations`: the app installed on Lena's account (id 42), or nothing.
pub async fn mock_installations(server: &MockServer, installed: bool) {
    let list = if installed {
        json!([{ "id": 42, "app_slug": SLUG, "account": {"login": LOGIN}, "repository_selection": "selected" }])
    } else {
        json!([])
    };
    Mock::given(method("GET"))
        .and(path("/user/installations"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"total_count": 0, "installations": list})))
        .mount(server)
        .await;
}

pub async fn requests_to(server: &MockServer, p: &str) -> Vec<wiremock::Request> {
    server.received_requests().await.unwrap().into_iter().filter(|r| r.url.path() == p).collect()
}
