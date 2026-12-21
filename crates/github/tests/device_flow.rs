//! Device-flow state machine + REST calls against a mocked GitHub (wiremock).

mod common;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::*;
use github::{DeviceFlowEvent, GithubService, NameCheck, TokenStore};
use serde_json::json;
use tw_core::ErrorKind;
use wiremock::matchers::{body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn mock_code(server: &MockServer, interval: u64, expires_in: u64) {
    Mock::given(method("POST"))
        .and(path("/login/device/code"))
        .and(header("accept", "application/json"))
        .and(body_string_contains("client_id=test-client"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "device_code": "dev-123",
            "user_code": "WDJB-MJHT",
            "verification_uri": "https://github.com/login/device",
            "expires_in": expires_in,
            "interval": interval,
        })))
        .mount(server)
        .await;
}

async fn mock_token_once(server: &MockServer, body: serde_json::Value, priority: u8) {
    Mock::given(method("POST"))
        .and(path("/login/oauth/access_token"))
        .and(body_string_contains("device_code=dev-123"))
        .and(body_string_contains("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .up_to_n_times(1)
        .with_priority(priority)
        .mount(server)
        .await;
}

async fn mock_token_always(server: &MockServer, body: serde_json::Value) {
    Mock::given(method("POST"))
        .and(path("/login/oauth/access_token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .with_priority(10)
        .mount(server)
        .await;
}

async fn mock_user(server: &MockServer) {
    let avatar = format!("{}/avatar.png", server.uri());
    Mock::given(method("GET"))
        .and(path("/user"))
        .and(header("authorization", "Bearer gho_token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "login": "lenahoffmann", "name": "Lena Hoffmann", "avatar_url": avatar,
        })))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/avatar.png"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"\x89PNG fake".to_vec()))
        .mount(server)
        .await;
}

type Events = Arc<Mutex<Vec<DeviceFlowEvent>>>;

fn recorder() -> (Events, impl Fn(DeviceFlowEvent) + Send + Sync + 'static) {
    let events: Events = Arc::default();
    let e2 = events.clone();
    (events, move |ev| e2.lock().unwrap().push(ev))
}

fn states(events: &Events) -> Vec<String> {
    events
        .lock()
        .unwrap()
        .iter()
        .map(|e| serde_json::to_value(e).unwrap()["state"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn success_stores_token_account_and_avatar() {
    let h = harness(Some("test-client")).await;
    mock_code(&h.server, 1, 900).await;
    mock_token_once(&h.server, json!({"error": "authorization_pending"}), 1).await;
    mock_token_always(
        &h.server,
        json!({
            "access_token": "gho_token", "token_type": "bearer", "scope": "",
            "expires_in": 28800, "refresh_token": "ghr_refresh", "refresh_token_expires_in": 15897600,
        }),
    )
    .await;
    mock_user(&h.server).await;

    let (events, on_event) = recorder();
    let mut shown = None;
    let account = h
        .service
        .sign_in(
            |code| {
                shown = Some(code.user_code.clone());
                true
            },
            on_event,
        )
        .await
        .unwrap();
    assert_eq!(shown.as_deref(), Some("WDJB-MJHT"));
    assert_eq!(account.login, "lenahoffmann");
    assert_eq!(account.name.as_deref(), Some("Lena Hoffmann"));
    assert_eq!(account.avatar_url.as_deref(), Some("twthumb://avatar/lenahoffmann"));
    assert!(h.service.avatar_path("lenahoffmann").is_file());
    assert_eq!(states(&events), ["code", "waiting", "success"]);
    // GitHub App: no scope is requested (permissions come from the app).
    let code_req = &requests_to(&h.server, "/login/device/code").await[0];
    assert!(!String::from_utf8_lossy(&code_req.body).contains("scope"), "no scope parameter");
    let t = stored(&h).expect("token stored as JSON");
    assert_eq!(t.access_token, "gho_token");
    assert_eq!(t.refresh_token.as_deref(), Some("ghr_refresh"));
    let n = now();
    assert!((n + 28790..=n + 28800).contains(&t.expires_at.unwrap()), "{:?}", t.expires_at);
    assert!(t.refresh_expires_at.unwrap() > n + 15_000_000);
    assert!(h.service.is_connected());
    assert!(!account.needs_reconnect);
    assert_eq!(h.service.account().unwrap().login, "lenahoffmann");

    // A new service instance remembers the account (github.toml), token still in the store.
    let again = GithubService::new(config(&h.server, h.tokens.clone(), h.tmp.path(), Some("test-client")));
    assert_eq!(again.account().unwrap().login, "lenahoffmann");

    // Sign out deletes the token and forgets the account.
    h.service.sign_out().unwrap();
    assert!(h.service.account().is_none());
    assert_eq!(h.tokens.get("lenahoffmann").unwrap(), None);
    assert!(!h.service.avatar_path("lenahoffmann").exists());
}

#[tokio::test]
async fn slow_down_increases_interval() {
    let h = harness(Some("test-client")).await;
    mock_code(&h.server, 1, 900).await;
    // First poll: slow down to 6 "seconds". Then success.
    mock_token_once(&h.server, json!({"error": "slow_down", "interval": 6}), 1).await;
    mock_token_always(&h.server, json!({"access_token": "gho_token"})).await;
    mock_user(&h.server).await;

    let (events, on_event) = recorder();
    let t = Instant::now();
    h.service.sign_in(|_| false, on_event).await.unwrap();
    let elapsed = t.elapsed();
    // 1 tick before the first poll, then 6 ticks before the second.
    assert!(elapsed >= TICK * 7, "polled too fast: {elapsed:?}");
    let polls = h
        .server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path() == "/login/oauth/access_token")
        .count();
    assert_eq!(polls, 2);
    assert_eq!(states(&events).last().map(String::as_str), Some("success"));
}

#[tokio::test]
async fn slow_down_without_interval_adds_five() {
    let h = harness(Some("test-client")).await;
    mock_code(&h.server, 1, 900).await;
    mock_token_once(&h.server, json!({"error": "slow_down"}), 1).await;
    mock_token_always(&h.server, json!({"access_token": "gho_token"})).await;
    mock_user(&h.server).await;
    let (_events, on_event) = recorder();
    let t = Instant::now();
    h.service.sign_in(|_| false, on_event).await.unwrap();
    assert!(t.elapsed() >= TICK * 7, "{:?}", t.elapsed());
}

#[tokio::test]
async fn expired_token_from_server() {
    let h = harness(Some("test-client")).await;
    mock_code(&h.server, 1, 900).await;
    mock_token_always(&h.server, json!({"error": "expired_token"})).await;
    let (events, on_event) = recorder();
    let err = h.service.sign_in(|_| true, on_event).await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Auth);
    assert!(err.message.contains("expired"), "{err:?}");
    assert_eq!(states(&events), ["code", "waiting", "expired"]);
    assert!(h.service.account().is_none());
}

#[tokio::test]
async fn expires_locally_after_expires_in() {
    let h = harness(Some("test-client")).await;
    mock_code(&h.server, 1, 3).await;
    mock_token_always(&h.server, json!({"error": "authorization_pending"})).await;
    let (events, on_event) = recorder();
    let err = h.service.sign_in(|_| true, on_event).await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Auth);
    assert_eq!(states(&events).last().map(String::as_str), Some("expired"));
}

#[tokio::test]
async fn access_denied() {
    let h = harness(Some("test-client")).await;
    mock_code(&h.server, 1, 900).await;
    mock_token_once(&h.server, json!({"error": "authorization_pending"}), 1).await;
    mock_token_always(&h.server, json!({"error": "access_denied", "error_description": "The user denied"})).await;
    let (events, on_event) = recorder();
    let err = h.service.sign_in(|_| true, on_event).await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Auth);
    assert!(err.message.contains("denied"));
    assert_eq!(states(&events), ["code", "waiting", "denied"]);
    assert_eq!(h.tokens.get("lenahoffmann").unwrap(), None);
}

#[tokio::test]
async fn cancel_stops_polling() {
    let h = harness(Some("test-client")).await;
    mock_code(&h.server, 1, 900).await;
    mock_token_always(&h.server, json!({"error": "authorization_pending"})).await;
    let (events, on_event) = recorder();
    let svc = h.service.clone();
    let task = tokio::spawn(async move { svc.sign_in(|_| true, on_event).await });
    tokio::time::sleep(TICK * 5).await;
    h.service.cancel_sign_in();
    let err = tokio::time::timeout(Duration::from_secs(2), task).await.unwrap().unwrap().unwrap_err();
    assert_eq!(err.kind, ErrorKind::Cancelled);
    assert_eq!(states(&events), ["code", "waiting"], "no failure event on cancel");
    // No more polling after cancel.
    let before = h.server.received_requests().await.unwrap().len();
    tokio::time::sleep(TICK * 5).await;
    assert_eq!(h.server.received_requests().await.unwrap().len(), before);
}

#[tokio::test]
async fn not_configured_is_a_friendly_auth_error() {
    let h = harness(None).await;
    let (events, on_event) = recorder();
    let err = h.service.sign_in(|_| true, on_event).await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Auth);
    assert_eq!(err.message, "GitHub isn't configured yet");
    assert_eq!(states(&events), ["failed"]);
    assert!(h.server.received_requests().await.unwrap().is_empty(), "no network call");
}

#[tokio::test]
async fn missing_app_slug_is_not_configured() {
    let h = harness_with(Some("test-client"), |c| c.app_slug = None).await;
    let (_events, on_event) = recorder();
    let err = h.service.sign_in(|_| true, on_event).await.unwrap_err();
    assert_eq!(err.message, "GitHub isn't configured yet");
    assert!(h.server.received_requests().await.unwrap().is_empty(), "no network call");
}

#[tokio::test]
async fn check_name() {
    let h = harness(Some("test-client")).await;
    signed_in(&h).await;
    Mock::given(method("GET"))
        .and(path("/repos/lenahoffmann/masters-thesis"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"name": "masters-thesis"})))
        .mount(&h.server)
        .await;
    Mock::given(method("GET"))
        .and(path("/repos/lenahoffmann/new-thesis"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({"message": "Not Found"})))
        .mount(&h.server)
        .await;
    assert_eq!(h.service.check_name("masters-thesis").await.unwrap(), NameCheck::Taken);
    assert_eq!(h.service.check_name("new-thesis").await.unwrap(), NameCheck::Available);
    assert!(matches!(h.service.check_name("my thesis").await.unwrap(), NameCheck::Invalid { .. }));
    assert!(matches!(h.service.check_name("x.git").await.unwrap(), NameCheck::Invalid { .. }));
}

#[tokio::test]
async fn check_name_requires_sign_in() {
    let h = harness(Some("test-client")).await;
    assert_eq!(h.service.check_name("ok-name").await.unwrap_err().kind, ErrorKind::Auth);
}
