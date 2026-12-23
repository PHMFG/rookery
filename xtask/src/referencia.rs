use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::documentacao::{Dono, dono_do_bloco, primeiro_nome, publicados};
use crate::guias::GRUPOS;
use crate::{Resultado, listar_rust, raiz};

pub const PASTA: &str = "docs/publica/referencia";
const AVISOS_DE_FORA: [&str; 3] = ["EventEmitter<", "Default for", "Focusable for"];
const LISTA_DE_ICONES: &str = "icones! {";

pub struct Referencia {
    pub arquivo: String,
    pub texto: String,
}

pub fn todas() -> Resultado<Vec<Referencia>> {
    let juntos = fs::read_to_string(raiz().join("rookery/src/lib.rs"))?;
    let mut referencias = Vec::new();
    for guia in GRUPOS.iter().flat_map(|grupo| grupo.guias) {
        let pacote = raiz().join(format!("rookery-{}", guia.arquivo));
        if pacote.join("src/lib.rs").is_file() {
            referencias.push(Referencia {
                arquivo: format!("{}.md", guia.arquivo),
                texto: escrever(guia.arquivo, &juntos, &itens_do_pacote(&pacote)?),
            });
        }
    }
    Ok(referencias)
}

fn escrever(pacote: &str, juntos: &str, itens: &BTreeMap<String, Vec<String>>) -> String {
    let caminho = if juntos.contains(&format!(" as {pacote};")) {
        format!("rookery::{pacote}")
    } else {
        format!("rookery_{pacote}")
    };
    let mut texto = format!(
        "Os nomes e os tipos de `{caminho}`, tirados do código. O guia `{pacote}.md` explica como usar.\n\nEm um `trait`, a função com `{{ .. }}` já vem pronta, e o app só a escreve se quiser outra resposta. Em um `struct`, `..` diz que há campos que o app não alcança.\n\n```rust,ignore\n"
    );
    let partes: Vec<String> = itens.values().map(|partes| partes.join("\n")).collect();
    texto.push_str(&partes.join("\n\n"));
    texto.push_str("\n```\n");
    texto
}

fn itens_do_pacote(pacote: &Path) -> Resultado<BTreeMap<String, Vec<String>>> {
    let publicos = publicados(&fs::read_to_string(pacote.join("src/lib.rs"))?);
    let mut arquivos = Vec::new();
    listar_rust(&pacote.join("src"), &mut arquivos)?;
    arquivos.sort();
    let mut itens = BTreeMap::new();
    for arquivo in arquivos {
        juntar_itens(&fs::read_to_string(arquivo)?, &publicos, &mut itens);
    }
    Ok(itens)
}

fn juntar_itens(
    codigo: &str,
    publicos: &std::collections::BTreeSet<String>,
    itens: &mut BTreeMap<String, Vec<String>>,
) {
    let codigo = codigo
        .split("\n#[cfg(test)]\nmod ")
        .next()
        .unwrap_or(codigo);
    let linhas: Vec<&str> = codigo.lines().collect();
    for (posicao, linha) in linhas.iter().enumerate() {
        if *linha == LISTA_DE_ICONES {
            guardar(itens, "Icone", icones(&linhas[posicao + 1..]));
        } else if let Some(nome) = nome_do_item(linha)
            && publicos.contains(nome)
        {
            guardar(itens, nome, declaracao(&linhas[posicao..]));
        } else if linha.starts_with("impl")
            && let Some(dono) = nome_do_dono(linha)
            && publicos.contains(dono)
        {
            let resumo = if linha.contains(" for ") {
                aviso_de_fora(linha)
            } else if dono_do_bloco(linha, publicos) == Dono::Publico {
                metodos(&linhas[posicao..])
            } else {
                None
            };
            if let Some(resumo) = resumo {
                guardar(itens, dono, resumo);
            }
        }
    }
}

fn guardar(itens: &mut BTreeMap<String, Vec<String>>, nome: &str, texto: String) {
    itens.entry(nome.to_owned()).or_default().push(texto);
}

fn nome_do_item(linha: &str) -> Option<&str> {
    let resto = linha.strip_prefix("pub ")?;
    let resto = resto.strip_prefix("const fn ").unwrap_or(resto);
    [
        "enum ", "struct ", "trait ", "type ", "mod ", "fn ", "const ",
    ]
    .iter()
    .find_map(|tipo| resto.strip_prefix(tipo))
    .map(primeiro_nome)
}

fn nome_do_dono(linha: &str) -> Option<&str> {
    let alvo = match linha.split_once(" for ") {
        Some((_, alvo)) => alvo,
        None => match linha.strip_prefix("impl<") {
            Some(resto) => resto.split_once("> ")?.1,
            None => linha.strip_prefix("impl ")?,
        },
    };
    Some(primeiro_nome(alvo)).filter(|nome| !nome.is_empty())
}

fn declaracao(linhas: &[&str]) -> String {
    let primeira = linhas[0];
    if primeira.contains(" fn ") {
        return assinatura(linhas);
    }
    if primeira.ends_with(';') || primeira.ends_with('}') {
        return primeira.to_owned();
    }
    let corpo: Vec<&str> = linhas[1..]
        .iter()
        .take_while(|linha| !linha.starts_with(['}', ')']))
        .copied()
        .collect();
    let visiveis = if primeira.starts_with("pub enum") {
        corpo
    } else if primeira.starts_with("pub trait") {
        return format!("{primeira}\n{}\n}}", contrato(&corpo).join("\n"));
    } else {
        so_publicos(&corpo)
    };
    if visiveis.is_empty() {
        return format!("{} {{ .. }}", primeira.trim_end_matches([' ', '{', '(']));
    }
    format!("{primeira}\n{}\n}}", visiveis.join("\n"))
}

fn so_publicos<'a>(corpo: &[&'a str]) -> Vec<&'a str> {
    corpo
        .iter()
        .filter(|linha| linha.starts_with("    pub "))
        .copied()
        .collect()
}

fn metodos(linhas: &[&str]) -> Option<String> {
    let corpo: Vec<&str> = linhas[1..]
        .iter()
        .take_while(|linha| !linha.starts_with('}'))
        .copied()
        .collect();
    let mut partes: Vec<String> = corpo
        .iter()
        .filter(|linha| linha.starts_with("    pub const ") && linha.ends_with(';'))
        .map(|linha| (*linha).to_owned())
        .collect();
    partes.extend(assinaturas(&corpo, "    pub fn "));
    partes.extend(assinaturas(&corpo, "    pub const fn "));
    (!partes.is_empty()).then(|| format!("{}\n{}\n}}", linhas[0], partes.join("\n")))
}

fn assinaturas(corpo: &[&str], comeco: &str) -> Vec<String> {
    corpo
        .iter()
        .enumerate()
        .filter(|(_, linha)| linha.starts_with(comeco))
        .map(|(posicao, _)| format!("    {}", assinatura(&corpo[posicao..])))
        .collect()
}

fn contrato(corpo: &[&str]) -> Vec<String> {
    corpo
        .iter()
        .enumerate()
        .filter(|(_, linha)| linha.starts_with("    fn "))
        .map(|(posicao, _)| {
            let inteira = assinatura(&corpo[posicao..]);
            let ja_pronta = corpo[posicao..]
                .iter()
                .find(|linha| linha.ends_with(['{', ';']))
                .is_some_and(|fim| fim.ends_with('{'));
            match inteira.strip_suffix(';').filter(|_| ja_pronta) {
                Some(sem_fim) => format!("    {sem_fim} {{ .. }}"),
                None => format!("    {inteira}"),
            }
        })
        .collect()
}

fn assinatura(linhas: &[&str]) -> String {
    let mut inteira = String::new();
    for linha in linhas {
        let pedaco = linha.trim();
        let cola = inteira.is_empty() || inteira.ends_with('(') || pedaco.starts_with([')', '>']);
        if !cola {
            inteira.push(' ');
        }
        inteira.push_str(pedaco);
        if pedaco.ends_with('{') || pedaco.ends_with(';') {
            break;
        }
    }
    let inteira = inteira.trim_end_matches(['{', ';', ' ', ',']);
    format!("{};", inteira.replace(",)", ")"))
}

fn aviso_de_fora(linha: &str) -> Option<String> {
    AVISOS_DE_FORA
        .iter()
        .any(|aviso| linha.contains(aviso))
        .then(|| format!("{} {{}}", linha.trim_end_matches([' ', '{', '}'])))
}

fn icones(linhas: &[&str]) -> String {
    let nomes: Vec<&str> = linhas
        .iter()
        .take_while(|linha| !linha.starts_with('}'))
        .map(|linha| primeiro_nome(linha.trim()))
        .collect();
    let fileiras: Vec<String> = nomes
        .chunks(8)
        .map(|fileira| format!("    {},", fileira.join(", ")))
        .collect();
    format!(
        "pub enum Icone {{\n{}\n    Proprio(&'static [u8]),\n}}",
        fileiras.join("\n")
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    const CODIGO: &str = "pub enum Legenda {\n    Oculta,\n    Visivel,\n}\n\n\
        pub struct Mosaico {\n    pub vao: f32,\n    dentro: u8,\n}\n\n\
        pub struct Fechado {\n    dentro: u8,\n}\n\n\
        impl EventEmitter<Escolheu> for Mosaico {}\n\n\
        impl Clone for Mosaico {\n    fn clone(&self) -> Self {\n    }\n}\n\n\
        impl Mosaico {\n    pub const LADO: f32 = 4.0;\n\n    pub fn trocar(\n        &mut self,\n        cx: &mut App,\n    ) -> bool {\n        true\n    }\n\n    fn escondida(&self) {}\n}\n\n\
        pub(crate) fn de_dentro() {}\n\n\
        pub fn iniciar(cx: &mut App) -> Result<(), Erro> {\n}\n\n\
        #[cfg(test)]\nmod testes {\n}\npub fn iniciar() {}\n";

    fn itens() -> BTreeMap<String, Vec<String>> {
        let publicos = publicados("pub use a::{Legenda, Mosaico, Fechado, iniciar};");
        let mut itens = BTreeMap::new();
        juntar_itens(CODIGO, &publicos, &mut itens);
        itens
    }

    #[test]
    fn enum_sai_com_todas_as_variantes() {
        assert_eq!(
            itens()["Legenda"],
            ["pub enum Legenda {\n    Oculta,\n    Visivel,\n}"]
        );
    }

    #[test]
    fn so_o_que_e_publico_aparece() {
        assert_eq!(
            itens()["Mosaico"],
            [
                "pub struct Mosaico {\n    pub vao: f32,\n}",
                "impl EventEmitter<Escolheu> for Mosaico {}",
                "impl Mosaico {\n    pub const LADO: f32 = 4.0;\n    pub fn trocar(&mut self, cx: &mut App) -> bool;\n}",
            ]
        );
        assert_eq!(itens()["Fechado"], ["pub struct Fechado { .. }"]);
    }

    #[test]
    fn funcao_solta_sai_so_com_a_assinatura() {
        assert_eq!(
            itens()["iniciar"],
            ["pub fn iniciar(cx: &mut App) -> Result<(), Erro>;"]
        );
    }

    #[test]
    fn contrato_diz_o_que_ja_vem_pronto() {
        let publicos = publicados("pub use acervo::Acervo;");
        let mut itens = BTreeMap::new();
        juntar_itens(
            "pub trait Acervo {\n    fn total(&self) -> usize;\n    fn nome(&self) -> String {\n        String::new()\n    }\n}\n",
            &publicos,
            &mut itens,
        );
        assert_eq!(
            itens["Acervo"],
            [
                "pub trait Acervo {\n    fn total(&self) -> usize;\n    fn nome(&self) -> String { .. }\n}"
            ]
        );
    }

    #[test]
    fn lista_de_icones_vira_enum() {
        let publicos = publicados("pub use icone::Icone;");
        let mut itens = BTreeMap::new();
        juntar_itens(
            "icones! {\n    Mais => \"mais\",\n    Menos => \"menos\",\n}\n",
            &publicos,
            &mut itens,
        );
        assert!(itens["Icone"][0].contains("    Mais, Menos,\n"));
    }
}
