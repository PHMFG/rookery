use std::fs;

use crate::{TaskResult, root};

pub const FOLDER: &str = "docs/public";
const FENCE: &str = "```";
const HIDDEN_LINE: &str = "# ";

pub struct Group {
    pub name: &'static str,
    pub guides: &'static [Guide],
}

#[derive(Clone, Copy)]
pub struct Guide {
    pub file: &'static str,
    pub name: &'static str,
}

pub const MAIN: Guide = Guide {
    file: "rookery",
    name: "Start an app",
};

pub const COMPLETE: Guide = Guide {
    file: "example",
    name: "A complete app",
};

pub const GROUPS: [Group; 3] = [
    Group {
        name: "Interface",
        guides: &[
            COMPONENTS,
            MEDIA,
            Guide {
                file: "tokens",
                name: "Colors and sizes",
            },
            Guide {
                file: "gallery",
                name: "Gallery",
            },
        ],
    },
    Group {
        name: "Library",
        guides: &[
            Guide {
                file: "store",
                name: "Store",
            },
            Guide {
                file: "search",
                name: "Search",
            },
            Guide {
                file: "indexer",
                name: "Meaning",
            },
            Guide {
                file: "preview",
                name: "Previews",
            },
        ],
    },
    Group {
        name: "App",
        guides: &[
            TERMINAL,
            TESTING,
            MEASURING,
            Guide {
                file: "files",
                name: "Files",
            },
            Guide {
                file: "update",
                name: "Updates",
            },
            Guide {
                file: "report",
                name: "Crash reports",
            },
            Guide {
                file: "macos",
                name: "macOS",
            },
        ],
    },
];

impl Guide {
    pub fn text(&self) -> TaskResult<String> {
        let path = root().join(FOLDER).join(format!("{}.md", self.file));
        fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()).into())
    }

    pub fn summary(&self) -> TaskResult<String> {
        Ok(first_paragraph(&self.text()?).to_owned())
    }
}

const COMPONENTS: Guide = Guide {
    file: "ui",
    name: "Components",
};

const MEDIA: Guide = Guide {
    file: "media",
    name: "Video and 3D",
};

const TESTING: Guide = Guide {
    file: "testing",
    name: "Testing",
};

const MEASURING: Guide = Guide {
    file: "measure",
    name: "Measuring",
};

const TERMINAL: Guide = Guide {
    file: "cli",
    name: "Command line",
};

const EXAMPLES: [(&Guide, &str); 10] = [
    (&MAIN, "rookery/examples/start.rs"),
    (&COMPLETE, "rookery/examples/album.rs"),
    (&COMPONENTS, "rookery/tests/keys/screen.rs"),
    (&COMPLETE, "rookery/tests/paste/arrival.rs"),
    (&MEDIA, "rookery-media/examples/model.rs"),
    (&TESTING, "rookery/tests/screen.rs"),
    (&TESTING, "rookery/tests/right_click.rs"),
    (&TESTING, "rookery/examples/photo.rs"),
    (&MEASURING, "rookery-measure/examples/measure.rs"),
    (&TERMINAL, "rookery-cli/examples/shelf.rs"),
];

pub fn require_examples() -> TaskResult<()> {
    for (guide, file) in EXAMPLES {
        if !guide
            .text()?
            .contains(&fs::read_to_string(root().join(file))?)
        {
            return Err(format!(
                "{FOLDER}/{}.md: the code in the guide is not the code of {file}",
                guide.file
            )
            .into());
        }
    }
    Ok(())
}

pub fn require_all() -> TaskResult<()> {
    let listed: Vec<&str> = GROUPS
        .iter()
        .flat_map(|group| group.guides)
        .chain([&MAIN, &COMPLETE])
        .map(|guide| guide.file)
        .collect();
    for entry in fs::read_dir(root().join(FOLDER))? {
        let path = entry?.path();
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        if path.extension().is_some_and(|end| end == "md") && !listed.contains(&&*name) {
            return Err(
                format!("{FOLDER}/{name}.md: missing from the xtask list of guides").into(),
            );
        }
    }
    Ok(())
}

pub fn first_paragraph(text: &str) -> &str {
    text.split("\n\n").next().unwrap_or_default().trim()
}

pub fn outside_code(text: &str, mut replace: impl FnMut(&str) -> String) -> String {
    let mut inside_code = false;
    let mut output = String::new();
    for line in text.lines() {
        let fence = line.starts_with(FENCE);
        if fence || inside_code {
            output.push_str(line);
        } else {
            output.push_str(&replace(line));
        }
        inside_code ^= fence;
        output.push('\n');
    }
    output
}

pub fn demote_headings(text: &str, levels: usize) -> String {
    outside_code(text, |line| {
        if line.starts_with('#') {
            format!("{}{line}", "#".repeat(levels))
        } else {
            line.to_owned()
        }
    })
}

pub fn with_language_named(text: &str) -> String {
    replace_fences(text, |language| match language {
        "" | "no_run" => "rust".to_owned(),
        other => other.to_owned(),
    })
}

fn replace_fences(text: &str, replace: impl Fn(&str) -> String) -> String {
    let mut inside_code = false;
    let mut output = String::new();
    for line in text.lines() {
        if let Some(language) = line.strip_prefix(FENCE) {
            inside_code = !inside_code;
            output.push_str(FENCE);
            if inside_code {
                output.push_str(&replace(language));
            }
        } else {
            output.push_str(line);
        }
        output.push('\n');
    }
    output
}

pub fn with_hidden_lines_shown(text: &str) -> String {
    let mut code = CodeBlock::Outside;
    let mut output = String::new();
    for line in text.lines() {
        if let Some(language) = line.strip_prefix(FENCE) {
            code = match (code, language) {
                (CodeBlock::Outside, "" | "no_run" | "rust") => CodeBlock::Rust,
                (CodeBlock::Outside, _) => CodeBlock::Other,
                _ => CodeBlock::Outside,
            };
        }
        let shown = match code {
            CodeBlock::Rust => line.strip_prefix(HIDDEN_LINE).unwrap_or(line),
            CodeBlock::Outside | CodeBlock::Other => line,
        };
        output.push_str(shown);
        output.push('\n');
    }
    output
}

#[derive(Clone, Copy)]
enum CodeBlock {
    Outside,
    Rust,
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUIDE: &str =
        "Adds.\n\n# Open\n\n```no_run\n# use a::B;\nopen();\n```\n\n```bash\n# cargo\n```\n";

    #[test]
    fn only_the_heading_is_demoted_and_the_hidden_line_stays() {
        let text = demote_headings(GUIDE, 2);
        assert!(text.contains("\n### Open\n"));
        assert!(text.contains("\n# use a::B;\n"));
    }

    #[test]
    fn hidden_line_shows_up_without_its_marker() {
        assert!(with_hidden_lines_shown(GUIDE).contains("\nuse a::B;\n"));
    }

    #[test]
    fn shell_comment_is_not_a_hidden_line() {
        assert!(with_hidden_lines_shown(GUIDE).contains("\n# cargo\n"));
    }

    #[test]
    fn code_without_a_language_is_rust() {
        let text = with_language_named(GUIDE);
        assert!(text.contains("```rust\n# use"));
        assert!(text.contains("```bash\n"));
        assert_eq!(text.matches("```\n").count(), 2);
    }

    #[test]
    fn summary_is_the_first_paragraph() {
        assert_eq!(first_paragraph(GUIDE), "Adds.");
    }
}
