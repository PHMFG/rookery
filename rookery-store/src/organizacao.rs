use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::biblioteca::registrar_conteudo;
use crate::historico::Registro;
use crate::leitura::Acao;
use crate::simples::{arrumar, simplificar};
use crate::{
    Biblioteca, Consulta, ConsultaId, Erro, EtiquetaId, Gesto, ItemId, PastaId, Preparado,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Avaliacao(u8);

impl TryFrom<u8> for Avaliacao {
    type Error = &'static str;

    fn try_from(estrelas: u8) -> Result<Self, Self::Error> {
        Self::nova(estrelas).ok_or("a avaliação vai de 0 a 5")
    }
}

impl From<Avaliacao> for u8 {
    fn from(avaliacao: Avaliacao) -> Self {
        avaliacao.0
    }
}

impl Avaliacao {
    pub const NENHUMA: Self = Self(0);
    pub const MAIOR: Self = Self(5);

    pub const fn nova(estrelas: u8) -> Option<Self> {
        if estrelas <= Self::MAIOR.0 {
            Some(Self(estrelas))
        } else {
            None
        }
    }

    pub const fn estrelas(self) -> u8 {
        self.0
    }

    pub(crate) const fn guardada(estrelas: u8) -> Self {
        match Self::nova(estrelas) {
            Some(avaliacao) => avaliacao,
            None => Self::MAIOR,
        }
    }
}

impl Biblioteca {
    pub fn renomear(&mut self, item: ItemId, nome: &str) -> Result<(), Erro> {
        self.renomear_varios(&[(item, nome)])
    }

    pub fn renomear_varios(&mut self, nomes: &[(ItemId, impl AsRef<str>)]) -> Result<(), Erro> {
        let nomes = nomes
            .iter()
            .map(|(item, nome)| Ok((*item, nome_escrito(nome.as_ref())?)))
            .collect::<Result<Vec<_>, Erro>>()?;
        self.operar(Gesto::Renomear, |registro| {
            nomes.iter().try_for_each(|(item, nome)| {
                mudar_item(
                    registro,
                    *item,
                    "UPDATE item SET nome = ?2 WHERE id = ?1",
                    nome,
                )
            })
        })
    }

    pub fn anotar(&mut self, item: ItemId, nota: &str) -> Result<(), Erro> {
        self.operar(Gesto::Anotar, |registro| {
            mudar_item(
                registro,
                item,
                "UPDATE item SET nota = ?2 WHERE id = ?1",
                nota,
            )
        })
    }

    pub fn avaliar(&mut self, itens: &[ItemId], avaliacao: Avaliacao) -> Result<(), Erro> {
        self.operar(Gesto::Avaliar, |registro| {
            let mut troca = registro
                .transacao
                .prepare_cached("UPDATE item SET avaliacao = ?2 WHERE id = ?1")?;
            for item in itens {
                exigir(troca.execute(params![item, avaliacao.estrelas()])?)?;
                registro.anotar(*item, Acao::Mudou)?;
            }
            Ok(())
        })
    }

    pub fn dizer_de_onde_veio(&mut self, item: ItemId, endereco: &str) -> Result<(), Erro> {
        self.operar(Gesto::Anotar, |registro| {
            mudar_item(
                registro,
                item,
                "UPDATE item SET endereco = ?2 WHERE id = ?1",
                endereco,
            )
        })
    }

    pub fn trocar_conteudo(&mut self, item: ItemId, novo: &Preparado) -> Result<(), Erro> {
        let pasta = self.pasta.clone();
        self.gravar_miniaturas(&[novo])?;
        self.operar(Gesto::TrocarConteudo, |registro| {
            registrar_conteudo(registro, &pasta, novo)?;
            exigir_item(registro, item)?;
            registro.transacao.execute(
                "INSERT OR IGNORE INTO item_versao (item, impressao, trocada_em)
                 SELECT ordem, impressao, ?2 FROM item WHERE id = ?1",
                params![item, registro.agora],
            )?;
            registro.transacao.execute(
                "UPDATE item SET impressao = ?2 WHERE id = ?1",
                params![item, novo.impressao],
            )?;
            registro.anotar(item, Acao::Trocou)
        })
    }

    pub fn etiquetar(&mut self, itens: &[ItemId], etiquetas: &[&str]) -> Result<(), Erro> {
        self.operar(Gesto::Etiquetar, |registro| {
            let etiquetas = etiquetas
                .iter()
                .map(|nome| garantir_etiqueta(registro, nome))
                .collect::<Result<Vec<_>, _>>()?;
            let mut ligar = registro.transacao.prepare_cached(
                "INSERT OR IGNORE INTO item_etiqueta (item, etiqueta)
                 SELECT ordem, ?2 FROM item WHERE id = ?1",
            )?;
            for item in itens {
                exigir_item(registro, *item)?;
                for etiqueta in &etiquetas {
                    ligar.execute(params![item, etiqueta])?;
                }
                registro.refazer_texto(*item)?;
                registro.anotar(*item, Acao::Mudou)?;
            }
            Ok(())
        })
    }

    pub fn tirar_etiqueta(&mut self, itens: &[ItemId], etiqueta: &str) -> Result<(), Erro> {
        let chave = simplificar_etiqueta(etiqueta);
        self.operar(Gesto::TirarEtiqueta, |registro| {
            let mut soltar = registro.transacao.prepare_cached(
                "DELETE FROM item_etiqueta
                 WHERE item = (SELECT ordem FROM item WHERE id = ?1)
                   AND etiqueta = (SELECT id FROM etiqueta WHERE chave = ?2)",
            )?;
            for item in itens {
                exigir_item(registro, *item)?;
                soltar.execute(params![item, chave])?;
                registro.refazer_texto(*item)?;
                registro.anotar(*item, Acao::Mudou)?;
            }
            apagar_etiquetas_soltas(registro.transacao)
        })
    }

    pub fn renomear_etiqueta(&mut self, antiga: &str, nova: &str) -> Result<(), Erro> {
        let (antiga, nome) = (simplificar_etiqueta(antiga), nome_escrito(nova)?);
        let chave = simplificar_etiqueta(&nome);
        self.operar(Gesto::RenomearEtiqueta, |registro| {
            if !existe_etiqueta(registro, &antiga)? {
                return Err(Erro::EtiquetaInexistente);
            }
            let itens = itens_com_etiqueta(registro, &antiga)?;
            if antiga == chave || !existe_etiqueta(registro, &chave)? {
                registro.transacao.execute(
                    "UPDATE etiqueta SET chave = ?2, nome = ?3 WHERE chave = ?1",
                    params![antiga, chave, nome],
                )?;
            } else {
                registro.transacao.execute(
                    "INSERT OR IGNORE INTO item_etiqueta (item, etiqueta)
                     SELECT item, (SELECT id FROM etiqueta WHERE chave = ?2) FROM item_etiqueta
                     WHERE etiqueta = (SELECT id FROM etiqueta WHERE chave = ?1)",
                    params![antiga, chave],
                )?;
                registro.transacao.execute(
                    "DELETE FROM item_etiqueta
                     WHERE etiqueta = (SELECT id FROM etiqueta WHERE chave = ?1)",
                    [&antiga],
                )?;
                apagar_etiquetas_soltas(registro.transacao)?;
            }
            for item in itens {
                registro.refazer_texto(item)?;
                registro.anotar(item, Acao::Mudou)?;
            }
            Ok(())
        })
    }

    pub fn criar_pasta(&mut self, nome: &str, mae: Option<PastaId>) -> Result<PastaId, Erro> {
        let nome = nome_escrito(nome)?;
        self.operar(Gesto::CriarPasta, |registro| {
            if let Some(mae) = mae {
                exigir_pasta(registro, mae)?;
            }
            let pasta = PastaId::novo();
            registro.transacao.execute(
                "INSERT INTO pasta (id, mae, nome, criada_em) VALUES (?1, ?2, ?3, ?4)",
                params![pasta, mae, nome, registro.agora],
            )?;
            registro.anotar_organizacao()?;
            Ok(pasta)
        })
    }

    pub fn renomear_pasta(&mut self, pasta: PastaId, nome: &str) -> Result<(), Erro> {
        let nome = nome_escrito(nome)?;
        self.operar(Gesto::MudarPasta, |registro| {
            exigir_pasta(registro, pasta)?;
            registro.transacao.execute(
                "UPDATE pasta SET nome = ?2 WHERE id = ?1",
                params![pasta, nome],
            )?;
            registro.anotar_organizacao()
        })
    }

    pub fn mover_pasta(&mut self, pasta: PastaId, mae: Option<PastaId>) -> Result<(), Erro> {
        self.operar(Gesto::MudarPasta, |registro| {
            exigir_pasta(registro, pasta)?;
            if let Some(mae) = mae {
                exigir_pasta(registro, mae)?;
                if fica_dentro(registro, mae, pasta)? {
                    return Err(Erro::PastaDentroDela);
                }
            }
            registro.transacao.execute(
                "UPDATE pasta SET mae = ?2 WHERE id = ?1",
                params![pasta, mae],
            )?;
            registro.anotar_organizacao()
        })
    }

    pub fn apagar_pasta(&mut self, pasta: PastaId) -> Result<(), Erro> {
        self.operar(Gesto::ApagarPasta, |registro| {
            exigir_pasta(registro, pasta)?;
            registro.transacao.execute(
                "WITH RECURSIVE dentro (id) AS (
                     VALUES (?1)
                     UNION SELECT pasta.id FROM pasta JOIN dentro ON pasta.mae = dentro.id
                 )
                 UPDATE pasta SET lixeira_em = ?2
                 WHERE id IN (SELECT id FROM dentro) AND lixeira_em IS NULL",
                params![pasta, registro.agora],
            )?;
            registro.anotar_organizacao()
        })
    }

    pub fn trazer_pasta(&mut self, pasta: PastaId) -> Result<(), Erro> {
        self.operar(Gesto::TrazerPasta, |registro| {
            let quando: Option<i64> = registro
                .transacao
                .query_row(
                    "SELECT lixeira_em FROM pasta WHERE id = ?1 AND lixeira_em IS NOT NULL",
                    [pasta],
                    |linha| linha.get(0),
                )
                .optional()?;
            let quando = quando.ok_or(Erro::PastaInexistente)?;
            registro.transacao.execute(
                "WITH RECURSIVE dentro (id) AS (
                     VALUES (?1)
                     UNION SELECT pasta.id FROM pasta JOIN dentro ON pasta.mae = dentro.id
                 )
                 UPDATE pasta SET lixeira_em = NULL
                 WHERE id IN (SELECT id FROM dentro) AND lixeira_em = ?2",
                params![pasta, quando],
            )?;
            registro.transacao.execute(
                "UPDATE pasta SET mae = NULL
                 WHERE id = ?1 AND mae IN (SELECT id FROM pasta WHERE lixeira_em IS NOT NULL)",
                [pasta],
            )?;
            registro.anotar_organizacao()
        })
    }

    pub fn por_na_pasta(&mut self, itens: &[ItemId], pasta: PastaId) -> Result<(), Erro> {
        self.operar(Gesto::PorNaPasta, |registro| {
            exigir_pasta(registro, pasta)?;
            organizar(
                registro,
                itens,
                pasta,
                "INSERT OR IGNORE INTO item_pasta (item, pasta)
                 SELECT ordem, ?2 FROM item WHERE id = ?1",
            )
        })
    }

    pub fn tirar_da_pasta(&mut self, itens: &[ItemId], pasta: PastaId) -> Result<(), Erro> {
        self.operar(Gesto::TirarDaPasta, |registro| {
            organizar(
                registro,
                itens,
                pasta,
                "DELETE FROM item_pasta
                 WHERE item = (SELECT ordem FROM item WHERE id = ?1) AND pasta = ?2",
            )
        })
    }

    pub fn salvar_consulta(&mut self, nome: &str, consulta: &Consulta) -> Result<ConsultaId, Erro> {
        let nome = nome_escrito(nome)?;
        let escrita = serde_json::to_string(consulta).map_err(Erro::ConsultaIlegivel)?;
        serde_json::from_str::<Consulta>(&escrita).map_err(Erro::ConsultaIlegivel)?;
        self.operar(Gesto::SalvarConsulta, |registro| {
            let id = ConsultaId::novo();
            registro.transacao.execute(
                "INSERT INTO consulta_salva (id, nome, consulta) VALUES (?1, ?2, ?3)",
                params![id, nome, escrita],
            )?;
            registro.anotar_organizacao()?;
            Ok(id)
        })
    }

    pub fn apagar_consulta(&mut self, consulta: ConsultaId) -> Result<(), Erro> {
        self.operar(Gesto::ApagarConsulta, |registro| {
            exigir(registro.transacao.execute(
                "UPDATE consulta_salva SET lixeira_em = ?2 WHERE id = ?1 AND lixeira_em IS NULL",
                params![consulta, registro.agora],
            )?)?;
            registro.anotar_organizacao()
        })
    }
}

pub(crate) fn exigir(linhas: usize) -> Result<(), Erro> {
    if linhas == 0 {
        Err(Erro::ItemInexistente)
    } else {
        Ok(())
    }
}

pub(crate) fn simplificar_etiqueta(nome: &str) -> String {
    arrumar(nome).to_lowercase()
}

fn nome_escrito(nome: &str) -> Result<String, Erro> {
    let nome = arrumar(nome);
    if simplificar(&nome).is_empty() {
        Err(Erro::NomeVazio)
    } else {
        Ok(nome)
    }
}

fn mudar_item(registro: &Registro<'_>, item: ItemId, sql: &str, valor: &str) -> Result<(), Erro> {
    let mut mudar = registro.transacao.prepare_cached(sql)?;
    exigir(mudar.execute(params![item, valor])?)?;
    registro.refazer_texto(item)?;
    registro.anotar(item, Acao::Mudou)
}

fn organizar(
    registro: &Registro<'_>,
    itens: &[ItemId],
    pasta: PastaId,
    sql: &str,
) -> Result<(), Erro> {
    let mut mover = registro.transacao.prepare_cached(sql)?;
    for item in itens {
        exigir_item(registro, *item)?;
        mover.execute(params![item, pasta])?;
        registro.anotar(*item, Acao::Mudou)?;
    }
    Ok(())
}

fn exigir_item(registro: &Registro<'_>, item: ItemId) -> Result<(), Erro> {
    let existe = registro
        .transacao
        .prepare_cached("SELECT 1 FROM item WHERE id = ?1")?
        .exists([item])?;
    exigir(usize::from(existe))
}

fn exigir_pasta(registro: &Registro<'_>, pasta: PastaId) -> Result<(), Erro> {
    let existe = registro
        .transacao
        .prepare_cached("SELECT 1 FROM pasta WHERE id = ?1 AND lixeira_em IS NULL")?
        .exists([pasta])?;
    if existe {
        Ok(())
    } else {
        Err(Erro::PastaInexistente)
    }
}

fn fica_dentro(registro: &Registro<'_>, pasta: PastaId, de: PastaId) -> Result<bool, Erro> {
    let dentro = registro
        .transacao
        .prepare_cached(
            "WITH RECURSIVE acima (id) AS (
                 VALUES (?1)
                 UNION SELECT pasta.mae FROM pasta JOIN acima ON pasta.id = acima.id
                 WHERE pasta.mae IS NOT NULL
             )
             SELECT 1 FROM acima WHERE id = ?2",
        )?
        .exists(params![pasta, de])?;
    Ok(dentro)
}

fn garantir_etiqueta(registro: &Registro<'_>, nome: &str) -> Result<EtiquetaId, Erro> {
    let nome = nome_escrito(nome)?;
    let chave = simplificar_etiqueta(&nome);
    registro.transacao.execute(
        "INSERT INTO etiqueta (id, chave, nome) VALUES (?1, ?2, ?3) ON CONFLICT (chave) DO NOTHING",
        params![EtiquetaId::novo(), chave, nome],
    )?;
    let etiqueta = registro.transacao.query_row(
        "SELECT id FROM etiqueta WHERE chave = ?1",
        [chave],
        |linha| linha.get(0),
    )?;
    Ok(etiqueta)
}

fn existe_etiqueta(registro: &Registro<'_>, chave: &str) -> Result<bool, Erro> {
    let existe = registro
        .transacao
        .prepare_cached("SELECT 1 FROM etiqueta WHERE chave = ?1")?
        .exists([chave])?;
    Ok(existe)
}

fn itens_com_etiqueta(registro: &Registro<'_>, chave: &str) -> Result<Vec<ItemId>, Erro> {
    let mut consulta = registro.transacao.prepare_cached(
        "SELECT item.id FROM item
         JOIN item_etiqueta ON item_etiqueta.item = item.ordem
         JOIN etiqueta ON etiqueta.id = item_etiqueta.etiqueta
         WHERE etiqueta.chave = ?1",
    )?;
    let itens = consulta
        .query_map([chave], |linha| linha.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(itens)
}

pub(crate) fn apagar_etiquetas_soltas(conexao: &Connection) -> Result<(), Erro> {
    conexao.execute(
        "DELETE FROM etiqueta WHERE id NOT IN (SELECT etiqueta FROM item_etiqueta)",
        [],
    )?;
    Ok(())
}
