use std::fs;

use super::SITE_SOURCES;
use super::figures::{FIGURES, TOP, motion, photo};
use crate::ai::{self, SITE, VERSION};
use crate::guides::{
    COMPLETE, GROUPS, Guide, MAIN, demote_headings, outside_code, with_language_named,
};
use crate::{TaskResult, reference, root};

const HOME: Guide = Guide {
    file: "index",
    name: "Início",
};
const START: Guide = Guide {
    file: "comecar",
    name: MAIN.name,
};
const WITH_AI: Guide = Guide {
    file: "ia",
    name: "Use com IA",
};
const MOTIONS: Guide = Guide {
    file: "movimentos",
    name: "Movimentos",
};
const PARTS_HEADING: &str = "As partes";
const COVER: &str = "<figure class=\"foto capa\"><img src=\"imagens/capa.png\" width=\"1280\" \
                    height=\"640\" alt=\"rookery: Componentes e assets para apps em Rust\"></figure>";

pub struct Page {
    pub file: String,
    pub text: String,
}

pub fn order() -> Vec<Guide> {
    let mut order = vec![HOME, START, COMPLETE, WITH_AI];
    for guide in GROUPS.iter().flat_map(|group| group.guides) {
        order.push(*guide);
        if guide.file == "ui" {
            order.push(MOTIONS);
        }
    }
    order
}

pub fn icon(file: &str) -> &'static str {
    match file {
        "index" => "inicio",
        "comecar" => "codigo",
        "example" => "navegador",
        "ia" => "robo",
        "ui" => "blocos",
        "movimentos" => "tocar",
        "tokens" => "cor",
        "gallery" => "mosaico",
        "store" => "biblioteca",
        "search" => "buscar",
        "indexer" => "significado",
        "preview" => "imagem",
        "cli" => "terminal",
        "testing" => "tarefa",
        "update" => "atualizar",
        "report" => "aviso",
        _ => "janela",
    }
}

pub fn all() -> TaskResult<Vec<Page>> {
    let references = reference::all()?;
    let has_names = |file: &str| {
        references
            .iter()
            .any(|reference| reference.file == format!("{file}.md"))
    };
    let mut pages = vec![
        Page {
            file: "SUMMARY.md".into(),
            text: table_of_contents(&references),
        },
        Page {
            file: "404.md".into(),
            text: site_page("404")?,
        },
        Page {
            file: "index.md".into(),
            text: site_page("inicio")?,
        },
    ];
    for guide in order().iter().skip(1) {
        let text = match guide.file {
            "ia" | "movimentos" => site_page(guide.file)?,
            "comecar" => guide_page(guide, &start()?, false)?,
            file => guide_page(guide, &guide.text()?, has_names(file))?,
        };
        pages.push(Page {
            file: format!("{}.md", guide.file),
            text: format!("{text}\n{}\n", neighbors(guide.file)),
        });
    }
    for reference in &references {
        pages.push(Page {
            text: names_page(reference),
            file: format!("referencia/{}", reference.file),
        });
    }
    check_figures(&pages)?;
    Ok(pages)
}

fn table_of_contents(references: &[reference::Reference]) -> String {
    let mut table_of_contents = "# Sumário\n\n".to_owned();
    for guide in order() {
        table_of_contents.push_str(&format!("- [{}]({}.md)\n", guide.name, guide.file));
    }
    for reference in references {
        let package = reference.file.trim_end_matches(".md");
        table_of_contents.push_str(&format!(
            "- [Nomes e tipos: {package}](referencia/{})\n",
            reference.file
        ));
    }
    table_of_contents
}

fn start() -> TaskResult<String> {
    let text = MAIN.text()?;
    let (parts, section) = text
        .split_once(&format!("\n# {}\n", MAIN.name))
        .ok_or("rookery.md: falta a parte Começar um app")?;
    Ok(format!(
        "{}\n\n# {PARTS_HEADING}\n\n{parts}",
        section.trim()
    ))
}

fn guide_page(guide: &Guide, text: &str, has_names: bool) -> TaskResult<String> {
    let text = with_language_named(&demote_headings(text, levels(text)));
    let text = with_figures(guide.file, &with_links(&text, ""))?;
    let (summary, rest) = text.split_once("\n\n").unwrap_or((&text, ""));
    let names = if has_names {
        let link = format!("referencia/{}.html", guide.file);
        buttons(&[("comum", "codigo", &link, "Nomes e tipos")])
    } else {
        String::new()
    };
    let at_top = top_figure(guide.file)?;
    Ok(format!(
        "# {}\n\n{summary}\n\n{names}\n\n{at_top}\n\n{rest}",
        title(guide.name)
    ))
}

fn names_page(reference: &reference::Reference) -> String {
    let package = reference.file.trim_end_matches(".md");
    format!(
        "# nomes e tipos: {package}\n\n{}",
        with_links(&reference.text, "../")
    )
}

fn levels(text: &str) -> usize {
    let mut levels = 0;
    outside_code(text, |line| {
        if line.starts_with("# ") {
            levels = 1;
        }
        line.to_owned()
    });
    levels
}

fn title(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .map(|first| first.to_lowercase().chain(chars).collect())
        .unwrap_or_default()
}

fn with_links(text: &str, to_root: &str) -> String {
    let guides: Vec<Guide> = order().into_iter().chain([MAIN]).collect();
    outside_code(text, |line| {
        guides.iter().fold(line.to_owned(), |line, guide| {
            let page = if guide.file == MAIN.file {
                START.file
            } else {
                guide.file
            };
            line.replace(
                &format!("`{}.md`", guide.file),
                &format!("[{}]({to_root}{page}.md)", guide.name),
            )
        })
    })
}

fn with_figures(guide: &str, text: &str) -> TaskResult<String> {
    let mut missing = Ok(());
    let with_figures = outside_code(text, |line| {
        let section = line.trim_start_matches('#').trim();
        let of_section = FIGURES.iter().find(|figure| {
            line.starts_with('#') && figure.guide == guide && figure.section == section
        });
        let Some(figure) = of_section else {
            return line.to_owned();
        };
        let mut output = line.to_owned();
        for (name, description) in figure.images {
            match photo(name, description) {
                Ok(photo) => output.push_str(&format!("\n\n{photo}\n")),
                Err(error) => missing = Err(error),
            }
        }
        output
    });
    missing.map(|()| with_figures)
}

fn top_figure(guide: &str) -> TaskResult<String> {
    let images: TaskResult<Vec<String>> = FIGURES
        .iter()
        .filter(|figure| figure.guide == guide && figure.section == TOP)
        .flat_map(|figure| figure.images)
        .map(|(name, description)| photo(name, description))
        .collect();
    Ok(images?.join("\n\n"))
}

fn check_figures(pages: &[Page]) -> TaskResult<()> {
    for figure in &FIGURES {
        let page = pages
            .iter()
            .find(|page| page.file == format!("{}.md", figure.guide));
        for (name, _) in figure.images {
            let is_placed =
                page.is_some_and(|page| page.text.contains(&format!("imagens/{name}-")));
            if !is_placed {
                return Err(format!(
                    "{}.md: não há a parte \"{}\" para a imagem {name}",
                    figure.guide, figure.section
                )
                .into());
            }
        }
    }
    Ok(())
}

fn neighbors(file: &str) -> String {
    let order = order();
    let Some(position) = order.iter().position(|guide| guide.file == file) else {
        return String::new();
    };
    let drawing = |name: &str| {
        format!("<svg class=\"i\" aria-hidden=\"true\"><use href=\"#icone-{name}\"/></svg>")
    };
    let previous = position.checked_sub(1).map(|previous| &order[previous]);
    let next = order.get(position + 1);
    let mut links = String::new();
    if let Some(guide) = previous {
        links.push_str(&format!(
            "<a class=\"botao varre\" rel=\"prev\" href=\"{}.html\">{}{}</a>",
            guide.file,
            drawing("esquerda"),
            guide.name
        ));
    }
    if let Some(guide) = next {
        links.push_str(&format!(
            "<a class=\"botao varre fim\" rel=\"next\" href=\"{}.html\">{}{}</a>",
            guide.file,
            guide.name,
            drawing("direita")
        ));
    }
    format!("<nav class=\"vizinhas\" aria-label=\"Páginas vizinhas\">{links}</nav>")
}

fn buttons(buttons: &[(&str, &str, &str, &str)]) -> String {
    let written: Vec<String> = buttons
        .iter()
        .map(|(emphasis, icon, url, name)| {
            format!(
                "<a class=\"botao varre {emphasis}\" href=\"{url}\">\
                 <svg class=\"i\" aria-hidden=\"true\"><use href=\"#icone-{icon}\"/></svg>{name}</a>"
            )
        })
        .collect();
    format!("<div class=\"botoes\">{}</div>", written.concat())
}

fn site_page(name: &str) -> TaskResult<String> {
    let path = root().join(SITE_SOURCES).join(format!("{name}.md"));
    let text = fs::read_to_string(&path)
        .map_err(|error| format!("{}: {error}", path.display()))?
        .replace("[[site]]", SITE)
        .replace("[[versao]]", VERSION);
    let mut output = Vec::new();
    for block in text.split("\n\n") {
        output.push(replace_directives(block.trim_end())?);
    }
    Ok(format!("{}\n", output.join("\n\n")))
}

fn replace_directives(block: &str) -> TaskResult<String> {
    let directives: Option<Vec<&str>> = block
        .lines()
        .map(|line| line.strip_prefix("[[")?.strip_suffix("]]"))
        .collect();
    let Some(directives) = directives.filter(|directives| !directives.is_empty()) else {
        return Ok(block.to_owned());
    };
    let replacements: TaskResult<Vec<String>> = directives
        .iter()
        .map(|directive| replace(directive))
        .collect();
    let replacements = replacements?;
    let wrap = |class: &str| format!("<div class=\"{class}\">{}</div>", replacements.concat());
    Ok(match directives[0].split(' ').next() {
        Some("botao") => wrap("botoes"),
        Some("movimento") => wrap("movimentos"),
        _ => replacements.concat(),
    })
}

fn replace(directive: &str) -> TaskResult<String> {
    let (name, rest) = directive.split_once(' ').unwrap_or((directive, ""));
    let wrong = || format!("{SITE_SOURCES}: não entendi [[{directive}]]");
    match name {
        "capa" => Ok(COVER.to_owned()),
        "cartao" => Ok("<section class=\"cartao\">".to_owned()),
        "fim" => Ok("</section>".to_owned()),
        "copiar" => skill_buttons(),
        "foto" => {
            let (file, description) = rest.split_once(' ').ok_or_else(wrong)?;
            photo(file, description)
        }
        "movimento" => {
            let (file, rest) = rest.split_once(' ').ok_or_else(wrong)?;
            let (name, phrase) = rest.split_once(": ").ok_or_else(wrong)?;
            motion(file, name, phrase)
        }
        "botao" => {
            let parts: Vec<&str> = rest.splitn(4, ' ').collect();
            let [emphasis, icon, url, name] = parts[..] else {
                return Err(wrong().into());
            };
            Ok(buttons(&[(emphasis, icon, url, name)])
                .replace("<div class=\"botoes\">", "")
                .replace("</div>", ""))
        }
        _ => Err(wrong().into()),
    }
}

fn skill_buttons() -> TaskResult<String> {
    let skill = fs::read_to_string(root().join(ai::FOLDER).join("SKILL.md"))?;
    if skill.contains("</script") {
        return Err("SKILL.md: não pode ter </script".into());
    }
    Ok(format!(
        "<div class=\"botoes\"><button class=\"botao varre primario\" type=\"button\" \
         id=\"copiar-skill\"><svg class=\"i\" aria-hidden=\"true\"><use href=\"#icone-copiar\"/></svg>\
         <span>Copiar a skill</span></button><a class=\"botao varre\" href=\"SKILL.md\" download=\"SKILL.md\">\
         <svg class=\"i\" aria-hidden=\"true\"><use href=\"#icone-importar\"/></svg>Baixar o SKILL.md</a>\
         </div>\n\n<script type=\"text/plain\" id=\"texto-da-skill\">\n{skill}</script>"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_comes_out_ready() {
        let pages = all().unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(
            pages.len(),
            2 + order().len() + reference::all().unwrap().len()
        );
        assert!(pages.iter().all(|page| !page.text.contains("[[")));
    }

    #[test]
    fn only_the_first_letter_of_the_title_is_lowercased() {
        assert_eq!(title("Um app completo"), "um app completo");
        assert_eq!(title("macOS"), "macOS");
    }

    #[test]
    fn guide_name_becomes_a_link_only_outside_code() {
        let text = "Leia `store.md` e `rookery.md`.\n\n```rust\n`store.md`\n```\n";
        assert_eq!(
            with_links(text, "../"),
            "Leia [Guardar](../store.md) e [Começar um app](../comecar.md).\n\n```rust\n`store.md`\n```\n"
        );
    }

    #[test]
    fn guide_that_already_starts_at_the_second_level_is_not_demoted_again() {
        assert_eq!(levels("Texto.\n\n## Parte\n\n```rust\n# use a;\n```\n"), 0);
        assert_eq!(levels("Texto.\n\n# Parte\n"), 1);
    }

    #[test]
    fn unknown_directive_is_refused() {
        assert!(replace_directives("[[bolo de cenoura]]").is_err());
    }
}
