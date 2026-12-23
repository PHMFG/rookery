use std::fs;

use rookery_tokens::{Cor, Marca, Modo, Tema, neutro};

use super::PARTES;
use super::paginas::{icone, ordem};
use crate::guias::GRUPOS;
use crate::{Resultado, raiz};

const DAS_PECAS: &str = "rookery-ui/icones";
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
    let claro = Tema::novo(&Marca::NEUTRA, Modo::Claro);
    let escuro = Tema::novo(&Marca::NEUTRA, Modo::Escuro);
    format!(
        ":root{{{};color-scheme:light}}\n:root[data-tema=escuro]{{{};color-scheme:dark}}\n",
        variaveis(&claro, neutro::N300, claro.chassi.fundo, claro.chassi.ativo),
        variaveis(&escuro, neutro::N600, neutro::N775, neutro::N675),
    )
}

fn variaveis(tema: &Tema, borda_hover: Cor, chassi: Cor, ativo: Cor) -> String {
    let texto_do_ativo = match tema.modo {
        Modo::Claro => neutro::N900,
        Modo::Escuro => neutro::N0,
    };
    let cores = [
        ("painel", tema.fundo.painel),
        ("recuo", tema.fundo.recuo),
        ("controle", tema.fundo.controle),
        ("controle-hover", tema.fundo.controle_hover),
        ("flutuante", tema.fundo.flutuante),
        ("inverso", tema.fundo.inverso),
        ("veu", tema.fundo.veu),
        ("forte", tema.texto.forte),
        ("medio", tema.texto.medio),
        ("fraco", tema.texto.fraco),
        ("texto-inverso", tema.texto.inverso),
        ("sutil", tema.borda.sutil),
        ("borda-forte", tema.borda.forte),
        ("borda-hover", borda_hover),
        ("acento", tema.acento),
        ("acento-hover", tema.acento_hover),
        ("sobre-acento", tema.sobre_acento),
        ("placa", tema.acento),
        ("placa-texto", tema.sobre_acento),
        ("chassi", chassi),
        ("chassi-texto", tema.chassi.texto),
        ("chassi-medio", tema.chassi.texto_medio),
        ("chassi-hover", tema.chassi.hover),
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
        let escuro = Tema::novo(&Marca::NEUTRA, Modo::Escuro);
        let luz = |cor: Cor| Cor::hex(0).contraste(cor);
        assert!(luz(neutro::N775) > luz(escuro.fundo.painel));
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
