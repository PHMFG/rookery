use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use workspace_checks::rust_files;

use crate::documentation::{Owner, block_owner, exported_names, first_identifier};
use crate::guides::GROUPS;
use crate::{TaskResult, root};

pub const FOLDER: &str = "docs/public/reference";
const FOREIGN_IMPLS: [&str; 6] = [
    "EventEmitter<",
    "Default for",
    "Focusable for",
    "From<",
    "FromStr for",
    "Display for",
];
const ICON_LIST: &str = "icons! {";
const REEXPORT: &str = "    pub use ";
const TYPE_TEMPLATE: &str = "    ($name:ident) => {";

pub struct Reference {
    pub file: String,
    pub text: String,
}

pub fn all() -> TaskResult<Vec<Reference>> {
    let facade = fs::read_to_string(root().join("rookery/src/lib.rs"))?;
    let mut references = Vec::new();
    for guide in GROUPS.iter().flat_map(|group| group.guides) {
        let package = root().join(format!("rookery-{}", guide.file));
        if package.join("src/lib.rs").is_file() {
            references.push(Reference {
                file: format!("{}.md", guide.file),
                text: render(guide.file, &facade, &package_items(&package)?),
            });
        }
    }
    Ok(references)
}

fn render(package: &str, facade: &str, items: &BTreeMap<String, Vec<String>>) -> String {
    let path = if facade.contains(&format!(" as {package};")) {
        format!("rookery::{package}")
    } else {
        format!("rookery_{package}")
    };
    let mut text = format!(
        "The names and types of `{path}`, taken from the code. The `{package}.md` guide explains how to use them.\n\nIn a `trait`, a function with `{{ .. }}` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.\n\n```rust,ignore\n"
    );
    let parts: Vec<String> = items.values().map(|parts| parts.join("\n")).collect();
    text.push_str(&parts.join("\n\n"));
    text.push_str("\n```\n");
    text
}

fn package_items(package: &Path) -> TaskResult<BTreeMap<String, Vec<String>>> {
    let public_names = exported_names(&fs::read_to_string(package.join("src/lib.rs"))?);
    let mut files = rust_files(&package.join("src"))?;
    files.sort();
    let mut items = BTreeMap::new();
    for file in files {
        collect_items(&fs::read_to_string(file)?, &public_names, &mut items);
    }
    Ok(items)
}

fn collect_items(
    code: &str,
    public_names: &std::collections::BTreeSet<String>,
    items: &mut BTreeMap<String, Vec<String>>,
) {
    let code = code.split("\n#[cfg(test)]\nmod ").next().unwrap_or(code);
    let code = with_templates_expanded(code);
    let lines: Vec<&str> = code.lines().collect();
    for (position, line) in lines.iter().enumerate() {
        if *line == ICON_LIST {
            add(items, "Icon", icons(&lines[position + 1..]));
        } else if let Some(name) = item_name(line)
            && public_names.contains(name)
        {
            let derives = derives(&lines[..position]);
            add(
                items,
                name,
                format!("{derives}{}", declaration(&lines[position..])),
            );
        } else if line.starts_with("impl")
            && let Some(owner) = owner_name(line)
            && public_names.contains(owner)
        {
            let summary = if line.contains(" for ") {
                foreign_impl(line)
            } else if block_owner(line, public_names) == Owner::Public {
                methods(&lines[position..])
            } else {
                None
            };
            if let Some(summary) = summary {
                add(items, owner, summary);
            }
        }
    }
}

fn add(items: &mut BTreeMap<String, Vec<String>>, name: &str, text: String) {
    items.entry(name.to_owned()).or_default().push(text);
}

fn item_name(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("pub ")?;
    let rest = rest.strip_prefix("const fn ").unwrap_or(rest);
    [
        "enum ", "struct ", "trait ", "type ", "mod ", "fn ", "const ",
    ]
    .iter()
    .find_map(|kind| rest.strip_prefix(kind))
    .map(first_identifier)
}

fn owner_name(line: &str) -> Option<&str> {
    let target = match line.split_once(" for ") {
        Some((_, target)) => target,
        None => match line.strip_prefix("impl<") {
            Some(rest) => rest.split_once("> ")?.1,
            None => line.strip_prefix("impl ")?,
        },
    };
    Some(first_identifier(target)).filter(|name| !name.is_empty())
}

fn with_templates_expanded(code: &str) -> String {
    let Some((before, rest)) = code.split_once(TYPE_TEMPLATE) else {
        return code.to_owned();
    };
    let Some((template, after)) = rest.split_once("\n    };\n}\n") else {
        return code.to_owned();
    };
    let template_name = before
        .rsplit("macro_rules! ")
        .next()
        .map(first_identifier)
        .unwrap_or_default();
    let template = template.replace("\n        ", "\n");
    let mut expanded = String::new();
    for line in after.lines() {
        let type_name = line
            .strip_prefix(&format!("{template_name}!("))
            .and_then(|rest| rest.strip_suffix(");"));
        match type_name {
            Some(type_name) => expanded.push_str(&template.replace("$name", type_name)),
            None => expanded.push_str(line),
        }
        expanded.push('\n');
    }
    expanded
}

fn derives(before: &[&str]) -> String {
    let attributes = before
        .iter()
        .rposition(|line| line.is_empty() || line.starts_with('}'))
        .map_or(before, |end| &before[end + 1..]);
    let joined: String = attributes.iter().map(|line| line.trim()).collect();
    joined
        .split_once("#[derive(")
        .and_then(|(_, rest)| rest.split_once(")]"))
        .map(|(names, _)| {
            let names: Vec<&str> = names
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .collect();
            format!("#[derive({})]\n", names.join(", "))
        })
        .unwrap_or_default()
}

fn declaration(lines: &[&str]) -> String {
    let first = lines[0];
    if first.contains(" fn ") {
        return signature(lines);
    }
    if first.ends_with(';') || first.ends_with('}') {
        return first.to_owned();
    }
    let body: Vec<&str> = lines[1..]
        .iter()
        .take_while(|line| !line.starts_with(['}', ')']))
        .copied()
        .collect();
    if first.starts_with("pub mod") {
        let mut inside = reexported_actions(&body);
        let constants = public_only(&body).into_iter();
        inside.extend(
            constants
                .filter(|line| !line.starts_with(REEXPORT))
                .map(str::to_owned),
        );
        return format!("{first}\n{}\n}}", inside.join("\n"));
    }
    let visible = if first.starts_with("pub enum") {
        body
    } else if first.starts_with("pub trait") {
        return format!("{first}\n{}\n}}", trait_methods(&body).join("\n"));
    } else {
        public_only(&body)
    };
    if visible.is_empty() {
        return format!("{} {{ .. }}", first.trim_end_matches([' ', '{', '(']));
    }
    format!("{first}\n{}\n}}", visible.join("\n"))
}

fn reexported_actions(body: &[&str]) -> Vec<String> {
    body.iter()
        .filter(|line| line.starts_with(REEXPORT))
        .filter_map(|line| line.rsplit("::").next())
        .flat_map(|names| names.split(','))
        .map(|name| name.trim_matches([' ', '{', '}', ';']))
        .filter(|name| !name.is_empty())
        .map(|name| format!("    pub struct {name};"))
        .collect()
}

fn public_only<'a>(body: &[&'a str]) -> Vec<&'a str> {
    body.iter()
        .filter(|line| line.starts_with("    pub "))
        .copied()
        .collect()
}

fn methods(lines: &[&str]) -> Option<String> {
    let body: Vec<&str> = lines[1..]
        .iter()
        .take_while(|line| !line.starts_with('}'))
        .copied()
        .collect();
    let mut parts: Vec<String> = body
        .iter()
        .filter(|line| line.starts_with("    pub const ") && line.ends_with(';'))
        .map(|line| (*line).to_owned())
        .collect();
    parts.extend(signatures(&body, "    pub fn "));
    parts.extend(signatures(&body, "    pub const fn "));
    parts.extend(signatures(&body, "    pub async fn "));
    (!parts.is_empty()).then(|| format!("{}\n{}\n}}", lines[0], parts.join("\n")))
}

fn signatures(body: &[&str], start: &str) -> Vec<String> {
    body.iter()
        .enumerate()
        .filter(|(_, line)| line.starts_with(start))
        .map(|(position, _)| format!("    {}", signature(&body[position..])))
        .collect()
}

fn trait_methods(body: &[&str]) -> Vec<String> {
    body.iter()
        .enumerate()
        .filter(|(_, line)| line.starts_with("    fn "))
        .map(|(position, _)| {
            let whole = signature(&body[position..]);
            let is_provided = body[position..]
                .iter()
                .find(|line| line.ends_with(['{', ';']))
                .is_some_and(|end| end.ends_with('{'));
            match whole.strip_suffix(';').filter(|_| is_provided) {
                Some(without_semicolon) => format!("    {without_semicolon} {{ .. }}"),
                None => format!("    {whole}"),
            }
        })
        .collect()
}

fn signature(lines: &[&str]) -> String {
    let mut whole = String::new();
    for line in lines {
        let piece = line.trim();
        let glued = whole.is_empty() || whole.ends_with('(') || piece.starts_with([')', '>']);
        if !glued {
            whole.push(' ');
        }
        whole.push_str(piece);
        if piece.ends_with('{') || piece.ends_with(';') {
            break;
        }
    }
    let whole = whole.trim_end_matches(['{', ';', ' ', ',']);
    format!("{};", whole.replace(",)", ")"))
}

fn foreign_impl(line: &str) -> Option<String> {
    FOREIGN_IMPLS
        .iter()
        .any(|marker| line.contains(marker))
        .then(|| format!("{} {{}}", line.trim_end_matches([' ', '{', '}'])))
}

fn icons(lines: &[&str]) -> String {
    let names: Vec<&str> = lines
        .iter()
        .take_while(|line| !line.starts_with('}'))
        .map(|line| first_identifier(line.trim()))
        .collect();
    let rows: Vec<String> = names
        .chunks(8)
        .map(|row| format!("    {},", row.join(", ")))
        .collect();
    format!(
        "pub enum Icon {{\n{}\n    Custom(&'static [u8]),\n}}",
        rows.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "pub enum Caption {\n    Hidden,\n    Visible,\n}\n\n\
        pub struct Mosaic {\n    pub gap: f32,\n    inner: u8,\n}\n\n\
        pub struct Closed {\n    inner: u8,\n}\n\n\
        impl EventEmitter<Chosen> for Mosaic {}\n\n\
        impl Clone for Mosaic {\n    fn clone(&self) -> Self {\n    }\n}\n\n\
        impl Mosaic {\n    pub const SIDE: f32 = 4.0;\n\n    pub fn toggle(\n        &mut self,\n        cx: &mut App,\n    ) -> bool {\n        true\n    }\n\n    pub async fn rest(&self) {\n    }\n\n    fn hidden(&self) {}\n}\n\n\
        pub(crate) fn from_inside() {}\n\n\
        pub fn start(cx: &mut App) -> Result<(), Error> {\n}\n\n\
        #[cfg(test)]\nmod tests {\n}\npub fn start() {}\n";

    fn items() -> BTreeMap<String, Vec<String>> {
        let public_names = exported_names("pub use a::{Caption, Mosaic, Closed, start};");
        let mut items = BTreeMap::new();
        collect_items(CODE, &public_names, &mut items);
        items
    }

    #[test]
    fn enum_comes_out_with_all_its_variants() {
        assert_eq!(
            items()["Caption"],
            ["pub enum Caption {\n    Hidden,\n    Visible,\n}"]
        );
    }

    #[test]
    fn only_what_is_public_appears() {
        assert_eq!(
            items()["Mosaic"],
            [
                "pub struct Mosaic {\n    pub gap: f32,\n}",
                "impl EventEmitter<Chosen> for Mosaic {}",
                "impl Mosaic {\n    pub const SIDE: f32 = 4.0;\n    pub fn toggle(&mut self, cx: &mut App) -> bool;\n    pub async fn rest(&self);\n}",
            ]
        );
        assert_eq!(items()["Closed"], ["pub struct Closed { .. }"]);
    }

    #[test]
    fn free_function_comes_out_with_only_its_signature() {
        assert_eq!(
            items()["start"],
            ["pub fn start(cx: &mut App) -> Result<(), Error>;"]
        );
    }

    #[test]
    fn trait_shows_what_is_already_provided() {
        let public_names = exported_names("pub use source::Source;");
        let mut items = BTreeMap::new();
        collect_items(
            "pub trait Source {\n    fn total(&self) -> usize;\n    fn name(&self) -> String {\n        String::new()\n    }\n}\n",
            &public_names,
            &mut items,
        );
        assert_eq!(
            items["Source"],
            [
                "pub trait Source {\n    fn total(&self) -> usize;\n    fn name(&self) -> String { .. }\n}"
            ]
        );
    }

    #[test]
    fn icon_list_becomes_an_enum() {
        let public_names = exported_names("pub use icon::Icon;");
        let mut items = BTreeMap::new();
        collect_items(
            "icons! {\n    Plus => \"plus\",\n    Minus => \"minus\",\n}\n",
            &public_names,
            &mut items,
        );
        assert!(items["Icon"][0].contains("    Plus, Minus,\n"));
    }

    fn written(code: &str, public_names: &str) -> BTreeMap<String, Vec<String>> {
        let mut items = BTreeMap::new();
        collect_items(code, &exported_names(public_names), &mut items);
        items
    }

    #[test]
    fn what_the_type_already_derives_is_shown() {
        let code =
            "#[derive(\n    Clone, Copy,\n)]\n#[serde(transparent)]\npub struct Order(u32);\n";
        assert_eq!(
            written(code, "pub use a::Order;")["Order"],
            ["#[derive(Clone, Copy)]\npub struct Order(u32);"]
        );
    }

    #[test]
    fn type_made_by_a_template_appears_with_its_functions() {
        let code = "macro_rules! identifier {\n    ($name:ident) => {\n        pub struct $name(Uuid);\n\n        impl $name {\n            pub fn bytes(self) -> [u8; 16] {\n            }\n        }\n    };\n}\n\nidentifier!(ItemId);\n";
        assert_eq!(
            written(code, "pub use a::ItemId;")["ItemId"],
            [
                "pub struct ItemId(Uuid);",
                "impl ItemId {\n    pub fn bytes(self) -> [u8; 16];\n}"
            ]
        );
    }

    #[test]
    fn keyboard_actions_appear_one_by_one() {
        let code = "pub mod actions {\n    pub use crate::search::Find;\n    pub use crate::editor::{Paste, Copy};\n}\n";
        assert_eq!(
            written(code, code)["actions"],
            [
                "pub mod actions {\n    pub struct Find;\n    pub struct Paste;\n    pub struct Copy;\n}"
            ]
        );
    }

    #[test]
    fn constants_of_a_module_come_out_whole() {
        let code = "pub mod curve {\n    use super::Curve;\n\n    pub const S: Curve = new(0.5, 1.0);\n}\n";
        assert_eq!(
            written(code, code)["curve"],
            ["pub mod curve {\n    pub const S: Curve = new(0.5, 1.0);\n}"]
        );
    }
}
