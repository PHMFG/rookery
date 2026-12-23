use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::{Resultado, listar_rust, raiz};

const PREFIXO: &str = "rookery-";
const DEPENDENCIAS: &str = "docs/DEPENDENCIAS.md";

pub fn exigir() -> Resultado<()> {
    let mut faltas = Vec::new();
    for entrada in fs::read_dir(raiz())? {
        let pacote = entrada?.path();
        let nome = pacote
            .file_name()
            .map(|nome| nome.to_string_lossy().into_owned())
            .unwrap_or_default();
        if let Some(assunto) = nome.strip_prefix(PREFIXO)
            && pacote.join("src/lib.rs").is_file()
        {
            let texto = format!("docs/publica/{assunto}.md");
            let escrito = fs::read_to_string(raiz().join(&texto)).unwrap_or_default();
            faltas.extend(
                funcoes_do_pacote(&pacote)?
                    .into_iter()
                    .filter(|funcao| !cita(&escrito, funcao))
                    .map(|funcao| format!("{texto}: falta a função {funcao}")),
            );
        }
    }
    let escrito = fs::read_to_string(raiz().join(DEPENDENCIAS)).unwrap_or_default();
    faltas.extend(
        dependencias(&fs::read_to_string(raiz().join("Cargo.toml"))?)
            .into_iter()
            .filter(|nome| !escrito.contains(&format!("`{nome}`")))
            .map(|nome| format!("{DEPENDENCIAS}: falta dizer por que {nome} é usada")),
    );
    if faltas.is_empty() {
        Ok(())
    } else {
        Err(faltas.join("\n").into())
    }
}

fn funcoes_do_pacote(pacote: &Path) -> Resultado<BTreeSet<String>> {
    let publicos = publicados(&fs::read_to_string(pacote.join("src/lib.rs"))?);
    let mut arquivos = Vec::new();
    listar_rust(&pacote.join("src"), &mut arquivos)?;
    let mut funcoes = BTreeSet::new();
    for arquivo in arquivos {
        funcoes.extend(funcoes_publicas(&fs::read_to_string(arquivo)?, &publicos));
    }
    Ok(funcoes)
}

pub fn publicados(biblioteca: &str) -> BTreeSet<String> {
    let modulos = biblioteca
        .lines()
        .filter_map(|linha| linha.strip_prefix("pub mod "));
    biblioteca
        .split("pub use ")
        .skip(1)
        .filter_map(|resto| resto.split(';').next())
        .chain(modulos)
        .flat_map(|lista| lista.split(|letra: char| !e_de_nome(letra)))
        .filter(|nome| !nome.is_empty())
        .map(str::to_owned)
        .collect()
}

fn funcoes_publicas(codigo: &str, publicos: &BTreeSet<String>) -> BTreeSet<String> {
    let mut dono = Dono::Ninguem;
    let mut funcoes = BTreeSet::new();
    for linha in codigo.lines() {
        if linha.starts_with("#[cfg(test)]") {
            break;
        }
        if linha.starts_with("impl") {
            dono = dono_do_bloco(linha, publicos);
        } else if let Some(nome) = linha.strip_prefix("pub trait ").map(primeiro_nome) {
            dono = if publicos.contains(nome) {
                Dono::Contrato
            } else {
                Dono::Ninguem
            };
        } else if linha.starts_with('}') {
            dono = Dono::Ninguem;
        } else if let Some(nome) = nome_da_funcao(linha, "")
            && publicos.contains(nome)
        {
            funcoes.insert(nome.to_owned());
        } else if let Some(nome) = nome_da_funcao(linha, "    ")
            && dono == Dono::Publico
        {
            funcoes.insert(nome.to_owned());
        } else if let Some(nome) = linha.strip_prefix("    fn ").map(primeiro_nome)
            && dono == Dono::Contrato
        {
            funcoes.insert(nome.to_owned());
        }
    }
    funcoes
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dono {
    Ninguem,
    Publico,
    Contrato,
}

pub fn dono_do_bloco(linha: &str, publicos: &BTreeSet<String>) -> Dono {
    if linha.contains(" for ") {
        return Dono::Ninguem;
    }
    let depois_dos_tipos = match linha.strip_prefix("impl<") {
        Some(resto) => resto.split_once("> ").map_or("", |(_, tipo)| tipo),
        None => linha.trim_start_matches("impl "),
    };
    if publicos.contains(primeiro_nome(depois_dos_tipos)) {
        Dono::Publico
    } else {
        Dono::Ninguem
    }
}

fn nome_da_funcao<'a>(linha: &'a str, recuo: &str) -> Option<&'a str> {
    let resto = linha.strip_prefix(recuo)?.strip_prefix("pub ")?;
    let resto = resto.strip_prefix("const ").unwrap_or(resto);
    resto.strip_prefix("fn ").map(primeiro_nome)
}

pub fn primeiro_nome(texto: &str) -> &str {
    let fim = texto
        .find(|letra: char| !e_de_nome(letra))
        .unwrap_or(texto.len());
    &texto[..fim]
}

fn e_de_nome(letra: char) -> bool {
    letra.is_alphanumeric() || letra == '_'
}

fn cita(escrito: &str, funcao: &str) -> bool {
    escrito
        .split(|letra: char| !e_de_nome(letra))
        .any(|palavra| palavra == funcao)
}

fn dependencias(manifesto: &str) -> Vec<String> {
    manifesto
        .lines()
        .skip_while(|linha| *linha != "[workspace.dependencies]")
        .skip(1)
        .take_while(|linha| !linha.starts_with('['))
        .filter(|linha| !linha.contains("path = "))
        .filter_map(|linha| linha.split_once(" = "))
        .map(|(nome, _)| nome.to_owned())
        .collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_conta_o_que_quem_usa_o_pacote_alcanca() {
        let publicos = publicados("mod a;\npub use a::{Caixa, abrir};\npub use b::Contrato;\n");
        let codigo = "pub fn abrir() {}\npub fn escondida() {}\n\
                      impl<'a> Caixa<'a> {\n    pub const fn lado(&self) {}\n    fn dentro() {}\n}\n\
                      impl Clone for Caixa {\n    fn clone() {}\n}\n\
                      impl Outra {\n    pub fn longe() {}\n}\n\
                      pub trait Contrato {\n    fn cumprir(&self);\n}\n\
                      #[cfg(test)]\nmod testes {\n    pub fn abrir() {}\n}\n";
        let funcoes: Vec<_> = funcoes_publicas(codigo, &publicos).into_iter().collect();
        assert_eq!(funcoes, ["abrir", "cumprir", "lado"]);
    }

    #[test]
    fn citar_exige_a_palavra_inteira() {
        assert!(cita("use `abrir` primeiro", "abrir"));
        assert!(!cita("use `reabrir` primeiro", "abrir"));
    }

    #[test]
    fn dependencia_da_casa_nao_precisa_de_motivo() {
        let manifesto = "[workspace.dependencies]\nrookery-ui = { path = \"rookery-ui\" }\n\
                         blake3 = \"1\"\n\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n";
        assert_eq!(dependencias(manifesto), ["blake3"]);
    }
}
