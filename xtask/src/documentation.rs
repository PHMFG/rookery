use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use workspace_checks::rust_files;

use crate::{TaskResult, root};

const PREFIX: &str = "rookery-";
const DEPENDENCIES: &str = "docs/DEPENDENCIES.md";

pub fn require() -> TaskResult<()> {
    let mut problems = Vec::new();
    for entry in fs::read_dir(root())? {
        let package = entry?.path();
        let name = package
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if let Some(topic) = name.strip_prefix(PREFIX)
            && package.join("src/lib.rs").is_file()
        {
            let guide_path = format!("docs/public/{topic}.md");
            let written = fs::read_to_string(root().join(&guide_path)).unwrap_or_default();
            problems.extend(
                package_functions(&package)?
                    .into_iter()
                    .filter(|function| !mentions(&written, function))
                    .map(|function| format!("{guide_path}: falta a função {function}")),
            );
        }
    }
    let written = fs::read_to_string(root().join(DEPENDENCIES)).unwrap_or_default();
    problems.extend(
        dependencies(&fs::read_to_string(root().join("Cargo.toml"))?)
            .into_iter()
            .filter(|name| !written.contains(&format!("`{name}`")))
            .map(|name| format!("{DEPENDENCIES}: falta dizer por que {name} é usada")),
    );
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n").into())
    }
}

fn package_functions(package: &Path) -> TaskResult<BTreeSet<String>> {
    let public_names = exported_names(&fs::read_to_string(package.join("src/lib.rs"))?);
    let mut functions = BTreeSet::new();
    for file in rust_files(&package.join("src"))? {
        functions.extend(public_functions(&fs::read_to_string(file)?, &public_names));
    }
    Ok(functions)
}

pub fn exported_names(lib_source: &str) -> BTreeSet<String> {
    let modules = lib_source
        .lines()
        .filter_map(|line| line.strip_prefix("pub mod "));
    lib_source
        .split("pub use ")
        .skip(1)
        .filter_map(|rest| rest.split(';').next())
        .chain(modules)
        .flat_map(|list| list.split(|ch: char| !is_name_char(ch)))
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

fn public_functions(code: &str, public_names: &BTreeSet<String>) -> BTreeSet<String> {
    let mut owner = Owner::Nobody;
    let mut functions = BTreeSet::new();
    for line in code.lines() {
        if line.starts_with("#[cfg(test)]") {
            break;
        }
        if line.starts_with("impl") {
            owner = block_owner(line, public_names);
        } else if let Some(name) = line.strip_prefix("pub trait ").map(first_identifier) {
            owner = if public_names.contains(name) {
                Owner::Trait
            } else {
                Owner::Nobody
            };
        } else if line.starts_with('}') {
            owner = Owner::Nobody;
        } else if let Some(name) = function_name(line, "")
            && public_names.contains(name)
        {
            functions.insert(name.to_owned());
        } else if let Some(name) = function_name(line, "    ")
            && owner == Owner::Public
        {
            functions.insert(name.to_owned());
        } else if let Some(name) = line.strip_prefix("    fn ").map(first_identifier)
            && owner == Owner::Trait
        {
            functions.insert(name.to_owned());
        }
    }
    functions
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Nobody,
    Public,
    Trait,
}

pub fn block_owner(line: &str, public_names: &BTreeSet<String>) -> Owner {
    if line.contains(" for ") {
        return Owner::Nobody;
    }
    let after_generics = match line.strip_prefix("impl<") {
        Some(rest) => rest.split_once("> ").map_or("", |(_, type_name)| type_name),
        None => line.trim_start_matches("impl "),
    };
    if public_names.contains(first_identifier(after_generics)) {
        Owner::Public
    } else {
        Owner::Nobody
    }
}

fn function_name<'a>(line: &'a str, indent: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(indent)?.strip_prefix("pub ")?;
    let rest = rest.strip_prefix("const ").unwrap_or(rest);
    rest.strip_prefix("fn ").map(first_identifier)
}

pub fn first_identifier(text: &str) -> &str {
    let end = text
        .find(|ch: char| !is_name_char(ch))
        .unwrap_or(text.len());
    &text[..end]
}

fn is_name_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn mentions(written: &str, function: &str) -> bool {
    written
        .split(|ch: char| !is_name_char(ch))
        .any(|word| word == function)
}

fn dependencies(manifest: &str) -> Vec<String> {
    manifest
        .lines()
        .skip_while(|line| *line != "[workspace.dependencies]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter(|line| !line.contains("path = "))
        .filter_map(|line| line.split_once(" = "))
        .map(|(name, _)| name.to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_only_what_users_of_the_package_can_reach() {
        let public_names =
            exported_names("mod a;\npub use a::{Caixa, abrir};\npub use b::Contrato;\n");
        let code = "pub fn abrir() {}\npub fn escondida() {}\n\
                      impl<'a> Caixa<'a> {\n    pub const fn lado(&self) {}\n    fn dentro() {}\n}\n\
                      impl Clone for Caixa {\n    fn clone() {}\n}\n\
                      impl Outra {\n    pub fn longe() {}\n}\n\
                      pub trait Contrato {\n    fn cumprir(&self);\n}\n\
                      #[cfg(test)]\nmod testes {\n    pub fn abrir() {}\n}\n";
        let functions: Vec<_> = public_functions(code, &public_names).into_iter().collect();
        assert_eq!(functions, ["abrir", "cumprir", "lado"]);
    }

    #[test]
    fn a_mention_requires_the_whole_word() {
        assert!(mentions("use `abrir` primeiro", "abrir"));
        assert!(!mentions("use `reabrir` primeiro", "abrir"));
    }

    #[test]
    fn in_house_dependency_needs_no_reason() {
        let manifest = "[workspace.dependencies]\nrookery-ui = { path = \"rookery-ui\" }\n\
                         blake3 = \"1\"\n\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n";
        assert_eq!(dependencies(manifest), ["blake3"]);
    }
}
