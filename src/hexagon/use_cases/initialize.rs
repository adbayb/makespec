use crate::hexagon::{
    error::Result,
    ports::{driven::project_store::ProjectStorePort, driver::initialize::InitializePort},
};

pub(crate) struct Initialize<'a> {
    store: &'a dyn ProjectStorePort,
}

impl<'a> Initialize<'a> {
    pub(crate) fn new(store: &'a dyn ProjectStorePort) -> Self {
        Self { store }
    }
}

impl InitializePort for Initialize<'_> {
    fn initialize(&self, date: &str, skill_files: &[(&str, &str)]) -> Result<()> {
        super::initialize(self.store, date, skill_files)
    }
}
