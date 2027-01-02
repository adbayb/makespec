use crate::hexagon::domain::{document::Document, document::StatusChange, error::Result};

pub(crate) trait ChangeDocumentStatusPort {
    /// Applies the change atomically and returns the resulting document. Requesting the current
    /// state changes nothing.
    fn change_status(&self, id: &str, change: StatusChange) -> Result<Document>;
}
