//! Repository setup with a GitHub App user token: create when installed, else the
//! browser steps; wait for access; list the repositories the app can access.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::*;
use github::{RepoAccessEvent, RepoSetup, repo_wait_timeout};
use serde_json::json;
use tw_core::ErrorKind;
use wiremock::matchers::{body_string_contains, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const SETTINGS_URL: &str = "https://github.com/settings/installations/42";
const INSTALL_URL: &str = "https://github.com/apps/paper-writer/installations/new";
const NEW_PRIVATE: &str = "https://github.com/new?owner=%40me&name=masters-thesis&visibility=private&description=Thesis+%E2%80%94+created+with+Paper+Writer";

async fn mock_get_repo(server: &MockServer, name: &str, status: u16, times: Option<u64>, priority: u8) {
    let body =
        if status == 200 { repo_json(name, true, "2026-11-05T10:00:00Z") } else { json!({"message": "Not Found"}) };
    let mut m = Mock::given(method("GET"))
        .and(path(format!("/repos/{LOGIN}/{name}")))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .with_priority(priority);
    if let Some(n) = times {
        m = m.up_to_n_times(n);
    }
    m.mount(server).await;
}

async fn mock_create(server: &MockServer, status: u16, body: serde_json::Value) {
    Mock::given(method("POST"))
        .and(path("/user/repos"))
        .and(body_string_contains("\"auto_init\":false"))
        .and(body_string_contains("Thesis — created with Paper Writer"))
        .and(body_string_contains("\"private\":true"))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(server)
        .await;
}

#[tokio::test]
async fn installed_and_accessible_is_ready_with_topic() {
    let h = harness(Some("test-client")).await;
    signed_in(&h).await;
    mock_installations(&h.server, true).await;
    mock_create(&h.server, 201, repo_json("masters-thesis", true, "2026-11-05T10:00:00Z")).await;
    mock_get_repo(&h.server, "masters-thesis", 200, None, 1).await;
    Mock::given(method("PUT"))
        .and(path("/repos/lenahoffmann/masters-thesis/topics"))
        .and(body_string_contains("paper-writer"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"names": ["paper-writer"]})))
        .expect(1)
        .mount(&h.server)
        .await;
    let RepoSetup::Ready { repo } = h.service.create_repo("masters-thesis", true).await.unwrap() else {
        panic!("expected ready")
    };
    assert_eq!(repo.owner, LOGIN);
    assert!(repo.private);
    assert_eq!(repo.clone_url, "https://github.com/lenahoffmann/masters-thesis.git");
}

#[tokio::test]
async fn installed_but_not_allowed_needs_browser() {
    let h = harness(Some("test-client")).await;
    signed_in(&h).await;
    mock_installations(&h.server, true).await;
    mock_create(
        &h.server,
        403,
        json!({"message": "Resource not accessible by integration", "documentation_url": "https://docs.github.com/rest"}),
    )
    .await;
    let setup = h.service.create_repo("masters-thesis", true).await.unwrap();
    assert_eq!(
        setup,
        RepoSetup::NeedsBrowser {
            owner: LOGIN.into(),
            name: "masters-thesis".into(),
            new_repo_url: NEW_PRIVATE.into(),
            access_url: SETTINGS_URL.into(),
            installed: true,
            repo_exists: false,
        }
    );
}

#[tokio::test]
async fn created_but_not_accessible_needs_access_only() {
    let h = harness(Some("test-client")).await;
    signed_in(&h).await;
    mock_installations(&h.server, true).await;
    mock_create(&h.server, 201, repo_json("masters-thesis", true, "2026-11-05T10:00:00Z")).await;
    mock_get_repo(&h.server, "masters-thesis", 404, None, 1).await;
    let RepoSetup::NeedsBrowser { access_url, installed, repo_exists, .. } =
        h.service.create_repo("masters-thesis", true).await.unwrap()
    else {
        panic!("expected needs-browser")
    };
    assert_eq!(access_url, SETTINGS_URL);
    assert!(installed && repo_exists);
    assert!(requests_to(&h.server, "/repos/lenahoffmann/masters-thesis/topics").await.is_empty());
}

#[tokio::test]
async fn not_installed_needs_browser_with_encoded_urls() {
    let h = harness(Some("test-client")).await;
    signed_in(&h).await;
    mock_installations(&h.server, false).await;
    let setup = h.service.create_repo("masters-thesis", false).await.unwrap();
    assert_eq!(
        setup,
        RepoSetup::NeedsBrowser {
            owner: LOGIN.into(),
            name: "masters-thesis".into(),
            new_repo_url: NEW_PRIVATE.replace("visibility=private", "visibility=public"),
            access_url: INSTALL_URL.into(),
            installed: false,
            repo_exists: false,
        }
    );
    assert!(requests_to(&h.server, "/user/repos").await.is_empty(), "no create attempt without the app");
    // Serialized for the UI as `status: "needs-browser"`.
    assert_eq!(serde_json::to_value(&setup).unwrap()["status"], "needs-browser");
}

#[tokio::test]
async fn installation_on_another_account_does_not_count() {
    let h = harness(Some("test-client")).await;
    signed_in(&h).await;
    Mock::given(method("GET"))
        .and(path("/user/installations"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"total_count": 1, "installations": [
            { "id": 7, "app_slug": SLUG, "account": {"login": "uni-lab"}, "repository_selection": "selected" }
        ]})))
        .mount(&h.server)
        .await;
    let RepoSetup::NeedsBrowser { installed, access_url, .. } =
        h.service.create_repo("masters-thesis", true).await.unwrap()
    else {
        panic!("expected needs-browser")
    };
    assert!(!installed);
    assert_eq!(access_url, INSTALL_URL);
}

#[tokio::test]
async fn name_taken_is_conflict() {
    let h = harness(Some("test-client")).await;
    signed_in(&h).await;
    mock_installations(&h.server, true).await;
    mock_create(
        &h.server,
        422,
        json!({
            "message": "Repository creation failed.",
            "errors": [{"resource": "Repository", "code": "custom", "field": "name", "message": "name already exists on this account"}]
        }),
    )
    .await;
    let err = h.service.create_repo("masters-thesis", true).await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Conflict);
}

#[tokio::test]
async fn invalid_name_and_signed_out() {
    let h = harness(Some("test-client")).await;
    assert_eq!(h.service.create_repo("ok-name", true).await.unwrap_err().kind, ErrorKind::Auth);
    signed_in(&h).await;
    assert_eq!(h.service.create_repo("my thesis", true).await.unwrap_err().kind, ErrorKind::Invalid);
}

type Events = Arc<Mutex<Vec<RepoAccessEvent>>>;

fn recorder() -> (Events, impl Fn(RepoAccessEvent) + Send + Sync + 'static) {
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
async fn wait_repo_access_resolves_once_accessible() {
    let h = harness(Some("test-client")).await;
    signed_in(&h).await;
    mock_get_repo(&h.server, "masters-thesis", 404, Some(2), 1).await;
    mock_get_repo(&h.server, "masters-thesis", 200, None, 10).await;
    let (events, on_event) = recorder();
    let repo = h.service.wait_repo_access("masters-thesis", on_event).await.unwrap();
    assert_eq!(repo.name, "masters-thesis");
    assert_eq!(states(&events), ["waiting", "ready"]);
    assert_eq!(requests_to(&h.server, "/repos/lenahoffmann/masters-thesis").await.len(), 3);
}

#[tokio::test]
async fn wait_repo_access_cancel_stops_polling() {
    let h = harness(Some("test-client")).await;
    signed_in(&h).await;
    mock_get_repo(&h.server, "masters-thesis", 404, None, 1).await;
    let (events, on_event) = recorder();
    let svc = h.service.clone();
    let task = tokio::spawn(async move { svc.wait_repo_access("masters-thesis", on_event).await });
    tokio::time::sleep(TICK * 8).await;
    h.service.cancel_wait();
    let err = tokio::time::timeout(Duration::from_secs(2), task).await.unwrap().unwrap().unwrap_err();
    assert_eq!(err.kind, ErrorKind::Cancelled);
    assert_eq!(states(&events), ["waiting"], "no terminal event on cancel");
    let before = h.server.received_requests().await.unwrap().len();
    assert!(before >= 2, "polled while waiting ({before})");
    tokio::time::sleep(TICK * 8).await;
    assert_eq!(h.server.received_requests().await.unwrap().len(), before);
}

#[tokio::test]
async fn wait_repo_access_times_out() {
    let h = harness_with(Some("test-client"), |c| c.repo_wait.timeout = TICK * 10).await;
    signed_in(&h).await;
    mock_get_repo(&h.server, "masters-thesis", 404, None, 1).await;
    let (events, on_event) = recorder();
    let err = h.service.wait_repo_access("masters-thesis", on_event).await.unwrap_err();
    assert_eq!(err.message, repo_wait_timeout());
    assert_eq!(states(&events), ["waiting", "timeout"]);
}

#[tokio::test]
async fn wait_repo_access_fails_on_expired_sign_in() {
    let h = harness(Some("test-client")).await;
    signed_in(&h).await;
    Mock::given(method("GET"))
        .and(path("/repos/lenahoffmann/masters-thesis"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({"message": "Bad credentials"})))
        .mount(&h.server)
        .await;
    let (events, on_event) = recorder();
    let err = h.service.wait_repo_access("masters-thesis", on_event).await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Auth);
    assert_eq!(states(&events), ["waiting", "failed"]);
}

#[tokio::test]
async fn list_repos_via_installations() {
    let h = harness(Some("test-client")).await;
    signed_in(&h).await;
    Mock::given(method("GET"))
        .and(path("/user/installations"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"total_count": 2, "installations": [
            { "id": 42, "app_slug": SLUG, "account": {"login": LOGIN}, "repository_selection": "selected" },
            { "id": 7, "app_slug": SLUG, "account": {"login": "uni-lab"}, "repository_selection": "selected" },
        ]})))
        .mount(&h.server)
        .await;
    Mock::given(method("GET"))
        .and(path("/user/installations/42/repositories"))
        .and(query_param("per_page", "100"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"total_count": 2, "repositories": [
            repo_json("old-notes", false, "2025-01-01T00:00:00Z"),
            repo_json("masters-thesis", true, "2026-11-05T10:00:00Z"),
        ]})))
        .mount(&h.server)
        .await;
    let mut lab = repo_json("lab-thesis", true, "2026-06-01T00:00:00Z");
    lab["owner"]["login"] = json!("uni-lab");
    Mock::given(method("GET"))
        .and(path("/user/installations/7/repositories"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"total_count": 1, "repositories": [lab]})))
        .mount(&h.server)
        .await;
    let list = h.service.list_repos().await.unwrap();
    let names: Vec<_> = list.repos.iter().map(|r| format!("{}/{}", r.owner, r.name)).collect();
    assert_eq!(names, ["lenahoffmann/masters-thesis", "uni-lab/lab-thesis", "lenahoffmann/old-notes"]);
    assert_eq!(list.access_url, SETTINGS_URL);
    assert_eq!(h.service.access_url().await.unwrap(), SETTINGS_URL);
}

#[tokio::test]
async fn list_repos_without_installation_offers_install() {
    let h = harness(Some("test-client")).await;
    signed_in(&h).await;
    mock_installations(&h.server, false).await;
    let list = h.service.list_repos().await.unwrap();
    assert!(list.repos.is_empty());
    assert_eq!(list.access_url, INSTALL_URL);
}
