use std::{fs, iter};

use crate::guides::{
    self, COMPLETO, GRUPOS, Guia, PRINCIPAL, com_a_lingua_dita, com_linhas_escondidas_a_mostra,
    primeiro_paragrafo, rebaixar_titulos,
};
use crate::{Resultado, raiz, reference};

pub const VERSAO: &str = env!("CARGO_PKG_VERSION");
pub const SITE: &str = "https://phmfg.github.io/rookery";
pub const PASTA: &str = "docs/ai";
const MODELO: &str = "docs/ai/template.md";
const REPOSITORIO: &str = "https://github.com/PHMFG/rookery";

#[derive(Debug, PartialEq, Eq)]
struct Pastas {
    guias: &'static str,
    referencia: &'static str,
}

struct Gerado {
    caminho: String,
    texto: String,
}

pub fn gerar() -> Resultado<()> {
    fs::create_dir_all(raiz().join(reference::PASTA))?;
    for gerado in todos()? {
        fs::write(raiz().join(&gerado.caminho), gerado.texto)?;
        println!("{}", gerado.caminho);
    }
    Ok(())
}

pub fn exigir() -> Resultado<()> {
    guides::exigir_todos()?;
    guides::exigir_exemplos()?;
    for gerado in todos()? {
        if fs::read_to_string(raiz().join(&gerado.caminho)).unwrap_or_default() != gerado.texto {
            return Err(format!(
                "{}: os guias ou o código mudaram. Rode: cargo xtask ia",
                gerado.caminho
            )
            .into());
        }
    }
    Ok(())
}

fn todos() -> Resultado<Vec<Gerado>> {
    let mut gerados = vec![
        Gerado {
            caminho: format!("{PASTA}/SKILL.md"),
            texto: skill()?,
        },
        Gerado {
            caminho: format!("{PASTA}/llms.txt"),
            texto: indice()?,
        },
    ];
    for referencia in reference::todas()? {
        gerados.push(Gerado {
            caminho: format!("{}/{}", reference::PASTA, referencia.arquivo),
            texto: referencia.texto,
        });
    }
    Ok(gerados)
}

fn pastas_da_versao(versao: &str) -> Pastas {
    if versao == "0.2.0" {
        Pastas {
            guias: "docs/publica",
            referencia: "referencia",
        }
    } else {
        Pastas {
            guias: guides::PASTA,
            referencia: "reference",
        }
    }
}

fn guias_no_github(versao: &str) -> String {
    let pasta = pastas_da_versao(versao).guias;
    format!("{REPOSITORIO}/tree/v{versao}/{pasta}")
}

fn skill() -> Resultado<String> {
    let modelo = fs::read_to_string(raiz().join(MODELO))?;
    let pastas = pastas_da_versao(VERSAO);
    let comecar = rebaixar_titulos(
        &com_a_lingua_dita(&com_linhas_escondidas_a_mostra(&PRINCIPAL.texto()?)),
        2,
    );
    Ok(modelo
        .replace("{{endereco}}", &guias_no_github(VERSAO))
        .replace("{{pasta}}", pastas.guias)
        .replace("{{referencia}}", pastas.referencia)
        .replace("{{versao}}", VERSAO)
        .replace("{{guias}}", tabela_de_guias()?.trim_end())
        .replace("{{comecar}}", comecar.trim_end()))
}

fn tabela_de_guias() -> Resultado<String> {
    let mut tabela = "| Guia | O que tem |\n| :- | :- |\n".to_owned();
    for guia in iter::once(&COMPLETO).chain(GRUPOS.iter().flat_map(|grupo| grupo.guias)) {
        tabela.push_str(&format!("| `{}.md` | {} |\n", guia.arquivo, guia.resumo()?));
    }
    Ok(tabela)
}

fn indice() -> Resultado<String> {
    let inicio = PRINCIPAL.texto()?;
    let mut indice = format!(
        "# rookery\n\n> {}\n\nOs nomes das peças e das funções são em português. Só para macOS. Estes guias são da versão {VERSAO}.\n\n## Começar\n\n",
        primeiro_paragrafo(&inicio)
    );
    indice.push_str(&linha_do_indice(&PRINCIPAL)?);
    indice.push_str(&linha_do_indice(&COMPLETO)?);
    indice.push_str(&format!(
        "- [Skill]({SITE}/SKILL.md): O mesmo começo, em um arquivo para agentes que leem skills\n"
    ));
    for grupo in &GRUPOS {
        indice.push_str(&format!("\n## {}\n\n", grupo.nome));
        for guia in grupo.guias {
            indice.push_str(&linha_do_indice(guia)?);
        }
    }
    Ok(indice)
}

fn linha_do_indice(guia: &Guia) -> Resultado<String> {
    Ok(format!(
        "- [{}]({SITE}/guias/{}.md): {}\n",
        guia.nome,
        guia.arquivo,
        guia.resumo()?
    ))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn versao_publicada_antes_da_mudanca_continua_com_as_pastas_dela() {
        assert_eq!(
            guias_no_github("0.2.0"),
            "https://github.com/PHMFG/rookery/tree/v0.2.0/docs/publica"
        );
    }

    #[test]
    fn versao_nova_usa_as_pastas_que_existem_aqui() {
        let pastas = pastas_da_versao("0.3.0");
        let guias = raiz().join(pastas.guias);
        assert!(guias.is_dir());
        assert!(guias.join(pastas.referencia).is_dir());
        assert!(guias_no_github("0.3.0").contains("/tree/v0.3.0/"));
    }

    #[test]
    fn skill_nao_manda_ninguem_para_o_main() {
        let skill = skill().expect("a skill se monta");
        assert!(!skill.contains("/tree/main/"));
        assert!(!skill.contains("{{"));
    }
}
