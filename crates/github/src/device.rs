//! OAuth Device Flow state machine (RFC 8628 as implemented by GitHub for GitHub Apps):
//! request a code, then poll for the token honoring `interval`, `slow_down`,
//! `expired_token`, `access_denied`, and cancellation. Plus the refresh-token grant
//! (no client secret is needed for tokens that came from the device flow).
//!
//! No `scope` is sent: a GitHub App's permissions come from the app configuration.

use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use tokio::sync::watch;
use tw_core::{AppError, AppResult};

use crate::config::Endpoints;
use crate::model::DeviceCode;
use crate::token::TokenGrant;

/// Seconds GitHub adds to the polling interval on `slow_down` (if it doesn't send a new one).
pub const SLOW_DOWN_STEP: u64 = 5;
const MAX_CONSECUTIVE_NETWORK_ERRORS: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DeviceCodeResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}

impl DeviceCodeResponse {
    pub fn public(&self) -> DeviceCode {
        DeviceCode {
            user_code: self.user_code.clone(),
            verification_uri: self.verification_uri.clone(),
            expires_in: self.expires_in as u32,
            interval: self.interval as u32,
        }
    }
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: Option<String>,
    expires_in: Option<i64>,
    refresh_token: Option<String>,
    refresh_token_expires_in: Option<i64>,
    error: Option<String>,
    error_description: Option<String>,
    interval: Option<u64>,
}

impl TokenResponse {
    fn grant(&mut self) -> Option<TokenGrant> {
        let access_token = self.access_token.take().filter(|t| !t.is_empty())?;
        Some(TokenGrant {
            access_token,
            expires_in: self.expires_in,
            refresh_token: self.refresh_token.take(),
            refresh_token_expires_in: self.refresh_token_expires_in,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PollOutcome {
    Token(TokenGrant),
    Expired,
    Denied,
    Cancelled,
}

/// Cancels a running poll (the "Cancel" button in the device-code sheet).
#[derive(Debug, Clone)]
pub struct CancelToken(Arc<watch::Sender<bool>>);

impl Default for CancelToken {
    fn default() -> Self {
        Self(Arc::new(watch::channel(false).0))
    }
}

impl CancelToken {
    pub fn cancel(&self) {
        self.0.send_replace(true);
    }
    /// Same token (clones share state)?
    pub fn same(&self, other: &CancelToken) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub fn is_cancelled(&self) -> bool {
        *self.0.borrow()
    }
    pub async fn cancelled(&self) {
        let mut rx = self.0.subscribe();
        let _ = rx.wait_for(|c| *c).await;
    }
}

/// One device-flow attempt. `tick` is the length of one protocol "second"
/// (1 s in production; milliseconds in tests).
pub struct DeviceFlow<'a> {
    pub http: &'a reqwest::Client,
    pub endpoints: &'a Endpoints,
    pub client_id: &'a str,
    pub tick: Duration,
}

impl DeviceFlow<'_> {
    pub async fn request_code(&self) -> AppResult<DeviceCodeResponse> {
        let url = self.endpoints.web.join("login/device/code").map_err(|e| AppError::internal(e.to_string()))?;
        let resp = self
            .http
            .post(url)
            .header("Accept", "application/json")
            .form(&[("client_id", self.client_id)])
            .send()
            .await
            .map_err(|e| AppError::network("Couldn't reach GitHub").with_detail(e.to_string()))?;
        let status = resp.status();
        let body =
            resp.text().await.map_err(|e| AppError::network("Couldn't reach GitHub").with_detail(e.to_string()))?;
        if !status.is_success() {
            return Err(AppError::auth("GitHub refused the sign-in request").with_detail(format!("{status}: {body}")));
        }
        if let Ok(err) = serde_json::from_str::<TokenResponse>(&body)
            && let Some(code) = err.error
        {
            let msg = match code.as_str() {
                "device_flow_disabled" => "Device sign-in is disabled for this GitHub app",
                "incorrect_client_credentials" => "GitHub isn't configured correctly (unknown client id)",
                _ => "GitHub refused the sign-in request",
            };
            return Err(AppError::auth(msg).with_detail(err.error_description.unwrap_or(code)));
        }
        serde_json::from_str(&body)
            .map_err(|e| AppError::network("GitHub sent an unexpected response").with_detail(e.to_string()))
    }

    /// Poll until the user authorizes, denies, the code expires, or `cancel` fires.
    pub async fn poll(&self, code: &DeviceCodeResponse, cancel: &CancelToken) -> AppResult<PollOutcome> {
        let url = self.endpoints.web.join("login/oauth/access_token").map_err(|e| AppError::internal(e.to_string()))?;
        let mut interval = code.interval.max(1);
        let deadline = tokio::time::Instant::now() + self.tick * code.expires_in as u32;
        let mut network_errors = 0;
        loop {
            if cancel.is_cancelled() {
                return Ok(PollOutcome::Cancelled);
            }
            tokio::select! {
                _ = tokio::time::sleep(self.tick * interval as u32) => {}
                _ = cancel.cancelled() => return Ok(PollOutcome::Cancelled),
            }
            if tokio::time::Instant::now() >= deadline {
                return Ok(PollOutcome::Expired);
            }
            let sent = self
                .http
                .post(url.clone())
                .header("Accept", "application/json")
                .form(&[
                    ("client_id", self.client_id),
                    ("device_code", code.device_code.as_str()),
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ])
                .send()
                .await;
            let mut resp: TokenResponse = match sent {
                Ok(r) => match r.json().await {
                    Ok(t) => t,
                    Err(e) => {
                        return Err(AppError::network("GitHub sent an unexpected response").with_detail(e.to_string()));
                    }
                },
                Err(e) => {
                    network_errors += 1;
                    if network_errors >= MAX_CONSECUTIVE_NETWORK_ERRORS {
                        return Err(AppError::network("Lost the connection to GitHub").with_detail(e.to_string()));
                    }
                    continue;
                }
            };
            network_errors = 0;
            if resp.error.is_none()
                && let Some(grant) = resp.grant()
            {
                return Ok(PollOutcome::Token(grant));
            }
            match resp.error.as_deref() {
                Some("authorization_pending") => {}
                Some("slow_down") => interval = resp.interval.unwrap_or(interval + SLOW_DOWN_STEP),
                Some("expired_token") => return Ok(PollOutcome::Expired),
                Some("access_denied") => return Ok(PollOutcome::Denied),
                other => {
                    return Err(AppError::auth("GitHub sign-in failed")
                        .with_detail(resp.error_description.or(other.map(str::to_string)).unwrap_or_default()));
                }
            }
        }
    }
}

/// Exchange a refresh token for a new token pair (`grant_type=refresh_token`).
/// GitHub doesn't require the client secret for tokens issued through the device flow,
/// so none is sent. Any refusal (`bad_refresh_token`, …) is an `Auth` error.
pub async fn refresh(
    http: &reqwest::Client,
    endpoints: &Endpoints,
    client_id: &str,
    refresh_token: &str,
) -> AppResult<TokenGrant> {
    let url = endpoints.web.join("login/oauth/access_token").map_err(|e| AppError::internal(e.to_string()))?;
    let resp = http
        .post(url)
        .header("Accept", "application/json")
        .form(&[("client_id", client_id), ("grant_type", "refresh_token"), ("refresh_token", refresh_token)])
        .send()
        .await
        .map_err(|e| AppError::network("Couldn't reach GitHub").with_detail(e.to_string()))?;
    let status = resp.status();
    let body = resp.text().await.map_err(|e| AppError::network("Couldn't reach GitHub").with_detail(e.to_string()))?;
    let parsed = serde_json::from_str::<TokenResponse>(&body);
    match parsed {
        Ok(mut t) if status.is_success() && t.error.is_none() => t
            .grant()
            .ok_or_else(|| AppError::network("GitHub sent an unexpected response").with_detail("no access_token")),
        Ok(t) if t.error.is_some() => Err(AppError::auth(crate::api::SIGN_IN_EXPIRED)
            .with_detail(t.error_description.or(t.error).unwrap_or_default())),
        _ if status.is_server_error() => Err(AppError::network(format!("GitHub error ({status})"))),
        _ => Err(AppError::auth(crate::api::SIGN_IN_EXPIRED).with_detail(format!("refresh failed: {status}"))),
    }
}
