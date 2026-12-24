use std::fs;

use rookery_tokens::{Brand, Color, ColorMode, Theme, neutral};

use super::PARTES;
use super::pages::{icone, ordem};
use crate::guides::GRUPOS;
use crate::{Resultado, raiz};

const DAS_PECAS: &str = "rookery-ui/icons";
const DOS_BOTOES: [&str; 11] = [
    "barra", "buscar", "certo", "codigo", "copiar", "direita", "esquerda", "importar", "lua",
    "sol", "tocar",
];

pub fn pagina_modelo() -> Resultado<String> {
    let modelo = fs::read_to_string(raiz().join(PARTES).join("pagina.hbs"))?;
    Ok(modelo
        .replace("[[icones]]", &icones()?)
        .replace("[[menu]]", &menu()))
}

fn icones() -> Resultado<String> {
    let mut nomes: Vec<&str> = ordem().iter().map(|pagina| icone(pagina.arquivo)).collect();
    nomes.extend(DOS_BOTOES);
    nomes.sort_unstable();
    nomes.dedup();
    let desenhos: Resultado<Vec<String>> = nomes.into_iter().map(simbolo).collect();
    Ok(format!(
        "<svg hidden style=\"display:none\">{}</svg>",
        desenhos?.concat()
    ))
}

fn simbolo(nome: &str) -> Resultado<String> {
    let arquivo = format!("{nome}.svg");
    let do_site = raiz().join(PARTES).join("icones").join(&arquivo);
    let caminho = if do_site.is_file() {
        do_site
    } else {
        raiz().join(DAS_PECAS).join(&arquivo)
    };
    let desenho =
        fs::read_to_string(&caminho).map_err(|erro| format!("{}: {erro}", caminho.display()))?;
    let entre = |comeco: &str, fim: &str| {
        let (_, resto) = desenho.split_once(comeco)?;
        Some(resto.split_once(fim)?.0.to_owned())
    };
    let caixa = entre("viewBox=\"", "\"").ok_or("ícone sem viewBox")?;
    let tracos = entre("<path", "</svg>").ok_or("ícone sem desenho")?;
    Ok(format!(
        "<symbol id=\"icone-{nome}\" viewBox=\"{caixa}\"><path{tracos}</symbol>"
    ))
}

fn menu() -> String {
    let mut menu = String::new();
    for pagina in ordem() {
        if let Some(grupo) = GRUPOS.iter().find(|grupo| {
            grupo
                .guias
                .first()
                .is_some_and(|guia| guia.arquivo == pagina.arquivo)
        }) {
            menu.push_str(&format!("<div class=\"grupo\">{}</div>\n", grupo.nome));
        }
        let arquivo = pagina.arquivo;
        menu.push_str(&format!(
            "<a class=\"item varre\" href=\"{{{{ path_to_root }}}}{arquivo}.html\"\
             {{{{#if (eq path \"{arquivo}.md\")}}}} aria-current=\"page\"{{{{/if}}}}>\
             <svg class=\"i\" aria-hidden=\"true\"><use href=\"#icone-{}\"/></svg>{}</a>\n",
            icone(arquivo),
            pagina.nome
        ));
    }
    menu
}

pub fn cores() -> String {
    let claro = Theme::new(&Brand::NEUTRAL, ColorMode::Light);
    let escuro = Theme::new(&Brand::NEUTRAL, ColorMode::Dark);
    format!(
        ":root{{{};color-scheme:light}}\n:root[data-tema=escuro]{{{};color-scheme:dark}}\n",
        variaveis(
            &claro,
            neutral::N300,
            claro.chrome.background,
            claro.chrome.active
        ),
        variaveis(&escuro, neutral::N600, neutral::N775, neutral::N675),
    )
}

fn variaveis(tema: &Theme, borda_hover: Color, chassi: Color, ativo: Color) -> String {
    let texto_do_ativo = match tema.mode {
        ColorMode::Light => neutral::N900,
        ColorMode::Dark => neutral::N0,
    };
    let cores = [
        ("painel", tema.background.panel),
        ("recuo", tema.background.inset),
        ("controle", tema.background.control),
        ("controle-hover", tema.background.control_hover),
        ("flutuante", tema.background.floating),
        ("inverso", tema.background.inverse),
        ("veu", tema.background.veil),
        ("forte", tema.text.strong),
        ("medio", tema.text.medium),
        ("fraco", tema.text.weak),
        ("texto-inverso", tema.text.inverse),
        ("sutil", tema.border.subtle),
        ("borda-forte", tema.border.strong),
        ("borda-hover", borda_hover),
        ("acento", tema.accent),
        ("acento-hover", tema.accent_hover),
        ("sobre-acento", tema.on_accent),
        ("placa", tema.accent),
        ("placa-texto", tema.on_accent),
        ("chassi", chassi),
        ("chassi-texto", tema.chrome.text),
        ("chassi-medio", tema.chrome.text_medium),
        ("chassi-hover", tema.chrome.hover),
        ("ativo", ativo),
        ("ativo-texto", texto_do_ativo),
    ];
    let escritas: Vec<String> = cores
        .into_iter()
        .map(|(nome, cor)| format!("--{nome}:#{:08x}", cor.rgba()))
        .collect();
    escritas.join(";")
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_chassi_e_mais_claro_que_o_painel_no_escuro() {
        let escuro = Theme::new(&Brand::NEUTRAL, ColorMode::Dark);
        let luz = |cor: Color| Color::hex(0).contrast(cor);
        assert!(luz(neutral::N775) > luz(escuro.background.panel));
        assert!(cores().contains("--chassi:#2c2c2cff"));
    }

    #[test]
    fn o_tema_e_guardado_antes_do_movimento_que_o_navegador_pode_pular() {
        let codigo = include_str!("../../../docs/site/site.js");
        let guardar = codigo.find("lembrar('tema', novo)");
        let mover = codigo.find("anoitecer(");
        assert!(guardar.is_some() && mover.is_some());
        assert!(guardar < mover);
    }

    #[test]
    fn todo_icone_do_menu_existe() {
        assert!(icones().is_ok());
    }
}
