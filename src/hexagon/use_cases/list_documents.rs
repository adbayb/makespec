use crate::hexagon::{
    domain::document::DocumentSummary,
    domain::error::Result,
    ports::{driven::project_store::ProjectStorePort, driver::list_documents::ListDocumentsPort},
};

pub(crate) struct ListDocuments<'a> {
    store: &'a dyn ProjectStorePort,
}

impl<'a> ListDocuments<'a> {
    pub(crate) fn new(store: &'a dyn ProjectStorePort) -> Self {
        Self { store }
    }
}

impl ListDocumentsPort for ListDocuments<'_> {
    fn list(&self) -> Result<Vec<DocumentSummary>> {
        self.store.catalog()
    }
}
