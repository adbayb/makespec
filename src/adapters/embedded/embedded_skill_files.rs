use crate::hexagon::ports::driven::skill_files::SkillFilesPort;

const SKILL_FILES: &[(&str, &str)] = &[
    (
        "SKILL.md",
        include_str!("../../../.agents/skills/makespec/SKILL.md"),
    ),
    (
        "references/decision-template.md",
        include_str!("../../../.agents/skills/makespec/references/decision-template.md"),
    ),
    (
        "references/cli.md",
        include_str!("../../../.agents/skills/makespec/references/cli.md"),
    ),
    (
        "references/specification-template.md",
        include_str!("../../../.agents/skills/makespec/references/specification-template.md"),
    ),
    (
        "references/writing.md",
        include_str!("../../../.agents/skills/makespec/references/writing.md"),
    ),
];

pub(crate) struct EmbeddedSkillFilesAdapter;

impl EmbeddedSkillFilesAdapter {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl SkillFilesPort for EmbeddedSkillFilesAdapter {
    fn get_files(&self) -> &'static [(&'static str, &'static str)] {
        SKILL_FILES
    }
}
