use crate::hexagon::domain::error::Result;

pub(crate) trait InitializePort {
    fn initialize(&self, date: &str) -> Result<()>;
}
