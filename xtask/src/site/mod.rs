mod appearance;
mod figures;
mod pages;

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::guides::{COMPLETE, GROUPS, MAIN, with_hidden_lines_shown, with_language_named};
use crate::{TaskResult, ai, reference, root};

const OUTPUT: &str = "target/site";
const SITE_SOURCES: &str = "docs/site";
const IMAGES: &str = "docs/public/images";
const COVER: &str = "docs/brand/capa.png";
const FONTS: [(&str, &str); 3] = [
    ("rookery-ui/fonts", "Sora-Regular.ttf"),
    ("rookery-ui/fonts", "Sora-SemiBold.ttf"),
    ("third-party", "LICENSE-sora.txt"),
];
const THEME_FILES: [&str; 3] = ["style.css", "motion.js", "site.js"];
const UNUSED: [&str; 10] = [
    "book-",
    "clipboard-",
    "css",
    "elasticlunr-",
    "favicon-",
    "fonts",
    "mark-",
    "searcher-",
    "toc-",
    "toc.",
];
const BOOK: &str = r#"[book]
title = "rookery"
language = "en"
src = "src"

[build]
build-dir = "livro"
create-missing = false

[output.html]
theme = "theme"
additional-css = ["theme/colors.css", "theme/style.css"]
additional-js = ["theme/motion.js", "theme/site.js"]
site-url = "/rookery/"
no-section-label = true
smart-punctuation = false

[output.html.playground]
runnable = false
copyable = false

[output.html.print]
enable = false
"#;

pub fn build() -> TaskResult<()> {
    let destination = root().join(OUTPUT);
    if destination.exists() {
        fs::remove_dir_all(&destination)?;
    }
    write(&destination.join("book.toml"), BOOK)?;
    for page in pages::all()? {
        write(&destination.join("src").join(page.file), &page.text)?;
    }
    copy_non_text(&destination.join("src"))?;
    write_theme(&destination.join("theme"))?;
    run_mdbook(&destination)?;
    let book = destination.join("livro");
    remove_unused(&book)?;
    deliver_to_agents(&book)?;
    println!("{}", book.join("index.html").display());
    Ok(())
}

pub fn require() -> TaskResult<()> {
    pages::all()?;
    appearance::page_template()?;
    Ok(())
}

fn write(path: &Path, text: &str) -> TaskResult<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()).into())
}

fn copy(source: &Path, destination: &Path) -> TaskResult<()> {
    if source.is_dir() {
        fs::create_dir_all(destination)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy(&entry.path(), &destination.join(entry.file_name()))?;
        }
        return Ok(());
    }
    fs::copy(source, destination)
        .map(|_| ())
        .map_err(|error| format!("{}: {error}", source.display()).into())
}

fn copy_non_text(pages: &Path) -> TaskResult<()> {
    copy(&root().join(IMAGES), &pages.join("images"))?;
    copy(&root().join(COVER), &pages.join("images/cover.png"))?;
    copy(
        &root().join(SITE_SOURCES).join("icon.svg"),
        &pages.join("icon.svg"),
    )?;
    fs::create_dir_all(pages.join("typefaces"))?;
    for (folder, name) in FONTS {
        copy(
            &root().join(folder).join(name),
            &pages.join("typefaces").join(name),
        )?;
    }
    Ok(())
}

fn write_theme(theme: &Path) -> TaskResult<()> {
    write(&theme.join("index.hbs"), &appearance::page_template()?)?;
    write(&theme.join("colors.css"), &appearance::colors())?;
    for name in THEME_FILES {
        copy(&root().join(SITE_SOURCES).join(name), &theme.join(name))?;
    }
    Ok(())
}

fn run_mdbook(destination: &Path) -> TaskResult<()> {
    let output = Command::new("mdbook")
        .arg("build")
        .arg(destination)
        .output()
        .map_err(|error| {
            format!("mdbook: {error}. To install it: cargo install mdbook --version 0.5.4 --locked")
        })?;
    let written = String::from_utf8_lossy(&output.stderr).into_owned();
    if output.status.success() && !written.contains("WARN") && !written.contains("ERROR") {
        Ok(())
    } else {
        Err(written.into())
    }
}

fn remove_unused(book: &Path) -> TaskResult<()> {
    for entry in fs::read_dir(book)? {
        let path = entry?.path();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if path.is_dir() && UNUSED.contains(&name.as_str()) {
            fs::remove_dir_all(&path)?;
        } else if path.is_file()
            && (name.ends_with(".css") || UNUSED.iter().any(|unused| name.starts_with(unused)))
        {
            fs::remove_file(&path)?;
        }
    }
    Ok(())
}

fn deliver_to_agents(book: &Path) -> TaskResult<()> {
    copy(
        &root().join(ai::FOLDER).join("SKILL.md"),
        &book.join("SKILL.md"),
    )?;
    copy(
        &root().join(ai::FOLDER).join("llms.txt"),
        &book.join("llms.txt"),
    )?;
    let ai_page = book.join("ai.html");
    let page = fs::read_to_string(&ai_page)?.replace("\"SKILL.html\"", "\"SKILL.md\"");
    write(&ai_page, &page)?;
    let guides = GROUPS.iter().flat_map(|group| group.guides);
    for guide in guides.chain([&MAIN, &COMPLETE]) {
        let text = with_language_named(&with_hidden_lines_shown(&guide.text()?));
        let path = book.join("guides").join(format!("{}.md", guide.file));
        write(&path, &text)?;
    }
    for reference in reference::all()? {
        let path = book.join("guides/reference").join(reference.file);
        write(&path, &reference.text)?;
    }
    Ok(())
}
