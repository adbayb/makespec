use crate::hexagon::domain::error::Result;

pub(crate) trait CheckDocumentsPort {
    /// Returns every validation problem, prefixed by its record path. Empty means valid.
    fn check(&self) -> Result<Vec<String>>;
}
