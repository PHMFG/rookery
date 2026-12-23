use std::fs;
use std::path::PathBuf;

use crate::guias::{
    self, GRUPOS, Guia, PRINCIPAL, com_a_lingua_dita, com_linhas_escondidas_a_mostra,
    primeiro_paragrafo, rebaixar_titulos,
};
use crate::{Resultado, raiz};

pub const SITE: &str = "https://phmfg.github.io/rookery";
const PASTA: &str = "docs/ia";
const MODELO: &str = "docs/ia/modelo.md";
const GUIAS_NO_GITHUB: &str = "https://github.com/PHMFG/rookery/tree/main/docs/publica";

struct Gerado {
    nome: &'static str,
    texto: String,
}

pub fn gerar() -> Resultado<()> {
    for gerado in todos()? {
        let caminho = lugar(gerado.nome);
        fs::write(&caminho, gerado.texto)?;
        println!("{}", caminho.display());
    }
    Ok(())
}

pub fn exigir() -> Resultado<()> {
    guias::exigir_todos()?;
    for gerado in todos()? {
        if fs::read_to_string(lugar(gerado.nome)).unwrap_or_default() != gerado.texto {
            return Err(format!(
                "{PASTA}/{}: os guias mudaram. Rode: cargo xtask ia",
                gerado.nome
            )
            .into());
        }
    }
    Ok(())
}

fn lugar(nome: &str) -> PathBuf {
    raiz().join(PASTA).join(nome)
}

fn todos() -> Resultado<[Gerado; 2]> {
    Ok([
        Gerado {
            nome: "SKILL.md",
            texto: skill()?,
        },
        Gerado {
            nome: "llms.txt",
            texto: indice()?,
        },
    ])
}

fn skill() -> Resultado<String> {
    let modelo = fs::read_to_string(raiz().join(MODELO))?;
    let comecar = rebaixar_titulos(
        &com_a_lingua_dita(&com_linhas_escondidas_a_mostra(&PRINCIPAL.texto()?)),
        2,
    );
    Ok(modelo
        .replace("{{endereco}}", GUIAS_NO_GITHUB)
        .replace("{{guias}}", tabela_de_guias()?.trim_end())
        .replace("{{comecar}}", comecar.trim_end()))
}

fn tabela_de_guias() -> Resultado<String> {
    let mut tabela = "| Guia | O que tem |\n| :- | :- |\n".to_owned();
    for guia in GRUPOS.iter().flat_map(|grupo| grupo.guias) {
        tabela.push_str(&format!("| `{}.md` | {} |\n", guia.arquivo, guia.resumo()?));
    }
    Ok(tabela)
}

fn indice() -> Resultado<String> {
    let inicio = PRINCIPAL.texto()?;
    let mut indice = format!(
        "# rookery\n\n> {}\n\nOs nomes das peças e das funções são em português. Só para macOS.\n\n## Começar\n\n",
        primeiro_paragrafo(&inicio)
    );
    indice.push_str(&linha_do_indice(&PRINCIPAL)?);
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
