use std::fs;

use super::PARTES;
use super::figuras::{FIGURAS, TOPO, foto, movimento};
use crate::guias::{
    COMPLETO, GRUPOS, Guia, PRINCIPAL, com_a_lingua_dita, fora_do_codigo, rebaixar_titulos,
};
use crate::ia::{self, SITE, VERSAO};
use crate::{Resultado, raiz, referencia};

const INICIO: Guia = Guia {
    arquivo: "index",
    nome: "Início",
};
const COMECAR: Guia = Guia {
    arquivo: "comecar",
    nome: PRINCIPAL.nome,
};
const COM_IA: Guia = Guia {
    arquivo: "ia",
    nome: "Use com IA",
};
const MOVIMENTOS: Guia = Guia {
    arquivo: "movimentos",
    nome: "Movimentos",
};
const PARTES_DA_BASE: &str = "As partes";
const CAPA: &str = "<figure class=\"foto capa\"><img src=\"imagens/capa.png\" width=\"1280\" \
                    height=\"640\" alt=\"rookery: Componentes e assets para apps em Rust\"></figure>";

pub struct Pagina {
    pub arquivo: String,
    pub texto: String,
}

pub fn ordem() -> Vec<Guia> {
    let mut ordem = vec![INICIO, COMECAR, COMPLETO, COM_IA];
    for guia in GRUPOS.iter().flat_map(|grupo| grupo.guias) {
        ordem.push(*guia);
        if guia.arquivo == "ui" {
            ordem.push(MOVIMENTOS);
        }
    }
    ordem
}

pub fn icone(arquivo: &str) -> &'static str {
    match arquivo {
        "index" => "inicio",
        "comecar" => "codigo",
        "exemplo" => "navegador",
        "ia" => "robo",
        "ui" => "blocos",
        "movimentos" => "tocar",
        "tokens" => "cor",
        "galeria" => "mosaico",
        "store" => "biblioteca",
        "search" => "buscar",
        "indexer" => "significado",
        "preview" => "imagem",
        "cli" => "terminal",
        "testes" => "tarefa",
        "update" => "atualizar",
        "report" => "aviso",
        _ => "janela",
    }
}

pub fn todas() -> Resultado<Vec<Pagina>> {
    let referencias = referencia::todas()?;
    let com_nomes = |arquivo: &str| {
        referencias
            .iter()
            .any(|referencia| referencia.arquivo == format!("{arquivo}.md"))
    };
    let mut paginas = vec![
        Pagina {
            arquivo: "SUMMARY.md".into(),
            texto: sumario(&referencias),
        },
        Pagina {
            arquivo: "404.md".into(),
            texto: do_site("404")?,
        },
        Pagina {
            arquivo: "index.md".into(),
            texto: do_site("inicio")?,
        },
    ];
    for guia in ordem().iter().skip(1) {
        let texto = match guia.arquivo {
            "ia" | "movimentos" => do_site(guia.arquivo)?,
            "comecar" => do_guia(guia, &comecar()?, false)?,
            arquivo => do_guia(guia, &guia.texto()?, com_nomes(arquivo))?,
        };
        paginas.push(Pagina {
            arquivo: format!("{}.md", guia.arquivo),
            texto: format!("{texto}\n{}\n", vizinhas(guia.arquivo)),
        });
    }
    for referencia in &referencias {
        paginas.push(Pagina {
            texto: dos_nomes(referencia),
            arquivo: format!("referencia/{}", referencia.arquivo),
        });
    }
    conferir_figuras(&paginas)?;
    Ok(paginas)
}

fn sumario(referencias: &[referencia::Referencia]) -> String {
    let mut sumario = "# Sumário\n\n".to_owned();
    for guia in ordem() {
        sumario.push_str(&format!("- [{}]({}.md)\n", guia.nome, guia.arquivo));
    }
    for referencia in referencias {
        let pacote = referencia.arquivo.trim_end_matches(".md");
        sumario.push_str(&format!(
            "- [Nomes e tipos: {pacote}](referencia/{})\n",
            referencia.arquivo
        ));
    }
    sumario
}

fn comecar() -> Resultado<String> {
    let texto = PRINCIPAL.texto()?;
    let (partes, comeco) = texto
        .split_once(&format!("\n# {}\n", PRINCIPAL.nome))
        .ok_or("rookery.md: falta a parte Começar um app")?;
    Ok(format!(
        "{}\n\n# {PARTES_DA_BASE}\n\n{partes}",
        comeco.trim()
    ))
}

fn do_guia(guia: &Guia, texto: &str, com_nomes: bool) -> Resultado<String> {
    let texto = com_a_lingua_dita(&rebaixar_titulos(texto, degraus(texto)));
    let texto = com_figuras(guia.arquivo, &com_ligacoes(&texto, ""))?;
    let (resumo, resto) = texto.split_once("\n\n").unwrap_or((&texto, ""));
    let nomes = if com_nomes {
        let ligacao = format!("referencia/{}.html", guia.arquivo);
        botoes(&[("comum", "codigo", &ligacao, "Nomes e tipos")])
    } else {
        String::new()
    };
    let no_topo = figura_do_topo(guia.arquivo)?;
    Ok(format!(
        "# {}\n\n{resumo}\n\n{nomes}\n\n{no_topo}\n\n{resto}",
        titulo(guia.nome)
    ))
}

fn dos_nomes(referencia: &referencia::Referencia) -> String {
    let pacote = referencia.arquivo.trim_end_matches(".md");
    format!(
        "# nomes e tipos: {pacote}\n\n{}",
        com_ligacoes(&referencia.texto, "../")
    )
}

fn degraus(texto: &str) -> usize {
    let mut degraus = 0;
    fora_do_codigo(texto, |linha| {
        if linha.starts_with("# ") {
            degraus = 1;
        }
        linha.to_owned()
    });
    degraus
}

fn titulo(nome: &str) -> String {
    let mut letras = nome.chars();
    letras
        .next()
        .map(|primeira| primeira.to_lowercase().chain(letras).collect())
        .unwrap_or_default()
}

fn com_ligacoes(texto: &str, ate_a_raiz: &str) -> String {
    let guias: Vec<Guia> = ordem().into_iter().chain([PRINCIPAL]).collect();
    fora_do_codigo(texto, |linha| {
        guias.iter().fold(linha.to_owned(), |linha, guia| {
            let pagina = if guia.arquivo == PRINCIPAL.arquivo {
                COMECAR.arquivo
            } else {
                guia.arquivo
            };
            linha.replace(
                &format!("`{}.md`", guia.arquivo),
                &format!("[{}]({ate_a_raiz}{pagina}.md)", guia.nome),
            )
        })
    })
}

fn com_figuras(guia: &str, texto: &str) -> Resultado<String> {
    let mut falta = Ok(());
    let com_figuras = fora_do_codigo(texto, |linha| {
        let secao = linha.trim_start_matches('#').trim();
        let da_secao = FIGURAS
            .iter()
            .find(|figura| linha.starts_with('#') && figura.guia == guia && figura.secao == secao);
        let Some(figura) = da_secao else {
            return linha.to_owned();
        };
        let mut saida = linha.to_owned();
        for (nome, descricao) in figura.imagens {
            match foto(nome, descricao) {
                Ok(foto) => saida.push_str(&format!("\n\n{foto}\n")),
                Err(erro) => falta = Err(erro),
            }
        }
        saida
    });
    falta.map(|()| com_figuras)
}

fn figura_do_topo(guia: &str) -> Resultado<String> {
    let imagens: Resultado<Vec<String>> = FIGURAS
        .iter()
        .filter(|figura| figura.guia == guia && figura.secao == TOPO)
        .flat_map(|figura| figura.imagens)
        .map(|(nome, descricao)| foto(nome, descricao))
        .collect();
    Ok(imagens?.join("\n\n"))
}

fn conferir_figuras(paginas: &[Pagina]) -> Resultado<()> {
    for figura in &FIGURAS {
        let pagina = paginas
            .iter()
            .find(|pagina| pagina.arquivo == format!("{}.md", figura.guia));
        for (nome, _) in figura.imagens {
            let posta =
                pagina.is_some_and(|pagina| pagina.texto.contains(&format!("imagens/{nome}-")));
            if !posta {
                return Err(format!(
                    "{}.md: não há a parte \"{}\" para a imagem {nome}",
                    figura.guia, figura.secao
                )
                .into());
            }
        }
    }
    Ok(())
}

fn vizinhas(arquivo: &str) -> String {
    let ordem = ordem();
    let Some(posicao) = ordem.iter().position(|guia| guia.arquivo == arquivo) else {
        return String::new();
    };
    let desenho = |nome: &str| {
        format!("<svg class=\"i\" aria-hidden=\"true\"><use href=\"#icone-{nome}\"/></svg>")
    };
    let antes = posicao.checked_sub(1).map(|antes| &ordem[antes]);
    let depois = ordem.get(posicao + 1);
    let mut ligacoes = String::new();
    if let Some(guia) = antes {
        ligacoes.push_str(&format!(
            "<a class=\"botao varre\" rel=\"prev\" href=\"{}.html\">{}{}</a>",
            guia.arquivo,
            desenho("esquerda"),
            guia.nome
        ));
    }
    if let Some(guia) = depois {
        ligacoes.push_str(&format!(
            "<a class=\"botao varre fim\" rel=\"next\" href=\"{}.html\">{}{}</a>",
            guia.arquivo,
            guia.nome,
            desenho("direita")
        ));
    }
    format!("<nav class=\"vizinhas\" aria-label=\"Páginas vizinhas\">{ligacoes}</nav>")
}

fn botoes(botoes: &[(&str, &str, &str, &str)]) -> String {
    let escritos: Vec<String> = botoes
        .iter()
        .map(|(destaque, icone, endereco, nome)| {
            format!(
                "<a class=\"botao varre {destaque}\" href=\"{endereco}\">\
                 <svg class=\"i\" aria-hidden=\"true\"><use href=\"#icone-{icone}\"/></svg>{nome}</a>"
            )
        })
        .collect();
    format!("<div class=\"botoes\">{}</div>", escritos.concat())
}

fn do_site(nome: &str) -> Resultado<String> {
    let caminho = raiz().join(PARTES).join(format!("{nome}.md"));
    let texto = fs::read_to_string(&caminho)
        .map_err(|erro| format!("{}: {erro}", caminho.display()))?
        .replace("[[site]]", SITE)
        .replace("[[versao]]", VERSAO);
    let mut saida = Vec::new();
    for bloco in texto.split("\n\n") {
        saida.push(trocar_pedidos(bloco.trim_end())?);
    }
    Ok(format!("{}\n", saida.join("\n\n")))
}

fn trocar_pedidos(bloco: &str) -> Resultado<String> {
    let pedidos: Option<Vec<&str>> = bloco
        .lines()
        .map(|linha| linha.strip_prefix("[[")?.strip_suffix("]]"))
        .collect();
    let Some(pedidos) = pedidos.filter(|pedidos| !pedidos.is_empty()) else {
        return Ok(bloco.to_owned());
    };
    let trocados: Resultado<Vec<String>> = pedidos.iter().map(|pedido| trocar(pedido)).collect();
    let trocados = trocados?;
    let em_volta = |classe: &str| format!("<div class=\"{classe}\">{}</div>", trocados.concat());
    Ok(match pedidos[0].split(' ').next() {
        Some("botao") => em_volta("botoes"),
        Some("movimento") => em_volta("movimentos"),
        _ => trocados.concat(),
    })
}

fn trocar(pedido: &str) -> Resultado<String> {
    let (nome, resto) = pedido.split_once(' ').unwrap_or((pedido, ""));
    let errado = || format!("{PARTES}: não entendi [[{pedido}]]");
    match nome {
        "capa" => Ok(CAPA.to_owned()),
        "cartao" => Ok("<section class=\"cartao\">".to_owned()),
        "fim" => Ok("</section>".to_owned()),
        "copiar" => botoes_da_skill(),
        "foto" => {
            let (arquivo, descricao) = resto.split_once(' ').ok_or_else(errado)?;
            foto(arquivo, descricao)
        }
        "movimento" => {
            let (arquivo, resto) = resto.split_once(' ').ok_or_else(errado)?;
            let (nome, frase) = resto.split_once(": ").ok_or_else(errado)?;
            movimento(arquivo, nome, frase)
        }
        "botao" => {
            let partes: Vec<&str> = resto.splitn(4, ' ').collect();
            let [destaque, icone, endereco, nome] = partes[..] else {
                return Err(errado().into());
            };
            Ok(botoes(&[(destaque, icone, endereco, nome)])
                .replace("<div class=\"botoes\">", "")
                .replace("</div>", ""))
        }
        _ => Err(errado().into()),
    }
}

fn botoes_da_skill() -> Resultado<String> {
    let skill = fs::read_to_string(raiz().join(ia::PASTA).join("SKILL.md"))?;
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
mod testes {
    use super::*;

    #[test]
    fn toda_pagina_fica_pronta() {
        let paginas = todas().unwrap_or_else(|erro| panic!("{erro}"));
        assert_eq!(
            paginas.len(),
            2 + ordem().len() + referencia::todas().unwrap().len()
        );
        assert!(paginas.iter().all(|pagina| !pagina.texto.contains("[[")));
    }

    #[test]
    fn so_a_primeira_letra_do_titulo_fica_minuscula() {
        assert_eq!(titulo("Um app completo"), "um app completo");
        assert_eq!(titulo("macOS"), "macOS");
    }

    #[test]
    fn nome_de_guia_vira_ligacao_so_fora_do_codigo() {
        let texto = "Leia `store.md` e `rookery.md`.\n\n```rust\n`store.md`\n```\n";
        assert_eq!(
            com_ligacoes(texto, "../"),
            "Leia [Guardar](../store.md) e [Começar um app](../comecar.md).\n\n```rust\n`store.md`\n```\n"
        );
    }

    #[test]
    fn guia_que_ja_comeca_no_segundo_degrau_nao_desce_outro() {
        assert_eq!(degraus("Texto.\n\n## Parte\n\n```rust\n# use a;\n```\n"), 0);
        assert_eq!(degraus("Texto.\n\n# Parte\n"), 1);
    }

    #[test]
    fn pedido_que_nao_existe_e_recusado() {
        assert!(trocar_pedidos("[[bolo de cenoura]]").is_err());
    }
}
