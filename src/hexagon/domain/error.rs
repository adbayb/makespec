use thiserror::Error;

#[derive(Debug, Error)]
pub enum MakespecError {
    #[error("{0}")]
    Invalid(String),
    #[error("project is not initialized; run `makespec init` first")]
    NotInitialized,
    #[error("document already exists: {0}")]
    AlreadyExists(std::path::PathBuf),
    #[error("document changed while it was being edited: {0}")]
    ConcurrentModification(std::path::PathBuf),
    #[error("document not found: {0}")]
    NotFound(String),
}

pub type Result<T> = std::result::Result<T, MakespecError>;
