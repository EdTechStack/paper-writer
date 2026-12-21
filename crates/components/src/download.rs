//! Resumable downloads: HTTP `Range` continuation of a `.part` file (kept on
//! cancel/failure so the next attempt resumes), plus `file://` for dev manifests.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::StatusCode;
use reqwest::header::{CONTENT_RANGE, RANGE};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Notify;
use tw_core::product;

use crate::error::{ComponentError, Result};

/// Cooperative cancellation shared between the manager and running downloads.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    flag: Arc<AtomicBool>,
    notify: Arc<Notify>,
}

impl CancelToken {
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
    pub async fn cancelled(&self) {
        loop {
            let notified = self.notify.notified();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }
    pub fn check(&self) -> Result<()> {
        if self.is_cancelled() { Err(ComponentError::Cancelled) } else { Ok(()) }
    }
}

/// The shared HTTP client (one per app, overview §3).
pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(format!("{}/{}", product::BINARY, env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .build()
        .expect("http client")
}

/// Network attempts per download (each resumes the `.part` file).
const ATTEMPTS: u32 = 3;

/// Download `url` into `part`, resuming an existing partial file.
/// `on_progress(bytes_done, total)` is called as data arrives.
pub async fn download(
    client: &reqwest::Client,
    url: &str,
    part: &Path,
    expected_size: Option<u64>,
    cancel: &CancelToken,
    on_progress: &mut (dyn FnMut(u64, u64) + Send),
) -> Result<()> {
    if let Some(parent) = part.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    if let Some(path) = url.strip_prefix("file://") {
        let path = url::Url::parse(url)
            .ok()
            .and_then(|u| u.to_file_path().ok())
            .unwrap_or_else(|| std::path::PathBuf::from(path));
        return copy_file(&path, part, cancel, on_progress).await;
    }
    let mut last_err = ComponentError::Network("no attempt".into());
    for attempt in 0..ATTEMPTS {
        cancel.check()?;
        match http_attempt(client, url, part, expected_size, cancel, on_progress).await {
            Ok(()) => return Ok(()),
            Err(e @ ComponentError::Network(_)) => {
                tracing::warn!(%url, attempt, error = %e, "download attempt failed");
                last_err = e;
                if attempt + 1 < ATTEMPTS {
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_millis(400 * u64::from(attempt + 1))) => {}
                        _ = cancel.cancelled() => return Err(ComponentError::Cancelled),
                    }
                }
            }
            Err(e) => return Err(e),
        }
    }
    Err(last_err)
}

async fn http_attempt(
    client: &reqwest::Client,
    url: &str,
    part: &Path,
    expected_size: Option<u64>,
    cancel: &CancelToken,
    on_progress: &mut (dyn FnMut(u64, u64) + Send),
) -> Result<()> {
    let mut have = tokio::fs::metadata(part).await.map(|m| m.len()).unwrap_or(0);
    if let Some(expected) = expected_size {
        if have == expected && expected > 0 {
            on_progress(have, expected);
            return Ok(());
        }
        if have > expected {
            have = 0;
        }
    }

    let mut req = client.get(url);
    if have > 0 {
        req = req.header(RANGE, format!("bytes={have}-"));
    }
    let resp = tokio::select! {
        r = req.send() => r?,
        _ = cancel.cancelled() => return Err(ComponentError::Cancelled),
    };

    let status = resp.status();
    let append = match status {
        StatusCode::PARTIAL_CONTENT => {
            let start = resp
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.strip_prefix("bytes "))
                .and_then(|v| v.split('-').next())
                .and_then(|v| v.parse::<u64>().ok());
            if start != Some(have) {
                return Err(ComponentError::Network(format!("server resumed at {start:?}, expected {have}")));
            }
            true
        }
        StatusCode::OK => false,
        StatusCode::RANGE_NOT_SATISFIABLE => {
            // Our partial file is complete (or garbage): restart from scratch next attempt.
            if expected_size == Some(have) {
                return Ok(());
            }
            tokio::fs::remove_file(part).await.ok();
            return Err(ComponentError::Network("range not satisfiable; restarting".into()));
        }
        s => return Err(ComponentError::Network(format!("HTTP {}", s.as_u16()))),
    };
    let done_before = if append { have } else { 0 };
    let total = resp.content_length().map(|n| n + done_before).or(expected_size).unwrap_or(0);

    let mut file =
        tokio::fs::OpenOptions::new().create(true).write(true).append(append).truncate(!append).open(part).await?;
    let mut done = done_before;
    on_progress(done, total);
    let mut stream = resp.bytes_stream();
    loop {
        let chunk = tokio::select! {
            c = stream.next() => c,
            _ = cancel.cancelled() => {
                file.flush().await.ok();
                return Err(ComponentError::Cancelled);
            }
        };
        match chunk {
            Some(Ok(bytes)) => {
                file.write_all(&bytes).await?;
                done += bytes.len() as u64;
                on_progress(done, total.max(done));
            }
            Some(Err(e)) => {
                file.flush().await.ok();
                return Err(ComponentError::Network(e.to_string()));
            }
            None => break,
        }
    }
    file.flush().await?;
    file.sync_all().await?;
    if let Some(expected) = expected_size
        && done != expected
    {
        return Err(ComponentError::Network(format!("incomplete download: {done} of {expected} bytes")));
    }
    Ok(())
}

async fn copy_file(
    src: &Path,
    part: &Path,
    cancel: &CancelToken,
    on_progress: &mut (dyn FnMut(u64, u64) + Send),
) -> Result<()> {
    let mut input =
        tokio::fs::File::open(src).await.map_err(|e| ComponentError::Network(format!("{}: {e}", src.display())))?;
    let total = input.metadata().await?.len();
    let mut out = tokio::fs::File::create(part).await?;
    let mut buf = vec![0u8; 512 * 1024];
    let mut done = 0u64;
    on_progress(0, total);
    loop {
        cancel.check()?;
        let n = input.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).await?;
        done += n as u64;
        on_progress(done, total);
    }
    out.flush().await?;
    Ok(())
}

/// Fetch a small resource fully into memory (manifest, signature, extras).
pub async fn fetch_bytes(client: &reqwest::Client, url: &str) -> Result<Vec<u8>> {
    if url.starts_with("file://") {
        let path = url::Url::parse(url)
            .ok()
            .and_then(|u| u.to_file_path().ok())
            .ok_or_else(|| ComponentError::Network(format!("bad file url {url}")))?;
        return tokio::fs::read(&path).await.map_err(|e| ComponentError::Network(format!("{}: {e}", path.display())));
    }
    let resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        return Err(ComponentError::Network(format!("HTTP {} for {url}", resp.status().as_u16())));
    }
    Ok(resp.bytes().await?.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{header, header_exists, method, path};
    use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

    fn payload() -> Vec<u8> {
        (0..200_000u32).map(|i| (i % 251) as u8).collect()
    }

    /// Serves `bytes`, honoring `Range: bytes=N-` with 206 + Content-Range.
    struct RangeResponder(Vec<u8>);

    impl Respond for RangeResponder {
        fn respond(&self, req: &Request) -> ResponseTemplate {
            let total = self.0.len();
            match req.headers.get("range").and_then(|v| v.to_str().ok()) {
                Some(r) => {
                    let start: usize = r.trim_start_matches("bytes=").trim_end_matches('-').parse().unwrap();
                    ResponseTemplate::new(206)
                        .insert_header("Content-Range", format!("bytes {start}-{}/{total}", total - 1))
                        .set_body_bytes(self.0[start..].to_vec())
                }
                None => ResponseTemplate::new(200).set_body_bytes(self.0.clone()),
            }
        }
    }

    #[tokio::test]
    async fn resumes_with_range() {
        let server = MockServer::start().await;
        let data = payload();
        // Exactly one ranged request starting at the partial size must arrive.
        Mock::given(method("GET"))
            .and(path("/engine.tar.zst"))
            .and(header("range", "bytes=50000-"))
            .respond_with(RangeResponder(data.clone()))
            .expect(1)
            .mount(&server)
            .await;

        let dir = tempfile::tempdir().unwrap();
        let part = dir.path().join("engine.part");
        std::fs::write(&part, &data[..50_000]).unwrap();
        let mut seen = Vec::new();
        download(
            &http_client(),
            &format!("{}/engine.tar.zst", server.uri()),
            &part,
            Some(data.len() as u64),
            &CancelToken::default(),
            &mut |done, total| seen.push((done, total)),
        )
        .await
        .unwrap();
        assert_eq!(std::fs::read(&part).unwrap(), data);
        assert_eq!(seen.first(), Some(&(50_000, data.len() as u64)));
        assert_eq!(seen.last(), Some(&(data.len() as u64, data.len() as u64)));
    }

    #[tokio::test]
    async fn server_without_range_support_restarts() {
        let server = MockServer::start().await;
        let data = payload();
        Mock::given(method("GET"))
            .and(header_exists("range"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(data.clone()))
            .mount(&server)
            .await;
        let dir = tempfile::tempdir().unwrap();
        let part = dir.path().join("x.part");
        std::fs::write(&part, b"stale partial bytes").unwrap();
        download(&http_client(), &format!("{}/x", server.uri()), &part, None, &CancelToken::default(), &mut |_, _| {})
            .await
            .unwrap();
        assert_eq!(std::fs::read(&part).unwrap(), data);
    }

    #[tokio::test]
    async fn complete_part_skips_network() {
        let server = MockServer::start().await; // no mocks: any request would 404
        let dir = tempfile::tempdir().unwrap();
        let part = dir.path().join("done.part");
        std::fs::write(&part, b"12345").unwrap();
        download(
            &http_client(),
            &format!("{}/x", server.uri()),
            &part,
            Some(5),
            &CancelToken::default(),
            &mut |_, _| {},
        )
        .await
        .unwrap();
        assert!(server.received_requests().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn offline_is_a_network_error() {
        let dir = tempfile::tempdir().unwrap();
        // Port 9 (discard) on localhost: connection refused.
        let err = download(
            &http_client(),
            "http://127.0.0.1:9/x",
            &dir.path().join("x.part"),
            None,
            &CancelToken::default(),
            &mut |_, _| {},
        )
        .await
        .unwrap_err();
        assert!(matches!(err, ComponentError::Network(_)));
        assert_eq!(err.reason(), "Couldn't download");
    }

    #[tokio::test]
    async fn http_error_status() {
        let server = MockServer::start().await;
        Mock::given(method("GET")).respond_with(ResponseTemplate::new(500)).mount(&server).await;
        let dir = tempfile::tempdir().unwrap();
        let err = download(
            &http_client(),
            &format!("{}/x", server.uri()),
            &dir.path().join("x.part"),
            None,
            &CancelToken::default(),
            &mut |_, _| {},
        )
        .await
        .unwrap_err();
        assert!(matches!(err, ComponentError::Network(_)));
    }

    #[tokio::test]
    async fn cancel_keeps_partial_file() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(payload()).set_delay(Duration::from_secs(5)))
            .mount(&server)
            .await;
        let dir = tempfile::tempdir().unwrap();
        let cancel = CancelToken::default();
        let c2 = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            c2.cancel();
        });
        let err = download(
            &http_client(),
            &format!("{}/x", server.uri()),
            &dir.path().join("x.part"),
            None,
            &cancel,
            &mut |_, _| {},
        )
        .await
        .unwrap_err();
        assert_eq!(err, ComponentError::Cancelled);
    }

    #[tokio::test]
    async fn file_urls_for_dev_manifests() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src.bin");
        std::fs::write(&src, b"dev bytes").unwrap();
        let url = url::Url::from_file_path(&src).unwrap().to_string();
        let part = dir.path().join("dst.part");
        download(&http_client(), &url, &part, None, &CancelToken::default(), &mut |_, _| {}).await.unwrap();
        assert_eq!(std::fs::read(&part).unwrap(), b"dev bytes");
        assert_eq!(fetch_bytes(&http_client(), &url).await.unwrap(), b"dev bytes");
    }
}
