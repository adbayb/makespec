use crate::hexagon::{
    domain::{
        document::Document, document::StatusChange, document::apply_status_change, error::Result,
    },
    ports::{
        driven::project_store::ProjectStorePort,
        driver::change_document_status::ChangeDocumentStatusPort,
    },
};

pub(crate) struct ChangeDocumentStatus<'a> {
    store: &'a dyn ProjectStorePort,
}

impl<'a> ChangeDocumentStatus<'a> {
    pub(crate) fn new(store: &'a dyn ProjectStorePort) -> Self {
        Self { store }
    }
}

impl ChangeDocumentStatusPort for ChangeDocumentStatus<'_> {
    fn change_status(&self, id: &str, change: StatusChange) -> Result<Document> {
        self.store.update_document(id, &|current, catalog| {
            apply_status_change(current, change, catalog)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hexagon::use_cases::tests::{StoreDouble, decision};

    #[test]
    fn superseding_requires_an_accepted_replacement() {
        let store = StoreDouble::new(vec![decision(1, "accepted"), decision(2, "proposed")]);
        let change_status = ChangeDocumentStatus::new(&store);
        let superseded = StatusChange::Superseded("ADR-0002".parse().unwrap());

        let premature = change_status.change_status("ADR-0001", superseded);

        assert!(
            premature
                .unwrap_err()
                .to_string()
                .contains("must be accepted first")
        );

        change_status
            .change_status("ADR-0002", StatusChange::Accepted)
            .unwrap();
        let updated = change_status.change_status("ADR-0001", superseded).unwrap();

        assert_eq!(updated.metadata().superseded_by(), superseded.replacement());
    }

    #[test]
    fn requesting_the_current_status_writes_nothing() {
        let store = StoreDouble::new(vec![decision(1, "accepted")]);

        ChangeDocumentStatus::new(&store)
            .change_status("ADR-0001", StatusChange::Accepted)
            .unwrap();

        assert_eq!(store.writes(), 0);
    }
}
