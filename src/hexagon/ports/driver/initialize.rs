use crate::hexagon::domain::error::Result;

pub(crate) trait InitializePort {
    /// Creates the adoption decision dated `date` (`YYYY-MM-DD`), the document directories, and the
    /// agent skill. Running it again keeps matching files; a conflicting file fails the call.
    fn initialize(&self, date: &str) -> Result<()>;
}
