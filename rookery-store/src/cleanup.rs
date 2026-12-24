use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::time::{Duration, SystemTime};

use rusqlite::{Transaction, TransactionBehavior, params};
use uuid::Uuid;

use crate::connection::agora;
use crate::organize::apagar_etiquetas_soltas;
use crate::reader::Acao;
use crate::{Biblioteca, Efeito, Erro, Gesto, Impressao, ItemId, changeset, migration, original};

pub const PRAZO_DA_LIXEIRA: Duration = Duration::from_secs(30 * 24 * 60 * 60);
const ENTRADA_ABANDONADA: Duration = Duration::from_secs(24 * 60 * 60);
const IMPRESSAO_DO_ITEM: usize = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Limpeza {
    pub itens: usize,
    pub em_uso: usize,
    pub originais: usize,
    pub bytes: u64,
}

impl Biblioteca {
    pub fn esvaziar_lixeira(&mut self, prazo: Duration) -> Result<Limpeza, Erro> {
        let limite = antes_de_agora(prazo);
        let transacao = self
            .conexao
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        migration::conferir(&transacao)?;
        let mut limpeza = apagar_registros(&transacao, limite)?;
        let sobras = conteudos_sem_dono(&transacao)?;
        limpeza.originais = sobras.len();
        limpeza.bytes = sobras.iter().map(|(_, _, bytes)| bytes).sum();
        if self.efeito == Efeito::Simular {
            transacao.rollback()?;
            return Ok(limpeza);
        }
        for (impressao, extensao, _) in &sobras {
            transacao
                .prepare_cached("DELETE FROM conteudo WHERE impressao = ?1")?
                .execute([impressao])?;
            transacao
                .prepare_cached(
                    "INSERT OR REPLACE INTO a_apagar (impressao, extensao) VALUES (?1, ?2)",
                )?
                .execute(params![impressao, extensao])?;
        }
        esquecer_como_desfazer(&transacao, limite.min(antes_de_agora(PRAZO_DA_LIXEIRA)))?;
        apagar_etiquetas_soltas(&transacao)?;
        transacao.commit()?;
        self.avisar();
        self.apagar_marcados()?;
        self.apagar_entradas_abandonadas()?;
        Ok(limpeza)
    }

    fn apagar_marcados(&mut self) -> Result<(), Erro> {
        let transacao = self
            .conexao
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let marcados: Vec<(Impressao, String)> = transacao
            .prepare("SELECT impressao, extensao FROM a_apagar")?
            .query_map([], |linha| Ok((linha.get(0)?, linha.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let (mut apagados, mut falha) = (Vec::new(), None);
        for (impressao, extensao) in marcados {
            let voltou = transacao
                .prepare_cached("SELECT 1 FROM conteudo WHERE impressao = ?1")?
                .exists([impressao])?;
            if !voltou {
                let caminho = original::caminho(&self.pasta, impressao, &extensao);
                if let Err(erro) = apagar_se_existir(&caminho) {
                    falha.get_or_insert(erro);
                    continue;
                }
                apagados.push(impressao);
            }
            transacao
                .prepare_cached("DELETE FROM a_apagar WHERE impressao = ?1")?
                .execute([impressao])?;
        }
        transacao.commit()?;
        self.mexer_nas_miniaturas(|transacao| {
            let mut apagar = transacao
                .prepare_cached("DELETE FROM miniaturas.miniatura WHERE impressao = ?1")?;
            for impressao in &apagados {
                apagar.execute([impressao])?;
            }
            Ok(())
        })?;
        falha.map_or(Ok(()), Err)
    }

    fn apagar_entradas_abandonadas(&self) -> Result<(), Erro> {
        let Ok(entradas) = fs::read_dir(original::pasta_de_entrada(&self.pasta)) else {
            return Ok(());
        };
        for caminho in entradas
            .filter_map(Result::ok)
            .map(|entrada| entrada.path())
        {
            let nome = caminho.file_name().and_then(|nome| nome.to_str());
            if nome
                .and_then(idade)
                .is_some_and(|idade| idade > ENTRADA_ABANDONADA)
            {
                apagar_se_existir(&caminho)?;
            }
        }
        Ok(())
    }
}

fn apagar_se_existir(caminho: &Path) -> Result<(), Erro> {
    match fs::remove_file(caminho) {
        Err(causa) if causa.kind() != ErrorKind::NotFound => Err(Erro::arquivo(caminho)(causa)),
        _ => Ok(()),
    }
}

fn antes_de_agora(prazo: Duration) -> i64 {
    agora().saturating_sub(i64::try_from(prazo.as_millis()).unwrap_or(i64::MAX))
}

fn idade(nome: &str) -> Option<Duration> {
    let (segundos, _) = Uuid::parse_str(nome).ok()?.get_timestamp()?.to_unix();
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH + Duration::from_secs(segundos))
        .ok()
}

fn apagar_registros(transacao: &Transaction<'_>, limite: i64) -> Result<Limpeza, Erro> {
    let em_uso = transacao.query_row(
        "SELECT count(*) FROM item WHERE lixeira_em <= ?1 AND id IN (SELECT item FROM uso)",
        [limite],
        |linha| linha.get(0),
    )?;
    let vencidos: Vec<ItemId> = transacao
        .prepare("SELECT id FROM item WHERE lixeira_em <= ?1 AND id NOT IN (SELECT item FROM uso)")?
        .query_map([limite], |linha| linha.get(0))?
        .collect::<Result<_, _>>()?;
    let mut apagar = transacao.prepare("DELETE FROM item WHERE id = ?1")?;
    let mut anotar =
        transacao.prepare("INSERT INTO mudanca (item, acao, em) VALUES (?1, ?2, ?3)")?;
    for item in &vencidos {
        apagar.execute([item])?;
        anotar.execute(params![item, Acao::Apagou.codigo(), agora()])?;
    }
    transacao.execute(
        "WITH RECURSIVE ficam (id, mae) AS (
             SELECT id, mae FROM pasta WHERE lixeira_em IS NULL OR lixeira_em > ?1
             UNION SELECT pasta.id, pasta.mae FROM pasta JOIN ficam ON pasta.id = ficam.mae
         )
         DELETE FROM pasta WHERE id NOT IN (SELECT id FROM ficam)",
        [limite],
    )?;
    transacao.execute(
        "DELETE FROM consulta_salva WHERE lixeira_em <= ?1",
        [limite],
    )?;
    Ok(Limpeza {
        itens: vencidos.len(),
        em_uso,
        ..Limpeza::default()
    })
}

fn conteudos_sem_dono(transacao: &Transaction<'_>) -> Result<Vec<(Impressao, String, u64)>, Erro> {
    let lembrados = conteudos_lembrados(transacao)?;
    let mut consulta = transacao.prepare(
        "SELECT impressao, extensao, bytes FROM conteudo
         WHERE impressao NOT IN (SELECT impressao FROM item)
           AND impressao NOT IN (SELECT impressao FROM item_versao)",
    )?;
    let mut sobras: Vec<(Impressao, String, u64)> = consulta
        .query_map([], |linha| {
            Ok((linha.get(0)?, linha.get(1)?, linha.get(2)?))
        })?
        .collect::<Result<_, _>>()?;
    sobras.retain(|(impressao, _, _)| !lembrados.contains(impressao));
    Ok(sobras)
}

fn conteudos_lembrados(transacao: &Transaction<'_>) -> Result<HashSet<Impressao>, Erro> {
    let mut consulta = transacao
        .prepare("SELECT mudancas FROM operacao WHERE gesto = ?1 AND mudancas NOT NULL")?;
    let mut trocas = consulta.query([Gesto::TrocarConteudo.codigo()])?;
    let mut existe = transacao.prepare("SELECT 1 FROM item WHERE ordem = ?1")?;
    let mut lembrados = HashSet::new();
    while let Some(troca) = trocas.next()? {
        let mudancas: Vec<u8> = troca.get(0)?;
        for linha in changeset::ler(&mudancas)? {
            if linha.tabela == "item" && existe.exists([linha.valor(0)])? {
                lembrados.extend(linha.impressoes(IMPRESSAO_DO_ITEM));
            }
        }
    }
    Ok(lembrados)
}

fn esquecer_como_desfazer(transacao: &Transaction<'_>, limite: i64) -> Result<(), Erro> {
    transacao.execute(
        "UPDATE operacao SET mudancas = NULL WHERE em <= ?1 AND mudancas IS NOT NULL",
        [limite],
    )?;
    Ok(())
}
