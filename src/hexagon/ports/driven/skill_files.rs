pub(crate) trait SkillFilesPort {
    fn get_files(&self) -> &'static [(&'static str, &'static str)];
}
