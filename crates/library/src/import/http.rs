//! The one HTTP client of the resolvers (§2.2 step 3, §13): 8 s timeout, 2 retries with
//! backoff, at most 2 concurrent requests per host, `Retry-After` respected, successful
//! responses cached for 30 days in `<cache>/http` (404s for a day).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio::sync::Semaphore;
use tw_core::product;

#[derive(Debug, Clone)]
pub struct HttpConfig {
    pub user_agent: String,
    /// Per request (connect + body).
    pub timeout: Duration,
    /// Extra attempts after the first (network errors, 429, 5xx).
    pub retries: u32,
    /// Concurrent requests per host.
    pub per_host: usize,
    /// `<data>/cache/http`; `None` = no response cache.
    pub cache_dir: Option<PathBuf>,
    pub cache_ttl: Duration,
    /// First retry delay (doubled per attempt).
    pub backoff: Duration,
    /// Longer `Retry-After` values fail the request instead of waiting.
    pub max_retry_after: Duration,
}

impl HttpConfig {
    /// Production values; `mailto` puts the user's email into the user agent (Crossref's
    /// "polite pool") only when they entered one in Settings.
    pub fn new(cache_dir: Option<PathBuf>, mailto: Option<&str>) -> HttpConfig {
        let version = env!("CARGO_PKG_VERSION");
        let user_agent = match mailto.map(str::trim).filter(|m| !m.is_empty()) {
            Some(m) => format!("{}/{version} (mailto:{m})", product::BINARY),
            None => format!("{}/{version}", product::BINARY),
        };
        HttpConfig {
            user_agent,
            timeout: Duration::from_secs(8),
            retries: 2,
            per_host: 2,
            cache_dir,
            cache_ttl: Duration::from_secs(30 * 24 * 3600),
            backoff: Duration::from_millis(400),
            max_retry_after: Duration::from_secs(20),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpError {
    /// No connection / DNS / timeout: the item goes to the offline queue.
    Offline(String),
    /// Final HTTP status (404 = not found; 429 after retries = rate limited).
    Status(u16),
    /// Download larger than allowed.
    TooLarge,
    /// Local disk or body decoding problem.
    Other(String),
}

impl HttpError {
    pub fn is_offline(&self) -> bool {
        matches!(self, HttpError::Offline(_))
    }
    pub fn is_not_found(&self) -> bool {
        matches!(self, HttpError::Status(404 | 410))
    }
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HttpError::Offline(m) => write!(f, "offline: {m}"),
            HttpError::Status(s) => write!(f, "HTTP {s}"),
            HttpError::TooLarge => write!(f, "download too large"),
            HttpError::Other(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for HttpError {}

#[derive(Serialize, Deserialize)]
struct CacheEntry {
    url: String,
    /// Unix seconds.
    fetched: u64,
    status: u16,
    body: String,
}

/// Negative (404) responses are cached this long.
const NOT_FOUND_TTL: Duration = Duration::from_secs(24 * 3600);

pub struct Http {
    client: reqwest::Client,
    cfg: HttpConfig,
    hosts: Mutex<HashMap<String, Arc<Semaphore>>>,
}

impl Http {
    pub fn new(cfg: HttpConfig) -> Http {
        let client = reqwest::Client::builder()
            .user_agent(cfg.user_agent.clone())
            .timeout(cfg.timeout)
            .connect_timeout(cfg.timeout)
            .build()
            .expect("reqwest client");
        Http { client, cfg, hosts: Mutex::new(HashMap::new()) }
    }

    pub fn config(&self) -> &HttpConfig {
        &self.cfg
    }

    fn host_gate(&self, url: &str) -> Arc<Semaphore> {
        let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
        self.hosts
            .lock()
            .expect("hosts lock")
            .entry(host)
            .or_insert_with(|| Arc::new(Semaphore::new(self.cfg.per_host.max(1))))
            .clone()
    }

    fn cache_path(&self, url: &str) -> Option<PathBuf> {
        let dir = self.cfg.cache_dir.as_ref()?;
        let h = hex::encode(&Sha256::digest(url.as_bytes())[..16]);
        Some(dir.join(&h[..2]).join(format!("{h}.json")))
    }

    fn cached(&self, url: &str) -> Option<Result<String, HttpError>> {
        let path = self.cache_path(url)?;
        let entry: CacheEntry = serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?;
        if entry.url != url {
            return None;
        }
        let ttl = if entry.status == 200 { self.cfg.cache_ttl } else { NOT_FOUND_TTL };
        if now_secs().saturating_sub(entry.fetched) > ttl.as_secs() {
            return None;
        }
        Some(if entry.status == 200 { Ok(entry.body) } else { Err(HttpError::Status(entry.status)) })
    }

    fn store(&self, url: &str, status: u16, body: &str) {
        let Some(path) = self.cache_path(url) else { return };
        let entry = CacheEntry { url: url.to_string(), fetched: now_secs(), status, body: body.to_string() };
        let Ok(bytes) = serde_json::to_vec(&entry) else { return };
        if let Err(e) = tw_core::fsutil::write_atomic(&path, &bytes) {
            tracing::debug!(error = %e, "http cache write failed");
        }
    }

    /// GET a text body (cached). `accept` is sent as the `Accept` header.
    pub async fn get_text(&self, url: &str, accept: &str) -> Result<String, HttpError> {
        if let Some(hit) = self.cached(url) {
            return hit;
        }
        let gate = self.host_gate(url);
        let resp = self.send(&gate, url, accept).await;
        match resp {
            Ok(r) => {
                let body = r.text().await.map_err(net_error)?;
                self.store(url, 200, &body);
                Ok(body)
            }
            Err(HttpError::Status(s @ (404 | 410))) => {
                self.store(url, s, "");
                Err(HttpError::Status(s))
            }
            Err(e) => Err(e),
        }
    }

    pub async fn get_json(&self, url: &str) -> Result<serde_json::Value, HttpError> {
        let text = self.get_text(url, "application/json").await?;
        serde_json::from_str(&text).map_err(|e| HttpError::Other(format!("bad JSON: {e}")))
    }

    /// Stream `url` into `dest` (not cached). Fails with [`HttpError::TooLarge`] past `max_bytes`.
    pub async fn download(&self, url: &str, dest: &Path, max_bytes: u64) -> Result<u64, HttpError> {
        let gate = self.host_gate(url);
        let mut resp = self.send(&gate, url, "application/pdf,*/*").await?;
        if resp.content_length().is_some_and(|n| n > max_bytes) {
            return Err(HttpError::TooLarge);
        }
        if let Some(dir) = dest.parent() {
            tokio::fs::create_dir_all(dir).await.map_err(|e| HttpError::Other(e.to_string()))?;
        }
        let mut file = tokio::fs::File::create(dest).await.map_err(|e| HttpError::Other(e.to_string()))?;
        let mut total = 0u64;
        while let Some(chunk) = resp.chunk().await.map_err(net_error)? {
            total += chunk.len() as u64;
            if total > max_bytes {
                drop(file);
                let _ = tokio::fs::remove_file(dest).await;
                return Err(HttpError::TooLarge);
            }
            file.write_all(&chunk).await.map_err(|e| HttpError::Other(e.to_string()))?;
        }
        file.flush().await.map_err(|e| HttpError::Other(e.to_string()))?;
        Ok(total)
    }

    /// One request with retries; holds a per-host permit for each attempt.
    async fn send(&self, gate: &Semaphore, url: &str, accept: &str) -> Result<reqwest::Response, HttpError> {
        let mut attempt = 0u32;
        loop {
            let result = {
                let _permit = gate.acquire().await.map_err(|_| HttpError::Other("closed".into()))?;
                self.client.get(url).header(reqwest::header::ACCEPT, accept).send().await
            };
            let delay = match result {
                Ok(r) if r.status().is_success() => return Ok(r),
                Ok(r) => {
                    let status = r.status().as_u16();
                    let retryable = status == 429 || status >= 500;
                    if !retryable || attempt >= self.cfg.retries {
                        return Err(HttpError::Status(status));
                    }
                    match retry_after(r.headers()) {
                        Some(d) if d > self.cfg.max_retry_after => return Err(HttpError::Status(status)),
                        Some(d) => d,
                        None => self.cfg.backoff * 2u32.pow(attempt),
                    }
                }
                Err(e) => {
                    if attempt >= self.cfg.retries {
                        return Err(net_error(e));
                    }
                    self.cfg.backoff * 2u32.pow(attempt)
                }
            };
            attempt += 1;
            tracing::debug!(url, attempt, ?delay, "retrying request");
            tokio::time::sleep(delay).await;
        }
    }
}

fn net_error(e: reqwest::Error) -> HttpError {
    if e.is_connect() || e.is_timeout() || e.is_request() || e.is_body() {
        HttpError::Offline(e.to_string())
    } else {
        HttpError::Other(e.to_string())
    }
}

/// `Retry-After: 3` or an HTTP date.
fn retry_after(h: &reqwest::header::HeaderMap) -> Option<Duration> {
    let v = h.get(reqwest::header::RETRY_AFTER)?.to_str().ok()?.trim();
    if let Ok(secs) = v.parse::<u64>() {
        return Some(Duration::from_secs(secs));
    }
    let at = chrono::DateTime::parse_from_rfc2822(v).ok()?;
    let secs = (at.timestamp() - chrono::Utc::now().timestamp()).max(0) as u64;
    Some(Duration::from_secs(secs))
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Percent-encode a path segment that may contain `/` (DOIs keep their slashes).
pub fn encode_path(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Encode a query parameter value.
pub fn encode_query(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn cfg(cache: Option<PathBuf>) -> HttpConfig {
        HttpConfig {
            timeout: Duration::from_millis(800),
            backoff: Duration::from_millis(10),
            max_retry_after: Duration::from_secs(2),
            ..HttpConfig::new(cache, None)
        }
    }

    #[tokio::test]
    async fn retries_then_succeeds_and_caches() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/x"))
            .respond_with(ResponseTemplate::new(503))
            .up_to_n_times(2)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/x"))
            .respond_with(ResponseTemplate::new(200).set_body_string("ok"))
            .mount(&server)
            .await;
        let dir = tempfile::tempdir().unwrap();
        let http = Http::new(cfg(Some(dir.path().to_path_buf())));
        let url = format!("{}/x", server.uri());
        assert_eq!(http.get_text(&url, "*/*").await.unwrap(), "ok");
        assert_eq!(server.received_requests().await.unwrap().len(), 3);
        // Second call comes from the cache.
        assert_eq!(http.get_text(&url, "*/*").await.unwrap(), "ok");
        assert_eq!(server.received_requests().await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn gives_up_after_two_retries_and_caches_404() {
        let server = MockServer::start().await;
        Mock::given(path("/busy")).respond_with(ResponseTemplate::new(500)).mount(&server).await;
        Mock::given(path("/gone")).respond_with(ResponseTemplate::new(404)).mount(&server).await;
        let dir = tempfile::tempdir().unwrap();
        let http = Http::new(cfg(Some(dir.path().to_path_buf())));
        assert_eq!(http.get_text(&format!("{}/busy", server.uri()), "*/*").await, Err(HttpError::Status(500)));
        assert_eq!(server.received_requests().await.unwrap().len(), 3);
        let gone = format!("{}/gone", server.uri());
        assert!(http.get_text(&gone, "*/*").await.unwrap_err().is_not_found());
        assert!(http.get_text(&gone, "*/*").await.unwrap_err().is_not_found());
        assert_eq!(server.received_requests().await.unwrap().len(), 4);
    }

    #[tokio::test]
    async fn respects_retry_after() {
        let server = MockServer::start().await;
        Mock::given(path("/rl"))
            .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "1"))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(path("/rl")).respond_with(ResponseTemplate::new(200).set_body_string("{}")).mount(&server).await;
        Mock::given(path("/long"))
            .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "3600"))
            .mount(&server)
            .await;
        let http = Http::new(cfg(None));
        let t = Instant::now();
        assert!(http.get_json(&format!("{}/rl", server.uri())).await.is_ok());
        assert!(t.elapsed() >= Duration::from_millis(950), "waited {:?}", t.elapsed());
        // A Retry-After beyond the limit fails right away (S2 without a key).
        let t = Instant::now();
        assert_eq!(http.get_text(&format!("{}/long", server.uri()), "*/*").await, Err(HttpError::Status(429)));
        assert!(t.elapsed() < Duration::from_millis(500));
    }

    #[tokio::test]
    async fn at_most_two_requests_per_host() {
        let server = MockServer::start().await;
        Mock::given(path("/slow"))
            .respond_with(ResponseTemplate::new(200).set_body_string("x").set_delay(Duration::from_millis(200)))
            .mount(&server)
            .await;
        let http = Arc::new(Http::new(cfg(None)));
        let t = Instant::now();
        let mut tasks = Vec::new();
        for i in 0..4 {
            let http = http.clone();
            let url = format!("{}/slow?i={i}", server.uri());
            tasks.push(tokio::spawn(async move { http.get_text(&url, "*/*").await }));
        }
        for t in tasks {
            t.await.unwrap().unwrap();
        }
        // 4 requests, 2 at a time, 200 ms each → ≥ 400 ms.
        assert!(t.elapsed() >= Duration::from_millis(390), "{:?}", t.elapsed());
    }

    #[tokio::test]
    async fn offline_is_detected() {
        // Nothing listens on this port.
        let http = Http::new(cfg(None));
        let err = http.get_text("http://127.0.0.1:9/x", "*/*").await.unwrap_err();
        assert!(err.is_offline(), "{err:?}");
    }

    #[tokio::test]
    async fn download_limits_size() {
        let server = MockServer::start().await;
        Mock::given(path("/a.pdf"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![b'x'; 2048]))
            .mount(&server)
            .await;
        let dir = tempfile::tempdir().unwrap();
        let http = Http::new(cfg(None));
        let dest = dir.path().join("a.pdf");
        assert_eq!(http.download(&format!("{}/a.pdf", server.uri()), &dest, 4096).await.unwrap(), 2048);
        assert_eq!(http.download(&format!("{}/a.pdf", server.uri()), &dest, 1000).await, Err(HttpError::TooLarge));
    }

    #[test]
    fn encodes() {
        assert_eq!(encode_path("10.1016/S0140-6736(20)30183-5"), "10.1016/S0140-6736%2820%2930183-5");
        assert_eq!(encode_query("Gadget: a b"), "Gadget%3A+a+b");
    }
}
