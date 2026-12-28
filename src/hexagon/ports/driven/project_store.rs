use crate::hexagon::{
    domain::document::{Document, DocumentSummary, NewDocument},
    domain::error::Result,
};

#[derive(Clone, Debug)]
pub(crate) struct ProjectFile {
    pub relative_path: String,
    pub content: String,
    pub seed: Option<SeedIdentity>,
}

#[derive(Clone, Debug)]
pub(crate) struct SeedIdentity {
    pub id: String,
    pub title: String,
}

pub(crate) trait ProjectStorePort {
    fn initialize(&self, files: &[ProjectFile]) -> Result<()>;
    fn existing_documents(&self) -> Result<Vec<Document>>;
    fn documents(&self) -> Result<Vec<Document>>;
    fn catalog(&self) -> Result<Vec<DocumentSummary>>;
    fn document(&self, id: &str) -> Result<Document>;
    fn create_proposal(&self, new_document: NewDocument) -> Result<Document>;
    fn replace(&self, previous: &Document, replacement: &Document) -> Result<()>;
}
