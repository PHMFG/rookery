use rusqlite::{Connection, TransactionBehavior, params};

use crate::connection::agora;
use crate::duplicates::gravar_assinatura;
use crate::history::TEXTO_DO_ITEM;
use crate::library::gravar_cores;
use crate::migration::GATILHOS_DA_BUSCA;
use crate::parallel::{Progresso, em_paralelo};
use crate::prepare::{Preparado, previa};
use crate::reader::Acao;
use crate::{Biblioteca, Efeito, Erro, Impressao, Situacao, migration, original};

const LOTE: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quais {
    Faltando,
    Todas,
}

impl Biblioteca {
    pub fn refazer_miniaturas(
        &mut self,
        quais: Quais,
        progresso: Progresso<'_>,
    ) -> Result<usize, Erro> {
        let alvos = self.sem_miniatura(quais)?;
        let pasta = self.pasta.clone();
        if self.efeito == Efeito::Simular {
            let dariam_certo = em_paralelo(&alvos, progresso, |(impressao, extensao)| {
                previa(&original::caminho(&pasta, *impressao, extensao))
                    .miniatura()
                    .is_some()
            });
            return Ok(dariam_certo.into_iter().filter(|certo| *certo).count());
        }
        let mut feitas = 0;
        for (numero, lote) in alvos.chunks(LOTE).enumerate() {
            let antes = numero * LOTE;
            let avancar = |feitos: usize, _: usize| progresso(antes + feitos, alvos.len());
            let preparados = em_paralelo(lote, &avancar, |(impressao, extensao)| Preparado {
                previa: previa(&original::caminho(&pasta, *impressao, extensao)),
                impressao: *impressao,
                extensao: extensao.clone(),
                bytes: 0,
                nome: String::new(),
                na_biblioteca: true,
            });
            feitas += self.trocar_miniaturas(&preparados)?;
        }
        self.avisar();
        Ok(feitas)
    }

    pub fn refazer_busca(&mut self) -> Result<usize, Erro> {
        let transacao = self
            .conexao
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        migration::conferir(&transacao)?;
        refazer_textos(&transacao)?;
        let itens = transacao.query_row("SELECT count(*) FROM texto", [], |linha| linha.get(0))?;
        match self.efeito {
            Efeito::Gravar => transacao.commit()?,
            Efeito::Simular => transacao.rollback()?,
        }
        self.avisar();
        Ok(itens)
    }

    fn sem_miniatura(&self, quais: Quais) -> Result<Vec<(Impressao, String)>, Erro> {
        let mut consulta = self.conexao.prepare(
            "SELECT impressao, extensao FROM conteudo
             WHERE situacao IN (0, 1, 2) AND (?1 OR largura > 0)
               AND (?1 OR impressao NOT IN (SELECT impressao FROM miniaturas.miniatura))",
        )?;
        let alvos = consulta
            .query_map([quais == Quais::Todas], |linha| {
                Ok((linha.get(0)?, linha.get(1)?))
            })?
            .collect::<Result<_, _>>()?;
        Ok(alvos)
    }

    fn trocar_miniaturas(&mut self, preparados: &[Preparado]) -> Result<usize, Erro> {
        let transacao = self
            .conexao
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        migration::conferir(&transacao)?;
        let mut feitas = 0;
        for preparado in preparados {
            let Some(imagem) = preparado.previa.miniatura() else {
                continue;
            };
            transacao
                .prepare_cached("DELETE FROM miniaturas.miniatura WHERE impressao = ?1")?
                .execute([preparado.impressao])?;
            transacao
                .prepare_cached("DELETE FROM cor WHERE impressao = ?1")?
                .execute([preparado.impressao])?;
            transacao
                .prepare_cached(
                    "INSERT INTO mudanca (item, acao, em)
                     SELECT item.id, ?2, ?3 FROM item JOIN conteudo USING (impressao)
                     WHERE impressao = ?1 AND situacao <> 0",
                )?
                .execute(params![preparado.impressao, Acao::Trocou.codigo(), agora()])?;
            transacao
                .prepare_cached(
                    "UPDATE conteudo SET largura = ?2, altura = ?3, cor = ?4, situacao = ?5
                     WHERE impressao = ?1",
                )?
                .execute(params![
                    preparado.impressao,
                    imagem.largura,
                    imagem.altura,
                    imagem.cor,
                    Situacao::Inteiro.codigo()
                ])?;
            gravar_cores(&transacao, preparado)?;
            transacao
                .prepare_cached(
                    "INSERT INTO miniaturas.miniatura (impressao, dados) VALUES (?1, ?2)",
                )?
                .execute(params![preparado.impressao, imagem.dados])?;
            gravar_assinatura(&transacao, preparado.impressao, &imagem.assinatura)?;
            feitas += 1;
        }
        transacao.commit()?;
        Ok(feitas)
    }
}

pub(crate) fn refazer_textos(conexao: &Connection) -> Result<(), Erro> {
    conexao.execute_batch(&format!(
        "DROP TRIGGER texto_entrou;
         DROP TRIGGER texto_saiu;
         DROP TRIGGER texto_mudou;
         DELETE FROM texto;
         INSERT INTO texto (item, conteudo) SELECT ordem, {TEXTO_DO_ITEM} FROM item;
         INSERT INTO busca (busca) VALUES ('rebuild');
         {GATILHOS_DA_BUSCA}"
    ))?;
    Ok(())
}
