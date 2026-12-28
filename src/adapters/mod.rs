pub mod cli;
pub mod embedded;
pub mod filesystem;

use std::io;

use crate::hexagon::domain::error::MakespecError;

impl From<io::Error> for MakespecError {
    fn from(error: io::Error) -> Self {
        Self::Invalid(format!("filesystem operation failed ({})", error.kind()))
    }
}
