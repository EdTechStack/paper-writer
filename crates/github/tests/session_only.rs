//! L4: with no keyring, sign-in still works for this session and the token is
//! never written anywhere under data, config, cache or state.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::TICK;
use github::{
    Endpoints, GithubConfig, GithubService, KeychainAccess, KeychainStore, RefusingKeyring, RepoWait, TokenStore,
};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn files_under(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            files_under(&p, out);
        } else {
            out.push(p);
        }
    }
}

#[tokio::test]
async fn sign_in_without_keyring_never_writes_the_token_to_disk() {
    let server = MockServer::start().await;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let data = root.join("data");
    let config = root.join("config");
    let cache = root.join("cache");
    let state = root.join("state");
    for d in [&data, &config, &cache, &state] {
        std::fs::create_dir_all(d).unwrap();
    }

    Mock::given(method("POST"))
        .and(path("/login/device/code"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "device_code": "dev-123",
            "user_code": "WDJB-MJHT",
            "verification_uri": "https://github.com/login/device",
            "expires_in": 900,
            "interval": 1,
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/login/oauth/access_token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "gho_secret_session_token",
            "token_type": "bearer",
            "scope": "",
            "expires_in": 28800,
            "refresh_token": "ghr_secret_refresh_token",
            "refresh_token_expires_in": 15897600,
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/user"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "login": "lenahoffmann",
            "name": "Lena Hoffmann",
            "avatar_url": format!("{}/avatar.png", server.uri()),
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/avatar.png"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"\x89PNG fake".to_vec()))
        .mount(&server)
        .await;

    // No keyring: the production Linux store with a refusing backend keeps the token in memory only.
    let tokens: Arc<dyn TokenStore> =
        Arc::new(KeychainStore::with_backend(&data, Arc::new(RefusingKeyring::missing())));
    let cfg = GithubConfig {
        endpoints: Endpoints::single(&server.uri()),
        client_id: Some("test-client".into()),
        app_slug: Some("paper-writer".into()),
        tokens: tokens.clone(),
        data_dir: data.clone(),
        tick: TICK,
        repo_wait: RepoWait { interval: TICK * 3, timeout: Duration::from_secs(5) },
        demo: false,
    };
    let service = GithubService::new(cfg);
    let account = service.sign_in(|_| true, |_| {}).await.unwrap();
    assert_eq!(account.login, "lenahoffmann");
    assert!(service.is_connected());
    assert_eq!(service.access_token().await.unwrap(), "gho_secret_session_token");
    assert!(tokens.get("lenahoffmann").unwrap().is_some(), "token is kept in memory");
    assert_eq!(account.keychain, Some(KeychainAccess::SessionMissing));

    // The secret must not appear in any file the app wrote (nor anywhere in the four roots).
    let mut files = Vec::new();
    for d in [&data, &config, &cache, &state] {
        files_under(d, &mut files);
    }
    assert!(files.iter().any(|p| p.ends_with("github.toml")), "account remembered: {files:?}");
    for file in files {
        let bytes = std::fs::read(&file).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("gho_secret_session_token"), "access token leaked to {}", file.display());
        assert!(!text.contains("ghr_secret_refresh_token"), "refresh token leaked to {}", file.display());
    }
}
