use std::collections::HashSet;

use rusqlite::hooks::Action;
use rusqlite::session::{ChangesetItem, ConflictAction, ConflictType, invert_strm};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};

use crate::changeset::{self, Linha, Tocadas, que_entraram};
use crate::connection::agora;
use crate::history::{Estado, Registro};
use crate::reader::Acao;
use crate::{Biblioteca, Erro, Gesto, ItemId, migration};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sentido {
    Desfazer,
    Refazer,
}

impl Sentido {
    const fn alvo(self) -> &'static str {
        match self {
            Self::Desfazer => {
                "SELECT numero, gesto FROM operacao
                 WHERE app = ?1 AND desfeita = 0 AND gesto <> ?2
                 ORDER BY numero DESC LIMIT 1"
            }
            Self::Refazer => {
                "SELECT numero, gesto FROM operacao
                 WHERE app = ?1 AND desfeita = 1 AND gesto <> ?2
                 ORDER BY numero LIMIT 1"
            }
        }
    }

    const fn se_der_certo(self) -> Estado {
        match self {
            Self::Desfazer => Estado::Desfeita,
            Self::Refazer => Estado::Feita,
        }
    }

    const fn se_algo_mudou(self) -> Estado {
        match self {
            Self::Desfazer => Estado::Presa,
            Self::Refazer => Estado::Abandonada,
        }
    }
}

impl Biblioteca {
    pub fn desfazer(&mut self) -> Result<Gesto, Erro> {
        self.virar(Sentido::Desfazer)
    }

    pub fn refazer(&mut self) -> Result<Gesto, Erro> {
        self.virar(Sentido::Refazer)
    }

    fn virar(&mut self, sentido: Sentido) -> Result<Gesto, Erro> {
        let transacao = self
            .conexao
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        migration::conferir(&transacao)?;
        let (numero, gesto) = procurar_operacao(&transacao, &self.autor.app, sentido)?;
        let registro = Registro {
            transacao: &transacao,
            agora: agora(),
            operacao: numero,
        };
        transacao.execute_batch("SAVEPOINT virada")?;
        let (estado, resposta) = match virar_operacao(&registro, gesto, sentido) {
            Ok(()) => (sentido.se_der_certo(), Ok(gesto)),
            Err(Erro::MudouDepois) => {
                transacao.execute_batch("ROLLBACK TO virada")?;
                (sentido.se_algo_mudou(), Err(Erro::MudouDepois))
            }
            Err(erro) => return Err(erro),
        };
        transacao.execute_batch("RELEASE virada")?;
        transacao.execute(
            "UPDATE operacao SET desfeita = ?2 WHERE numero = ?1",
            params![numero, estado.codigo()],
        )?;
        self.efeito.concluir(transacao)?;
        self.avisar();
        resposta
    }
}

fn procurar_operacao(
    transacao: &Transaction<'_>,
    app: &str,
    sentido: Sentido,
) -> Result<(i64, Gesto), Erro> {
    let achada: Option<(i64, u8)> = transacao
        .query_row(
            sentido.alvo(),
            params![app, Gesto::Consertar.codigo()],
            |linha| Ok((linha.get(0)?, linha.get(1)?)),
        )
        .optional()?;
    achada
        .and_then(|(numero, codigo)| Some((numero, Gesto::do_codigo(codigo)?)))
        .ok_or(Erro::NadaParaDesfazer)
}

fn virar_operacao(registro: &Registro<'_>, gesto: Gesto, sentido: Sentido) -> Result<(), Erro> {
    if gesto == Gesto::Guardar {
        return virar_guardados(registro, sentido);
    }
    let transacao = registro.transacao;
    let guardadas: Option<Vec<u8>> = transacao.query_row(
        "SELECT mudancas FROM operacao WHERE numero = ?1",
        [registro.operacao],
        |linha| linha.get(0),
    )?;
    let guardadas = guardadas.ok_or(Erro::MudouDepois)?;
    if gesto == Gesto::Juntar && sentido == Sentido::Refazer {
        exigir_itens_intocados(registro)?;
    }
    let linhas = changeset::ler(&guardadas)?;
    exigir_que_ninguem_mudou(registro, &linhas)?;
    let etiquetados = itens_das_etiquetas(transacao, &linhas)?;
    match sentido {
        Sentido::Refazer => aplicar(transacao, &guardadas)?,
        Sentido::Desfazer => {
            exigir_pastas_vazias(transacao, &linhas)?;
            let alheias = EtiquetasAlheias::separar(transacao, &linhas)?;
            aplicar(transacao, &ao_contrario(&guardadas)?)?;
            alheias.devolver(transacao)?;
        }
    }
    exigir_arvore_inteira(transacao)?;
    let acao = if gesto == Gesto::TrocarConteudo {
        Acao::Trocou
    } else {
        Acao::Mudou
    };
    let da_operacao = itens_da_operacao(transacao, registro.operacao)?;
    let itens: HashSet<ItemId> = da_operacao
        .into_iter()
        .chain(etiquetados)
        .chain(itens_das_etiquetas(transacao, &linhas)?)
        .collect();
    for item in itens {
        registro.refazer_texto(item)?;
        registro.anotar(item, acao)?;
    }
    registro.anotar_organizacao()
}

fn virar_guardados(registro: &Registro<'_>, sentido: Sentido) -> Result<(), Erro> {
    let (esperado, lixeira, acao) = match sentido {
        Sentido::Desfazer => ("NULL", Some(registro.agora), Acao::FoiParaLixeira),
        Sentido::Refazer => ("NOT NULL", None, Acao::Voltou),
    };
    let no_lugar: bool = registro.transacao.query_row(
        &format!(
            "SELECT NOT EXISTS (
                 SELECT 1 FROM (SELECT DISTINCT item FROM mudanca WHERE operacao = ?1) AS guardado
                 LEFT JOIN item ON item.id = guardado.item AND item.lixeira_em IS {esperado}
                 WHERE item.id IS NULL
             )"
        ),
        [registro.operacao],
        |linha| linha.get(0),
    )?;
    if !no_lugar {
        return Err(Erro::MudouDepois);
    }
    exigir_itens_intocados(registro)?;
    let mut troca = registro
        .transacao
        .prepare_cached("UPDATE item SET lixeira_em = ?2 WHERE id = ?1")?;
    for item in itens_da_operacao(registro.transacao, registro.operacao)? {
        troca.execute(params![item, lixeira])?;
        registro.anotar(item, acao)?;
    }
    Ok(())
}

fn exigir_itens_intocados(registro: &Registro<'_>) -> Result<(), Erro> {
    let tocados: bool = registro.transacao.query_row(
        "WITH meu (item) AS (SELECT item FROM mudanca WHERE operacao = ?1 AND acao <> ?2)
         SELECT EXISTS (
             SELECT 1 FROM mudanca JOIN operacao ON operacao.numero = mudanca.operacao
             WHERE operacao.numero > ?1 AND operacao.desfeita IN (0, 2)
               AND mudanca.item IN (SELECT item FROM meu)
         ) OR EXISTS (
             SELECT 1 FROM mudanca JOIN operacao ON operacao.numero = mudanca.operacao
             WHERE mudanca.numero > (SELECT max(numero) FROM mudanca WHERE operacao = ?1)
               AND operacao.numero < ?1
               AND operacao.app <> (SELECT app FROM operacao WHERE numero = ?1)
               AND mudanca.item IN (SELECT item FROM meu)
         )",
        params![registro.operacao, Acao::Organizou.codigo()],
        |linha| linha.get(0),
    )?;
    if tocados {
        Err(Erro::MudouDepois)
    } else {
        Ok(())
    }
}

fn itens_da_operacao(transacao: &Transaction<'_>, numero: i64) -> Result<Vec<ItemId>, Erro> {
    let mut consulta = transacao.prepare(
        "SELECT DISTINCT mudanca.item FROM mudanca JOIN item ON item.id = mudanca.item
         WHERE operacao = ?1",
    )?;
    let itens = consulta
        .query_map([numero], |linha| linha.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(itens)
}

fn exigir_que_ninguem_mudou(registro: &Registro<'_>, linhas: &[Linha]) -> Result<(), Erro> {
    let minhas = Tocadas::por(linhas);
    let mut depois = registro.transacao.prepare(
        "SELECT mudancas FROM operacao
         WHERE numero > ?1 AND desfeita IN (0, 2) AND mudancas IS NOT NULL",
    )?;
    let mut depois = depois.query([registro.operacao])?;
    while let Some(outra) = depois.next()? {
        let outra: Vec<u8> = outra.get(0)?;
        if minhas.cruzam(&Tocadas::por(&changeset::ler(&outra)?)) {
            return Err(Erro::MudouDepois);
        }
    }
    Ok(())
}

fn exigir_pastas_vazias(transacao: &Transaction<'_>, linhas: &[Linha]) -> Result<(), Erro> {
    let mut ocupada = transacao.prepare_cached(
        "SELECT 1 WHERE EXISTS (SELECT 1 FROM item_pasta WHERE pasta = ?1)
                     OR EXISTS (SELECT 1 FROM pasta WHERE mae = ?1)",
    )?;
    for pasta in que_entraram(linhas, "pasta") {
        if ocupada.exists([pasta])? {
            return Err(Erro::MudouDepois);
        }
    }
    Ok(())
}

fn exigir_arvore_inteira(transacao: &Transaction<'_>) -> Result<(), Erro> {
    let perdidas: bool = transacao.query_row(
        "WITH RECURSIVE alcance (id) AS (
             SELECT id FROM pasta WHERE mae IS NULL AND lixeira_em IS NULL
             UNION SELECT pasta.id FROM pasta JOIN alcance ON pasta.mae = alcance.id
             WHERE pasta.lixeira_em IS NULL
         )
         SELECT EXISTS (
             SELECT 1 FROM pasta WHERE lixeira_em IS NULL AND id NOT IN (SELECT id FROM alcance)
         )",
        [],
        |linha| linha.get(0),
    )?;
    if perdidas {
        Err(Erro::MudouDepois)
    } else {
        Ok(())
    }
}

struct EtiquetasAlheias {
    etiquetas: Vec<(Vec<u8>, String, String)>,
    ligacoes: Vec<(i64, Vec<u8>)>,
}

impl EtiquetasAlheias {
    fn separar(transacao: &Transaction<'_>, linhas: &[Linha]) -> Result<Self, Erro> {
        let minhas: HashSet<(i64, Vec<u8>)> = linhas
            .iter()
            .filter(|linha| linha.tabela == "item_etiqueta")
            .filter_map(Linha::ligacao)
            .collect();
        let mut alheias = Self {
            etiquetas: Vec::new(),
            ligacoes: Vec::new(),
        };
        for etiqueta in que_entraram(linhas, "etiqueta") {
            let ligacoes = transacao
                .prepare_cached("SELECT item, etiqueta FROM item_etiqueta WHERE etiqueta = ?1")?
                .query_map([&etiqueta], |linha| Ok((linha.get(0)?, linha.get(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            let dos_outros: Vec<_> = ligacoes
                .into_iter()
                .filter(|ligacao| !minhas.contains(ligacao))
                .collect();
            if dos_outros.is_empty() {
                continue;
            }
            alheias.ligacoes.extend(dos_outros);
            alheias.etiquetas.push(transacao.query_row(
                "SELECT id, chave, nome FROM etiqueta WHERE id = ?1",
                [&etiqueta],
                |linha| Ok((linha.get(0)?, linha.get(1)?, linha.get(2)?)),
            )?);
        }
        Ok(alheias)
    }

    fn devolver(&self, transacao: &Transaction<'_>) -> Result<(), Erro> {
        for (id, chave, nome) in &self.etiquetas {
            transacao.execute(
                "INSERT INTO etiqueta (id, chave, nome) VALUES (?1, ?2, ?3)",
                params![id, chave, nome],
            )?;
        }
        for (item, etiqueta) in &self.ligacoes {
            transacao.execute(
                "INSERT INTO item_etiqueta (item, etiqueta) VALUES (?1, ?2)",
                params![item, etiqueta],
            )?;
        }
        Ok(())
    }
}

fn itens_das_etiquetas(transacao: &Transaction<'_>, linhas: &[Linha]) -> Result<Vec<ItemId>, Erro> {
    let etiquetas: HashSet<Vec<u8>> = linhas
        .iter()
        .filter(|linha| linha.tabela == "etiqueta")
        .filter_map(Linha::identidade)
        .collect();
    let mut consulta = transacao.prepare_cached(
        "SELECT id FROM item JOIN item_etiqueta ON item_etiqueta.item = item.ordem
         WHERE item_etiqueta.etiqueta = ?1",
    )?;
    let mut itens = Vec::new();
    for etiqueta in etiquetas {
        for item in consulta.query_map([etiqueta], |linha| linha.get(0))? {
            itens.push(item?);
        }
    }
    Ok(itens)
}

fn ao_contrario(mudancas: &[u8]) -> Result<Vec<u8>, Erro> {
    let mut entrada = mudancas;
    let mut contrario = Vec::new();
    invert_strm(&mut entrada, &mut contrario)?;
    Ok(contrario)
}

fn aplicar(transacao: &Transaction<'_>, mudancas: &[u8]) -> Result<(), Erro> {
    let mut entrada = mudancas;
    transacao
        .apply_strm(&mut entrada, None::<fn(&str) -> bool>, decidir)
        .map_err(|_| Erro::MudouDepois)
}

fn decidir(conflito: ConflictType, mudanca: &ChangesetItem) -> ConflictAction {
    let pode_seguir = match conflito {
        ConflictType::SQLITE_CHANGESET_NOTFOUND => mudanca
            .op()
            .is_ok_and(|operacao| operacao.code() == Action::SQLITE_DELETE),
        ConflictType::SQLITE_CHANGESET_CONFLICT => mudanca
            .op()
            .is_ok_and(|operacao| operacao.table_name() == "etiqueta"),
        _ => false,
    };
    if pode_seguir {
        ConflictAction::SQLITE_CHANGESET_OMIT
    } else {
        ConflictAction::SQLITE_CHANGESET_ABORT
    }
}
