use std::collections::{BTreeMap, BTreeSet};

use crate::hexagon::{
    domain::{
        document::Document, document::DocumentId, document::Status, document::slugify,
        error::Result, validation::validate_document,
    },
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
        let mut documents = Vec::new();
        let mut errors = Vec::new();

        for document in self.store.documents()? {
            match document {
                Ok(document) => documents.push(document),
                Err(error) => errors.push(error.to_string()),
            }
        }

        let mut by_id = BTreeMap::new();

        for document in &documents {
            let path = document.path();
            let id = document.metadata().id();

            if !has_canonical_filename(document) {
                errors.push(format!(
                    "{path}: filename must start with `{}` and end in a kebab-case `.md` slug",
                    expected_prefix(id)
                ));
            }

            if by_id.insert(id, document).is_some() {
                errors.push(format!(
                    "{path}: duplicate {} identifier number {:04}",
                    id.kind(),
                    id.number()
                ));
            }

            errors.extend(
                validate_document(document)
                    .into_iter()
                    .map(|error| format!("{path}: {error}")),
            );
        }

        for document in &documents {
            let path = document.path();
            let Some(target_id) = document.metadata().superseded_by() else {
                continue;
            };

            match by_id.get(&target_id) {
                Some(target)
                    if matches!(
                        target.metadata().status(),
                        Status::Accepted | Status::Deprecated | Status::Superseded
                    ) => {}
                Some(_) => errors.push(format!(
                    "{path}: supersession target `{target_id}` has an invalid status"
                )),
                None => errors.push(format!(
                    "{path}: supersession target `{target_id}` does not exist"
                )),
            }

            if supersession_reaches(target_id, document.metadata().id(), &by_id) {
                errors.push(format!("{path}: supersession chain contains a cycle"));
            }
        }

        Ok(errors)
    }
}

fn expected_prefix(id: DocumentId) -> String {
    format!("docs/{}/{:04}-", id.kind().directory(), id.number())
}

fn has_canonical_filename(document: &Document) -> bool {
    document
        .path()
        .strip_prefix(&expected_prefix(document.metadata().id()))
        .and_then(|filename| filename.strip_suffix(".md"))
        .is_some_and(|slug| slugify(slug).is_ok_and(|normalized| normalized == slug))
}

fn supersession_reaches(
    start: DocumentId,
    sought: DocumentId,
    documents: &BTreeMap<DocumentId, &Document>,
) -> bool {
    let mut current = start;
    let mut visited = BTreeSet::new();

    while visited.insert(current) {
        if current == sought {
            return true;
        }

        let Some(next) = documents
            .get(&current)
            .and_then(|document| document.metadata().superseded_by())
        else {
            return false;
        };

        current = next;
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hexagon::use_cases::tests::{StoreDouble, decision, superseded_decision};

    #[test]
    fn supersession_cycles_are_reported() {
        let store = StoreDouble::new(vec![
            superseded_decision(1, "ADR-0002"),
            superseded_decision(2, "ADR-0001"),
        ]);

        let errors = CheckDocuments::new(&store).check().unwrap();

        assert!(
            errors.iter().any(|error| error.contains("cycle")),
            "{errors:?}"
        );
    }

    #[test]
    fn missing_supersession_targets_are_reported() {
        let store = StoreDouble::new(vec![
            decision(1, "accepted"),
            superseded_decision(2, "ADR-0009"),
        ]);

        let errors = CheckDocuments::new(&store).check().unwrap();

        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("does not exist"), "{errors:?}");
    }

    #[test]
    fn duplicate_identifiers_are_reported() {
        let store = StoreDouble::new(vec![decision(1, "accepted"), decision(1, "accepted")]);

        let errors = CheckDocuments::new(&store).check().unwrap();

        assert!(
            errors.iter().any(|error| error.contains("duplicate")),
            "{errors:?}"
        );
    }
}
