use std::{fs, iter};

use crate::guides::{
    self, COMPLETE, GROUPS, Guide, MAIN, demote_headings, first_paragraph, with_hidden_lines_shown,
    with_language_named,
};
use crate::{TaskResult, reference, root};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const SITE: &str = "https://phmfg.github.io/rookery";
pub const FOLDER: &str = "docs/ai";
const TEMPLATE: &str = "docs/ai/template.md";
const REPOSITORY: &str = "https://github.com/PHMFG/rookery";

#[derive(Debug, PartialEq, Eq)]
struct Folders {
    guides: &'static str,
    reference: &'static str,
}

struct Generated {
    path: String,
    text: String,
}

pub fn generate() -> TaskResult<()> {
    fs::create_dir_all(root().join(reference::FOLDER))?;
    for generated in generated_files()? {
        fs::write(root().join(&generated.path), generated.text)?;
        println!("{}", generated.path);
    }
    Ok(())
}

pub fn require() -> TaskResult<()> {
    guides::require_all()?;
    guides::require_examples()?;
    for generated in generated_files()? {
        if fs::read_to_string(root().join(&generated.path)).unwrap_or_default() != generated.text {
            return Err(format!(
                "{}: the guides or the code changed. Run: cargo xtask ai",
                generated.path
            )
            .into());
        }
    }
    Ok(())
}

fn generated_files() -> TaskResult<Vec<Generated>> {
    let mut files = vec![
        Generated {
            path: format!("{FOLDER}/SKILL.md"),
            text: skill()?,
        },
        Generated {
            path: format!("{FOLDER}/llms.txt"),
            text: index()?,
        },
    ];
    for reference in reference::all()? {
        files.push(Generated {
            path: format!("{}/{}", reference::FOLDER, reference.file),
            text: reference.text,
        });
    }
    Ok(files)
}

fn folders_of_version(version: &str) -> Folders {
    if version == "0.2.0" {
        Folders {
            guides: "docs/publica",
            reference: "referencia",
        }
    } else {
        Folders {
            guides: guides::FOLDER,
            reference: "reference",
        }
    }
}

fn guides_on_github(version: &str) -> String {
    let folder = folders_of_version(version).guides;
    format!("{REPOSITORY}/tree/v{version}/{folder}")
}

fn skill() -> TaskResult<String> {
    let template = fs::read_to_string(root().join(TEMPLATE))?;
    let folders = folders_of_version(VERSION);
    let start = demote_headings(
        &with_language_named(&with_hidden_lines_shown(&MAIN.text()?)),
        2,
    );
    Ok(template
        .replace("{{address}}", &guides_on_github(VERSION))
        .replace("{{folder}}", folders.guides)
        .replace("{{reference}}", folders.reference)
        .replace("{{version}}", VERSION)
        .replace("{{guides}}", guide_table()?.trim_end())
        .replace("{{start}}", start.trim_end()))
}

fn guide_table() -> TaskResult<String> {
    let mut table = "| Guide | What is in it |\n| :- | :- |\n".to_owned();
    for guide in iter::once(&COMPLETE).chain(GROUPS.iter().flat_map(|group| group.guides)) {
        table.push_str(&format!("| `{}.md` | {} |\n", guide.file, guide.summary()?));
    }
    Ok(table)
}

fn index() -> TaskResult<String> {
    let start = MAIN.text()?;
    let mut index = format!(
        "# rookery\n\n> {}\n\nComponents and functions have English names. macOS only. These guides are for version {VERSION}.\n\n## Get started\n\n",
        first_paragraph(&start)
    );
    index.push_str(&index_line(&MAIN)?);
    index.push_str(&index_line(&COMPLETE)?);
    index.push_str(&format!(
        "- [Skill]({SITE}/SKILL.md): The same start, in one file for agents that read skills\n"
    ));
    for group in &GROUPS {
        index.push_str(&format!("\n## {}\n\n", group.name));
        for guide in group.guides {
            index.push_str(&index_line(guide)?);
        }
    }
    Ok(index)
}

fn index_line(guide: &Guide) -> TaskResult<String> {
    Ok(format!(
        "- [{}]({SITE}/guides/{}.md): {}\n",
        guide.name,
        guide.file,
        guide.summary()?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_published_before_the_change_keeps_its_folders() {
        assert_eq!(
            guides_on_github("0.2.0"),
            "https://github.com/PHMFG/rookery/tree/v0.2.0/docs/publica"
        );
    }

    #[test]
    fn new_version_uses_the_folders_that_exist_here() {
        let folders = folders_of_version("0.3.0");
        let guides = root().join(folders.guides);
        assert!(guides.is_dir());
        assert!(guides.join(folders.reference).is_dir());
        assert!(guides_on_github("0.3.0").contains("/tree/v0.3.0/"));
    }

    #[test]
    fn skill_sends_nobody_to_main() {
        let skill = skill().expect("the skill builds");
        assert!(!skill.contains("/tree/main/"));
        assert!(!skill.contains("{{"));
    }
}
