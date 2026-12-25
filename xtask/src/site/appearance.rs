use std::fs;

use rookery_tokens::{Brand, Color, ColorMode, Theme, neutral};

use super::SITE_SOURCES;
use super::pages::{icon, order};
use crate::guides::GROUPS;
use crate::{TaskResult, root};

const COMPONENT_ICONS: &str = "rookery-ui/icons";
const BUTTON_ICONS: [&str; 11] = [
    "barra", "buscar", "certo", "codigo", "copiar", "direita", "esquerda", "importar", "lua",
    "sol", "tocar",
];

pub fn page_template() -> TaskResult<String> {
    let template = fs::read_to_string(root().join(SITE_SOURCES).join("page.hbs"))?;
    Ok(template
        .replace("[[icons]]", &icons()?)
        .replace("[[menu]]", &menu()))
}

fn icons() -> TaskResult<String> {
    let mut names: Vec<&str> = order().iter().map(|page| icon(page.file)).collect();
    names.extend(BUTTON_ICONS);
    names.sort_unstable();
    names.dedup();
    let drawings: TaskResult<Vec<String>> = names.into_iter().map(symbol).collect();
    Ok(format!(
        "<svg hidden style=\"display:none\">{}</svg>",
        drawings?.concat()
    ))
}

fn symbol(name: &str) -> TaskResult<String> {
    let file = format!("{name}.svg");
    let site_path = root().join(SITE_SOURCES).join("icons").join(&file);
    let path = if site_path.is_file() {
        site_path
    } else {
        root().join(COMPONENT_ICONS).join(&file)
    };
    let drawing =
        fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let between = |start: &str, end: &str| {
        let (_, rest) = drawing.split_once(start)?;
        Some(rest.split_once(end)?.0.to_owned())
    };
    let view_box = between("viewBox=\"", "\"").ok_or("icon without viewBox")?;
    let path_data = between("<path", "</svg>").ok_or("icon without a drawing")?;
    Ok(format!(
        "<symbol id=\"icon-{name}\" viewBox=\"{view_box}\"><path{path_data}</symbol>"
    ))
}

fn menu() -> String {
    let mut menu = String::new();
    for page in order() {
        if let Some(group) = GROUPS.iter().find(|group| {
            group
                .guides
                .first()
                .is_some_and(|guide| guide.file == page.file)
        }) {
            menu.push_str(&format!("<div class=\"group\">{}</div>\n", group.name));
        }
        let file = page.file;
        menu.push_str(&format!(
            "<a class=\"item sweep\" href=\"{{{{ path_to_root }}}}{file}.html\"\
             {{{{#if (eq path \"{file}.md\")}}}} aria-current=\"page\"{{{{/if}}}}>\
             <svg class=\"i\" aria-hidden=\"true\"><use href=\"#icon-{}\"/></svg>{}</a>\n",
            icon(file),
            page.name
        ));
    }
    menu
}

pub fn colors() -> String {
    let light = Theme::new(&Brand::NEUTRAL, ColorMode::Light);
    let dark = Theme::new(&Brand::NEUTRAL, ColorMode::Dark);
    format!(
        ":root{{{};color-scheme:light}}\n:root[data-theme=dark]{{{};color-scheme:dark}}\n",
        variables(
            &light,
            neutral::N300,
            light.chrome.background,
            light.chrome.active
        ),
        variables(&dark, neutral::N600, neutral::N775, neutral::N675),
    )
}

fn variables(theme: &Theme, hover_border: Color, chrome: Color, active: Color) -> String {
    let active_text = match theme.mode {
        ColorMode::Light => neutral::N900,
        ColorMode::Dark => neutral::N0,
    };
    let colors = [
        ("panel", theme.background.panel),
        ("inset", theme.background.inset),
        ("control", theme.background.control),
        ("control-hover", theme.background.control_hover),
        ("floating", theme.background.floating),
        ("inverse", theme.background.inverse),
        ("veil", theme.background.veil),
        ("strong", theme.text.strong),
        ("medium", theme.text.medium),
        ("weak", theme.text.weak),
        ("text-inverse", theme.text.inverse),
        ("subtle", theme.border.subtle),
        ("border-strong", theme.border.strong),
        ("border-hover", hover_border),
        ("accent", theme.accent),
        ("accent-hover", theme.accent_hover),
        ("on-accent", theme.on_accent),
        ("plate", theme.accent),
        ("plate-text", theme.on_accent),
        ("chrome", chrome),
        ("chrome-text", theme.chrome.text),
        ("chrome-medium", theme.chrome.text_medium),
        ("chrome-hover", theme.chrome.hover),
        ("active", active),
        ("active-text", active_text),
    ];
    let declarations: Vec<String> = colors
        .into_iter()
        .map(|(name, color)| format!("--{name}:#{:08x}", color.rgba()))
        .collect();
    declarations.join(";")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_is_lighter_than_the_panel_in_dark_mode() {
        let dark = Theme::new(&Brand::NEUTRAL, ColorMode::Dark);
        let lightness = |color: Color| Color::hex(0).contrast(color);
        assert!(lightness(neutral::N775) > lightness(dark.background.panel));
        assert!(colors().contains("--chrome:#2c2c2cff"));
    }

    #[test]
    fn theme_is_saved_before_the_transition_the_browser_may_skip() {
        let code = include_str!("../../../docs/site/site.js");
        let save_position = code.find("remember('theme', next)");
        let transition_position = code.find("nightfall(");
        assert!(save_position.is_some() && transition_position.is_some());
        assert!(save_position < transition_position);
    }

    #[test]
    fn every_menu_icon_exists() {
        assert!(icons().is_ok());
    }
}
