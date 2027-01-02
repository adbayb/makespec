use crate::hexagon::domain::{document::DocumentSummary, error::Result};

pub(crate) trait ListDocumentsPort {
    /// Returns decisions before specifications, each ordered by number. Fails on the first record
    /// with invalid front matter, or with `NotInitialized` without the document directories.
    fn list(&self) -> Result<Vec<DocumentSummary>>;
}
