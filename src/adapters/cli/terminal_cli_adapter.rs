use std::io::{self, IsTerminal, Read};

use clap::{CommandFactory, Parser, Subcommand};

use crate::hexagon::{
    domain::document::{Kind, MAX_DOCUMENT_BYTES, Status},
    domain::error::{MakespecError, Result},
};

#[derive(Parser)]
#[command(
    name = "makespec",
    version,
    disable_version_flag = true,
    disable_help_subcommand = true,
    about = "Manage decisions and specifications in your repository"
)]
pub(crate) struct Cli {
    #[arg(short = 'v', long, action = clap::ArgAction::Version)]
    version: Option<bool>,
    #[command(subcommand)]
    pub(crate) command: Option<CommandLine>,
}

#[derive(Subcommand)]
pub(crate) enum CommandLine {
    Init,
    New {
        #[arg(value_name = "decision|specification")]
        kind: Kind,
        title: String,
    },
    List,
    Status {
        id: String,
        status: Status,
        replacement_id: Option<String>,
    },
    Check,
}

pub(crate) struct TerminalCliAdapter;

impl TerminalCliAdapter {
    pub(crate) fn new() -> Self {
        Self
    }

    pub(crate) fn parse(&self) -> Result<Option<CommandLine>> {
        let cli = Cli::parse();

        if cli.command.is_none() {
            Cli::command().print_help()?;
            println!();
        }

        Ok(cli.command)
    }

    pub(crate) fn read_stdin_bounded(&self) -> Result<String> {
        if io::stdin().is_terminal() {
            return Err(MakespecError::Invalid(
                "new reads a Markdown body from stdin; pipe a Markdown body into the command"
                    .into(),
            ));
        }

        let mut bytes = Vec::new();
        io::stdin()
            .take(MAX_DOCUMENT_BYTES + 1)
            .read_to_end(&mut bytes)?;

        if bytes.len() as u64 > MAX_DOCUMENT_BYTES {
            return Err(MakespecError::Invalid(format!(
                "stdin body exceeds {MAX_DOCUMENT_BYTES} bytes"
            )));
        }

        String::from_utf8(bytes)
            .map_err(|_| MakespecError::Invalid("stdin body must be valid UTF-8".into()))
    }
}
