use crate::hexagon::{
    domain::document::{Document, Status},
    domain::error::Result,
};

pub(crate) trait ChangeDocumentStatusPort {
    fn change_status(
        &self,
        id: &str,
        status: Status,
        superseded_by: Option<&str>,
    ) -> Result<Document>;
}
