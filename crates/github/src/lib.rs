//! GitHub App device flow (expiring user tokens + refresh), REST API, repository
//! setup and Keychain token storage (Issue 1 §8.3).

pub mod api;
pub mod config;
pub mod device;
pub mod model;
pub mod service;
pub mod token;

pub use api::{MANIFEST, SIGN_IN_EXPIRED, validate_repo_name};
pub use config::Endpoints;
pub use device::{CancelToken, DeviceCodeResponse, DeviceFlow, PollOutcome};
pub use model::*;
pub use service::{GithubConfig, GithubService, RepoWait, StoredAccount, repo_wait_timeout};
pub use token::{
    KEYCHAIN_CONFIRM, KEYCHAIN_DENIED, KEYRING_TIMEOUT, KeychainAccess, KeychainStore, KeyringBackend, KeyringFailure,
    KeyringProblem, MemoryStore, RefusingKeyring, StoredToken, SystemKeyring, TokenGrant, TokenStore, keyring_quiet,
};
