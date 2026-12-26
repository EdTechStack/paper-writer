use tw_core::{AppError, ErrorKind};

/// Installer errors. `reason()` is the short inline copy shown in the row
/// (11D, Settings › Account): e.g. "Couldn't download" + Retry. Never a modal.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ComponentError {
    #[error("network: {0}")]
    Network(String),
    #[error("checksum mismatch (expected {expected}, got {actual})")]
    Checksum { expected: String, actual: String },
    #[error("signature: {0}")]
    Signature(String),
    #[error("components signing key not configured")]
    NoKey,
    #[error("cancelled")]
    Cancelled,
    #[error("i/o: {0}")]
    Io(String),
    #[error("archive: {0}")]
    Archive(String),
    #[error("not available: {0}")]
    NotFound(String),
    #[error("manifest: {0}")]
    Manifest(String),
}

impl ComponentError {
    pub fn reason(&self) -> String {
        match self {
            Self::Network(_) => "Couldn't download".into(),
            Self::Checksum { .. } => "Download corrupted (checksum mismatch)".into(),
            Self::Signature(_) => "Signature check failed".into(),
            Self::NoKey => "Components signing key not configured".into(),
            Self::Cancelled => "Cancelled".into(),
            Self::Io(_) => "Couldn't install (disk error)".into(),
            Self::Archive(_) => "Couldn't unpack the download".into(),
            Self::NotFound(_) => format!("Not available for this {}", tw_core::words::COMPUTER),
            Self::Manifest(_) => "Couldn't read the component list".into(),
        }
    }
}

impl From<std::io::Error> for ComponentError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

impl From<reqwest::Error> for ComponentError {
    fn from(e: reqwest::Error) -> Self {
        Self::Network(e.to_string())
    }
}

impl From<ComponentError> for AppError {
    fn from(e: ComponentError) -> Self {
        let kind = match e {
            ComponentError::Network(_) => ErrorKind::Network,
            ComponentError::Cancelled => ErrorKind::Cancelled,
            ComponentError::NotFound(_) => ErrorKind::NotFound,
            ComponentError::Io(_) => ErrorKind::Io,
            ComponentError::Checksum { .. }
            | ComponentError::Signature(_)
            | ComponentError::NoKey
            | ComponentError::Archive(_)
            | ComponentError::Manifest(_) => ErrorKind::Invalid,
        };
        AppError::new(kind, e.reason()).with_detail(e.to_string())
    }
}

pub type Result<T, E = ComponentError> = std::result::Result<T, E>;
