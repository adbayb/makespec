use std::collections::{BTreeMap, BTreeSet};

use crate::hexagon::{
    domain::document::{Document, Status, slugify, validate_document},
    domain::error::Result,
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
        let documents = self.store.documents()?;
        let mut errors = Vec::new();
        let mut by_id = BTreeMap::new();

        for document in &documents {
            let path = &document.path;

            match document.metadata.validate() {
                Ok((kind, number)) => {
                    let expected_prefix = format!("docs/{}/{number:04}-", kind.directory());
                    let valid_filename = path
                        .strip_prefix(&expected_prefix)
                        .and_then(|filename| filename.strip_suffix(".md"))
                        .is_some_and(|slug| {
                            slugify(slug).is_ok_and(|normalized_slug| normalized_slug == slug)
                        });

                    if !valid_filename {
                        errors.push(format!(
                            "{path}: filename must start with `{expected_prefix}` and end in a kebab-case `.md` slug"
                        ));
                    }

                    if by_id
                        .insert(document.metadata.id.as_str(), document)
                        .is_some()
                    {
                        errors.push(format!(
                            "{path}: duplicate {} identifier number {number:04}",
                            kind.as_str()
                        ));
                    }

                    errors.extend(
                        validate_document(document)
                            .into_iter()
                            .map(|error| format!("{path}: {error}")),
                    );
                }
                Err(error) => errors.push(format!("{path}: {error}")),
            }
        }

        for document in &documents {
            let metadata = &document.metadata;
            let Some(target_id) = metadata.superseded_by.as_deref() else {
                continue;
            };

            match by_id.get(target_id) {
                Some(target)
                    if matches!(
                        target.metadata.status,
                        Status::Accepted | Status::Deprecated | Status::Superseded
                    ) => {}
                Some(_) => errors.push(format!(
                    "{}: supersession target `{target_id}` has an invalid status",
                    document.path
                )),
                None => errors.push(format!(
                    "{}: supersession target `{target_id}` does not exist",
                    document.path
                )),
            }

            if supersession_reaches(target_id, &metadata.id, &by_id) {
                errors.push(format!(
                    "{}: supersession chain contains a cycle",
                    document.path
                ));
            }
        }

        Ok(errors)
    }
}

fn supersession_reaches(start: &str, sought: &str, documents: &BTreeMap<&str, &Document>) -> bool {
    let mut current = start;
    let mut visited = BTreeSet::new();

    while visited.insert(current) {
        if current == sought {
            return true;
        }

        let Some(next) = documents
            .get(current)
            .and_then(|document| document.metadata.superseded_by.as_deref())
        else {
            return false;
        };

        current = next;
    }

    true
}
