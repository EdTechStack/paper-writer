//! Expiring GitHub App user tokens: transparent refresh (no client secret), expiry → reconnect.

mod common;

use common::*;
use github::{NameCheck, SIGN_IN_EXPIRED, StoredToken};
use serde_json::json;
use tw_core::ErrorKind;
use wiremock::matchers::{body_string_contains, header, method, path};
use wiremock::{Mock, ResponseTemplate};

fn expiring(access: &str, expires_in: i64, refresh_expires_in: i64) -> StoredToken {
    StoredToken {
        access_token: access.into(),
        refresh_token: Some("ghr_old".into()),
        expires_at: Some(now() + expires_in),
        refresh_expires_at: Some(now() + refresh_expires_in),
    }
}

async fn mock_repo_404(h: &Harness, token: &str) {
    Mock::given(method("GET"))
        .and(path("/repos/lenahoffmann/new-thesis"))
        .and(header("authorization", format!("Bearer {token}").as_str()))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({"message": "Not Found"})))
        .mount(&h.server)
        .await;
}

#[tokio::test]
async fn refreshes_shortly_before_expiry_without_client_secret() {
    let h = harness(Some("test-client")).await;
    signed_in_with(&h, expiring("ghu_old", 60, 1_000_000));
    Mock::given(method("POST"))
        .and(path("/login/oauth/access_token"))
        .and(header("accept", "application/json"))
        .and(body_string_contains("client_id=test-client"))
        .and(body_string_contains("grant_type=refresh_token"))
        .and(body_string_contains("refresh_token=ghr_old"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "ghu_new", "expires_in": 28800,
            "refresh_token": "ghr_new", "refresh_token_expires_in": 15897600,
            "token_type": "bearer", "scope": "",
        })))
        .expect(1)
        .mount(&h.server)
        .await;
    mock_repo_404(&h, "ghu_new").await;

    // Two concurrent uses: one refresh (refresh tokens are single-use).
    let (a, b) = tokio::join!(h.service.check_name("new-thesis"), h.service.check_name("new-thesis"));
    assert_eq!(a.unwrap(), NameCheck::Available);
    assert_eq!(b.unwrap(), NameCheck::Available);

    let refreshes = requests_to(&h.server, "/login/oauth/access_token").await;
    assert_eq!(refreshes.len(), 1);
    let body = String::from_utf8_lossy(&refreshes[0].body).to_string();
    assert!(!body.contains("client_secret"), "no client secret is sent: {body}");

    let t = stored(&h).unwrap();
    assert_eq!(t.access_token, "ghu_new");
    assert_eq!(t.refresh_token.as_deref(), Some("ghr_new"));
    assert!(t.expires_at.unwrap() > now() + 28_000);
    assert_eq!(h.service.access_token().await.unwrap(), "ghu_new", "no second refresh");
    assert!(!h.service.account().unwrap().needs_reconnect);
}

#[tokio::test]
async fn valid_token_is_used_as_is() {
    let h = harness(Some("test-client")).await;
    signed_in_with(&h, expiring("ghu_valid", 3_600, 1_000_000));
    mock_repo_404(&h, "ghu_valid").await;
    assert_eq!(h.service.check_name("new-thesis").await.unwrap(), NameCheck::Available);
    assert!(requests_to(&h.server, "/login/oauth/access_token").await.is_empty());
}

#[tokio::test]
async fn plain_legacy_token_never_refreshes() {
    let h = harness(Some("test-client")).await;
    signed_in(&h).await;
    assert_eq!(h.service.access_token().await.unwrap(), "gho_token");
    assert!(h.server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn expired_refresh_token_asks_to_reconnect() {
    let h = harness(Some("test-client")).await;
    signed_in_with(&h, expiring("ghu_old", -10, -5));
    assert!(h.service.account().unwrap().needs_reconnect, "known dead before any call");
    let err = h.service.check_name("new-thesis").await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Auth);
    assert_eq!(err.message, SIGN_IN_EXPIRED);
    assert!(h.server.received_requests().await.unwrap().is_empty(), "no refresh attempt");
    // Still "connected" (a token is stored), so a new project's backup reports the problem.
    assert!(h.service.is_connected());
}

#[tokio::test]
async fn refused_refresh_asks_to_reconnect() {
    let h = harness(Some("test-client")).await;
    signed_in_with(&h, expiring("ghu_old", -10, 1_000_000));
    Mock::given(method("POST"))
        .and(path("/login/oauth/access_token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "error": "bad_refresh_token", "error_description": "The refresh token passed is incorrect or expired.",
        })))
        .mount(&h.server)
        .await;
    assert!(!h.service.account().unwrap().needs_reconnect);
    let err = h.service.access_token().await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Auth);
    assert_eq!(err.message, SIGN_IN_EXPIRED);
    assert!(h.service.account().unwrap().needs_reconnect);
}

#[tokio::test]
async fn unauthorized_api_answer_marks_reconnect() {
    let h = harness(Some("test-client")).await;
    signed_in(&h).await;
    Mock::given(method("GET"))
        .and(path("/repos/lenahoffmann/new-thesis"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({"message": "Bad credentials"})))
        .mount(&h.server)
        .await;
    let err = h.service.check_name("new-thesis").await.unwrap_err();
    assert_eq!(err.message, SIGN_IN_EXPIRED);
    assert!(h.service.account().unwrap().needs_reconnect);
    h.service.sign_out().unwrap();
    assert!(h.service.account().is_none());
}

/// Signed in before the token store moved (rc.3–rc.5): the account is remembered but
/// its token isn't in the new place. Settings must say "Reconnect", backups wait.
#[tokio::test]
async fn a_remembered_account_without_a_token_needs_reconnect() {
    let h = harness(Some("test-client")).await;
    h.service.remember_account(github::StoredAccount { login: LOGIN.into(), name: None, id: None }).unwrap();
    assert!(h.service.account().unwrap().needs_reconnect);
    assert!(!h.service.is_connected());
}
