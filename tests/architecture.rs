use std::{
    fs,
    path::{Path, PathBuf},
};

use syn::{
    Attribute, ItemMod, ItemUse, UseTree,
    visit::{self, Visit},
};

/// Crates the hexagon may use, as recorded in ADR-0006: pure parsing, formatting, and errors.
const HEXAGON_CRATES: [&str; 6] = [
    "chrono",
    "deunicode",
    "pulldown_cmark",
    "serde",
    "serde_yaml_ng",
    "thiserror",
];
/// Manifest dependencies, checked against the hexagon allow list.
const MANIFEST: &str = include_str!("../Cargo.toml");
/// Paths through which the hexagon would perform I/O or read values that vary between runs.
const HEXAGON_BANNED: [&str; 10] = [
    "std::env",
    "std::fs",
    "std::io",
    "std::net",
    "std::process",
    "std::thread",
    "std::time",
    "std::os",
    "chrono::Local",
    "chrono::Utc",
];

#[test]
fn production_sources_follow_the_dependency_rules() {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files = rust_files(&sources);
    let mut violations = Vec::new();

    for path in &files {
        let module = module_of(path.strip_prefix(&sources).unwrap());
        let source = fs::read_to_string(path).unwrap();

        violations.extend(violations_in(&module, &source));
    }

    assert!(
        files
            .iter()
            .any(|path| path.ends_with("hexagon/domain/document.rs")),
        "the scan found no hexagon"
    );
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}

#[test]
fn forbidden_dependencies_are_detected() {
    for (module, source) in [
        ("hexagon::domain::a", "use crate::{adapters::filesystem};"),
        ("hexagon::domain::a", "use crate::hexagon::ports::driven;"),
        ("hexagon::domain::a", "use super::super::use_cases::b;"),
        ("hexagon::domain::a", "fn f() { std::fs::read(\"a\"); }"),
        ("hexagon::domain::a", "use std::{fs, path::Path};"),
        ("hexagon::domain::a", "use chrono::{Local, NaiveDate};"),
        ("hexagon::domain::a", "fn f() { chrono::Utc::now(); }"),
        ("hexagon::domain::a", "use sha2::Digest;"),
        (
            "hexagon::ports::driver::a",
            "use crate::hexagon::ports::driven::b;",
        ),
        ("hexagon::use_cases::a", "use crate::adapters::embedded::b;"),
        ("adapters::filesystem::a", "use crate::adapters::embedded;"),
        ("adapters::filesystem::a", "use crate::hosts::cli;"),
    ] {
        assert!(
            !violations_in(module, source).is_empty(),
            "`{source}` should be rejected in {module}"
        );
    }
}

#[test]
fn allowed_dependencies_pass() {
    for (module, source) in [
        ("hexagon::domain::a", "use super::b;"),
        (
            "hexagon::domain::a",
            "use std::{collections::BTreeMap, path};",
        ),
        ("hexagon::domain::a", "use chrono::NaiveDate;"),
        (
            "hexagon::use_cases::a",
            "use crate::hexagon::{domain::b, ports::driven::c};",
        ),
        ("adapters::filesystem::a", "use crate::hexagon::domain::b;"),
        ("adapters::filesystem::a", "use std::fs;"),
        ("hosts::cli", "use crate::adapters::filesystem;"),
        (
            "hexagon::domain::a",
            "#[cfg(test)] mod tests { use std::fs; }",
        ),
    ] {
        assert_eq!(
            violations_in(module, source),
            Vec::<String>::new(),
            "`{source}` should be allowed in {module}"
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
    let filesystem =
        fs::read_to_string(root.join("src/adapters/filesystem/filesystem_project_store.rs"))
            .unwrap();
    let embedded =
        fs::read_to_string(root.join("src/adapters/embedded/embedded_skill_files.rs")).unwrap();

    assert!(filesystem.contains("impl ProjectStorePort for FilesystemProjectStoreAdapter"));
    assert!(filesystem.contains("pub(crate) struct FilesystemProjectStoreAdapter"));
    assert!(embedded.contains("impl SkillFilesPort for EmbeddedSkillFilesAdapter"));
    assert!(embedded.contains("pub(crate) struct EmbeddedSkillFilesAdapter"));
}

#[test]
fn structure_is_flattened_with_hexagon_adapters_and_host() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let required = [
        "src/hexagon/domain/document.rs",
        "src/hexagon/ports/driver/initialize.rs",
        "src/hexagon/ports/driven/project_store.rs",
        "src/hexagon/use_cases/initialize.rs",
        "src/adapters/filesystem/filesystem_project_store.rs",
        "src/adapters/embedded/embedded_skill_files.rs",
        "src/hosts/cli/mod.rs",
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
    assert!(
        !root.join("src/adapters/cli").exists(),
        "CLI concerns must live in src/hosts rather than src/adapters"
    );
}

/// Collects every path a production item names, through `use` trees or written in full. Paths
/// inside macro invocations are not parsed.
#[derive(Default)]
struct Paths {
    inline_modules: Vec<String>,
    found: Vec<(Vec<String>, Vec<String>)>,
}

impl Paths {
    fn add(&mut self, segments: Vec<String>) {
        self.found.push((self.inline_modules.clone(), segments));
    }

    fn add_tree(&mut self, prefix: &[String], tree: &UseTree) {
        let joined = |segment: String| [prefix, &[segment]].concat();

        match tree {
            UseTree::Path(path) => self.add_tree(&joined(path.ident.to_string()), &path.tree),
            UseTree::Name(name) => self.add(joined(name.ident.to_string())),
            UseTree::Rename(rename) => self.add(joined(rename.ident.to_string())),
            UseTree::Glob(_) => self.add(prefix.to_vec()),
            UseTree::Group(group) => {
                for item in &group.items {
                    self.add_tree(prefix, item);
                }
            }
        }
    }
}

impl<'ast> Visit<'ast> for Paths {
    fn visit_item_mod(&mut self, item: &'ast ItemMod) {
        if is_test_only(&item.attrs) {
            return;
        }

        self.inline_modules.push(item.ident.to_string());
        visit::visit_item_mod(self, item);
        self.inline_modules.pop();
    }

    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        if !is_test_only(&item.attrs) {
            self.add_tree(&[], &item.tree);
        }
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        if path.segments.len() > 1 {
            self.add(
                path.segments
                    .iter()
                    .map(|segment| segment.ident.to_string())
                    .collect(),
            );
        }

        visit::visit_path(self, path);
    }
}

fn is_test_only(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        attribute.path().is_ident("cfg")
            && attribute
                .parse_args::<syn::Ident>()
                .is_ok_and(|condition| condition == "test")
    })
}

fn violations_in(module: &str, source: &str) -> Vec<String> {
    let mut paths = Paths::default();

    paths.visit_file(&syn::parse_file(source).expect("source must parse"));

    paths
        .found
        .into_iter()
        .filter_map(|(inline_modules, segments)| {
            let mut current: Vec<String> = module.split("::").map(str::to_string).collect();

            current.extend(inline_modules);

            let target = absolute(&current, segments);

            (!is_allowed(module, &target))
                .then(|| format!("{module} must not depend on {}", target.join("::")))
        })
        .collect()
}

/// Rewrites `self` and `super` paths as `crate` paths.
fn absolute(current: &[String], segments: Vec<String>) -> Vec<String> {
    let parents = segments.iter().take_while(|part| *part == "super").count();
    let is_relative = parents > 0 || segments.first().is_some_and(|part| part == "self");

    if !is_relative {
        return segments;
    }

    let skipped = parents.max(1);
    let base = &current[..current.len().saturating_sub(parents)];

    std::iter::once("crate".to_string())
        .chain(base.iter().cloned())
        .chain(segments.into_iter().skip(skipped))
        .collect()
}

fn is_allowed(module: &str, target: &[String]) -> bool {
    let path = target.join("::");
    let starts_with = |prefix: &str| path == prefix || path.starts_with(&format!("{prefix}::"));
    let inside = |prefix: &str| module == prefix || module.starts_with(&format!("{prefix}::"));
    let is_internal = target[0] == "crate";

    if inside("hosts") {
        return true;
    }

    if inside("adapters") {
        let own: Vec<_> = module.split("::").take(2).collect();

        return !is_internal
            || starts_with("crate::hexagon")
            || starts_with(&format!("crate::{}", own.join("::")))
            || module == "adapters";
    }

    if !inside("hexagon") {
        return true;
    }

    if HEXAGON_BANNED.iter().any(|banned| starts_with(banned)) {
        return false;
    }

    if !is_internal {
        return !is_dependency(&target[0]) || HEXAGON_CRATES.contains(&target[0].as_str());
    }

    let layers: &[&str] = if inside("hexagon::domain") {
        &["domain"]
    } else if inside("hexagon::ports::driver") {
        &["domain", "ports::driver"]
    } else if inside("hexagon::ports::driven") {
        &["domain", "ports::driven"]
    } else {
        &["domain", "ports", "use_cases"]
    };

    layers
        .iter()
        .any(|layer| starts_with(&format!("crate::hexagon::{layer}")))
}

fn is_dependency(name: &str) -> bool {
    MANIFEST
        .lines()
        .skip_while(|line| *line != "[dependencies]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once('=').map(|(key, _)| key.trim()))
        .any(|key| key.replace('-', "_") == name)
}

fn module_of(relative: &Path) -> String {
    let mut parts: Vec<_> = relative
        .with_extension("")
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();

    if parts.last().is_some_and(|part| part == "mod") {
        parts.pop();
    }

    parts.join("::")
}

fn rust_files(directory: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();

    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();

        if path.is_dir() {
            files.extend(rust_files(&path));
        } else if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".rs"))
        {
            files.push(path);
        }
    }

    files
}
