pub mod change_document_status;
pub mod check_documents;
pub mod create_document;
pub mod initialize;
pub mod list_documents;

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use crate::hexagon::{
        domain::{
            document::parse_document,
            document::{Document, DocumentSummary, NewDocument},
            error::{MakespecError, Result},
        },
        ports::driven::{
            project_store::{Decision, ProjectFile, ProjectStorePort},
            skill_files::SkillFilesPort,
        },
    };

    /// In-memory records, enough to run use cases without a filesystem.
    pub(super) struct StoreDouble {
        documents: RefCell<Vec<Document>>,
        published: RefCell<Vec<String>>,
        writes: Cell<usize>,
    }

    impl StoreDouble {
        pub(super) fn new(documents: Vec<Document>) -> Self {
            Self {
                documents: RefCell::new(documents),
                published: RefCell::default(),
                writes: Cell::default(),
            }
        }

        pub(super) fn published(&self) -> Vec<String> {
            self.published.borrow().clone()
        }

        pub(super) fn writes(&self) -> usize {
            self.writes.get()
        }
    }

    impl ProjectStorePort for StoreDouble {
        fn initialize(&self, files: &[ProjectFile]) -> Result<()> {
            self.published
                .borrow_mut()
                .extend(files.iter().map(|file| file.relative_path.clone()));

            Ok(())
        }

        fn existing_documents(&self) -> Result<Vec<Document>> {
            Ok(self.documents.borrow().clone())
        }

        fn documents(&self) -> Result<Vec<Result<Document>>> {
            Ok(self.documents.borrow().iter().cloned().map(Ok).collect())
        }

        fn catalog(&self) -> Result<Vec<DocumentSummary>> {
            Ok(self
                .documents
                .borrow()
                .iter()
                .map(|document| DocumentSummary {
                    metadata: document.metadata().clone(),
                    path: document.path().to_string(),
                })
                .collect())
        }

        fn create_proposal(&self, _new_document: NewDocument) -> Result<Document> {
            unimplemented!("creation is covered against the filesystem adapter")
        }

        fn update_document(&self, id: &str, decide: &Decision<'_>) -> Result<Document> {
            let catalog = self.catalog()?;
            let mut documents = self.documents.borrow_mut();
            let current = documents
                .iter_mut()
                .find(|document| document.metadata().id().to_string() == id)
                .ok_or_else(|| MakespecError::NotFound(id.to_string()))?;

            if let Some(updated) = decide(current, &catalog)? {
                self.writes.set(self.writes.get() + 1);
                *current = updated;
            }

            Ok(current.clone())
        }
    }

    pub(super) struct SkillFilesDouble;

    impl SkillFilesPort for SkillFilesDouble {
        fn get_files(&self) -> &'static [(&'static str, &'static str)] {
            &[("SKILL.md", "skill")]
        }
    }

    pub(super) fn decision(number: u32, status: &str) -> Document {
        record(number, &format!("status: {status}\n"))
    }

    pub(super) fn superseded_decision(number: u32, replacement: &str) -> Document {
        record(
            number,
            &format!("status: superseded\nsuperseded_by: {replacement}\n"),
        )
    }

    fn record(number: u32, state: &str) -> Document {
        let content = format!(
            "---\nid: ADR-{number:04}\ntitle: Record\ndate: 2026-11-09\n{state}---\n\n# ADR-{number:04}: Record\n\n## Context\n\nIssue.\n\n## Decision\n\nChoice.\n\n## Consequences\n\nTrade-off."
        );

        parse_document(&content, format!("docs/decisions/{number:04}-record.md")).unwrap()
    }
}
