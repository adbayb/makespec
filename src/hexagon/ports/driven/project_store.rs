use crate::hexagon::domain::{
    document::SeedIdentity,
    document::{Document, DocumentSummary, NewDocument},
    error::Result,
};

/// A managed file initialization must publish. With a `seed`, a differing existing record is
/// accepted when it still matches that identity.
#[derive(Clone, Debug)]
pub(crate) struct ProjectFile {
    pub relative_path: String,
    pub content: String,
    pub seed: Option<SeedIdentity>,
}

/// Decides, from the stored document and the current catalog, what an update writes.
/// `None` leaves the document unchanged.
pub(crate) type Decision<'a> =
    dyn Fn(&Document, &[DocumentSummary]) -> Result<Option<Document>> + 'a;

/// Records of one project. Writes are serialized against other writers using this port.
pub(crate) trait ProjectStorePort {
    /// Publishes every missing file without overwriting. Fails on a conflicting file, and
    /// removes what this call published when a later publication fails.
    fn initialize(&self, files: &[ProjectFile]) -> Result<()>;

    /// Every record, ordered by ID, treating a missing document directory as empty. Fails on
    /// the first unreadable record.
    fn existing_documents(&self) -> Result<Vec<Document>>;

    /// One result per record file of an initialized project, so each unreadable record can be
    /// reported. Fails with `NotInitialized` without the document directories.
    fn documents(&self) -> Result<Vec<Result<Document>>>;

    /// Metadata of every record, ordered by ID, read without loading bodies. Fails on the first
    /// invalid front matter, or with `NotInitialized` without the document directories.
    fn catalog(&self) -> Result<Vec<DocumentSummary>>;

    /// Allocates the next ID of the document kind and publishes it as proposed, atomically with
    /// respect to other creations. Fails with `AlreadyExists` instead of overwriting.
    fn create_proposal(&self, new_document: NewDocument) -> Result<Document>;

    /// Reads the record, runs `decide`, and writes its result as one step no other writer can
    /// interleave. Fails with `NotFound` for an unknown ID, or `ConcurrentModification` when an
    /// outside editor changed the file meanwhile.
    fn update_document(&self, id: &str, decide: &Decision<'_>) -> Result<Document>;
}
