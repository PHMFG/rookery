use std::collections::BTreeSet;

use rusqlite::types::Value;
use serde::{Deserialize, Serialize};

use crate::colors::perceptual;
use crate::organize::simplificar_etiqueta;
use crate::text_folding::simplificar;
use crate::{Avaliacao, PastaId, Tipo};

const LETRAS_DO_INDICE: usize = 3;
const PERTO: i64 = 150 * 150;
const PARTE_QUE_APARECE: i64 = 80;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Consulta {
    pub regras: Vec<Regra>,
    pub juncao: Juncao,
    pub lugar: Lugar,
    pub ordenacao: Ordenacao,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Juncao {
    #[default]
    Todas,
    Qualquer,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lugar {
    #[default]
    Biblioteca,
    Lixeira,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ordenacao {
    #[default]
    MaisNovos,
    MaisAntigos,
    Nome,
    Maiores,
    MelhorAvaliados,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Regra {
    Texto(String),
    Frase(String),
    Tipo(Tipo),
    Formato(String),
    Etiqueta(String),
    EtiquetaSemAcento(String),
    SemEtiqueta,
    Pasta(PastaId),
    SemPasta,
    AvaliacaoMinima(Avaliacao),
    PertoDaCor([u8; 3]),
    BytesDesde(u64),
    BytesAte(u64),
    GuardadoDesde(i64),
    GuardadoAte(i64),
    Nao(Box<Regra>),
    Todas(Vec<Regra>),
    Alguma(Vec<Regra>),
}

pub(crate) struct Pergunta {
    pub onde: String,
    pub ordem: &'static str,
    pub valores: Vec<Value>,
}

impl Consulta {
    pub fn com(mut self, regra: Regra) -> Self {
        self.regras.push(regra);
        self
    }

    pub(crate) fn traduzir(&self) -> Pergunta {
        let mut valores = Vec::new();
        let lugar = match self.lugar {
            Lugar::Biblioteca => "item.lixeira_em IS NULL",
            Lugar::Lixeira => "item.lixeira_em IS NOT NULL",
        };
        let onde = if self.regras.is_empty() {
            lugar.to_owned()
        } else {
            let regras = juntar(&self.regras, self.juncao, &mut valores);
            format!("{lugar} AND {regras}")
        };
        Pergunta {
            onde,
            ordem: self.ordenacao.traduzir(),
            valores,
        }
    }
}

impl Ordenacao {
    const fn traduzir(self) -> &'static str {
        match self {
            Self::MaisNovos => "item.ordem DESC",
            Self::MaisAntigos => "item.ordem",
            Self::Nome => "item.nome COLLATE alfabetica, item.ordem DESC",
            Self::Maiores => "conteudo.bytes DESC, item.ordem DESC",
            Self::MelhorAvaliados => "item.avaliacao DESC, item.ordem DESC",
        }
    }
}

impl Regra {
    fn traduzir(&self, valores: &mut Vec<Value>) -> String {
        match self {
            Self::Texto(texto) => traduzir_texto(texto, valores),
            Self::Frase(frase) => traduzir_trecho(&simplificar(frase).replace('\0', " "), valores),
            Self::Tipo(tipo) => comparar("conteudo.tipo = ?", i64::from(tipo.codigo()), valores),
            Self::Formato(formato) => comparar(
                "conteudo.extensao = ?",
                formato.trim_start_matches('.').to_ascii_lowercase(),
                valores,
            ),
            Self::Etiqueta(nome) => comparar(
                "item.ordem IN (
                     SELECT item_etiqueta.item FROM item_etiqueta
                     JOIN etiqueta ON etiqueta.id = item_etiqueta.etiqueta
                     WHERE etiqueta.chave = ?)",
                simplificar_etiqueta(nome),
                valores,
            ),
            Self::EtiquetaSemAcento(nome) => comparar(
                "item.ordem IN (
                     SELECT item_etiqueta.item FROM item_etiqueta
                     JOIN etiqueta ON etiqueta.id = item_etiqueta.etiqueta
                     WHERE simplificar(etiqueta.chave) = ?)",
                simplificar(&simplificar_etiqueta(nome)),
                valores,
            ),
            Self::SemEtiqueta => "item.ordem NOT IN (SELECT item FROM item_etiqueta)".to_owned(),
            Self::Pasta(pasta) => comparar(
                "item.ordem IN (
                     WITH RECURSIVE dentro (id) AS (
                         SELECT id FROM pasta WHERE id = ? AND lixeira_em IS NULL
                         UNION SELECT pasta.id FROM pasta JOIN dentro ON pasta.mae = dentro.id
                         WHERE pasta.lixeira_em IS NULL
                     )
                     SELECT item_pasta.item FROM item_pasta
                     JOIN dentro ON dentro.id = item_pasta.pasta)",
                pasta.bytes().to_vec(),
                valores,
            ),
            Self::SemPasta => "item.ordem NOT IN (
                     SELECT item_pasta.item FROM item_pasta
                     JOIN pasta ON pasta.id = item_pasta.pasta
                     WHERE pasta.lixeira_em IS NULL)"
                .to_owned(),
            Self::AvaliacaoMinima(minima) => {
                comparar("item.avaliacao >= ?", i64::from(minima.estrelas()), valores)
            }
            Self::PertoDaCor(cor) => traduzir_cor(*cor, valores),
            Self::BytesDesde(bytes) => comparar("conteudo.bytes >= ?", limitar(*bytes), valores),
            Self::BytesAte(bytes) => comparar("conteudo.bytes <= ?", limitar(*bytes), valores),
            Self::GuardadoDesde(quando) => comparar("item.guardado_em >= ?", *quando, valores),
            Self::GuardadoAte(quando) => comparar("item.guardado_em <= ?", *quando, valores),
            Self::Nao(regra) => format!("NOT ({})", regra.traduzir(valores)),
            Self::Todas(regras) => juntar(regras, Juncao::Todas, valores),
            Self::Alguma(regras) => juntar(regras, Juncao::Qualquer, valores),
        }
    }
}

fn juntar(regras: &[Regra], juncao: Juncao, valores: &mut Vec<Value>) -> String {
    let (ligacao, vazia) = match juncao {
        Juncao::Todas => (" AND ", "1"),
        Juncao::Qualquer => (" OR ", "0"),
    };
    let condicoes: Vec<String> = regras.iter().map(|regra| regra.traduzir(valores)).collect();
    ligar(&condicoes, ligacao, vazia)
}

fn ligar(condicoes: &[String], ligacao: &str, vazia: &str) -> String {
    match condicoes {
        [] => vazia.to_owned(),
        [unica] => format!("({unica})"),
        _ => {
            let (metade, resto) = condicoes.split_at(condicoes.len() / 2);
            format!(
                "({}{ligacao}{})",
                ligar(metade, ligacao, vazia),
                ligar(resto, ligacao, vazia)
            )
        }
    }
}

fn comparar(condicao: &str, valor: impl Into<Value>, valores: &mut Vec<Value>) -> String {
    valores.push(valor.into());
    condicao.to_owned()
}

fn limitar(bytes: u64) -> i64 {
    i64::try_from(bytes).unwrap_or(i64::MAX)
}

fn traduzir_texto(texto: &str, valores: &mut Vec<Value>) -> String {
    let texto = simplificar(texto);
    let palavras: BTreeSet<&str> = texto
        .split(|letra: char| letra.is_whitespace() || letra.is_control())
        .filter(|palavra| !palavra.is_empty())
        .collect();
    let condicoes: Vec<String> = palavras
        .into_iter()
        .map(|palavra| traduzir_trecho(palavra, valores))
        .collect();
    ligar(&condicoes, " AND ", "1")
}

fn traduzir_trecho(trecho: &str, valores: &mut Vec<Value>) -> String {
    let (no_item, valor) = if trecho.chars().count() >= LETRAS_DO_INDICE {
        (
            "SELECT rowid FROM busca WHERE busca MATCH ?",
            format!("\"{}\"", trecho.replace('"', "\"\"")),
        )
    } else {
        (
            "SELECT item FROM texto WHERE instr(conteudo, ?) > 0",
            trecho.to_owned(),
        )
    };
    valores.extend([valor, trecho.to_owned()].map(Value::from));
    format!(
        "item.ordem IN ({no_item}
             UNION ALL SELECT item FROM anotacao WHERE instr(simples, ?) > 0)"
    )
}

fn traduzir_cor(cor: [u8; 3], valores: &mut Vec<Value>) -> String {
    let [luz, verde_vermelho, azul_amarelo] = perceptual(cor).map(i64::from);
    valores.extend(
        [
            PARTE_QUE_APARECE,
            luz,
            luz,
            verde_vermelho,
            verde_vermelho,
            azul_amarelo,
            azul_amarelo,
            PERTO,
        ]
        .map(Value::from),
    );
    "item.impressao IN (
         SELECT impressao FROM cor WHERE parte >= ?
         AND (luz - ?) * (luz - ?) / 4
           + (verde_vermelho - ?) * (verde_vermelho - ?)
           + (azul_amarelo - ?) * (azul_amarelo - ?) <= ?)"
        .to_owned()
}
