use crate::hexagon::domain::{document::Document, document::Kind, error::Result};

pub(crate) trait CreateDocumentPort {
    /// Creates a proposal from a Markdown body without front matter. Nothing is written when
    /// the title or the body structure is invalid.
    fn create(&self, kind: Kind, title: String, body: String, date: &str) -> Result<Document>;
}
