use std::path::{Path, PathBuf};

use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};

use crate::aviso::Vigia;
use crate::conexao::{Uso, abrir_para_ler, caminho_do_banco, marcar_uso};
use crate::cores::Tom;
use crate::preparo::separar;
use crate::simples::arrumar;
use crate::{
    Anotacao, Avaliacao, BibliotecaId, Consulta, ConsultaId, Erro, EtiquetaId, Gesto, ItemId,
    Ordem, PastaId, Porta, Situacao, Tipo, migracao, original,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entrada {
    pub ordem: Ordem,
    pub largura: u16,
    pub altura: u16,
    pub cor: [u8; 3],
    pub tipo: Tipo,
    pub situacao: Situacao,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acao {
    Guardou,
    FoiParaLixeira,
    Voltou,
    Mudou,
    Organizou,
    Apagou,
    Trocou,
    Restaurou,
}

impl Acao {
    pub(crate) const fn codigo(self) -> u8 {
        match self {
            Self::Guardou => 1,
            Self::FoiParaLixeira => 2,
            Self::Voltou => 3,
            Self::Mudou => 4,
            Self::Organizou => 5,
            Self::Apagou => 6,
            Self::Trocou => 7,
            Self::Restaurou => 8,
        }
    }

    const fn do_codigo(codigo: u8) -> Option<Self> {
        match codigo {
            1 => Some(Self::Guardou),
            2 => Some(Self::FoiParaLixeira),
            3 => Some(Self::Voltou),
            4 => Some(Self::Mudou),
            5 => Some(Self::Organizou),
            6 => Some(Self::Apagou),
            7 => Some(Self::Trocou),
            8 => Some(Self::Restaurou),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mudanca {
    pub numero: u64,
    pub item: Option<ItemId>,
    pub acao: Acao,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ficha {
    pub id: ItemId,
    pub ordem: Ordem,
    pub nome: String,
    pub nota: String,
    pub avaliacao: Avaliacao,
    pub endereco: String,
    pub tipo: Tipo,
    pub formato: String,
    pub situacao: Situacao,
    pub bytes: u64,
    pub largura: u32,
    pub altura: u32,
    pub cores: Vec<Tom>,
    pub guardado_em: i64,
    pub guardado_por: String,
    pub lixeira_em: Option<i64>,
    pub original: PathBuf,
    pub etiquetas: Vec<String>,
    pub pastas: Vec<PastaId>,
    pub usos: Vec<Referencia>,
    pub anotacoes: Vec<Anotacao>,
    pub versoes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Referencia {
    pub app: String,
    pub documento: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pasta {
    pub id: PastaId,
    pub mae: Option<PastaId>,
    pub nome: String,
    pub itens: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Etiqueta {
    pub id: EtiquetaId,
    pub nome: String,
    pub itens: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsultaSalva {
    pub id: ConsultaId,
    pub nome: String,
    pub consulta: Consulta,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operacao {
    pub numero: u64,
    pub app: String,
    pub porta: Porta,
    pub gesto: Gesto,
    pub em: i64,
    pub desfeita: bool,
    pub itens: usize,
}

pub struct Leitor {
    pub(crate) conexao: Connection,
    pasta: PathBuf,
    uso: Uso,
}

impl Leitor {
    pub fn abrir(pasta: impl Into<PathBuf>) -> Result<Self, Erro> {
        let pasta = pasta.into();
        if !caminho_do_banco(&pasta).is_file() {
            return Err(Erro::BibliotecaNaoEncontrada { caminho: pasta });
        }
        let uso = marcar_uso(&pasta)?;
        let conexao = abrir_para_ler(&pasta)?;
        migracao::exigir_formato_atual(&conexao)?;
        Ok(Self {
            conexao,
            pasta,
            uso,
        })
    }

    pub(crate) fn com_uso(pasta: &Path, uso: Uso) -> Result<Self, Erro> {
        Ok(Self {
            conexao: abrir_para_ler(pasta)?,
            pasta: pasta.to_path_buf(),
            uso,
        })
    }

    pub fn pasta(&self) -> &Path {
        &self.pasta
    }

    pub fn id(&self) -> Result<BibliotecaId, Erro> {
        identidade(&self.conexao)
    }

    pub fn vigia(&self) -> Result<Vigia, Erro> {
        Vigia::abrir(&self.pasta, self.id()?, self.uso.clone())
    }

    pub fn quantos(&self) -> Result<usize, Erro> {
        self.contar(&Consulta::default())
    }

    pub fn contar(&self, consulta: &Consulta) -> Result<usize, Erro> {
        let pergunta = consulta.traduzir();
        let sql = format!(
            "SELECT count(*) FROM item JOIN conteudo USING (impressao) WHERE {}",
            pergunta.onde
        );
        let total = self
            .conexao
            .prepare_cached(&sql)?
            .query_row(params_from_iter(pergunta.valores), |linha| linha.get(0))?;
        Ok(total)
    }

    pub fn procurar(&self, consulta: &Consulta) -> Result<Vec<Entrada>, Erro> {
        let mut entradas = Vec::new();
        self.percorrer(consulta, |entrada| entradas.push(entrada))?;
        entradas.shrink_to_fit();
        Ok(entradas)
    }

    pub fn percorrer(&self, consulta: &Consulta, receber: impl FnMut(Entrada)) -> Result<(), Erro> {
        let pergunta = consulta.traduzir();
        self.entradas(&pergunta.onde, pergunta.ordem, pergunta.valores, receber)?;
        self.conexao.execute_batch("PRAGMA shrink_memory;")?;
        Ok(())
    }

    pub fn identificadores(&self, consulta: &Consulta) -> Result<Vec<ItemId>, Erro> {
        let pergunta = consulta.traduzir();
        let sql = format!(
            "SELECT item.id FROM item JOIN conteudo USING (impressao) WHERE {} ORDER BY {}",
            pergunta.onde, pergunta.ordem
        );
        let mut busca = self.conexao.prepare_cached(&sql)?;
        let itens = busca
            .query_map(params_from_iter(pergunta.valores), |linha| linha.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(itens)
    }

    pub fn entrada(&self, item: ItemId) -> Result<Option<Entrada>, Erro> {
        let mut achada = None;
        self.entradas(
            "item.id = ?",
            "item.ordem",
            vec![Value::Blob(item.bytes().to_vec())],
            |entrada| achada = Some(entrada),
        )?;
        Ok(achada)
    }

    pub fn entradas_de(&self, itens: &[ItemId]) -> Result<Vec<(ItemId, Entrada)>, Erro> {
        let mut presentes = Vec::with_capacity(itens.len());
        for item in itens {
            self.entradas(
                "item.id = ? AND item.lixeira_em IS NULL",
                "item.ordem",
                vec![Value::Blob(item.bytes().to_vec())],
                |entrada| presentes.push((*item, entrada)),
            )?;
        }
        Ok(presentes)
    }

    pub fn miniatura(&self, ordem: Ordem) -> Result<Option<Vec<u8>>, Erro> {
        let dados = self
            .conexao
            .prepare_cached(
                "SELECT dados FROM miniaturas.miniatura
                 WHERE impressao = (SELECT impressao FROM item WHERE ordem = ?1)",
            )?
            .query_row(params![ordem], |linha| linha.get(0))
            .optional()?;
        Ok(dados)
    }

    pub fn identificador(&self, ordem: Ordem) -> Result<ItemId, Erro> {
        self.conexao
            .prepare_cached("SELECT id FROM item WHERE ordem = ?1")?
            .query_row([ordem], |linha| linha.get(0))
            .optional()?
            .ok_or(Erro::ItemInexistente)
    }

    pub fn original(&self, item: ItemId) -> Result<PathBuf, Erro> {
        caminho_do_original(&self.conexao, &self.pasta, item)
    }

    pub fn ficha(&self, item: ItemId) -> Result<Ficha, Erro> {
        let mut ficha = self
            .conexao
            .prepare_cached(
                "SELECT item.id, item.ordem, nome, nota, avaliacao, endereco, tipo, extensao,
                        situacao, bytes, largura, altura, guardado_em, origem, lixeira_em, impressao,
                        (SELECT count(*) FROM item_versao WHERE item = item.ordem)
                 FROM item JOIN conteudo USING (impressao) WHERE id = ?1",
            )?
            .query_row([item], |linha| self.ler_ficha(linha))
            .optional()?
            .ok_or(Erro::ItemInexistente)?;
        ficha.cores = self.cores(item)?;
        ficha.etiquetas = self.listar(
            "SELECT etiqueta.nome FROM etiqueta
             JOIN item_etiqueta ON item_etiqueta.etiqueta = etiqueta.id
             WHERE item_etiqueta.item = ?1 ORDER BY chave",
            ficha.ordem,
            |linha| linha.get(0),
        )?;
        ficha.pastas = self.listar(
            "SELECT pasta.id FROM pasta JOIN item_pasta ON item_pasta.pasta = pasta.id
             WHERE item_pasta.item = ?1 AND pasta.lixeira_em IS NULL ORDER BY pasta.nome",
            ficha.ordem,
            |linha| linha.get(0),
        )?;
        ficha.usos = self.usos(item)?;
        ficha.anotacoes = self.anotacoes(item)?;
        Ok(ficha)
    }

    pub fn usos(&self, item: ItemId) -> Result<Vec<Referencia>, Erro> {
        self.listar(
            "SELECT app, documento FROM uso WHERE item = ?1 ORDER BY app, documento",
            item,
            |linha| {
                Ok(Referencia {
                    app: linha.get(0)?,
                    documento: linha.get(1)?,
                })
            },
        )
    }

    pub fn pastas(&self) -> Result<Vec<Pasta>, Erro> {
        self.listar(
            "SELECT id, mae, nome,
                    (SELECT count(*) FROM item_pasta JOIN item ON item.ordem = item_pasta.item
                     WHERE item_pasta.pasta = pasta.id AND item.lixeira_em IS NULL)
             FROM pasta WHERE lixeira_em IS NULL AND ?1 ORDER BY nome COLLATE alfabetica, id",
            true,
            |linha| {
                Ok(Pasta {
                    id: linha.get(0)?,
                    mae: linha.get(1)?,
                    nome: linha.get(2)?,
                    itens: linha.get(3)?,
                })
            },
        )
    }

    pub fn achar_pasta(&self, nome: &str, mae: Option<PastaId>) -> Result<Option<PastaId>, Erro> {
        let pasta = self
            .conexao
            .prepare_cached(
                "SELECT id FROM pasta WHERE mae IS ?1 AND nome = ?2 AND lixeira_em IS NULL
                 ORDER BY criada_em, id LIMIT 1",
            )?
            .query_row(params![mae, arrumar(nome)], |linha| linha.get(0))
            .optional()?;
        Ok(pasta)
    }

    pub fn etiquetas(&self) -> Result<Vec<Etiqueta>, Erro> {
        self.listar(
            "SELECT id, nome,
                    (SELECT count(*) FROM item_etiqueta JOIN item ON item.ordem = item_etiqueta.item
                     WHERE item_etiqueta.etiqueta = etiqueta.id AND item.lixeira_em IS NULL)
             FROM etiqueta
             WHERE EXISTS (SELECT 1 FROM item_etiqueta WHERE etiqueta = etiqueta.id) AND ?1
             ORDER BY chave",
            true,
            |linha| {
                Ok(Etiqueta {
                    id: linha.get(0)?,
                    nome: linha.get(1)?,
                    itens: linha.get(2)?,
                })
            },
        )
    }

    pub fn consultas_salvas(&self) -> Result<Vec<ConsultaSalva>, Erro> {
        let linhas: Vec<(ConsultaId, String, String)> = self.listar(
            "SELECT id, nome, consulta FROM consulta_salva
             WHERE lixeira_em IS NULL AND ?1 ORDER BY nome COLLATE alfabetica, id",
            true,
            |linha| Ok((linha.get(0)?, linha.get(1)?, linha.get(2)?)),
        )?;
        Ok(linhas
            .into_iter()
            .filter_map(|(id, nome, escrita)| {
                let consulta = serde_json::from_str(&escrita).ok()?;
                Some(ConsultaSalva { id, nome, consulta })
            })
            .collect())
    }

    pub fn dado(&self, app: &str, chave: &str) -> Result<Option<Vec<u8>>, Erro> {
        let valor = self
            .conexao
            .prepare_cached("SELECT valor FROM dado WHERE app = ?1 AND chave = ?2")?
            .query_row([app, chave], |linha| linha.get(0))
            .optional()?;
        Ok(valor)
    }

    pub fn historico(&self, limite: usize) -> Result<Vec<Operacao>, Erro> {
        let mut busca = self.conexao.prepare_cached(
            "SELECT numero, app, porta, gesto, em, desfeita,
                    (SELECT count(DISTINCT item) FROM mudanca
                     WHERE operacao = operacao.numero AND acao <> 5)
             FROM operacao ORDER BY numero DESC",
        )?;
        let conhecidas = busca.query_map([], |linha| {
            let Some(gesto) = Gesto::do_codigo(linha.get(3)?) else {
                return Ok(None);
            };
            Ok(Some(Operacao {
                numero: linha.get(0)?,
                app: linha.get(1)?,
                porta: Porta::do_codigo(linha.get(2)?),
                gesto,
                em: linha.get(4)?,
                desfeita: linha.get::<_, u8>(5)? == 1,
                itens: linha.get(6)?,
            }))
        })?;
        let historico = conhecidas
            .filter_map(Result::transpose)
            .take(limite)
            .collect::<Result<_, _>>()?;
        Ok(historico)
    }

    pub fn mudancas_desde(&self, numero: u64) -> Result<Vec<Mudanca>, Erro> {
        let linhas: Vec<(u64, ItemId, u8)> = self.listar(
            "SELECT numero, item, acao FROM mudanca WHERE numero > ?1 ORDER BY numero",
            numero,
            |linha| Ok((linha.get(0)?, linha.get(1)?, linha.get(2)?)),
        )?;
        Ok(linhas
            .into_iter()
            .filter_map(|(numero, item, codigo)| {
                Acao::do_codigo(codigo).map(|acao| Mudanca {
                    numero,
                    item: (!matches!(acao, Acao::Organizou | Acao::Restaurou)).then_some(item),
                    acao,
                })
            })
            .collect())
    }

    pub fn ultima_mudanca(&self) -> Result<u64, Erro> {
        let numero =
            self.conexao
                .query_row("SELECT ifnull(max(numero), 0) FROM mudanca", [], |linha| {
                    linha.get(0)
                })?;
        Ok(numero)
    }

    pub(crate) fn entradas(
        &self,
        onde: &str,
        ordem: &str,
        valores: Vec<Value>,
        mut receber: impl FnMut(Entrada),
    ) -> Result<(), Erro> {
        let sql = format!(
            "SELECT item.ordem, largura, altura, conteudo.cor, tipo, situacao
             FROM item JOIN conteudo USING (impressao) WHERE {onde} ORDER BY {ordem}"
        );
        let mut busca = self.conexao.prepare_cached(&sql)?;
        let mut linhas = busca.query(params_from_iter(valores))?;
        while let Some(linha) = linhas.next()? {
            receber(entrada_da_linha(linha)?);
        }
        Ok(())
    }

    fn cores(&self, item: ItemId) -> Result<Vec<Tom>, Erro> {
        self.listar(
            "SELECT cor, parte FROM cor
             WHERE impressao = (SELECT impressao FROM item WHERE id = ?1) ORDER BY posicao",
            item,
            |linha| {
                Ok(Tom {
                    cor: separar(linha.get(0)?),
                    parte: linha.get(1)?,
                })
            },
        )
    }

    fn ler_ficha(&self, linha: &Row<'_>) -> rusqlite::Result<Ficha> {
        let formato: String = linha.get(7)?;
        Ok(Ficha {
            id: linha.get(0)?,
            ordem: linha.get(1)?,
            nome: linha.get(2)?,
            nota: linha.get(3)?,
            avaliacao: Avaliacao::guardada(linha.get(4)?),
            endereco: linha.get(5)?,
            tipo: Tipo::do_codigo(linha.get(6)?),
            situacao: Situacao::do_codigo(linha.get(8)?),
            bytes: linha.get(9)?,
            largura: linha.get(10)?,
            altura: linha.get(11)?,
            guardado_em: linha.get(12)?,
            guardado_por: linha.get(13)?,
            lixeira_em: linha.get(14)?,
            original: original::caminho(&self.pasta, linha.get(15)?, &formato),
            versoes: linha.get(16)?,
            formato,
            cores: Vec::new(),
            etiquetas: Vec::new(),
            pastas: Vec::new(),
            usos: Vec::new(),
            anotacoes: Vec::new(),
        })
    }

    pub(crate) fn listar<T>(
        &self,
        sql: &str,
        valor: impl rusqlite::ToSql,
        ler: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Vec<T>, Erro> {
        let mut busca = self.conexao.prepare_cached(sql)?;
        let lista = busca.query_map([valor], ler)?.collect::<Result<_, _>>()?;
        Ok(lista)
    }
}

pub(crate) fn entrada_da_linha(linha: &Row<'_>) -> rusqlite::Result<Entrada> {
    Ok(Entrada {
        ordem: linha.get(0)?,
        largura: medida(linha.get(1)?),
        altura: medida(linha.get(2)?),
        cor: separar(linha.get(3)?),
        tipo: Tipo::do_codigo(linha.get(4)?),
        situacao: Situacao::do_codigo(linha.get(5)?),
    })
}

pub(crate) fn identidade(conexao: &Connection) -> Result<BibliotecaId, Erro> {
    let id = conexao.query_row("SELECT id FROM biblioteca", [], |linha| linha.get(0))?;
    Ok(id)
}

pub(crate) fn caminho_do_original(
    conexao: &Connection,
    pasta: &Path,
    item: ItemId,
) -> Result<PathBuf, Erro> {
    conexao
        .prepare_cached(
            "SELECT impressao, extensao FROM item JOIN conteudo USING (impressao) WHERE id = ?1",
        )?
        .query_row([item], |linha| {
            let extensao: String = linha.get(1)?;
            Ok(original::caminho(pasta, linha.get(0)?, &extensao))
        })
        .optional()?
        .ok_or(Erro::ItemInexistente)
}

fn medida(pixels: u32) -> u16 {
    u16::try_from(pixels).unwrap_or(u16::MAX)
}
