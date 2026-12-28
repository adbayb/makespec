use crate::hexagon::{
    domain::document::{Document, Kind, NewDocument, Status, slugify, validate_document_structure},
    domain::error::{MakespecError, Result},
    ports::{driven::project_store::ProjectStorePort, driver::create_document::CreateDocumentPort},
};

pub(crate) struct CreateDocument<'a> {
    store: &'a dyn ProjectStorePort,
}

impl<'a> CreateDocument<'a> {
    pub(crate) fn new(store: &'a dyn ProjectStorePort) -> Self {
        Self { store }
    }
}

impl CreateDocumentPort for CreateDocument<'_> {
    fn create(&self, kind: Kind, title: String, body: String, date: &str) -> Result<Document> {
        if body.trim_start().starts_with("---") {
            return Err(MakespecError::Invalid(
                "new accepts only the Markdown body; omit YAML front matter".into(),
            ));
        }

        let slug = slugify(&title)?;
        let new_document = NewDocument {
            kind,
            title,
            slug,
            date: date.to_string(),
            body,
        };
        let validation_document = new_document.build(1, Status::Proposed)?;
        let errors = validate_document_structure(&validation_document);

        if !errors.is_empty() {
            return Err(MakespecError::Invalid(format!(
                "document structure is invalid: {}",
                errors.join("; ")
            )));
        }

        self.store.create_proposal(new_document)
    }
}
