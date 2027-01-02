use std::{
    env,
    io::{self, IsTerminal, Read},
    process::ExitCode,
};

use chrono::Local;
use clap::{CommandFactory, Parser, Subcommand};

use crate::{
    adapters::{
        embedded::embedded_skill_files::EmbeddedSkillFilesAdapter,
        filesystem::filesystem_project_store::FilesystemProjectStoreAdapter,
    },
    hexagon::{
        domain::{
            document::Kind,
            document::{DocumentSummary, MAX_DOCUMENT_BYTES},
            document::{Status, StatusChange},
            error::{MakespecError, Result},
        },
        ports::driver::{
            change_document_status::ChangeDocumentStatusPort, check_documents::CheckDocumentsPort,
            create_document::CreateDocumentPort, initialize::InitializePort,
            list_documents::ListDocumentsPort,
        },
        use_cases::{
            change_document_status::ChangeDocumentStatus, check_documents::CheckDocuments,
            create_document::CreateDocument, initialize::Initialize, list_documents::ListDocuments,
        },
    },
};

#[derive(Parser)]
#[command(
    name = "makespec",
    version,
    disable_version_flag = true,
    disable_help_subcommand = true,
    about = "Manage decisions and specifications in your repository"
)]
struct Cli {
    #[arg(short = 'v', long, action = clap::ArgAction::Version)]
    version: Option<bool>,
    #[command(subcommand)]
    command: Option<CommandLine>,
}

#[derive(Subcommand)]
enum CommandLine {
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

pub fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("makespec: {}", sanitize_terminal_text(&error.to_string()));

            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();

    let Some(command) = cli.command else {
        Cli::command()
            .print_help()
            .map_err(|error| MakespecError::io("standard output", error))?;
        println!();

        return Ok(());
    };

    let path =
        env::current_dir().map_err(|error| MakespecError::io("the current directory", error))?;
    let store = FilesystemProjectStoreAdapter::new(&path)?;
    let skill_files = EmbeddedSkillFilesAdapter::new();
    let initialize = Initialize::new(&store, &skill_files);
    let create_document = CreateDocument::new(&store);
    let list_documents = ListDocuments::new(&store);
    let change_document_status = ChangeDocumentStatus::new(&store);
    let check_documents = CheckDocuments::new(&store);

    match command {
        CommandLine::Init => {
            initialize.initialize(&today())?;

            let root = std::fs::canonicalize(&path)
                .map_err(|error| MakespecError::io(path.display(), error))?;

            println!(
                "Initialized Makespec in {}",
                sanitize_terminal_text(&root.display().to_string())
            );
        }
        CommandLine::New { kind, title } => {
            let body = read_stdin_bounded()?;
            let document = create_document.create(kind, title, body, &today())?;

            println!("Created {} ({})", document.metadata().id(), document.path());
        }
        CommandLine::List => {
            print_document_list(&list_documents.list()?);
        }
        CommandLine::Status {
            id,
            status,
            replacement_id,
        } => {
            let change = StatusChange::new(status, replacement_id.as_deref())?;
            let document = change_document_status.change_status(&id, change)?;

            println!(
                "{} is {}",
                document.metadata().id(),
                document.metadata().status()
            );
        }
        CommandLine::Check => {
            let errors = check_documents.check()?;

            if errors.is_empty() {
                println!("Makespec documents are valid");
            } else {
                for error in &errors {
                    eprintln!("error: {}", sanitize_terminal_text(error));
                }

                return Err(MakespecError::Invalid(format!(
                    "{} validation error(s)",
                    errors.len()
                )));
            }
        }
    }

    Ok(())
}

fn print_document_list(documents: &[DocumentSummary]) {
    if documents.is_empty() {
        println!("No records found.");

        return;
    }

    let mut has_printed_group = false;

    for (heading, kind) in [
        ("Decisions", Kind::Decision),
        ("Specifications", Kind::Specification),
    ] {
        let group: Vec<_> = documents
            .iter()
            .filter(|document| document.metadata.id().kind() == kind)
            .collect();

        if group.is_empty() {
            continue;
        }

        if has_printed_group {
            println!();
        }

        println!("{heading} ({})", group.len());
        has_printed_group = true;

        for (index, document) in group.iter().enumerate() {
            if index > 0 {
                println!();
            }

            println!(
                "  {}  {}",
                document.metadata.id(),
                sanitize_terminal_text(document.metadata.title())
            );
            println!(
                "    Status: {}  Date: {}",
                document.metadata.status(),
                sanitize_terminal_text(document.metadata.date())
            );
            println!("    Path: {}", sanitize_terminal_text(&document.path));
        }
    }
}

fn read_stdin_bounded() -> Result<String> {
    if io::stdin().is_terminal() {
        return Err(MakespecError::Invalid(
            "new reads a Markdown body from stdin; pipe a Markdown body into the command".into(),
        ));
    }

    let mut bytes = Vec::new();
    io::stdin()
        .take(MAX_DOCUMENT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| MakespecError::io("standard input", error))?;

    if bytes.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(MakespecError::Invalid(format!(
            "stdin body exceeds {} bytes",
            MAX_DOCUMENT_BYTES
        )));
    }

    String::from_utf8(bytes)
        .map_err(|_| MakespecError::Invalid("stdin body must be valid UTF-8".into()))
}

fn today() -> String {
    Local::now().date_naive().to_string()
}

fn sanitize_terminal_text(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_control() && character != '\n' {
                '\u{fffd}'
            } else {
                character
            }
        })
        .collect()
}
