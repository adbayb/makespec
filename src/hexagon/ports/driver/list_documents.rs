use crate::hexagon::{domain::document::DocumentSummary, error::Result};

pub(crate) trait ListDocumentsPort {
    fn list(&self) -> Result<Vec<DocumentSummary>>;
}
