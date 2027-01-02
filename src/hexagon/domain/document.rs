use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize, Serializer};
use serde_yaml_ng::Value;

use crate::hexagon::domain::{
    error::{MakespecError, Result},
    validation::validate_document,
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Kind {
    Decision,
    Specification,
}

impl Kind {
    pub const ALL: [Self; 2] = [Self::Decision, Self::Specification];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Decision => "decision",
            Self::Specification => "specification",
        }
    }

    pub fn id_prefix(self) -> &'static str {
        match self {
            Self::Decision => "ADR",
            Self::Specification => "RFC",
        }
    }

    pub fn directory(self) -> &'static str {
        match self {
            Self::Decision => "decisions",
            Self::Specification => "specifications",
        }
    }
}

impl std::str::FromStr for Kind {
    type Err = MakespecError;

    fn from_str(value: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.as_str().eq_ignore_ascii_case(value))
            .ok_or_else(|| {
                MakespecError::Invalid(format!(
                    "unknown document kind `{value}`; expected `decision` or `specification`"
                ))
            })
    }
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Proposed,
    Accepted,
    Rejected,
    Deprecated,
    Superseded,
}

impl Status {
    pub const ALL: [Self; 5] = [
        Self::Proposed,
        Self::Accepted,
        Self::Rejected,
        Self::Deprecated,
        Self::Superseded,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
            Self::Deprecated => "deprecated",
            Self::Superseded => "superseded",
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Proposed, Self::Accepted | Self::Rejected)
                | (Self::Accepted, Self::Deprecated | Self::Superseded)
                | (Self::Deprecated, Self::Superseded)
        )
    }
}

impl std::str::FromStr for Status {
    type Err = MakespecError;

    fn from_str(value: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str().eq_ignore_ascii_case(value))
            .ok_or_else(|| {
                MakespecError::Invalid(format!(
                    "unknown status `{value}`; expected proposed, accepted, rejected, deprecated, or superseded"
                ))
            })
    }
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A requested lifecycle change. Only supersession carries a replacement, so no other
/// combination can be expressed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StatusChange {
    Proposed,
    Accepted,
    Rejected,
    Deprecated,
    Superseded(DocumentId),
}

impl StatusChange {
    /// Builds a change from a status and the optional replacement ID a driver received.
    pub fn new(status: Status, replacement: Option<&str>) -> Result<Self> {
        match (status, replacement) {
            (Status::Superseded, Some(target)) => Ok(Self::Superseded(target.parse()?)),
            (Status::Superseded, None) => Err(MakespecError::Invalid(
                "superseding a document requires a replacement ID".into(),
            )),
            (_, Some(_)) => Err(MakespecError::Invalid(
                "a replacement ID is only valid when setting status to `superseded`".into(),
            )),
            (Status::Proposed, None) => Ok(Self::Proposed),
            (Status::Accepted, None) => Ok(Self::Accepted),
            (Status::Rejected, None) => Ok(Self::Rejected),
            (Status::Deprecated, None) => Ok(Self::Deprecated),
        }
    }

    pub fn status(self) -> Status {
        match self {
            Self::Proposed => Status::Proposed,
            Self::Accepted => Status::Accepted,
            Self::Rejected => Status::Rejected,
            Self::Deprecated => Status::Deprecated,
            Self::Superseded(_) => Status::Superseded,
        }
    }

    pub fn replacement(self) -> Option<DocumentId> {
        match self {
            Self::Superseded(target) => Some(target),
            _ => None,
        }
    }
}

/// A canonical document identifier such as `ADR-0001`, ordered by kind and then by number.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct DocumentId {
    kind: Kind,
    number: u32,
}

impl DocumentId {
    /// Fails when `number` is zero.
    pub fn new(kind: Kind, number: u32) -> Result<Self> {
        if number == 0 {
            return Err(MakespecError::Invalid(
                "document sequence numbers start at 0001".into(),
            ));
        }

        Ok(Self { kind, number })
    }

    pub fn kind(self) -> Kind {
        self.kind
    }

    pub fn number(self) -> u32 {
        self.number
    }
}

impl std::str::FromStr for DocumentId {
    type Err = MakespecError;

    fn from_str(id: &str) -> Result<Self> {
        let malformed = || {
            MakespecError::Invalid(format!(
                "invalid document ID `{id}`; expected ADR-0001 or RFC-0001"
            ))
        };
        let (prefix, number_text) = id.split_once('-').ok_or_else(malformed)?;
        let kind = Kind::ALL
            .into_iter()
            .find(|kind| kind.id_prefix() == prefix)
            .ok_or_else(malformed)?;

        if number_text.len() < 4 || !number_text.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(malformed());
        }

        let number = number_text
            .parse::<u32>()
            .map_err(|_| MakespecError::Invalid(format!("document ID `{id}` is out of range")))?;

        if number == 0 || format!("{number:04}") != number_text {
            return Err(MakespecError::Invalid(format!(
                "invalid document ID `{id}`; sequence numbers start at 0001 and use the shortest four-digit form"
            )));
        }

        Ok(Self { kind, number })
    }
}

impl std::fmt::Display for DocumentId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}-{:04}", self.kind.id_prefix(), self.number)
    }
}

impl Serialize for DocumentId {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// Largest complete document, front matter included.
pub const MAX_DOCUMENT_BYTES: u64 = 2 * 1024 * 1024;

/// Front matter that has passed validation. Build it with `Metadata::try_from`.
#[derive(Clone, Debug, Serialize)]
pub struct Metadata {
    id: DocumentId,
    title: String,
    date: String,
    status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    superseded_by: Option<DocumentId>,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

/// Front matter as written in a file, before validation.
#[derive(Deserialize)]
pub struct RawMetadata {
    pub id: String,
    pub title: String,
    pub date: String,
    pub status: Status,
    #[serde(default)]
    pub superseded_by: Option<String>,
    #[serde(default, flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl TryFrom<RawMetadata> for Metadata {
    type Error = MakespecError;

    fn try_from(raw: RawMetadata) -> Result<Self> {
        let id: DocumentId = raw.id.parse()?;

        NaiveDate::parse_from_str(&raw.date, "%Y-%m-%d").map_err(|_| {
            MakespecError::Invalid(format!(
                "invalid document date `{}`; expected YYYY-MM-DD",
                raw.date
            ))
        })?;

        if raw.title.trim().is_empty() {
            return Err(MakespecError::Invalid("title must not be empty".into()));
        }

        let superseded_by = match (raw.status, raw.superseded_by) {
            (Status::Superseded, Some(target)) => Some(replacement_for(id, target.parse()?)?),
            (Status::Superseded, None) => {
                return Err(MakespecError::Invalid(
                    "superseded documents must name `superseded_by`".into(),
                ));
            }
            (_, Some(_)) => {
                return Err(MakespecError::Invalid(
                    "`superseded_by` is only valid for superseded documents".into(),
                ));
            }
            (_, None) => None,
        };

        Ok(Self {
            id,
            title: raw.title,
            date: raw.date,
            status: raw.status,
            superseded_by,
            extra: raw.extra,
        })
    }
}

impl Metadata {
    pub fn id(&self) -> DocumentId {
        self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn date(&self) -> &str {
        &self.date
    }

    pub fn status(&self) -> Status {
        self.status
    }

    pub fn superseded_by(&self) -> Option<DocumentId> {
        self.superseded_by
    }

    /// Returns the metadata after an allowed lifecycle change, keeping every other field.
    pub fn changed(&self, change: StatusChange) -> Result<Self> {
        let status = change.status();

        if !self.status.can_transition_to(status) {
            return Err(MakespecError::Invalid(format!(
                "cannot change `{}` from {} to {status}",
                self.id, self.status
            )));
        }

        let superseded_by = change
            .replacement()
            .map(|target| replacement_for(self.id, target))
            .transpose()?;

        Ok(Self {
            status,
            superseded_by,
            ..self.clone()
        })
    }
}

#[derive(Clone, Debug)]
pub struct Document {
    metadata: Metadata,
    body: String,
    path: String,
    raw: String,
}

impl Document {
    fn new(metadata: Metadata, body: String, path: String, raw: String) -> Self {
        Self {
            metadata,
            body,
            path,
            raw,
        }
    }

    pub fn metadata(&self) -> &Metadata {
        &self.metadata
    }

    pub fn body(&self) -> &str {
        &self.body
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn raw(&self) -> &str {
        &self.raw
    }
}

#[derive(Clone, Debug)]
pub struct DocumentSummary {
    pub metadata: Metadata,
    pub path: String,
}

/// A document waiting for its sequence number.
#[derive(Clone, Debug)]
pub struct NewDocument {
    kind: Kind,
    title: String,
    slug: String,
    date: String,
    body: String,
}

impl NewDocument {
    /// Derives the filename slug from `title`, failing when the title cannot produce one. The date
    /// is validated later, by `build`.
    pub fn new(kind: Kind, title: String, body: String, date: &str) -> Result<Self> {
        let slug = slugify(&title)?;

        Ok(Self {
            kind,
            title,
            slug,
            date: date.to_string(),
            body,
        })
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Renders the complete document under `number`. Fails when the metadata is invalid or the
    /// result exceeds `MAX_DOCUMENT_BYTES`.
    pub fn build(&self, number: u32, status: Status) -> Result<Document> {
        let metadata = Metadata::try_from(RawMetadata {
            id: DocumentId::new(self.kind, number)?.to_string(),
            title: self.title.clone(),
            date: self.date.clone(),
            status,
            superseded_by: None,
            extra: BTreeMap::new(),
        })?;
        let path = format!(
            "docs/{}/{number:04}-{}.md",
            self.kind.directory(),
            self.slug
        );
        let raw = render_document(&metadata, &self.body)?;

        if raw.len() as u64 > MAX_DOCUMENT_BYTES {
            return Err(MakespecError::Invalid(format!(
                "complete document exceeds {MAX_DOCUMENT_BYTES} bytes"
            )));
        }

        parse_document(&raw, path)
    }
}

fn replacement_for(id: DocumentId, target: DocumentId) -> Result<DocumentId> {
    if target == id || target.kind() != id.kind() {
        return Err(MakespecError::Invalid(format!(
            "supersession target `{target}` must be a different {} document",
            id.kind()
        )));
    }

    Ok(target)
}

/// Decides what a status change writes: the updated document, or nothing when the document
/// already has the requested state. `catalog` must describe the project at the time of writing.
pub fn apply_status_change(
    current: &Document,
    change: StatusChange,
    catalog: &[DocumentSummary],
) -> Result<Option<Document>> {
    let id = current.metadata().id();
    let status = change.status();

    if current.metadata().status() == status {
        if current.metadata().superseded_by() != change.replacement() {
            return Err(MakespecError::Invalid(format!(
                "{id} is already superseded by a different document"
            )));
        }

        return Ok(None);
    }

    let metadata = current.metadata().changed(change)?;

    if let Some(target_id) = change.replacement() {
        let target = catalog
            .iter()
            .find(|document| document.metadata.id() == target_id)
            .ok_or_else(|| MakespecError::NotFound(target_id.to_string()))?;

        if target.metadata.status() != Status::Accepted {
            return Err(MakespecError::Invalid(format!(
                "replacement `{target_id}` must be accepted first"
            )));
        }
    }

    let updated = update_metadata(current, &metadata)?;

    if status == Status::Accepted {
        let errors = validate_document(&updated);

        if !errors.is_empty() {
            return Err(MakespecError::Invalid(format!(
                "cannot set {id} to {status}: {}",
                errors.join("; ")
            )));
        }
    }

    Ok(Some(updated))
}

/// Parses and validates the front matter, keeping `content` unchanged as the raw document.
/// Body structure is not checked.
pub fn parse_document(content: &str, path: String) -> Result<Document> {
    let normalized = content.replace("\r\n", "\n");
    let (yaml, body) = split_front_matter(&normalized, &path)?;
    let metadata = parse_metadata(yaml, &path)?;

    Ok(Document::new(
        metadata,
        body.to_string(),
        path,
        content.to_string(),
    ))
}

/// Like `parse_document` for a document read only up to its closing front matter delimiter.
pub fn parse_metadata_prefix(content: &str, path: &str) -> Result<Metadata> {
    let normalized = content.replace("\r\n", "\n");
    let (yaml, _) = split_front_matter(&normalized, path)?;

    parse_metadata(yaml, path)
}

/// Rewrites only the front matter, preserving the line endings and body bytes of the document.
fn update_metadata(document: &Document, metadata: &Metadata) -> Result<Document> {
    let newline = if document.raw().starts_with("---\r\n") {
        "\r\n"
    } else {
        "\n"
    };

    let opening = format!("---{newline}");
    let closing = format!("{newline}---{newline}");
    let (_, body) = document
        .raw()
        .strip_prefix(&opening)
        .and_then(|rest| rest.split_once(&closing))
        .ok_or_else(|| {
            MakespecError::Invalid(format!(
                "{}: missing YAML front matter delimiter",
                document.path()
            ))
        })?;

    let yaml = serialize_metadata(metadata)?;
    let yaml = if newline == "\r\n" {
        yaml.replace('\n', "\r\n")
    } else {
        yaml
    };
    let raw = format!("{opening}{yaml}---{newline}{body}");

    parse_document(&raw, document.path().to_string())
}

fn render_document(metadata: &Metadata, body: &str) -> Result<String> {
    let yaml = serialize_metadata(metadata)?;

    Ok(format!(
        "---\n{yaml}---\n\n# {}: {}\n\n{}",
        metadata.id(),
        escape_markdown_text(metadata.title()),
        body.trim()
    ))
}

fn serialize_metadata(metadata: &Metadata) -> Result<String> {
    serde_yaml_ng::to_string(metadata)
        .map_err(|error| MakespecError::Invalid(format!("invalid YAML front matter: {error}")))
}

fn escape_markdown_text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());

    for character in text.chars() {
        if matches!(
            character,
            '\\' | '`'
                | '*'
                | '_'
                | '{'
                | '}'
                | '['
                | ']'
                | '<'
                | '>'
                | '('
                | ')'
                | '#'
                | '+'
                | '-'
                | '.'
                | '!'
                | '|'
        ) {
            escaped.push('\\');
        }

        escaped.push(character);
    }

    escaped
}

fn split_front_matter<'a>(content: &'a str, path: &str) -> Result<(&'a str, &'a str)> {
    let rest = content.strip_prefix("---\n").ok_or_else(|| {
        MakespecError::Invalid(format!(
            "{path}: missing YAML front matter opening delimiter"
        ))
    })?;

    rest.split_once("\n---\n").ok_or_else(|| {
        MakespecError::Invalid(format!(
            "{path}: missing YAML front matter closing delimiter"
        ))
    })
}

fn parse_metadata(yaml: &str, path: &str) -> Result<Metadata> {
    let with_path =
        |error: &dyn std::fmt::Display| MakespecError::Invalid(format!("{path}: {error}"));
    let raw: RawMetadata = serde_yaml_ng::from_str(yaml).map_err(|error| with_path(&error))?;

    if let Some(field) = ["kind", "slug", "schema_version"]
        .into_iter()
        .find(|field| raw.extra.contains_key(*field))
    {
        return Err(MakespecError::Invalid(format!(
            "{path}: unsupported front matter field `{field}`"
        )));
    }

    Metadata::try_from(raw).map_err(|error| with_path(&error))
}

/// Longest accepted title, which keeps the derived filename within common filesystem limits.
const MAX_TITLE_BYTES: usize = 200;

/// Returns the ASCII kebab-case form of a title, transliterating other scripts. Rejects empty or
/// overlong titles, control characters, and path separators.
pub fn slugify(title: &str) -> Result<String> {
    let title = title.trim();

    if title.is_empty() || title.len() > MAX_TITLE_BYTES {
        return Err(MakespecError::Invalid(format!(
            "title must contain 1 to {MAX_TITLE_BYTES} bytes"
        )));
    }

    if title
        .chars()
        .any(|ch| ch.is_control() || matches!(ch, '/' | '\\'))
    {
        return Err(MakespecError::Invalid(
            "title must not contain control characters or path separators".into(),
        ));
    }

    let transliterated = deunicode::deunicode(title).to_ascii_lowercase();
    let mut slug = String::new();
    let mut previous_dash = true;

    for ch in transliterated.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            previous_dash = false;
        } else if !previous_dash {
            slug.push('-');
            previous_dash = true;
        }
    }

    while slug.ends_with('-') {
        slug.pop();
    }

    if slug.is_empty() {
        return Err(MakespecError::Invalid(
            "title must produce a non-empty ASCII kebab-case slug".into(),
        ));
    }

    Ok(slug)
}

/// Allocates the next number of one document kind from the highest number visible in the project
/// and the cached high-water mark. A kind without visible records restarts at 1.
pub fn next_number(highest_visible: Option<u32>, cached: u32) -> Result<u32> {
    let Some(highest_visible) = highest_visible else {
        return Ok(1);
    };

    cached
        .max(highest_visible)
        .checked_add(1)
        .ok_or_else(|| MakespecError::Invalid("document ID sequence is exhausted".into()))
}

/// What an existing record must match to count as the record initialization would create.
#[derive(Clone, Debug)]
pub struct SeedIdentity {
    id: DocumentId,
    title: String,
}

impl SeedIdentity {
    pub fn of(document: &Document) -> Self {
        Self {
            id: document.metadata().id(),
            title: document.metadata().title().to_string(),
        }
    }

    /// Fails unless `document` is a complete, accepted record with this ID and title at
    /// `expected_path`.
    pub fn validate(&self, document: &Document, expected_path: &str) -> Result<()> {
        if document.path() != expected_path
            || document.metadata().id() != self.id
            || document.metadata().title() != self.title
            || document.metadata().status() != Status::Accepted
        {
            return Err(MakespecError::Invalid(format!(
                "initialization conflict: existing {} does not match the accepted seed record",
                document.path()
            )));
        }

        let errors = validate_document(document);

        if !errors.is_empty() {
            return Err(MakespecError::Invalid(format!(
                "existing seed {} is invalid: {}",
                self.id,
                errors.join("; ")
            )));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_transitions_follow_the_lifecycle() {
        assert!("unknown".parse::<Status>().is_err());
        assert!(Status::Proposed.can_transition_to(Status::Rejected));
        assert!(Status::Proposed.can_transition_to(Status::Accepted));
        assert!(Status::Accepted.can_transition_to(Status::Superseded));
        assert!(!Status::Accepted.can_transition_to(Status::Rejected));
        assert!(!Status::Rejected.can_transition_to(Status::Accepted));
    }

    #[test]
    fn document_ids_use_canonical_positive_sequences() {
        assert_eq!(
            "ADR-0001".parse::<DocumentId>().unwrap(),
            DocumentId::new(Kind::Decision, 1).unwrap()
        );
        assert_eq!(
            "RFC-10000".parse::<DocumentId>().unwrap(),
            DocumentId::new(Kind::Specification, 10_000).unwrap()
        );
        assert!("ADR-0000".parse::<DocumentId>().is_err());
        assert!("ADR-00001".parse::<DocumentId>().is_err());
    }

    #[test]
    fn document_size_limit_includes_metadata_and_expanding_identifiers() {
        let new_document = |body: String| {
            NewDocument::new(Kind::Decision, "Bounded record".into(), body, "2026-11-09").unwrap()
        };
        let overhead = new_document(String::new())
            .build(9999, Status::Proposed)
            .unwrap()
            .raw()
            .len();
        let document = new_document("x".repeat(MAX_DOCUMENT_BYTES as usize - overhead));

        assert_eq!(
            document.build(9999, Status::Proposed).unwrap().raw().len(),
            MAX_DOCUMENT_BYTES as usize
        );
        assert!(document.build(10_000, Status::Proposed).is_err());
    }

    const BODY: &str =
        "## Context\n\nIssue.\n\n## Decision\n\nChoice.\n\n## Consequences\n\nTrade-off.";

    fn content(extra: &str) -> String {
        format!(
            "---\nid: ADR-0001\ntitle: A focused decision\ndate: 2026-11-09\nstatus: proposed\n{extra}---\n\n# ADR-0001: A focused decision\n\n{BODY}"
        )
    }

    #[test]
    fn unrelated_front_matter_fields_are_preserved_when_documents_are_updated() {
        let document = parse_document(&content("owner: platform\n"), "record.md".into()).unwrap();
        let metadata = document.metadata().changed(StatusChange::Accepted).unwrap();

        let updated = update_metadata(&document, &metadata).unwrap();

        assert!(updated.raw().contains("owner: platform"));
    }

    #[test]
    fn unsupported_front_matter_fields_are_rejected() {
        for field in [
            "kind: decision",
            "slug: focused-decision",
            "schema_version: 1",
        ] {
            let error =
                parse_document(&content(&format!("{field}\n")), "record.md".into()).unwrap_err();
            let field_name = field.split_once(':').unwrap().0;

            assert!(
                error
                    .to_string()
                    .contains(&format!("unsupported front matter field `{field_name}`"))
            );
        }
    }

    #[test]
    fn metadata_updates_preserve_crlf_body_bytes() {
        let raw = content("").replace('\n', "\r\n");
        let document = parse_document(&raw, "record.md".into()).unwrap();
        let metadata = document.metadata().changed(StatusChange::Accepted).unwrap();

        let updated = update_metadata(&document, &metadata).unwrap();

        assert!(updated.raw().ends_with("## Consequences\r\n\r\nTrade-off."));
    }

    #[test]
    fn slugify_transliterates_and_rejects_paths() {
        assert_eq!(slugify("Use naïve search").unwrap(), "use-naive-search");
        assert!(slugify("../escape").is_err());
        assert!(slugify("東京").unwrap().is_ascii());
    }

    #[test]
    fn numbers_continue_from_the_highest_known_value() {
        assert_eq!(next_number(Some(2), 9).unwrap(), 10);
        assert_eq!(next_number(Some(12), 9).unwrap(), 13);
        assert_eq!(next_number(None, 9).unwrap(), 1);
        assert!(next_number(Some(u32::MAX), 0).is_err());
    }
}
