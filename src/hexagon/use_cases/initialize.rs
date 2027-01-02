use crate::hexagon::{
    domain::{
        document::Kind,
        document::SeedIdentity,
        document::Status,
        document::{Document, NewDocument},
        error::{MakespecError, Result},
        validation::validate_document,
    },
    ports::{
        driven::{
            project_store::{ProjectFile, ProjectStorePort},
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
        let decision = seed_decision(date)?;
        let mut files = vec![ProjectFile {
            relative_path: decision.path().to_string(),
            content: decision.raw().to_string(),
            seed: Some(SeedIdentity::of(&decision)),
        }];

        for (relative_path, content) in self.skill_files.get_files() {
            files.push(ProjectFile {
                relative_path: format!(".agents/skills/makespec/{relative_path}"),
                content: (*content).to_string(),
                seed: None,
            });
        }

        let existing = self.store.existing_documents()?;

        if !existing
            .iter()
            .any(|document| document.metadata().id().kind() == Kind::Specification)
        {
            files.push(ProjectFile {
                relative_path: "docs/specifications/.gitkeep".into(),
                content: String::new(),
                seed: None,
            });
        }

        if let Some(document) = existing
            .iter()
            .find(|document| document.metadata().id() == decision.metadata().id())
        {
            SeedIdentity::of(&decision).validate(document, decision.path())?;
            files.retain(|file| file.relative_path != document.path());
        }

        self.store.initialize(&files)
    }
}

fn seed_decision(date: &str) -> Result<Document> {
    let decision = NewDocument::new(
        Kind::Decision,
        SEED_DECISION_TITLE.to_string(),
        decision_seed_body().to_string(),
        date,
    )?
    .build(1, Status::Accepted)?;
    let errors = validate_document(&decision);

    if !errors.is_empty() {
        return Err(MakespecError::Invalid(format!(
            "built-in seed {} is invalid: {}",
            decision.metadata().id(),
            errors.join("; ")
        )));
    }

    Ok(decision)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hexagon::use_cases::tests::{SkillFilesDouble, StoreDouble};

    #[test]
    fn initialization_publishes_the_seed_the_skill_and_the_placeholder() {
        let store = StoreDouble::new(Vec::new());

        Initialize::new(&store, &SkillFilesDouble)
            .initialize("2026-11-09")
            .unwrap();

        assert_eq!(
            store.published(),
            [
                "docs/decisions/0001-use-makespec-to-manage-decisions-and-specifications.md",
                ".agents/skills/makespec/SKILL.md",
                "docs/specifications/.gitkeep",
            ]
        );
    }

    #[test]
    fn initialization_rejects_an_unrelated_record_using_the_seed_id() {
        let store = StoreDouble::new(vec![crate::hexagon::use_cases::tests::decision(
            1, "accepted",
        )]);

        let result = Initialize::new(&store, &SkillFilesDouble).initialize("2026-11-09");

        assert!(result.unwrap_err().to_string().contains("conflict"));
        assert!(store.published().is_empty());
    }
}
