use serde::{Deserialize, Serialize};

use crate::product;

/// The one error type that crosses IPC (overview §6). Every crate converts its own
/// error type into this at the command boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type, thiserror::Error)]
#[error("{kind:?}: {message}")]
pub struct AppError {
    pub kind: ErrorKind,
    pub message: String,
    pub detail: Option<String>,
    /// What the UI can offer next to the message (Retry, Reconnect, Locate, Show log).
    /// Defaults by kind; call sites with better knowledge override it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<ErrorAction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub enum ErrorKind {
    NotFound,
    Network,
    Invalid,
    Conflict,
    Engine,
    Io,
    Auth,
    Cancelled,
    Internal,
}

/// The one action an inline error row may offer (overview §6: specific, actionable).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorAction {
    Retry,
    Reconnect,
    Locate,
    ShowLog,
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into(), detail: None, action: None }
    }
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
    /// Offer this action to the UI instead of the kind's default.
    pub fn with_action(mut self, action: ErrorAction) -> Self {
        self.action = Some(action);
        self
    }
    pub fn not_found(m: impl Into<String>) -> Self {
        Self::new(ErrorKind::NotFound, m)
    }
    pub fn invalid(m: impl Into<String>) -> Self {
        Self::new(ErrorKind::Invalid, m)
    }
    pub fn network(m: impl Into<String>) -> Self {
        Self::new(ErrorKind::Network, m).with_action(ErrorAction::Retry)
    }
    pub fn conflict(m: impl Into<String>) -> Self {
        Self::new(ErrorKind::Conflict, m)
    }
    pub fn engine(m: impl Into<String>) -> Self {
        Self::new(ErrorKind::Engine, m).with_action(ErrorAction::Retry)
    }
    pub fn auth(m: impl Into<String>) -> Self {
        Self::new(ErrorKind::Auth, m).with_action(ErrorAction::Reconnect)
    }
    pub fn cancelled() -> Self {
        Self::new(ErrorKind::Cancelled, "Cancelled")
    }
    pub fn internal(m: impl Into<String>) -> Self {
        Self::new(ErrorKind::Internal, m).with_action(ErrorAction::ShowLog)
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        // Be specific about the cases users can fix themselves (overview §6).
        let (message, action) = match e.kind() {
            std::io::ErrorKind::NotFound => ("File or folder not found".to_string(), None),
            std::io::ErrorKind::PermissionDenied => (
                format!(
                    "{} doesn’t have permission to use this file. Check the folder’s permissions and try again.",
                    product::NAME
                ),
                Some(ErrorAction::Retry),
            ),
            std::io::ErrorKind::StorageFull => {
                ("The disk is full. Free up space and try again.".to_string(), Some(ErrorAction::Retry))
            }
            std::io::ErrorKind::ReadOnlyFilesystem => {
                ("This volume is read-only. Choose another location.".to_string(), None)
            }
            std::io::ErrorKind::QuotaExceeded => {
                ("Your disk quota is full. Free up space and try again.".to_string(), Some(ErrorAction::Retry))
            }
            _ => ("Could not read or write the file".to_string(), None),
        };
        let kind = match e.kind() {
            std::io::ErrorKind::NotFound => ErrorKind::NotFound,
            _ => ErrorKind::Io,
        };
        let error = Self::new(kind, message).with_detail(e.to_string());
        match action {
            Some(action) => error.with_action(action),
            None => error,
        }
    }
}

impl From<toml::de::Error> for AppError {
    fn from(e: toml::de::Error) -> Self {
        AppError::invalid("This file isn’t valid TOML").with_detail(e.to_string())
    }
}

impl From<toml::ser::Error> for AppError {
    fn from(e: toml::ser::Error) -> Self {
        AppError::internal("Could not serialize TOML").with_detail(e.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::invalid("Invalid JSON").with_detail(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_default_by_kind() {
        assert_eq!(AppError::network("x").action, Some(ErrorAction::Retry));
        assert_eq!(AppError::auth("x").action, Some(ErrorAction::Reconnect));
        assert_eq!(AppError::engine("x").action, Some(ErrorAction::Retry));
        assert_eq!(AppError::internal("x").action, Some(ErrorAction::ShowLog));
        assert_eq!(AppError::invalid("x").action, None);
        assert_eq!(AppError::not_found("x").with_action(ErrorAction::Locate).action, Some(ErrorAction::Locate));
    }

    #[test]
    fn io_errors_are_specific_and_actionable() {
        let full = AppError::from(std::io::Error::from(std::io::ErrorKind::StorageFull));
        assert!(full.message.contains("disk is full"), "{}", full.message);
        assert_eq!(full.action, Some(ErrorAction::Retry));
        let denied = AppError::from(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        assert!(denied.message.contains("permission"), "{}", denied.message);
        assert_eq!(denied.action, Some(ErrorAction::Retry));
        let missing = AppError::from(std::io::Error::from(std::io::ErrorKind::NotFound));
        assert_eq!(missing.kind, ErrorKind::NotFound);
        assert!(!missing.message.contains("os error"), "{}", missing.message);
    }
}
