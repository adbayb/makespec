use thiserror::Error;

pub type Result<T> = std::result::Result<T, MakespecError>;

#[derive(Debug, Error)]
pub enum MakespecError {
    #[error("{0}")]
    Invalid(String),
    #[error("cannot access {context}: {source}")]
    Io {
        context: String,
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    #[error("project is not initialized; run `makespec init` first")]
    NotInitialized,
    #[error("document already exists: {0}")]
    AlreadyExists(std::path::PathBuf),
    #[error("document changed while it was being edited: {0}")]
    ConcurrentModification(std::path::PathBuf),
    #[error("document not found: {0}")]
    NotFound(String),
}

impl MakespecError {
    /// Wraps a failed input or output operation, keeping what was accessed and why it failed.
    pub fn io(
        context: impl std::fmt::Display,
        source: impl Into<Box<dyn std::error::Error + Send + Sync>>,
    ) -> Self {
        Self::Io {
            context: context.to_string(),
            source: source.into(),
        }
    }
}
