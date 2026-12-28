use crate::hexagon::error::Result;

pub(crate) trait InitializePort {
    fn initialize(&self, date: &str, skill_files: &[(&str, &str)]) -> Result<()>;
}
