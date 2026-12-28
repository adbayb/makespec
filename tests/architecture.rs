use std::{
    fs,
    path::{Path, PathBuf},
};

fn rust_files(directory: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();

    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();

        if path.is_dir() {
            files.extend(rust_files(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }

    files
}

#[test]
fn hexagon_has_no_adapter_or_host_dependencies() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let hexagon = root.join("src/hexagon");

    for path in rust_files(&hexagon) {
        let source = fs::read_to_string(&path).unwrap();

        assert!(
            !source.contains("crate::adapters"),
            "{} is a hexagon file with an adapter dependency",
            path.display()
        );
        assert!(
            !source.contains("crate::hosts"),
            "{} is a hexagon file with a host dependency",
            path.display()
        );
    }
}

#[test]
fn adapters_do_not_import_the_composition_root() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let adapters = root.join("src/adapters");

    for path in rust_files(&adapters) {
        let source = fs::read_to_string(&path).unwrap();

        assert!(
            !source.contains("crate::hosts"),
            "{} is an adapter that imports the composition root",
            path.display()
        );
    }
}

#[test]
fn domain_errors_do_not_import_infrastructure_types() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let error = fs::read_to_string(root.join("src/hexagon/domain/error.rs")).unwrap();

    assert!(!error.contains("std::io"), "domain errors import I/O");
    assert!(
        !error.contains("serde_yaml_ng"),
        "domain errors import YAML infrastructure"
    );
}

#[test]
fn adapter_implementations_and_names_follow_hexagonal_conventions() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let filesystem = fs::read_to_string(
        root.join("src/adapters/filesystem/filesystem_project_store_adapter.rs"),
    )
    .unwrap();
    let embedded =
        fs::read_to_string(root.join("src/adapters/embedded/embedded_skill_files_adapter.rs"))
            .unwrap();
    let terminal =
        fs::read_to_string(root.join("src/adapters/cli/terminal_cli_adapter.rs")).unwrap();

    assert!(filesystem.contains("impl ProjectStorePort for FilesystemProjectStoreAdapter"));
    assert!(filesystem.contains("pub(crate) struct FilesystemProjectStoreAdapter"));
    assert!(embedded.contains("impl SkillFilesPort for EmbeddedSkillFilesAdapter"));
    assert!(embedded.contains("pub(crate) struct EmbeddedSkillFilesAdapter"));
    assert!(terminal.contains("pub(crate) struct TerminalCliAdapter"));
}

#[test]
fn structure_is_flattened_with_hexagon_adapters_and_host() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let required = [
        "src/hexagon/domain/document.rs",
        "src/hexagon/ports/driver/initialize.rs",
        "src/hexagon/ports/driven/project_store.rs",
        "src/hexagon/use_cases/initialize.rs",
        "src/adapters/filesystem/filesystem_project_store_adapter.rs",
        "src/adapters/embedded/embedded_skill_files_adapter.rs",
        "src/adapters/cli/terminal_cli_adapter.rs",
        "src/hosts/cli.rs",
    ];

    for relative in required {
        assert!(
            root.join(relative).is_file(),
            "required architecture path is missing: {relative}"
        );
    }

    assert!(
        !root.join("src/modules").exists(),
        "one-module projects must not have a modules folder"
    );
}
