use std::env;

use crate::{
    adapters::{
        cli::terminal_cli_adapter::{CommandLine, TerminalCliAdapter},
        embedded::embedded_skill_files_adapter::EmbeddedSkillFilesAdapter,
        filesystem::filesystem_project_store_adapter::FilesystemProjectStoreAdapter,
    },
    hexagon::{
        domain::document::{DocumentSummary, today},
        domain::error::{MakespecError, Result},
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
    sanitize_terminal_text,
};

pub fn run() -> Result<()> {
    let terminal = TerminalCliAdapter::new();
    let Some(command) = terminal.parse()? else {
        return Ok(());
    };

    let path = env::current_dir()?;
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

            println!(
                "Initialized Makespec in {}",
                sanitize_terminal_text(&std::fs::canonicalize(path)?.display().to_string())
            );
        }
        CommandLine::New { kind, title } => {
            let body = terminal.read_stdin_bounded()?;
            let document = create_document.create(kind, title, body, &today())?;

            println!("Created {} ({})", document.metadata.id, document.path);
        }
        CommandLine::List => {
            print_document_list(&list_documents.list()?);
        }
        CommandLine::Status {
            id,
            status,
            replacement_id,
        } => {
            let document =
                change_document_status.change_status(&id, status, replacement_id.as_deref())?;

            println!("{} is {}", document.metadata.id, document.metadata.status);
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

    for (heading, prefix) in [("Decisions", "ADR-"), ("Specifications", "RFC-")] {
        let group: Vec<_> = documents
            .iter()
            .filter(|document| document.metadata.id.starts_with(prefix))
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
                sanitize_terminal_text(&document.metadata.id),
                sanitize_terminal_text(&document.metadata.title)
            );
            println!(
                "    Status: {}  Date: {}",
                document.metadata.status,
                sanitize_terminal_text(&document.metadata.date)
            );
            println!("    Path: {}", sanitize_terminal_text(&document.path));
        }
    }
}
