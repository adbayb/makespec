use chrono::NaiveDate;

use crate::hexagon::{
    domain::document::{Document, Kind, NewDocument, Status, slugify, validate_document},
    domain::error::{MakespecError, Result},
    ports::{
        driven::{
            project_store::{ProjectFile, ProjectStorePort, SeedIdentity},
            skill_files::SkillFilesPort,
        },
        driver::initialize::InitializePort,
    },
};

const SEED_DECISION_TITLE: &str = "Use Makespec to manage decisions and specifications";

pub(crate) struct Initialize<'a> {
    store: &'a dyn ProjectStorePort,
    skill_files: &'a dyn SkillFilesPort,
}

impl<'a> Initialize<'a> {
    pub(crate) fn new(
        store: &'a dyn ProjectStorePort,
        skill_files: &'a dyn SkillFilesPort,
    ) -> Self {
        Self { store, skill_files }
    }
}

impl InitializePort for Initialize<'_> {
    fn initialize(&self, date: &str) -> Result<()> {
        NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .map_err(|_| MakespecError::Invalid(format!("invalid initialization date `{date}`")))?;

        let decision = seed_document(
            Kind::Decision,
            SEED_DECISION_TITLE,
            date,
            decision_seed_body(),
        )?;
        let errors = validate_document(&decision);

        if !errors.is_empty() {
            return Err(MakespecError::Invalid(format!(
                "built-in seed {} is invalid: {}",
                decision.metadata.id,
                errors.join("; ")
            )));
        }

        let mut files = vec![ProjectFile {
            relative_path: decision.path.clone(),
            content: decision.raw.clone(),
            seed: Some(seed_identity(&decision)),
        }];

        for (relative_path, content) in self.skill_files.get_files() {
            files.push(ProjectFile {
                relative_path: format!(".agents/skills/makespec/{relative_path}"),
                content: (*content).to_string(),
                seed: None,
            });
        }

        let existing = self.store.existing_documents()?;

        if !existing.iter().any(|document| {
            document
                .metadata
                .id
                .starts_with(Kind::Specification.id_prefix())
        }) {
            files.push(ProjectFile {
                relative_path: "docs/specifications/.gitkeep".into(),
                content: String::new(),
                seed: None,
            });
        }

        if let Some(document) = existing
            .iter()
            .find(|document| document.metadata.id == decision.metadata.id)
        {
            seed_identity(&decision).validate(document, &decision.path)?;
            files.retain(|file| file.relative_path != document.path);
        }

        self.store.initialize(&files)
    }
}

impl SeedIdentity {
    pub(crate) fn validate(&self, document: &Document, expected_path: &str) -> Result<()> {
        if document.path != expected_path
            || document.metadata.id != self.id
            || document.metadata.title != self.title
            || document.metadata.status != Status::Accepted
        {
            return Err(MakespecError::Invalid(format!(
                "initialization conflict: existing {} does not match the accepted seed record",
                document.path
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

fn seed_identity(document: &Document) -> SeedIdentity {
    SeedIdentity {
        id: document.metadata.id.clone(),
        title: document.metadata.title.clone(),
    }
}

fn seed_document(kind: Kind, title: &str, date: &str, body: &str) -> Result<Document> {
    NewDocument {
        kind,
        title: title.to_string(),
        slug: slugify(title)?,
        date: date.to_string(),
        body: body.to_string(),
    }
    .build(1, Status::Accepted)
}

fn decision_seed_body() -> &'static str {
    r#"## Context

Contributors need a shared way to document proposed functionality and preserve the reasoning behind focused choices. Humans and coding agents need to find and review these records in the repository.

## Decision

Use Makespec to create, validate, and manage the lifecycle of decisions and specifications stored as Markdown. Makespec relies on the architecture decision record (ADR) format for focused decisions and the request for comments (RFC) format for functionality specifications, including product requirements documents (PRDs).

Keep decisions in `docs/decisions/` and specifications in `docs/specifications/`. Contributors may write and edit content with ordinary editors or agent tools.

## Consequences

Contributors gain stable references and a shared lifecycle. They must keep records current and validate changes with `makespec check`. Makespec becomes a contributor tool, but reading the records does not require the binary. Contributors can review and version records in Git.

Follow the installed skill, templates, and command reference for authoring and review rather than maintaining a separate workflow specification.

## References

- [Contribution workflow](../../.agents/skills/makespec/SKILL.md#workflow) defines authoring, planning, and approval boundaries.
- [Decision template](../../.agents/skills/makespec/references/decision-template.md) and [specification template](../../.agents/skills/makespec/references/specification-template.md) define record structure.
- [Command reference](../../.agents/skills/makespec/references/cli.md) defines syntax and lifecycle transitions."#
}
