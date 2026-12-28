use crate::hexagon::{
    error::Result,
    ports::{driven::project_store::ProjectStorePort, driver::check_documents::CheckDocumentsPort},
};

pub(crate) struct CheckDocuments<'a> {
    store: &'a dyn ProjectStorePort,
}

impl<'a> CheckDocuments<'a> {
    pub(crate) fn new(store: &'a dyn ProjectStorePort) -> Self {
        Self { store }
    }
}

impl CheckDocumentsPort for CheckDocuments<'_> {
    fn check(&self) -> Result<Vec<String>> {
        super::check(self.store)
    }
}
