/// The agent skill installed by initialization.
pub(crate) trait SkillFilesPort {
    /// Pairs of path, relative to the skill directory with `/` separators, and UTF-8 content.
    fn get_files(&self) -> &'static [(&'static str, &'static str)];
}
