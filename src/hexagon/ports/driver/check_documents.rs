use crate::hexagon::error::Result;

pub(crate) trait CheckDocumentsPort {
    fn check(&self) -> Result<Vec<String>>;
}
