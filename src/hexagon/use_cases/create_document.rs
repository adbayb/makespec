use crate::hexagon::{
    domain::document::{Document, Kind},
    error::Result,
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
        super::create(self.store, kind, title, body, date)
    }
}
