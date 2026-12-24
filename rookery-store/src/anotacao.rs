use rusqlite::types::ToSql;
use rusqlite::{OptionalExtension, params};

use crate::historico::Registro;
use crate::leitura::Acao;
use crate::organizacao::exigir;
use crate::simples::simplificar;
use crate::{AnotacaoId, Biblioteca, Erro, Gesto, ItemId, Leitor};

const PARTES: f32 = 1_000_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ponto {
    x: u32,
    y: u32,
}

impl Ponto {
    pub fn novo(x: f32, y: f32) -> Option<Self> {
        let dentro = |lado: f32| {
            (0.0..=1.0)
                .contains(&lado)
                .then(|| (lado * PARTES).round() as u32)
        };
        Some(Self {
            x: dentro(x)?,
            y: dentro(y)?,
        })
    }

    pub fn x(self) -> f32 {
        self.x as f32 / PARTES
    }

    pub fn y(self) -> f32 {
        self.y as f32 / PARTES
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anotacao {
    pub id: AnotacaoId,
    pub ponto: Ponto,
    pub texto: String,
    pub criada_em: i64,
}

impl Leitor {
    pub fn anotacoes(&self, item: ItemId) -> Result<Vec<Anotacao>, Erro> {
        self.listar(
            "SELECT anotacao.id, x, y, texto, criada_em
             FROM anotacao JOIN item ON item.ordem = anotacao.item
             WHERE item.id = ?1 ORDER BY criada_em, anotacao.id",
            item,
            |linha| {
                Ok(Anotacao {
                    id: linha.get(0)?,
                    ponto: Ponto {
                        x: linha.get(1)?,
                        y: linha.get(2)?,
                    },
                    texto: linha.get(3)?,
                    criada_em: linha.get(4)?,
                })
            },
        )
    }
}

impl Biblioteca {
    pub fn criar_anotacao(
        &mut self,
        item: ItemId,
        ponto: Ponto,
        texto: &str,
    ) -> Result<AnotacaoId, Erro> {
        let simples = exigir_texto(texto)?;
        self.operar(Gesto::CriarAnotacao, |registro| {
            let anotacao = AnotacaoId::novo();
            let linhas = registro
                .transacao
                .prepare_cached(
                    "INSERT INTO anotacao (id, item, x, y, texto, simples, criada_em)
                     SELECT ?2, ordem, ?3, ?4, ?5, ?6, ?7 FROM item WHERE id = ?1",
                )?
                .execute(params![
                    item,
                    anotacao,
                    ponto.x,
                    ponto.y,
                    texto,
                    simples,
                    registro.agora
                ])?;
            exigir(linhas)?;
            registro.anotar(item, Acao::Mudou)?;
            Ok(anotacao)
        })
    }

    pub fn mudar_anotacao(&mut self, anotacao: AnotacaoId, texto: &str) -> Result<(), Erro> {
        let simples = exigir_texto(texto)?;
        self.operar(Gesto::MudarAnotacao, |registro| {
            mexer(
                registro,
                anotacao,
                "UPDATE anotacao SET texto = ?2, simples = ?3 WHERE id = ?1",
                params![anotacao, texto, simples],
            )
        })
    }

    pub fn mover_anotacao(&mut self, anotacao: AnotacaoId, ponto: Ponto) -> Result<(), Erro> {
        self.operar(Gesto::MudarAnotacao, |registro| {
            mexer(
                registro,
                anotacao,
                "UPDATE anotacao SET x = ?2, y = ?3 WHERE id = ?1",
                params![anotacao, ponto.x, ponto.y],
            )
        })
    }

    pub fn apagar_anotacao(&mut self, anotacao: AnotacaoId) -> Result<(), Erro> {
        self.operar(Gesto::ApagarAnotacao, |registro| {
            mexer(
                registro,
                anotacao,
                "DELETE FROM anotacao WHERE id = ?1",
                params![anotacao],
            )
        })
    }
}

fn exigir_texto(texto: &str) -> Result<String, Erro> {
    let simples = simplificar(texto);
    if simples.trim().is_empty() {
        Err(Erro::AnotacaoVazia)
    } else {
        Ok(simples)
    }
}

fn mexer(
    registro: &Registro<'_>,
    anotacao: AnotacaoId,
    sql: &str,
    valores: &[&dyn ToSql],
) -> Result<(), Erro> {
    let item: Option<ItemId> = registro
        .transacao
        .prepare_cached(
            "SELECT item.id FROM anotacao JOIN item ON item.ordem = anotacao.item
             WHERE anotacao.id = ?1",
        )?
        .query_row([anotacao], |linha| linha.get(0))
        .optional()?;
    let item = item.ok_or(Erro::AnotacaoInexistente)?;
    registro.transacao.prepare_cached(sql)?.execute(valores)?;
    registro.anotar(item, Acao::Mudou)
}

pub(crate) fn copiar_anotacoes(
    registro: &Registro<'_>,
    de: ItemId,
    para: ItemId,
) -> Result<(), Erro> {
    let mut ler = registro.transacao.prepare_cached(
        "SELECT anotacao.id FROM anotacao JOIN item ON item.ordem = anotacao.item
         WHERE item.id = ?1 AND NOT EXISTS (
             SELECT 1 FROM anotacao AS igual
             WHERE igual.item = (SELECT ordem FROM item WHERE id = ?2)
               AND igual.x = anotacao.x AND igual.y = anotacao.y
               AND igual.texto = anotacao.texto)
         ORDER BY criada_em, anotacao.id",
    )?;
    let faltam: Vec<AnotacaoId> = ler
        .query_map(params![de, para], |linha| linha.get(0))?
        .collect::<Result<_, _>>()?;
    let mut copiar = registro.transacao.prepare_cached(
        "INSERT INTO anotacao (id, item, x, y, texto, simples, criada_em)
         SELECT ?2, (SELECT ordem FROM item WHERE id = ?3), x, y, texto, simples, criada_em
         FROM anotacao WHERE id = ?1",
    )?;
    for anotacao in faltam {
        copiar.execute(params![anotacao, AnotacaoId::novo(), para])?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ponto_fora_da_imagem_nao_existe() {
        for (x, y) in [
            (-0.01, 0.5),
            (0.5, 1.01),
            (f32::NAN, 0.5),
            (0.5, f32::INFINITY),
        ] {
            assert_eq!(Ponto::novo(x, y), None);
        }
        for canto in [(0.0, 0.0), (1.0, 1.0)] {
            let ponto = Ponto::novo(canto.0, canto.1).unwrap();
            assert_eq!((ponto.x(), ponto.y()), canto);
        }
    }

    #[test]
    fn ponto_lido_e_gravado_de_novo_nao_anda() {
        for parte in 0..=1000_u16 {
            let ponto = Ponto::novo(f32::from(parte) / 1000.0, 0.3).unwrap();
            assert_eq!(Ponto::novo(ponto.x(), ponto.y()), Some(ponto));
        }
    }
}
