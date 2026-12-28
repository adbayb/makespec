use crate::hexagon::{
    domain::document::{Document, Kind},
    domain::error::Result,
};

pub(crate) trait CreateDocumentPort {
    fn create(&self, kind: Kind, title: String, body: String, date: &str) -> Result<Document>;
}
