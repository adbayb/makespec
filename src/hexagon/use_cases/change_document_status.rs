use crate::hexagon::{
    domain::document::{Document, Status, parse_id, update_metadata, validate_document},
    domain::error::{MakespecError, Result},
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
    fn change_status(
        &self,
        id: &str,
        status: Status,
        superseded_by: Option<&str>,
    ) -> Result<Document> {
        if status != Status::Superseded && superseded_by.is_some() {
            return Err(MakespecError::Invalid(
                "a replacement ID is only valid when setting status to `superseded`".into(),
            ));
        }

        if status == Status::Superseded && superseded_by.is_none() {
            return Err(MakespecError::Invalid(
                "superseding a document requires a replacement ID".into(),
            ));
        }

        let current = self.store.document(id)?;

        if current.metadata.status == status {
            if let Some(target) = superseded_by
                && current.metadata.superseded_by.as_deref() != Some(target)
            {
                return Err(MakespecError::Invalid(format!(
                    "{id} is already superseded by a different document"
                )));
            }

            return Ok(current);
        }

        if !current.metadata.status.can_transition_to(status) {
            return Err(MakespecError::Invalid(format!(
                "cannot change `{id}` from {} to {status}",
                current.metadata.status
            )));
        }

        let mut metadata = current.metadata.clone();
        metadata.status = status;
        metadata.superseded_by = None;

        if status == Status::Superseded {
            let target_id = superseded_by.expect("checked above");
            let (target_kind, _) = parse_id(target_id)?;
            let (current_kind, _) = current.metadata.validate()?;

            if target_kind != current_kind.id_prefix() || target_id == id {
                return Err(MakespecError::Invalid(format!(
                    "`{target_id}` must be a different {} document",
                    current_kind.as_str()
                )));
            }

            let documents = self.store.catalog()?;
            let target = documents
                .iter()
                .find(|document| document.metadata.id == target_id)
                .ok_or_else(|| MakespecError::NotFound(target_id.to_string()))?;

            if target.metadata.status != Status::Accepted {
                return Err(MakespecError::Invalid(format!(
                    "replacement `{target_id}` must be accepted first"
                )));
            }

            metadata.superseded_by = Some(target_id.to_string());
        }

        let replacement = update_metadata(&current, metadata)?;

        if status == Status::Accepted {
            let errors = validate_document(&replacement);

            if !errors.is_empty() {
                return Err(MakespecError::Invalid(format!(
                    "cannot set {id} to {status}: {}",
                    errors.join("; ")
                )));
            }
        }

        self.store.replace(&current, &replacement)?;

        Ok(replacement)
    }
}
